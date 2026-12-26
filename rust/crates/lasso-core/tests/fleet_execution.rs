use lasso_core::{
    Client, LifecycleError,
    forms::{FleetAction, FleetReadback},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
#[derive(Clone, Copy)]
enum Mode {
    Good,
    Legacy,
    OtherRefusal,
    MalformedRefusal,
    DuplicateRefusal,
    OversizedRefusal,
    UnauthorizedRefusal,
    GenerationDrift,
    StartupDrift,
    ActorDrift,
    Denied,
    WrongTargets,
    EmptyTargets,
    PriorPhrase,
    LostSubmission,
    WrongReceipt,
    ReadbackFailure,
}
#[derive(Default)]
struct State {
    reads: usize,
    defaults: usize,
    executes: usize,
    running: bool,
}
fn available() -> Value {
    json!({"supported":true,"available":true,"reasonCode":null})
}
fn envelope(data: Value) -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":data})
}
fn context(drift: bool) -> Value {
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":{"instanceBinding":format!("slrc_{}","a".repeat(64)),"workspaceBinding":format!("slrc_{}","b".repeat(64)),"actorBinding":format!("slrc_{}",if drift{"f"}else{"c"}.repeat(64)),"clientBinding":format!("slrc_{}","d".repeat(64))}})
}
fn discovery() -> Value {
    json!({"metadataRevision":"metadata","modelEpoch":"epoch","supportedJourneys":["overview"],"mutationSemantics":"legacy_serialized_current_model","limits":{"requestBytes":65536,"responseBytes":262144,"errorBytes":8192,"depth":16,"totalValues":8192,"propertyNameBytes":128,"publicStringBytes":4096,"idBytes":128,"summaryBytes":512,"displayNameBytes":256,"descriptionBytes":1024,"pageRows":100,"contextBytes":4096},"capabilities":[{"id":"read_overview","availability":available(),"requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]}]})
}
fn availability(mode: Mode, reads: usize, legacy: bool) -> Value {
    let allowed = if matches!(mode, Mode::Denied) {
        json!({"supported":true,"available":false,"reasonCode":"permission_denied"})
    } else {
        available()
    };
    let actions = [
        (
            "runtime_start_all",
            "administrator",
            "service-lasso:runtime:admin",
        ),
        (
            "runtime_stop_all",
            "administrator",
            "service-lasso:runtime:admin",
        ),
        (
            "runtime_reload",
            "operator",
            "service-lasso:lifecycle:write",
        ),
        (
            "runtime_set_autostart",
            "maintainer",
            "service-lasso:config:write",
        ),
    ];
    let n = if legacy { 2 } else { 4 };
    let caps:Vec<_>=actions.iter().take(n).map(|(id,role,scope)|json!({"id":id,"availability":allowed,"requiredProfile":role,"requiredScopes":["service-lasso:read",scope],"confirmationPolicy":"required","bindingRequirements":["graph_revision","definition_revision","runtime_generation","model_epoch","allocation_revision","artifact_revision"]})).collect();
    let bindings:Vec<_>=actions.iter().take(n).map(|(id,_,_)|json!({"actionId":id,"expectedRevision":if matches!(mode,Mode::Denied){Value::Null}else{json!("revision")},"availability":allowed})).collect();
    let mut data = json!({"runtimeRevision":"revision","generation":if matches!(mode,Mode::GenerationDrift)&&reads>=4{"changed"}else{"generation"},"modelEpoch":"epoch","capabilities":caps,"mutationBindings":bindings,"availability":available()});
    if !legacy {
        data["startup"] = json!({"autostart":matches!(mode,Mode::StartupDrift)&&reads>=4});
    }
    data
}
fn operation(wrong: bool) -> Value {
    json!({"scope":"runtime","operationId":"runtime-operation-fixture","actionId":"runtime_start_all","targets":if wrong{vec!["api","db"]}else{vec!["db","api"]},"status":"succeeded","phase":"completed","outcome":"succeeded","correlationId":"correlation","createdAt":"2026-12-26T00:00:00.000Z","updatedAt":"2026-12-26T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false})
}
fn run(mode: Mode, test: impl FnOnce(&Client), expected: usize, defaults: usize) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let c = Client::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        "fixture",
    )
    .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let done = stop.clone();
    let state = Arc::new(Mutex::new(State::default()));
    let observed = state.clone();
    let worker = thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            let (mut socket, _) = match listener.accept() {
                Ok(v) => v,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                }
                Err(e) => panic!("{e}"),
            };
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let headers: Vec<String> = reader
                .by_ref()
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .collect();
            assert!(
                headers
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case("x-service-lasso-admin-token: fixture"))
            );
            let first = headers[0].split_whitespace().collect::<Vec<_>>();
            let (method, path) = (first[0], first[1]);
            let mut s = observed.lock().unwrap();
            let mut status = 200;
            let body = if method == "POST" {
                let n = headers
                    .iter()
                    .find_map(|h| {
                        h.to_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|v| v.parse::<usize>().unwrap())
                    })
                    .unwrap();
                assert!(n <= 65536);
                let mut bytes = vec![0; n];
                reader.read_exact(&mut bytes).unwrap();
                serde_json::from_slice::<Value>(&bytes).unwrap()
            } else {
                Value::Null
            };
            let data = match (method, path) {
                ("GET", "/api/operator/v2/discovery?metadata=cas&mutations=cas&plans=queue") => {
                    envelope(discovery())
                }
                ("GET", "/api/operator/v2/reconciliation-context") => {
                    context(matches!(mode, Mode::ActorDrift) && s.reads >= 3)
                }
                ("GET", "/api/operator/v2/runtime/availability?actions=extended") => {
                    s.reads += 1;
                    if matches!(
                        mode,
                        Mode::Legacy
                            | Mode::OtherRefusal
                            | Mode::MalformedRefusal
                            | Mode::DuplicateRefusal
                            | Mode::OversizedRefusal
                            | Mode::UnauthorizedRefusal
                    ) {
                        status = if matches!(mode, Mode::UnauthorizedRefusal) {
                            401
                        } else {
                            400
                        };
                        json!({"code":if matches!(mode,Mode::OtherRefusal){"other_error"}else{"invalid_request"},"error":if matches!(mode,Mode::MalformedRefusal){json!([])}else{json!("private ignored")}})
                    } else {
                        envelope(availability(mode, s.reads, false))
                    }
                }
                ("GET", "/api/operator/v2/runtime/availability") => {
                    s.defaults += 1;
                    envelope(availability(mode, s.reads, true))
                }
                ("POST", "/api/operator/v2/runtime/preview") => {
                    assert_eq!(
                        body,
                        json!({"actionId":"runtime_start_all","expectedRevision":"revision"})
                    );
                    envelope(
                        json!({"scope":"runtime","actionId":"runtime_start_all","planId":"plan","expectedRevision":"revision","generation":"generation","modelEpoch":"epoch","targets":if matches!(mode,Mode::WrongTargets){vec!["db","db"]}else if matches!(mode,Mode::EmptyTargets){vec![]}else{vec!["db","api"]},"effects":["start_runtime"],"availability":available(),"confirmation":{"required":true,"id":"confirmation","phraseKey":if matches!(mode,Mode::PriorPhrase){"confirm service-runtime_start_all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}else{"confirm runtime-start-all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"expiresAt":"2099-01-01T00:00:00.000Z"},"expiresAt":"2099-01-01T00:00:00.000Z"}),
                    )
                }
                ("POST", "/api/operator/v2/runtime/execute") => {
                    s.executes += 1;
                    assert_eq!(body.as_object().unwrap().len(), 6);
                    assert_eq!(body["actionId"], "runtime_start_all");
                    assert_eq!(body["planId"], "plan");
                    assert_eq!(body["expectedRevision"], "revision");
                    assert_eq!(body["confirmationId"], "confirmation");
                    assert_eq!(
                        body["confirmationResponse"],
                        "confirm runtime-start-all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    );
                    assert_eq!(body["idempotencyKey"].as_str().unwrap().len(), 32);
                    s.running = true;
                    if matches!(mode, Mode::LostSubmission) {
                        status = 503;
                    }
                    envelope(
                        json!({"kind":"accepted","operation":operation(matches!(mode,Mode::WrongReceipt))}),
                    )
                }
                ("GET", "/api/operator/v2/services?filter=all&limit=25") => {
                    if matches!(mode, Mode::ReadbackFailure) {
                        status = 503;
                    }
                    let rows:Vec<_>=["db","api"].iter().map(|id|json!({"serviceId":id,"displayName":id,"description":"Owned fixture","definitionRevision":"definition","generation":"generation","modelEpoch":"epoch","installed":"yes","configured":"yes","running":if s.running{"yes"}else{"no"},"healthStatus":"unknown","updateStatus":"not_checked","inboxUnread":null,"queuePending":null,"capabilityIds":[]})).collect();
                    envelope(
                        json!({"snapshotId":"snapshot","sourceRevision":"source","expiresAt":"2099-01-01T00:00:00.000Z","truncated":false,"nextCursor":null,"rows":rows}),
                    )
                }
                ("GET", "/api/operator/v2/operations/runtime-operation-fixture") => {
                    envelope(json!({"operation":operation(false)}))
                }
                _ => panic!("unexpected {method} {path}"),
            };
            let body = if path == "/api/operator/v2/runtime/availability?actions=extended"
                && matches!(mode, Mode::DuplicateRefusal)
            {
                r#"{"code":"other","code":"invalid_request"}"#.into()
            } else if path == "/api/operator/v2/runtime/availability?actions=extended"
                && matches!(mode, Mode::OversizedRefusal)
            {
                format!(
                    r#"{{"code":"invalid_request","error":"{}"}}"#,
                    "x".repeat(8193)
                )
            } else {
                data.to_string()
            };
            write!(
                socket,
                "HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    test(&c);
    stop.store(true, Ordering::SeqCst);
    worker.join().unwrap();
    let s = state.lock().unwrap();
    assert_eq!(s.executes, expected);
    assert_eq!(s.defaults, defaults);
}
#[test]
fn runtime_scope_plan_consumes_six_fields_and_preserves_ordered_receipt() {
    run(
        Mode::Good,
        |c| {
            let p = c
                .fleet_preview(
                    c.fleet_source(true)
                        .unwrap()
                        .select(FleetAction::StartAll)
                        .unwrap(),
                )
                .unwrap();
            let r = c
                .fleet_execute(
                    p,
                    "confirm runtime-start-all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                )
                .unwrap();
            assert_eq!(r.readback(), FleetReadback::Verified);
            assert_eq!(r.targets(), ["db", "api"]);
            assert_eq!(
                c.fleet_operation(&r).unwrap().operation_id(),
                r.operation_id()
            );
        },
        1,
        0,
    );
}
#[test]
fn only_closed_literal_invalid_request_allows_default_read_fallback() {
    run(
        Mode::Legacy,
        |c| {
            let p = c
                .fleet_preview(
                    c.fleet_source(true)
                        .unwrap()
                        .select(FleetAction::StartAll)
                        .unwrap(),
                )
                .unwrap();
            assert_eq!(
                c.fleet_execute(
                    p,
                    "confirm runtime-start-all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                )
                .unwrap()
                .readback(),
                FleetReadback::Verified
            );
        },
        1,
        4,
    );
    for mode in [
        Mode::OtherRefusal,
        Mode::MalformedRefusal,
        Mode::DuplicateRefusal,
        Mode::OversizedRefusal,
        Mode::UnauthorizedRefusal,
    ] {
        run(mode, |c| assert!(c.fleet_source(true).is_err()), 0, 0);
    }
}
#[test]
fn runtime_source_drift_or_malformed_target_cannot_dispatch() {
    for mode in [
        Mode::GenerationDrift,
        Mode::StartupDrift,
        Mode::ActorDrift,
        Mode::WrongTargets,
        Mode::EmptyTargets,
        Mode::PriorPhrase,
        Mode::Denied,
    ] {
        run(
            mode,
            |c| {
                let s = c.fleet_source(true).unwrap();
                let choice = s.select(FleetAction::StartAll);
                if matches!(mode, Mode::Denied) {
                    assert!(choice.is_err());
                    return;
                }
                let p = c.fleet_preview(choice.unwrap());
                if matches!(
                    mode,
                    Mode::ActorDrift | Mode::WrongTargets | Mode::EmptyTargets | Mode::PriorPhrase
                ) {
                    assert!(p.is_err());
                } else {
                    assert!(
                        c.fleet_execute(
                            p.unwrap(),
                            "confirm runtime-start-all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                        )
                        .is_err()
                    );
                }
            },
            0,
            0,
        );
    }
}
#[test]
fn failed_or_reordered_submission_is_uncertain() {
    for mode in [Mode::LostSubmission, Mode::WrongReceipt] {
        run(
            mode,
            |c| {
                let p = c
                    .fleet_preview(
                        c.fleet_source(true)
                            .unwrap()
                            .select(FleetAction::StartAll)
                            .unwrap(),
                    )
                    .unwrap();
                assert!(matches!(
                    c.fleet_execute(
                        p,
                        "confirm runtime-start-all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    ),
                    Err(LifecycleError::Uncertain)
                ));
            },
            1,
            0,
        );
    }
}
#[test]
fn accepted_runtime_operation_survives_unavailable_inventory() {
    run(
        Mode::ReadbackFailure,
        |c| {
            let p = c
                .fleet_preview(
                    c.fleet_source(true)
                        .unwrap()
                        .select(FleetAction::StartAll)
                        .unwrap(),
                )
                .unwrap();
            let r = c
                .fleet_execute(
                    p,
                    "confirm runtime-start-all aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                )
                .unwrap();
            assert_eq!(r.status(), "succeeded");
            assert_eq!(r.readback(), FleetReadback::Unavailable);
        },
        1,
        0,
    );
}
