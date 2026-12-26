//! Strict loopback fixtures: these tests never contact an installed Core.
use lasso_core::{Client, LifecycleError, RegisterInput};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};
const EXP: &str = "2099-01-01T00:00:00.000Z";
fn context() -> Value {
    let b = format!("slrc_{}", "4".repeat(64));
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":{"instanceBinding":b,"workspaceBinding":b,"actorBinding":b,"clientBinding":b}})
}
fn selection() -> Value {
    json!({"packageId":"pkg","version":"1.0","assetName":"release.zip","source":"org/repo","sha256":"a".repeat(64),"serviceId":"app","serviceVersion":"1.0"})
}
fn available() -> Value {
    json!({"supported":true,"available":true,"reasonCode":null})
}
fn grant() -> Value {
    json!({"actionId":"service_install","expectedRevision":"revision","selection":selection(),"availability":available(),"confirmationPolicy":"required"})
}
fn phrase() -> String {
    format!("confirm service-install {}", "a".repeat(32))
}
fn preview() -> Value {
    json!({"scope":"catalog","actionId":"service_install","planId":"plan","expectedRevision":"revision","generation":"gen","selection":selection(),"targets":["app"],"effects":["catalog_install"],"confirmation":{"required":true,"id":"confirm","phraseKey":phrase(),"expiresAt":EXP},"expiresAt":EXP})
}
fn input() -> RegisterInput {
    RegisterInput {
        repo: "org/repo".into(),
        tag: "v1".into(),
        expected_commit: "b".repeat(40),
        expected_manifest_sha256: "c".repeat(64),
    }
}
fn registration() -> Value {
    let i = input();
    json!({"planId":"plan","expectedRevision":"revision","selection":{"repo":i.repo,"tag":i.tag,"expectedCommit":i.expected_commit,"expectedManifestSha256":i.expected_manifest_sha256,"targetServiceId":"app"},"confirmation":{"required":true,"id":"confirm","phraseKey":phrase()},"expiresAt":EXP})
}
fn registration_grant() -> Value {
    json!({"availability":available(),"expectedRevision":"revision","allowlist":[{"repo":"org/repo"}]})
}
fn operation(action: &str) -> Value {
    json!({"kind":"accepted","operation":{"operationId":"op","actionId":action,"serviceId":"app","targets":["app"],"status":"queued","phase":"preflight","outcome":null,"correlationId":"corr","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":EXP,"cancellationSupported":false}})
}
type Step = (&'static str, u16, Value);
const CTX: &str = "GET /reconciliation-context";
const GRANT: &str = "GET /catalog/pkg/install/availability";
const PREVIEW: &str = "POST /catalog/pkg/install/preview";
const EXEC: &str = "POST /catalog/pkg/install/execute";
fn steps() -> Vec<Step> {
    vec![
        (CTX, 200, context()),
        (GRANT, 200, grant()),
        (PREVIEW, 200, preview()),
        (CTX, 200, context()),
    ]
}
fn run(steps: Vec<Step>, test: impl FnOnce(&Client)) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let client = Client::local(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let worker = thread::spawn(move || {
        for (path, status, value) in steps {
            let deadline = Instant::now() + Duration::from_secs(3);
            let mut socket = loop {
                match listener.accept() {
                    Ok((s, _)) => break s,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(1))
                    }
                    _ => panic!("missing {path}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut headers = Vec::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                headers.push(line.trim().to_owned());
            }
            assert_eq!(
                headers[0],
                format!("{} HTTP/1.1", path.replace(" /", " /api/operator/v2/"))
            );
            if path.starts_with("POST") {
                let size = headers
                    .iter()
                    .find_map(|h| {
                        h.to_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|v| v.parse::<usize>().unwrap())
                    })
                    .unwrap();
                let mut body = vec![0; size];
                reader.read_exact(&mut body).unwrap();
                let mut b: Value = serde_json::from_slice(&body).unwrap();
                if path == PREVIEW {
                    assert_eq!(b, json!({"expectedRevision":"revision"}));
                } else if path.ends_with("/execute") {
                    let key = b.as_object_mut().unwrap().remove("idempotencyKey").unwrap();
                    assert_eq!(key.as_str().unwrap().len(), 32);
                    assert_eq!(
                        b,
                        json!({"planId":"plan","expectedRevision":"revision","confirmationId":"confirm","confirmationResponse":phrase()})
                    );
                } else {
                    let i = input();
                    assert_eq!(
                        b,
                        json!({"expectedRevision":"revision","repo":i.repo,"tag":i.tag,"expectedCommit":i.expected_commit,"expectedManifestSha256":i.expected_manifest_sha256})
                    );
                }
            }
            let data=if path==CTX||status>=400{value}else{json!({"contractVersion":"service-lasso-operator.v2","generatedAt":"2026-01-01T00:00:00.000Z","requestId":"req","data":value})}.to_string();
            write!(
                socket,
                "HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",
                data.len()
            )
            .unwrap();
        }
        // Unexpected retries or execute calls cannot disappear unnoticed.
        thread::sleep(Duration::from_millis(20));
        assert!(listener.accept().is_err());
    });
    test(&client);
    worker.join().unwrap();
}
#[test]
fn catalog_admits_exact_selection_and_durable_receipt() {
    let mut s = steps();
    s.extend([
        (CTX, 200, context()),
        (GRANT, 200, grant()),
        (CTX, 200, context()),
        (EXEC, 202, operation("service_install")),
    ]);
    run(s, |c| {
        let p = c.catalog_preview("pkg").unwrap();
        assert_eq!(p.service_id(), "app");
        assert!(p.provenance().join(" ").contains(&"a".repeat(64)));
        let r = c.catalog_execute(p, &phrase()).unwrap();
        assert_eq!(r.operation_id(), "op");
        assert!(!r.terminal());
    });
}
#[test]
fn registration_binds_all_release_inputs() {
    let mut s = vec![
        (CTX, 200, context()),
        ("GET /register/availability", 200, registration_grant()),
        ("POST /register/preview", 200, registration()),
        (CTX, 200, context()),
    ];
    s.extend([
        (CTX, 200, context()),
        ("GET /register/availability", 200, registration_grant()),
        (CTX, 200, context()),
        (
            "POST /register/execute",
            200,
            operation("service_registration"),
        ),
    ]);
    run(s, |c| {
        let p = c.registration_preview(input()).unwrap();
        assert_eq!(p.targets(), ["app"]);
        assert_eq!(
            c.catalog_execute(p, &phrase()).unwrap().action(),
            lasso_core::LifecycleAction::Registration
        );
    });
}
#[test]
fn wrong_confirmation_cannot_submit() {
    run(steps(), |c| {
        let p = c.catalog_preview("pkg").unwrap();
        assert!(matches!(
            c.catalog_execute(p, "yes"),
            Err(LifecycleError::Confirmation)
        ));
    });
}
#[test]
fn changed_grant_or_context_cannot_submit() {
    for identity in [false, true] {
        let mut s = steps();
        let mut changed = if identity { context() } else { grant() };
        if identity {
            changed["context"]["actorBinding"] = json!(format!("slrc_{}", "5".repeat(64)));
            s.push((CTX, 200, changed));
        } else {
            changed["selection"]["sha256"] = json!("b".repeat(64));
            s.extend([(CTX, 200, context()), (GRANT, 200, changed)]);
        }
        run(s, |c| {
            let p = c.catalog_preview("pkg").unwrap();
            assert!(matches!(
                c.catalog_execute(p, &phrase()),
                Err(LifecycleError::Stale)
            ));
        });
    }
}
#[test]
fn malformed_or_expired_preview_never_admitted() {
    for n in 0..7 {
        let mut s = steps();
        match n {
            0 => s[2].2["targets"] = json!(["other"]),
            1 => s[2].2["selection"]["sha256"] = json!("secret"),
            2 => s[2].2["expectedRevision"] = json!("other"),
            3 => s[2].2["effects"] = json!(["start_runtime"]),
            4 => s[2].2["downloadUrl"] = json!("private"),
            5 => s[2].2["confirmation"]["phraseKey"] = json!("yes"),
            _ => s[2].2["expiresAt"] = json!("2020-01-01T00:00:00.000Z"),
        };
        if n == 4 {
            s.pop();
        }
        run(s, |c| assert!(c.catalog_preview("pkg").is_err()));
    }
}
#[test]
fn denied_preflight_safe_and_retry_is_explicit() {
    run(
        vec![
            (CTX, 200, context()),
            (GRANT, 403, json!({"secret":"private credentials"})),
        ],
        |c| {
            let e = c.catalog_preview("pkg").unwrap_err().to_string();
            assert!(!e.contains("private"));
        },
    );
    run(steps(), |c| assert!(c.catalog_preview("pkg").is_ok()));
}
#[test]
fn unavailable_catalog_is_not_misreported_as_permission_refusal() {
    for (reason, message) in [
        ("permission_denied", "permission denied"),
        ("source_unavailable", "Core refused catalog preflight"),
    ] {
        let mut value = grant();
        value["availability"] = json!({"supported":true,"available":false,"reasonCode":reason});
        run(vec![(CTX, 200, context()), (GRANT, 200, value)], |c| {
            assert!(matches!(c.catalog_preview("pkg"),Err(LifecycleError::Denied(m)) if m==message))
        });
    }
}
#[test]
fn lost_submission_is_uncertain_and_not_retried() {
    let mut s = steps();
    s.extend([
        (CTX, 200, context()),
        (GRANT, 200, grant()),
        (CTX, 200, context()),
        (EXEC, 500, json!({})),
    ]);
    run(s, |c| {
        let p = c.catalog_preview("pkg").unwrap();
        assert!(matches!(
            c.catalog_execute(p, &phrase()),
            Err(LifecycleError::Uncertain)
        ));
    });
}
#[test]
fn registration_rejects_unapproved_or_changed_release() {
    run(
        vec![
            (CTX, 200, context()),
            (
                "GET /register/availability",
                200,
                json!({"availability":available(),"expectedRevision":"revision","allowlist":[]}),
            ),
        ],
        |c| assert!(c.registration_preview(input()).is_err()),
    );
    let mut p = registration();
    p["selection"]["expectedCommit"] = json!("e".repeat(40));
    run(
        vec![
            (CTX, 200, context()),
            ("GET /register/availability", 200, registration_grant()),
            ("POST /register/preview", 200, p),
            (CTX, 200, context()),
        ],
        |c| assert!(c.registration_preview(input()).is_err()),
    );
}
fn completed() -> Value {
    let mut body = operation("service_install");
    let op = &mut body["operation"];
    op["status"] = json!("succeeded");
    op["phase"] = json!("completed");
    op["outcome"] = json!("succeeded");
    body.as_object_mut().unwrap().remove("kind");
    body["result"] = json!({"operationId":"op","actionId":"service_install","serviceId":"app","targets":["app"],"effects":["catalog_install"],"summary":"Installed","resultingState":[{"serviceId":"app","installed":true,"configured":false,"running":false}]});
    body
}
#[test]
fn terminal_receipt_requires_matching_durable_postconditions() {
    for fault in 0..7 {
        let mut s = steps();
        s.extend([
            (CTX, 200, context()),
            (GRANT, 200, grant()),
            (CTX, 200, context()),
            (EXEC, 202, operation("service_install")),
        ]);
        let mut done = completed();
        match fault {
            1 | 5 => {
                done.as_object_mut().unwrap().remove("result");
            }
            2 => done["result"]["operationId"] = json!("other"),
            3 => done["result"]["resultingState"][0]["serviceId"] = json!("other"),
            4 => done["result"]["resultingState"][0]["installed"] = json!(false),
            _ => {}
        }
        s.extend([
            (CTX, 200, context()),
            ("GET /operations/op", 200, done),
            (CTX, 200, context()),
        ]);
        if matches!(fault, 0 | 1 | 5 | 6) {
            let version = if fault == 5 { "other" } else { "1.0" };
            let catalog = json!({"snapshotId":"snap","sourceRevision":"source","expiresAt":EXP,"rows":[{"rowId":"pkg","packageId":"pkg","displayName":"Package","category":"apps","approved":true,"installed":true,"serviceId":"app","installedVersion":version}],"nextCursor":null,"truncated":false});
            s.extend([
                (CTX, 200, context()),
                ("GET /catalog?limit=25", 200, catalog),
            ]);
            if fault != 5 {
                let mut ctx = context();
                if fault == 6 {
                    ctx["context"]["actorBinding"] = json!(format!("slrc_{}", "5".repeat(64)));
                }
                s.push((CTX, 200, ctx));
            }
        }
        run(s, |c| {
            let p = c.catalog_preview("pkg").unwrap();
            let r = c.catalog_execute(p, &phrase()).unwrap();
            let result = c.operation(&r);
            if matches!(fault, 0 | 1) {
                let r = result.unwrap();
                assert!(r.terminal());
                assert!(r.postconditions()[0].contains("installed true"));
            } else if matches!(fault, 5 | 6) {
                let known = result.unwrap();
                assert_eq!(known.operation_id(), r.operation_id());
                assert_eq!(known.status(), "succeeded");
                assert!(known.postcondition_error().is_some());
                assert!(
                    !known
                        .postconditions()
                        .iter()
                        .any(|v| v.contains("Core catalog readback"))
                );
                assert!(
                    known
                        .postconditions()
                        .iter()
                        .any(|v| v.contains("no retry"))
                );
            } else {
                assert!(result.is_err());
            }
        });
    }
}

#[test]
fn unsafe_package_paths_are_rejected_before_any_network_request() {
    let c = Client::local("http://127.0.0.1:1").unwrap();
    for p in [".", "..", "../other", "pkg/path", "@", "%2f", "-pkg"] {
        assert!(
            matches!(
                c.catalog_preview(p),
                Err(LifecycleError::Core(lasso_core::Error::InvalidResponse))
            ),
            "{p}"
        );
    }
}

#[test]
fn registration_postcondition_is_registration_without_runtime_installation() {
    let mut accepted = operation("service_registration");
    accepted["operation"]["status"] = json!("succeeded");
    accepted["operation"]["phase"] = json!("completed");
    accepted["operation"]["outcome"] = json!("succeeded");
    let installed = json!({"snapshotId":"snap","sourceRevision":"source","expiresAt":EXP,"rows":[{"rowId":"app","serviceId":"app","name":"Registered","role":"service","declaredVersion":null,"installedVersion":null,"installed":false,"configured":false,"running":false}],"nextCursor":null,"truncated":false});
    run(
        vec![
            (CTX, 200, context()),
            ("GET /register/availability", 200, registration_grant()),
            ("POST /register/preview", 200, registration()),
            (CTX, 200, context()),
            (CTX, 200, context()),
            ("GET /register/availability", 200, registration_grant()),
            (CTX, 200, context()),
            ("POST /register/execute", 200, accepted),
            (CTX, 200, context()),
            ("GET /installed?limit=25", 200, installed),
            (CTX, 200, context()),
        ],
        |c| {
            let p = c.registration_preview(input()).unwrap();
            let r = c.catalog_execute(p, &phrase()).unwrap();
            assert_eq!(r.status(), "succeeded");
            assert!(
                r.postconditions()
                    .join(" ")
                    .contains("registered true · runtime installed no")
            );
            assert!(
                r.postconditions()
                    .join(" ")
                    .contains("does not expose repository")
            );
        },
    );
}
