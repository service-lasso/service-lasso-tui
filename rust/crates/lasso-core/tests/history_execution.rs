//! Consuming config plans use source DTOs, not a rendered row or caller-made grant.
use lasso_core::{Client, LifecycleError};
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
const DIFF: &str = "/services/app/config/backups/backup-1/diff";
const BACKUPS: &str = "/services/app/config/backups?limit=25";
const PREVIEW: &str = "/services/app/config/backups/backup-1/restore/preview";
const EXECUTE: &str = "/services/app/config/backups/backup-1/restore/execute";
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
    json!({"serviceId":"app","definitionRevision":"def","modelEpoch":"epoch","fields":[],"catalogs":[],"availability":available()})
}
fn phrase() -> String {
    format!("confirm service-configure {}", "a".repeat(32))
}
fn preview() -> Value {
    json!({"planId":"plan","expectedRevision":"def","revisionId":"backup-1","backupHash":"a".repeat(64),"currentHash":"b".repeat(64),"diffSummary":{"added":2,"removed":1},"confirmation":{"required":true,"id":"approval","phraseKey":phrase()},"expiresAt":EXPIRY})
}
fn diff() -> Value {
    json!({"serviceId":"app","revisionId":"backup-1","backupHash":"a".repeat(64),"currentHash":"b".repeat(64),"lines":[],"truncated":false})
}
fn backups(hash: &str) -> Value {
    json!({"serviceId":"app","currentHash":hash.repeat(64),"revisions":[],"page":{"nextCursor":null}})
}
fn operation(terminal: bool) -> Value {
    json!({"operationId":"mcp-operation-config","serviceId":"app","actionId":"service_configure","targets":["app"],"status":if terminal{"succeeded"}else{"queued"},"phase":if terminal{"completed"}else{"preflight"},"outcome":if terminal{json!("succeeded")}else{Value::Null},"correlationId":"correlation","createdAt":NOW,"updatedAt":NOW,"expiresAt":EXPIRY,"cancellationSupported":false})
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
        get(FORM, form()),
        post(PREVIEW, preview()),
        get(CTX, context()),
    ]
}
fn execution() -> Vec<Step> {
    vec![
        get(CTX, context()),
        get(DETAIL, detail()),
        get(FORM, form()),
        get(DIFF, diff()),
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
                    assert_eq!(body, json!({"expectedRevision":"def"}));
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
fn restore_consumes_once_and_verifies_fresh_hash() {
    let mut steps = plans();
    steps.extend(execution());
    steps.extend([
        get(CTX, context()),
        get(POLL, json!({"operation":operation(true)})),
        get(CTX, context()),
        get(CTX, context()),
        get(BACKUPS, backups("a")),
        get(CTX, context()),
    ]);
    run(steps, |c| {
        let p = c.config_restore_preview("app", "backup-1").unwrap();
        assert_eq!(p.diff_summary(), (2, 1));
        let r = c.config_restore_execute(p, &phrase()).unwrap();
        assert!(!r.terminal());
        let r = c.config_restore_operation(&r).unwrap();
        assert_eq!(r.status(), "succeeded");
        assert_eq!(r.hash_verified(), Some(true));
    });
}
#[test]
fn wrong_phrase_and_source_drift_submit_nothing() {
    run(plans(), |c| {
        let p = c.config_restore_preview("app", "backup-1").unwrap();
        assert!(matches!(
            c.config_restore_execute(p, "wrong"),
            Err(LifecycleError::Confirmation)
        ));
    });
    let mut steps = plans();
    let mut changed = diff();
    changed["currentHash"] = json!("c".repeat(64));
    steps.extend([
        get(CTX, context()),
        get(DETAIL, detail()),
        get(FORM, form()),
        get(DIFF, changed),
    ]);
    run(steps, |c| {
        let p = c.config_restore_preview("app", "backup-1").unwrap();
        assert!(matches!(
            c.config_restore_execute(p, &phrase()),
            Err(LifecycleError::Stale)
        ));
    });
}
#[test]
fn malformed_plan_is_refused_before_execution() {
    for field in [
        "revisionId",
        "expectedRevision",
        "backupHash",
        "currentHash",
        "expiresAt",
    ] {
        let mut steps = plans();
        steps.iter_mut().find(|s| s.path == PREVIEW).unwrap().body[field] = json!("invalid");
        if field == "expectedRevision" {
            steps.pop();
        }
        run(steps, |c| {
            assert!(c.config_restore_preview("app", "backup-1").is_err());
        });
    }
}
#[test]
fn dispatch_failure_is_uncertain() {
    let mut steps = plans();
    let mut e = execution();
    e.last_mut().unwrap().status = 503;
    steps.extend(e);
    run(steps, |c| {
        let p = c.config_restore_preview("app", "backup-1").unwrap();
        assert!(matches!(
            c.config_restore_execute(p, &phrase()),
            Err(LifecycleError::Uncertain)
        ));
    });
}
#[test]
fn terminal_hash_mismatch_is_explicit_and_never_retried() {
    let mut steps = plans();
    let mut e = execution();
    e.last_mut().unwrap().body = json!({"kind":"accepted","operation":operation(true)});
    steps.extend(e);
    steps.extend([
        get(CTX, context()),
        get(BACKUPS, backups("c")),
        get(CTX, context()),
    ]);
    run(steps, |c| {
        let p = c.config_restore_preview("app", "backup-1").unwrap();
        let r = c.config_restore_execute(p, &phrase()).unwrap();
        assert!(r.terminal());
        assert_eq!(r.hash_verified(), Some(false));
    });
}
#[test]
fn restore_fresh_form_revision_drift_never_dispatches() {
    let mut steps = plans();
    let mut changed = form();
    changed["definitionRevision"] = json!("changed");
    steps.extend([
        get(CTX, context()),
        get(DETAIL, detail()),
        get(FORM, changed),
    ]);
    run(steps, |c| {
        let p = c.config_restore_preview("app", "backup-1").unwrap();
        assert!(c.config_restore_execute(p, &phrase()).is_err());
    });
}
