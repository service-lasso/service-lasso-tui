mod common;
use common::{page, response, serve, service};
use lasso_core::{Client, Error, Graph};
use serde_json::{Value, json};

const NOW: &str = "2026-01-01T00:00:00.000Z";

fn envelope(data: Value) -> Value {
    let mut value = page(vec![], None);
    value["data"] = data;
    value
}

fn read<T>(path: &str, body: Value, call: impl FnOnce(&Client) -> T) -> T {
    serve(vec![(path.into(), response(200, body))], call)
}

fn available() -> Value {
    json!({"supported":true,"available":true,"reasonCode":null})
}

fn edge(source: &str) -> Value {
    json!({"fromServiceId":source,"toServiceId":"api","kind":"service","state":"satisfied"})
}

#[test]
fn detail_allows_only_matching_public_metadata() {
    let body = envelope(json!({
        "summary":service("api"),"provider":{"role":"service","availability":available()},
        "dependencies":[edge("db")],
        "endpoints":[{"label":"web","protocol":"https","port":443,"availability":available()}],
        "variableMetadata":[{"name":"KEY","scope":"manifest","resolution":"masked"}],
        "setupMetadata":[{"stepId":"init","description":"Initialize","rerun":"manual",
            "definitionRevision":"r1","inputFields":[],"status":null,"availability":available(),"expectedRevision":"r1"}],
        "actionMetadata":[{"actionId":"clean","description":"Clean","definitionRevision":"r1",
            "payloadPolicy":{"inline":false,"references":false,"allowMixed":false,"required":false},
            "inputFields":null,"payloadReferences":[],"requiredProfile":"operator","requiredScopes":[],
            "declaredPermission":"service:read","availability":available(),"expectedRevision":"r1"}]
    }));
    let detail = |data| read("/services/api", data, |client| client.detail("api"));
    let value = detail(body.clone()).unwrap();
    assert_eq!(value.action_metadata[0].action_id, "clean");
    assert_eq!(value.setup_metadata[0].step_id, "init");
    assert_eq!(value.endpoints[0].port, Some(443));
    for (key, bad) in [
        ("/summary/serviceId", json!("other")),
        ("/provider/availability/available", json!(false)),
        ("/dependencies/0/toServiceId", json!("db")),
        ("/endpoints/0/port", json!(0)),
        (
            "/actionMetadata/0/inputFields",
            json!({"secret":"fixture-only"}),
        ),
        ("/setupMetadata/0/definitionRevision", json!("other")),
        ("/variableMetadata/0/name", json!("\u{1b}[31m")),
    ] {
        let mut reject = body.clone();
        *reject["data"].pointer_mut(key).unwrap() = bad;
        assert_eq!(detail(reject).unwrap_err(), Error::InvalidResponse);
    }
}

#[test]
fn logs_preserve_window_and_bind_stream_service_and_rows() {
    let row = json!({"rowId":"l1","serviceId":"api","stream":"stderr","runId":"run","time":NOW,"text":"A & B","truncated":true});
    let mut body = page(vec![row.clone()], Some("next"));
    body["data"]["truncated"] = json!(true);
    let logs = |data| {
        read(
            "/services/api/logs?limit=25&stream=stderr&search=A+%26+B&cursor=before",
            data,
            |client| client.logs("api", "stderr", "A & B", Some("before")),
        )
    };
    let value = logs(body.clone()).unwrap();
    assert!(value.truncated && value.rows[0].truncated);
    assert_eq!(value.next_cursor.as_deref(), Some("next"));
    for (key, bad) in [
        ("/rows/0/serviceId", json!("other")),
        ("/rows/0/stream", json!("stdout")),
        ("/rows/0/text", json!("bad\ntext")),
        ("/rows/0/time", json!("now")),
        ("/rows", json!([row, row])),
        ("/nextCursor", json!("before")),
    ] {
        let mut reject = body.clone();
        *reject["data"].pointer_mut(key).unwrap() = bad;
        assert_eq!(logs(reject).unwrap_err(), Error::InvalidResponse);
    }
}

#[test]
fn runtime_preserves_nulls_and_rejects_mismatches() {
    let body = envelope(json!({
        "observedAt":NOW,"coreUptimeMs":5000,"activeOperations":{"scope":"workspace","count":2},
        "rows":[{"serviceId":"api","stackIntent":"optional","uptimeMs":null,"restartCount":null},
            {"serviceId":"db","uptimeMs":500,"restartCount":0}],
        "incidents":[{"at":NOW,"serviceId":"api","kind":"health_failed"}]
    }));
    let runtime = |data| {
        read(
            "/stack-runtime?serviceId=api&serviceId=db",
            data,
            |client| client.stack_runtime(&["api".into(), "db".into()]),
        )
    };
    let frame = runtime(body.clone()).unwrap();
    assert_eq!(frame.active_operations, Some(2));
    assert_eq!(frame.rows[0].uptime_ms, None);
    assert_eq!(frame.rows[1].restart_count, Some(0));
    for (key, bad) in [
        ("/rows/0/serviceId", json!("db")),
        ("/rows/1/restartCount", json!(-1)),
        ("/incidents/0/serviceId", json!("other")),
        ("/activeOperations/scope", json!("local")),
        ("/incidents/0/at", json!("2026-01-01T00:00:00.001Z")),
    ] {
        let mut reject = body.clone();
        *reject["data"].pointer_mut(key).unwrap() = bad;
        assert_eq!(runtime(reject).unwrap_err(), Error::InvalidResponse);
    }
}

fn fragment(id: &str, edges: Vec<Value>, offset: usize, total: usize) -> Value {
    let complete = offset + edges.len() == total;
    json!({"node":{"serviceId":id,"role":"service","presence":"present","availability":available()},
        "edges":edges,"edgeOffset":offset,"edgeTotal":total,"complete":complete})
}
fn graph(first: Value, last: Value) -> Result<Graph, Error> {
    serve(
        vec![
            ("/graph?limit=10".into(), response(200, first)),
            ("/graph?limit=10&cursor=abc%3A1".into(), response(200, last)),
        ],
        Client::graph,
    )
}

#[test]
fn graph_reassembles_only_complete_consistent_snapshots() {
    let first = page(vec![fragment("api", vec![edge("db")], 0, 2)], Some("abc:1"));
    let mut last = page(
        vec![
            fragment("api", vec![edge("redis")], 1, 2),
            fragment("db", vec![], 0, 0),
            fragment("redis", vec![], 0, 0),
        ],
        None,
    );
    last["data"]["rows"][2]["node"] = json!({"serviceId":"redis","role":"unknown","presence":"missing","availability":{"supported":true,"available":false,"reasonCode":"dependency_blocked"}});
    last["data"]["rows"][0]["edges"][0]["state"] = json!("blocked");
    let result = graph(first.clone(), last.clone()).unwrap();
    assert_eq!((result.nodes.len(), result.edges.len()), (3, 2));
    assert_eq!(result.nodes[2].presence, "missing");
    for (key, bad) in [
        ("/snapshotId", json!("other")),
        ("/sourceRevision", json!("other")),
        ("/expiresAt", json!("2098-01-01T00:00:00.000Z")),
        ("/nextCursor", json!("abc:1")),
        ("/truncated", json!(true)),
        ("/rows/0/node/role", json!("provider")),
        ("/rows/0/edgeOffset", json!(0)),
        ("/rows/0/edgeTotal", json!(4)),
        ("/rows/0/edges/0/fromServiceId", json!("db")),
        ("/rows/0/edges/0/fromServiceId", json!("unknown")),
        ("/rows/1/node/serviceId", json!("api")),
        ("/rows/0/complete", json!(false)),
    ] {
        let mut reject = last.clone();
        *reject["data"].pointer_mut(key).unwrap() = bad;
        assert!(graph(first.clone(), reject).is_err(), "{key}");
    }
    assert_eq!(
        graph(first, page(vec![], None)).unwrap_err(),
        Error::Incomplete
    );
}

#[test]
fn invalid_queries_are_rejected_before_io_and_errors_are_closed() {
    let client = Client::new("http://127.0.0.1:1", "fixture-only").unwrap();
    assert_eq!(
        client.detail("../admin").unwrap_err(),
        Error::InvalidResponse
    );
    assert_eq!(
        client
            .logs("api", "combined", &"x".repeat(257), None)
            .unwrap_err(),
        Error::InvalidResponse
    );
    assert_eq!(
        client.stack_runtime(&["a".into(), "a".into()]).unwrap_err(),
        Error::InvalidResponse
    );
    assert_eq!(
        client
            .stack_runtime(&(0..26).map(|i| i.to_string()).collect::<Vec<_>>())
            .unwrap_err(),
        Error::InvalidResponse
    );
    let err = serve(
        vec![(
            "/services/api/logs?limit=25&stream=combined".into(),
            response(410, "fixture-only"),
        )],
        |c| c.logs("api", "combined", "", None),
    )
    .unwrap_err();
    assert_eq!(err, Error::Incomplete);
    assert!(!err.to_string().contains("fixture-only"));
}

#[test]
fn check_history_preserves_gaps_failures_and_window() {
    let body = envelope(json!({"observedAt":NOW,"windowSeconds":900,"rows":[
        {"serviceId":"api","state":"configured","samples":[
        {"at":"2025-12-31T23:45:00.000Z","passed":true,"durationMs":0},
        {"at":"2025-12-31T23:59:59.000Z","passed":false,"durationMs":80},
        {"at":NOW,"passed":true,"durationMs":2}]},
        {"serviceId":"db","state":"not_configured","samples":[]}]}));
    let history = |body| {
        read(
            "/health-check-samples?serviceId=api&serviceId=db",
            body,
            |c| c.http_history(&["api".into(), "db".into()]),
        )
    };
    let rows = history(body.clone()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].last_ms, 2);
    assert_eq!(rows[0].buckets[0], Some(true));
    assert_eq!(rows[0].buckets[1], None);
    assert_eq!(rows[0].buckets[29], Some(false));
    for (path, value) in [
        ("/windowSeconds", json!(901)),
        ("/rows/1/serviceId", json!("api")),
        ("/rows/0/state", json!("not_configured")),
        ("/rows/0/samples/1/at", json!("2026-01-01T00:01:00.000Z")),
        ("/rows/0/samples/0/at", json!("2025-12-31T23:44:59.999Z")),
        ("/rows/0/samples/0/at", json!(NOW)),
        ("/rows/0/samples/2/durationMs", json!(-1)),
        (
            "/rows/0/samples",
            json!(vec![body["data"]["rows"][0]["samples"][2].clone(); 61]),
        ),
    ] {
        let mut bad = body.clone();
        *bad["data"].pointer_mut(path).unwrap() = value;
        assert_eq!(history(bad).unwrap_err(), Error::InvalidResponse);
    }
}

#[test]
fn broker_and_instance_reads_use_the_real_metadata_routes_and_fail_closed() {
    use lasso_core::Collection;
    for (route, kind, row) in [
        (
            "/secrets-broker?limit=25",
            Collection::Broker,
            json!({"rowId":"services/api/session", "ref":"services/api/session", "status":"present", "provider":"vault", "namespace":"services/api", "serviceIds":["api"], "value":"PRIVATE"}),
        ),
        (
            "/instances?limit=25",
            Collection::Instances,
            json!({"id":"sl_0123456789abcdef", "name":"Local", "status":"active", "baseUrl":"http://127.0.0.1:5050", "lastSeen":null, "token":"PRIVATE"}),
        ),
    ] {
        let rows = read(route, page(vec![row], None), |client| client.records(kind)).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(!format!("{rows:?}").contains("PRIVATE"));
        let denied = serve(
            vec![(
                route.into(),
                response(403, json!({"error":{"message":"PRIVATE"}})),
            )],
            |client| client.records(kind),
        );
        assert!(denied.is_err());
        assert!(!format!("{denied:?}").contains("PRIVATE"));
    }
}

mod form_sources {
    use super::common;
    use common::{response, serve};
    use serde_json::{Value, json};
    fn body(fixture: &str, case: &str) -> String {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        let case = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == case)
            .unwrap();
        let data: Value = serde_json::from_str(case["form"].as_str().unwrap()).unwrap();
        json!({"contractVersion":"service-lasso-operator.v2","requestId":"reference","generatedAt":"2026-12-26T00:00:00.000Z","data":data}).to_string()
    }
    #[test]
    fn form_sources_use_bounded_authenticated_read_routes_only() {
        // Use real-reference admitted shapes; server asserts each exact GET and header.
        let config = body(
            include_str!("fixtures/config-forms-go.json"),
            "template_entry-set",
        );
        let setup = body(
            include_str!("fixtures/service-forms-go.json"),
            "setup-valid",
        );
        let removal = body(
            include_str!("fixtures/service-forms-go.json"),
            "removal-valid",
        );
        let action = body(
            include_str!("fixtures/action-forms-go.json"),
            "inline-valid",
        );
        serve(
            vec![
                (
                    "/services/fixture/config-form".into(),
                    response(200, config),
                ),
                ("/services/fixture/setup-form".into(), response(200, setup)),
                (
                    "/services/fixture/removal-form".into(),
                    response(200, removal),
                ),
                (
                    "/services/fixture/action-form".into(),
                    response(200, action),
                ),
            ],
            |client| {
                assert_eq!(
                    client.config_form("fixture").unwrap().service_id(),
                    "fixture"
                );
                assert_eq!(
                    client.setup_form("fixture").unwrap().steps()[0].id(),
                    "step"
                );
                assert_eq!(
                    client.removal_form("fixture").unwrap().categories().len(),
                    6
                );
                assert_eq!(
                    client.action_form("fixture").unwrap().actions()[0].id(),
                    "run"
                );
                assert!(client.config_form("../foreign").is_err());
                assert!(client.setup_form("../foreign").is_err());
                assert!(client.removal_form("../foreign").is_err());
                assert!(client.action_form("../foreign").is_err());
            },
        );
    }
}

#[test]
fn declared_action_detail_admits_source_schema_but_discards_private_grants() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/action-forms-go.json")).unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "inline-valid")
        .unwrap();
    let form: Value = serde_json::from_str(case["form"].as_str().unwrap()).unwrap();
    let mut action = form["actions"][0].clone();
    action["definitionRevision"] = json!("r1");
    action["inputFields"]["nodes"][1]["constraints"]["enum"] = json!(["private-schema-canary"]);
    let body = envelope(
        json!({"summary":service("api"),"provider":{"role":"service","availability":available()},"dependencies":[],"endpoints":[],"variableMetadata":[],"setupMetadata":[],"actionMetadata":[action]}),
    );
    let detail = read("/services/api", body.clone(), |client| client.detail("api")).unwrap();
    assert_eq!(detail.action_metadata[0].action_id, "run");
    let diagnostic = format!("{detail:?}");
    for private in [
        "issued-a",
        "conditional",
        "private-schema-canary",
        "payloadPolicy",
    ] {
        assert!(!diagnostic.contains(private));
    }
    // A same-looking reference from another action is not independent authority.
    let mut duplicate = body.clone();
    let mut second = duplicate["data"]["actionMetadata"][0].clone();
    second["actionId"] = json!("second");
    duplicate["data"]["actionMetadata"]
        .as_array_mut()
        .unwrap()
        .push(second);
    assert!(read("/services/api", duplicate, |client| client.detail("api")).is_err());
    let raw = body.to_string().replace(
        "\"additionalProperties\":false",
        "\"additionalProperties\":false,\"additionalProperties\":false",
    );
    assert!(
        serve(
            vec![("/services/api".into(), response(200, raw))],
            |client| client.detail("api")
        )
        .is_err()
    );
}

#[test]
fn fleet_default_extended_and_recovery_use_exact_authenticated_read_paths() {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/fleet-go.json")).unwrap();
    let data = |name: &str| {
        let case = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap();
        envelope(serde_json::from_str(case["data"].as_str().unwrap()).unwrap())
    };
    serve(
        vec![
            (
                "/runtime/availability".into(),
                response(200, data("legacy")),
            ),
            (
                "/runtime/availability?actions=extended".into(),
                response(200, data("extended")),
            ),
            (
                "/services/api/recovery?limit=25".into(),
                response(200, data("doctor-denied")),
            ),
        ],
        |client| {
            assert!(
                !client
                    .fleet_availability_projection(false)
                    .unwrap()
                    .is_extended()
            );
            let extended = client.fleet_availability_projection(true).unwrap();
            assert_eq!(extended.startup(), Some(false));
            assert_eq!(extended.capabilities().count(), 4);
            let recovery = client.recovery("api", None).unwrap();
            assert!(!recovery.doctor_availability().available);
            assert!(recovery.history().rows.is_empty());
            assert!(client.recovery("../foreign", None).is_err());
            assert!(client.recovery("api", Some("\nprivate")).is_err());
        },
    );
}
