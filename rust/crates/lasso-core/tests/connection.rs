mod common;
use common::{page, response, serve, service};
use lasso_core::{Client, Error, connection_hint};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
};

const DISCOVERY: &str = "/discovery?metadata=cas&mutations=cas&plans=queue";
const CONTEXT: &str = "/reconciliation-context";

fn discovery() -> Value {
    json!({
        "contractVersion":"service-lasso-operator.v2","requestId":"read-1","generatedAt":"2026-01-01T00:00:00.000Z",
        "data":{"metadataRevision":"rev1","modelEpoch":"epoch1","supportedJourneys":["overview","detail","logs"],
        "mutationSemantics":"unavailable","limits":{
            "requestBytes":65536,"responseBytes":262144,"errorBytes":8192,"depth":16,
            "totalValues":8192,"propertyNameBytes":128,"publicStringBytes":4096,"idBytes":128,
            "summaryBytes":512,"displayNameBytes":256,"descriptionBytes":1024,"pageRows":100,"contextBytes":4096},
        "capabilities":[
           {"id":"read_overview","availability":{"supported":true,"available":true,"reasonCode":null},
            "requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]},
           {"id":"read_logs","availability":{"supported":true,"available":false,"reasonCode":"permission_denied"},
            "requiredProfile":"observer","requiredScopes":["service-lasso:read","service-lasso:logs:read"],"confirmationPolicy":"none","bindingRequirements":[]},
           {"id":"queue_plan_execute","availability":{"supported":true,"available":true,"reasonCode":null},
            "requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:lifecycle:write"],"confirmationPolicy":"required","bindingRequirements":["projection_revision"]}
        ]}
    })
}
fn context() -> Value {
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1",
        "context":{"instanceBinding":format!("slrc_{}","a".repeat(64)),"workspaceBinding":format!("slrc_{}","b".repeat(64)),
        "actorBinding":format!("slrc_{}","c".repeat(64)),"clientBinding":format!("slrc_{}","d".repeat(64))}})
}
fn replies(context: impl ToString) -> Vec<(String, String)> {
    vec![
        (DISCOVERY.into(), response(200, discovery())),
        (CONTEXT.into(), response(200, context)),
    ]
}

#[test]
fn authenticated_handshake_returns_only_admitted_hints_and_redacts_context() {
    let mut calls = replies(context());
    calls.push((
        "/services?filter=all&limit=25".into(),
        response(200, page(vec![service("worker")], None)),
    ));
    let first = serve(calls, |c| {
        let result = c.connect().unwrap();
        assert_eq!(c.services().unwrap().len(), 1);
        result
    });
    assert!(first.allows("read_overview") && first.allows("queue_plan_execute"));
    assert!(!first.allows("read_logs") && !first.allows("service_start"));
    assert_eq!(first.model_epoch, "epoch1");
    assert!(!format!("{first:?}").contains("slrc_"));
    assert!(first.same_context(&serve(replies(context()), |c| c.connect().unwrap())));
    for key in [
        "instanceBinding",
        "workspaceBinding",
        "actorBinding",
        "clientBinding",
    ] {
        let mut other = context();
        other["context"][key] = json!(format!("slrc_{}", "f".repeat(64)));
        let next = serve(replies(other), |c| c.connect().unwrap());
        assert!(!first.same_context(&next));
    }
}

#[test]
fn invalid_discovery_stops_before_reconciliation() {
    for (path, value, expected) in [
        ("/data/limits/pageRows", json!(25), Error::InvalidResponse),
        (
            "/data/capabilities/0/availability",
            json!({"supported":true,"available":false,"reasonCode":"permission_denied"}),
            Error::PermissionDenied,
        ),
        (
            "/data/capabilities/0/id",
            json!("read_detail"),
            Error::Unsupported,
        ),
        (
            "/data/capabilities/1/id",
            json!("read_overview"),
            Error::InvalidResponse,
        ),
        (
            "/data/capabilities/1/requiredScopes",
            json!(["service-lasso:read"]),
            Error::InvalidResponse,
        ),
        (
            "/data/capabilities/2/confirmationPolicy",
            json!("none"),
            Error::InvalidResponse,
        ),
        (
            "/data/capabilities/2/id",
            json!("service_restart"),
            Error::InvalidResponse,
        ),
        (
            "/data/supportedJourneys",
            json!(["overview", "overview"]),
            Error::InvalidResponse,
        ),
        (
            "/data/supportedJourneys",
            json!(["detail"]),
            Error::Unsupported,
        ),
        (
            "/data/modelEpoch",
            json!("bad\nvalue"),
            Error::InvalidResponse,
        ),
        (
            "/data/capabilities",
            json!([["read_overview"]]),
            Error::InvalidResponse,
        ),
        ("/contractVersion", json!("old"), Error::InvalidResponse),
    ] {
        let mut d = discovery();
        *d.pointer_mut(path).unwrap() = value;
        let err = serve(vec![(DISCOVERY.into(), response(200, d))], |c| {
            c.connect().unwrap_err()
        });
        assert_eq!(err, expected, "{path}");
    }
}

#[test]
fn context_rejects_malformed_unbounded_or_unexpected_bindings() {
    let mut unknown = context();
    unknown["context"]["secret"] = json!("private");
    let mut bad = context();
    bad["context"]["clientBinding"] = json!(format!("slrc_{}", "A".repeat(64)));
    for body in [
        bad.to_string(),
        unknown.to_string(),
        format!("{}{}", context(), " ".repeat(4096)),
        discovery().to_string(),
        "{}".into(),
    ] {
        assert_eq!(
            serve(replies(body), |c| c.connect().unwrap_err()),
            Error::InvalidResponse
        )
    }
}

#[test]
fn rejection_never_retries_or_displays_private_payloads() {
    for (status, expected) in [
        (401, Error::Authentication),
        (403, Error::PermissionDenied),
        (404, Error::Unsupported),
        (503, Error::Unavailable),
        (302, Error::InvalidResponse),
    ] {
        let err = serve(vec![(DISCOVERY.into(), response(status, "private"))], |c| {
            c.connect().unwrap_err()
        });
        assert_eq!(err, expected);
        assert!(!connection_hint(err).contains("private"));
    }
}

#[test]
fn local_transport_omits_credentials_and_restricts_targets() {
    for s in [
        "http://example.org:17883",
        "http://127.0.0.1:0",
        "http://127.0.0.1:17883/extra",
        "http://u@127.0.0.1:17883",
        "http://[::1%25lo]:80",
        "http://localhost:17883",
    ] {
        assert!(matches!(Client::local(s), Err(Error::Configuration)));
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let api = format!("http://{}", listener.local_addr().unwrap());
    assert!(matches!(Client::new(&api, ""), Err(Error::Authentication)));
    let worker = thread::spawn(move || {
        for (path, reply) in replies(context()) {
            let (mut stream, _) = listener.accept().unwrap();
            let headers: Vec<_> = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .collect();
            assert_eq!(headers[0], format!("GET /api/operator/v2{path} HTTP/1.1"));
            assert!(!headers.iter().any(|h| {
                let h = h.to_lowercase();
                h.starts_with("authorization:") || h.starts_with("x-service-lasso-admin-token:")
            }));
            stream.write_all(reply.as_bytes()).unwrap()
        }
    });
    assert!(
        Client::local(&api)
            .unwrap()
            .connect()
            .unwrap()
            .allows("read_overview")
    );
    worker.join().unwrap();
}
