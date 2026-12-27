//! Consuming config plans use source DTOs, not a rendered row or caller-made grant.
use lasso_core::{
    Client, LifecycleError,
    forms::{ConfigForm, ConfigReadback},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};
const CTX: &str = "/reconciliation-context";
const DETAIL: &str = "/services/app";
const FORM: &str = "/services/app/config-form";
const PREVIEW: &str = "/services/app/config-preview";
const EXECUTE: &str = "/services/app/execute";
const POLL: &str = "/operations/mcp-operation-config";
const NOW: &str = "2026-01-01T00:00:00.000Z";
const EXPIRY: &str = "2099-01-01T00:00:00.000Z";
fn available() -> Value {
    json!({"supported":true,"available":true,"reasonCode":null})
}
fn context() -> Value {
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":{"instanceBinding":format!("slrc_{}","4".repeat(64)),"workspaceBinding":format!("slrc_{}","4".repeat(64)),"actorBinding":format!("slrc_{}","4".repeat(64)),"clientBinding":format!("slrc_{}","4".repeat(64))}})
}
fn envelope(data: Value) -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":NOW,"data":data})
}
fn form(enabled: bool) -> Value {
    json!({"serviceId":"app","definitionRevision":"def","modelEpoch":"epoch","fields":[{"selector":"enabled","type":"boolean","value":enabled,"constraints":{},"readonly":false,"availability":available()}],"catalogs":[],"availability":available()})
}
fn detail() -> Value {
    json!({"summary":{"serviceId":"app","displayName":"App","description":"Owned fixture","definitionRevision":"def","generation":"gen","modelEpoch":"epoch","installed":"yes","configured":"yes","running":"no","healthStatus":"unknown","updateStatus":"not_checked","inboxUnread":null,"queuePending":null,"capabilityIds":[]},"provider":{"role":"service","availability":available()},"dependencies":[],"endpoints":[],"variableMetadata":[],"setupMetadata":[],"actionMetadata":[]})
}
fn phrase() -> String {
    format!("confirm config-patch {}", "a".repeat(32))
}
fn preview() -> Value {
    json!({"planId":"plan","serviceId":"app","actionId":"config_patch","definitionRevision":"def","expectedRevision":"def","generation":"gen","modelEpoch":"epoch","targets":["app"],"effects":["materialize_config"],"availability":available(),"confirmation":{"required":true,"id":"approval","phraseKey":phrase(),"expiresAt":EXPIRY},"expiresAt":EXPIRY})
}
fn operation(terminal: bool) -> Value {
    json!({"operationId":"mcp-operation-config","serviceId":"app","actionId":"config_patch","targets":["app"],"status":if terminal{"succeeded"}else{"queued"},"phase":if terminal{"completed"}else{"preflight"},"outcome":if terminal{json!("succeeded")}else{Value::Null},"correlationId":"correlation","createdAt":NOW,"updatedAt":NOW,"expiresAt":EXPIRY,"cancellationSupported":false})
}
struct Step {
    method: &'static str,
    path: &'static str,
    status: u16,
    body: Value,
}
fn get(path: &'static str, body: Value) -> Step {
    Step {
        method: "GET",
        path,
        status: 200,
        body,
    }
}
fn post(path: &'static str, body: Value) -> Step {
    Step {
        method: "POST",
        path,
        status: 200,
        body,
    }
}
fn plans() -> Vec<Step> {
    vec![
        get(CTX, context()),
        get(DETAIL, detail()),
        get(FORM, form(false)),
        post(PREVIEW, preview()),
        get(CTX, context()),
    ]
}
fn execution() -> Vec<Step> {
    vec![
        get(CTX, context()),
        get(DETAIL, detail()),
        get(FORM, form(false)),
        get(CTX, context()),
        post(
            EXECUTE,
            json!({"kind":"accepted","operation":operation(false)}),
        ),
    ]
}
fn draft() -> lasso_core::forms::ConfigBatch {
    ConfigForm::decode(envelope(form(false)).to_string().as_bytes(), "app")
        .unwrap()
        .parse_batch(br#"[{"op":"set","selector":"enabled","value":true}]"#)
        .unwrap()
}
fn run(steps: Vec<Step>, test: impl FnOnce(&Client)) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let client = Client::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        "test-credential",
    )
    .unwrap();
    let worker = thread::spawn(move || {
        for step in steps {
            let end = Instant::now() + Duration::from_secs(4);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < end =>
                    {
                        thread::sleep(Duration::from_millis(1))
                    }
                    Err(e) => panic!("expected {} {}: {e}", step.method, step.path),
                }
            };
            socket.set_nonblocking(false).unwrap();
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
            assert_eq!(
                headers[0],
                format!("{} /api/operator/v2{} HTTP/1.1", step.method, step.path)
            );
            assert!(headers.iter().any(|h|h.eq_ignore_ascii_case("x-service-lasso-admin-token: test-credential")));
            assert!(
                !headers
                    .iter()
                    .any(|h| h.to_lowercase().starts_with("authorization:"))
            );
            if step.method == "POST" {
                let size = headers
                    .iter()
                    .find_map(|h| {
                        h.to_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|v| v.parse::<usize>().unwrap())
                    })
                    .unwrap();
                let mut raw = vec![0; size];
                reader.read_exact(&mut raw).unwrap();
                let mut body: Value = serde_json::from_slice(&raw).unwrap();
                if step.path == PREVIEW {
                    assert_eq!(
                        body,
                        json!({"expectedRevision":"def","operations":[{"op":"set","selector":"enabled","value":true}]})
                    );
                } else {
                    let key = body
                        .as_object_mut()
                        .unwrap()
                        .remove("idempotencyKey")
                        .unwrap();
                    assert!(
                        key.as_str().is_some_and(
                            |s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
                        )
                    );
                    assert_eq!(
                        body,
                        json!({"planId":"plan","expectedRevision":"def","confirmationId":"approval","confirmationResponse":phrase()})
                    );
                }
            }
            let raw = if step.path == CTX || step.status >= 400 {
                step.body
            } else {
                envelope(step.body)
            }
            .to_string();
            write!(
                socket,
                "HTTP/1.1 {} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{raw}",
                step.status,
                raw.len()
            )
            .unwrap();
        }
    });
    test(&client);
    worker.join().unwrap();
}
#[test]
fn config_plan_is_consumed_once_and_scalar_readback_is_independent() {
    let mut steps = plans();
    steps.extend(execution());
    steps.extend([
        get(CTX, context()),
        get(POLL, json!({"operation":operation(true)})),
        get(CTX, context()),
        get(CTX, context()),
        get(FORM, form(true)),
        get(CTX, context()),
    ]);
    run(steps, |client| {
        let plan = client.config_preview(draft()).unwrap();
        assert_eq!(plan.phrase(), phrase());
        let receipt = client.execute(plan, &phrase()).unwrap();
        let receipt = client.operation(&receipt).unwrap();
        assert_eq!(receipt.status(), "succeeded");
        assert_eq!(
            receipt.config_readback(),
            Some(ConfigReadback::VerifiedScalar)
        );
        assert!(
            receipt
                .postconditions()
                .iter()
                .any(|s| s.contains("postcondition verified"))
        );
    });
}
#[test]
fn definition_runtime_source_drift_and_wrong_phrase_never_execute() {
    let mut steps = plans();
    let mut fresh = detail();
    fresh["summary"]["generation"] = json!("changed");
    steps.extend([
        get(CTX, context()),
        get(DETAIL, fresh),
        get(FORM, form(false)),
        get(CTX, context()),
    ]);
    run(steps, |client| {
        let plan = client.config_preview(draft()).unwrap();
        assert!(matches!(
            client.execute(plan, &phrase()),
            Err(LifecycleError::Stale)
        ));
    });
    run(plans(), |client| {
        let plan = client.config_preview(draft()).unwrap();
        assert!(matches!(
            client.execute(plan, "wrong"),
            Err(LifecycleError::Confirmation)
        ));
    });
}
#[test]
fn dispatched_failure_is_uncertain_and_terminal_mismatch_is_not_retried() {
    let mut steps = plans();
    let mut execute = execution();
    execute.last_mut().unwrap().status = 500;
    execute.last_mut().unwrap().body = json!({"message":"private-response-canary"});
    steps.extend(execute);
    run(steps, |client| {
        let plan = client.config_preview(draft()).unwrap();
        assert!(matches!(
            client.execute(plan, &phrase()),
            Err(LifecycleError::Uncertain)
        ));
    });
    let mut steps = plans();
    steps.extend(execution());
    steps.extend([
        get(CTX, context()),
        get(POLL, json!({"operation":operation(true)})),
        get(CTX, context()),
        get(CTX, context()),
        get(FORM, form(false)),
        get(CTX, context()),
    ]);
    run(steps, |client| {
        let plan = client.config_preview(draft()).unwrap();
        let pending = client.execute(plan, &phrase()).unwrap();
        let receipt = client.operation(&pending).unwrap();
        assert_eq!(receipt.config_readback(), Some(ConfigReadback::Mismatch));
        assert!(
            receipt
                .postconditions()
                .iter()
                .any(|s| s.contains("mismatch") && s.contains("no retry"))
        );
    });
}

#[test]
fn local_cleanup_permit_requires_fresh_exact_root_and_verified_original_scalar_values() {
    for matches in [false, true] {
        let mut steps = plans();
        steps.extend(execution());
        steps.extend([
            get(CTX, context()),
            get(POLL, json!({"operation":operation(true)})),
            get(CTX, context()),
            get(CTX, context()),
            get(FORM, form(matches)),
            get(CTX, context()),
        ]);
        run(steps, |client| {
            let plan = client.config_preview(draft()).unwrap();
            let receipt = client.execute(plan, &phrase()).unwrap();
            let permit = client.saved_receipt_cleanup(&receipt).unwrap();
            assert_eq!(permit.is_some(), matches);
            if let Some(permit) = permit {
                assert_eq!(
                    permit.basis(),
                    lasso_core::CleanupBasis::ScalarPostcondition
                );
                assert_eq!(
                    permit.metadata_if_fresh().unwrap().operation_id(),
                    receipt.operation_id()
                );
                client.retirement().retire();
                assert!(permit.metadata_if_fresh().is_none())
            }
        })
    }
}
