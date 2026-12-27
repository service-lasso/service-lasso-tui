//! Consuming config plans use source DTOs, not a rendered row or caller-made grant.
use lasso_core::{Client, LifecycleError, forms::RemovalForm};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};
const CTX: &str = "/reconciliation-context";
const DETAIL: &str = "/services/app";
const FORM: &str = "/services/app/removal-form";
const PREVIEW: &str = "/services/app/preview";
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
fn detail() -> Value {
    json!({"summary":{"serviceId":"app","displayName":"App","description":"Owned fixture","definitionRevision":"def","generation":"gen","modelEpoch":"epoch","installed":"yes","configured":"yes","running":"no","healthStatus":"unknown","updateStatus":"not_checked","inboxUnread":null,"queuePending":null,"capabilityIds":[]},"provider":{"role":"service","availability":available()},"dependencies":[],"endpoints":[],"variableMetadata":[],"setupMetadata":[],"actionMetadata":[]})
}
fn form() -> Value {
    json!({"serviceId":"app","definitionRevision":"def","generation":"gen","expectedRevision":"conditional","categories":[{"code":"runtime_artifacts","disposition":"eligible_remove"},{"code":"config","disposition":"retain"},{"code":"userdata","disposition":"retain"},{"code":"backups","disposition":"retain"},{"code":"logs","disposition":"retain"},{"code":"private_recovery","disposition":"retain"}],"availability":available()})
}
fn phrase() -> String {
    format!("confirm service-remove-retain-data {}", "a".repeat(32))
}
fn preview() -> Value {
    json!({"planId":"plan","serviceId":"app","actionId":"service_remove_retain_data","definitionRevision":"def","expectedRevision":"conditional","generation":"gen","modelEpoch":"epoch","targets":["app"],"effects":["detach_registration","remove_eligible_artifact","retain_data","retain_recovery"],"availability":available(),"confirmation":{"required":true,"id":"approval","phraseKey":phrase(),"expiresAt":EXPIRY},"expiresAt":EXPIRY})
}
fn operation(terminal: bool) -> Value {
    json!({"operationId":"mcp-operation-config","serviceId":"app","actionId":"service_remove_retain_data","targets":["app"],"status":if terminal{"succeeded"}else{"queued"},"phase":if terminal{"completed"}else{"preflight"},"outcome":if terminal{json!("succeeded")}else{Value::Null},"correlationId":"correlation","createdAt":NOW,"updatedAt":NOW,"expiresAt":EXPIRY,"cancellationSupported":false})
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
fn select() -> lasso_core::forms::RemovalSelection {
    RemovalForm::decode(envelope(form()).to_string().as_bytes(), "app")
        .unwrap()
        .select()
        .unwrap()
}
fn plans() -> Vec<Step> {
    vec![
        get(CTX, context()),
        get(FORM, form()),
        get(DETAIL, detail()),
        post(PREVIEW, preview()),
        get(CTX, context()),
    ]
}
fn execution() -> Vec<Step> {
    vec![
        get(CTX, context()),
        get(FORM, form()),
        get(DETAIL, detail()),
        get(CTX, context()),
        post(
            EXECUTE,
            json!({"kind":"accepted","operation":operation(false)}),
        ),
    ]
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
                        json!({"actionId":"service_remove_retain_data","definitionRevision":"def","expectedRevision":"conditional","input":{"retainData":true}})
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
                        json!({"planId":"plan","expectedRevision":"conditional","confirmationId":"approval","confirmationResponse":phrase(),"actionId":"service_remove_retain_data","confirm":true})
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

fn postcondition(available: bool) -> Vec<Step> {
    vec![get(CTX,context()),Step{method:"GET",path:"/services?filter=all&limit=25",status:if available{200}else{503},body:json!({"snapshotId":"snap","sourceRevision":"source","expiresAt":EXPIRY,"nextCursor":null,"truncated":false,"rows":[]})}].into_iter().chain(if available{vec![get(CTX,context())]}else{vec![]}).collect()
}
#[test]
fn removal_sends_required_confirmation_and_preserves_receipt() {
    for available in [true, false] {
        let mut steps = plans();
        let mut e = execution();
        e.last_mut().unwrap().body = json!({"kind":"accepted","operation":operation(true)});
        steps.extend(e);
        steps.extend(postcondition(available));
        run(steps, |c| {
            let p = c.removal_preview(select()).unwrap();
            let r = c.execute(p, &phrase()).unwrap();
            assert!(r.terminal());
            assert_eq!(r.status(), "succeeded");
            let lines = r.postconditions().join("\n");
            assert!(lines.contains(if available {
                "no longer contains"
            } else {
                "unverified"
            }));
        });
    }
}
#[test]
fn removal_wrong_phrase_and_generation_drift_submit_nothing() {
    run(plans(), |c| {
        let p = c.removal_preview(select()).unwrap();
        assert!(matches!(
            c.execute(p, "wrong"),
            Err(LifecycleError::Confirmation)
        ));
    });
    let mut steps = plans();
    let mut f = form();
    f["generation"] = json!("changed");
    steps.extend([get(CTX, context()), get(FORM, f), get(DETAIL, detail())]);
    run(steps, |c| {
        let p = c.removal_preview(select()).unwrap();
        assert!(c.execute(p, &phrase()).is_err());
    });
}
#[test]
fn removal_requires_all_retention_effects() {
    let mut steps = plans();
    steps[3].body["effects"] = json!(["detach_registration", "remove_eligible_artifact"]);
    run(steps, |c| assert!(c.removal_preview(select()).is_err()));
}
#[test]
fn removal_dispatch_failure_retains_uncertainty() {
    let mut steps = plans();
    let mut e = execution();
    e.last_mut().unwrap().status = 503;
    steps.extend(e);
    run(steps, |c| {
        let p = c.removal_preview(select()).unwrap();
        assert!(matches!(
            c.execute(p, &phrase()),
            Err(LifecycleError::Uncertain)
        ));
    });
}
#[test]
fn removal_pending_receipt_follows_original_operation() {
    let mut steps = plans();
    steps.extend(execution());
    steps.extend([
        get(CTX, context()),
        get(POLL, json!({"operation":operation(true)})),
        get(CTX, context()),
    ]);
    steps.extend(postcondition(true));
    run(steps, |c| {
        let p = c.removal_preview(select()).unwrap();
        let r = c.execute(p, &phrase()).unwrap();
        assert!(!r.terminal());
        let r = c.operation(&r).unwrap();
        assert!(r.terminal());
        assert_eq!(r.status(), "succeeded");
    });
}
