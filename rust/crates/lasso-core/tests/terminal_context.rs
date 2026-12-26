#[allow(dead_code)]
mod common;
use common::{response, serve};
use lasso_core::{Error, TerminalError};
use serde_json::{Value, json};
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

fn baseline() -> Vec<(String, String)> {
    vec![
        (DISCOVERY.into(), response(200, discovery())),
        (CONTEXT.into(), response(200, context())),
    ]
}
#[test]
fn terminal_context_matches_all_four_original_bindings_only() {
    let mut calls = baseline();
    calls.push((CONTEXT.into(), response(200, context())));
    serve(calls, |client| {
        let binding = client.connect().unwrap();
        let session = client.terminal_session("demo").unwrap();
        session.check_connection(&binding).unwrap();
    });
    for key in [
        "instanceBinding",
        "workspaceBinding",
        "actorBinding",
        "clientBinding",
    ] {
        let mut changed = context();
        changed["context"][key] = json!(format!("slrc_{}", "f".repeat(64)));
        let mut calls = baseline();
        calls.push((CONTEXT.into(), response(200, changed)));
        serve(calls, |client| {
            let binding = client.connect().unwrap();
            let session = client.terminal_session("demo").unwrap();
            assert_eq!(
                session.check_connection(&binding).unwrap_err(),
                TerminalError::Stale
            );
        });
    }
}
#[test]
fn terminal_context_is_closed_bounded_and_has_no_private_error_chain() {
    let mut extra = context();
    extra["PRIVATE-UNKNOWN-KEY"] = json!("PRIVATE-RAW-VALUE");
    let mut malformed = context();
    malformed["context"]["actorBinding"] = json!("PRIVATE-RAW-VALUE");
    let mut wrong = context();
    wrong["contractVersion"] = json!("other");
    for body in [
        extra.to_string(),
        malformed.to_string(),
        wrong.to_string(),
        format!("{}{}", context(), " ".repeat(4096)),
        "{\"context\":{},\"context\":{},\"contractVersion\":\"PRIVATE\"}".into(),
    ] {
        let mut calls = baseline();
        calls.push((CONTEXT.into(), response(200, body)));
        serve(calls, |client| {
            let binding = client.connect().unwrap();
            let session = client.terminal_session("demo").unwrap();
            let error = session.check_connection(&binding).unwrap_err();
            assert_eq!(error, TerminalError::Core(Error::InvalidResponse));
            assert!(!error.to_string().contains("PRIVATE"));
            assert!(std::error::Error::source(&error).is_none());
        });
    }
}
#[test]
fn retired_terminal_context_check_sends_no_request() {
    serve(baseline(), |client| {
        let binding = client.connect().unwrap();
        let session = client.terminal_session("demo").unwrap();
        session.retirement().retire();
        assert_eq!(
            session.check_connection(&binding).unwrap_err(),
            TerminalError::Stale
        );
    });
}
