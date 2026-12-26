//! Exact-root read-only reconciliation: generated loopback metadata, no files.
use lasso_core::{Client, Error, SavedOperation, SavedScope};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};
fn context() -> Value {
    let b = format!("slrc_{}", "4".repeat(64));
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":{"instanceBinding":b,"workspaceBinding":b,"actorBinding":b,"clientBinding":b}})
}
fn record(runtime: bool, id: &str) -> SavedOperation {
    let mut v = json!({"version":3,"operationId":id,"actionId":if runtime {"runtime_set_autostart"}else{"config_patch"},"context":context()["context"]});
    if runtime {
        v["scope"] = json!("runtime")
    } else {
        v["serviceId"] = json!("app")
    }
    SavedOperation::decode(&serde_json::to_vec(&v).unwrap()).unwrap()
}
fn operation(runtime: bool) -> Value {
    let mut v = json!({"operationId":"root","actionId":if runtime {"runtime_set_autostart"}else{"config_patch"},"targets":["app"],"status":"succeeded","phase":"completed","outcome":"succeeded","correlationId":"correlation","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false});
    if runtime {
        v["scope"] = json!("runtime")
    } else {
        v["serviceId"] = json!("app")
    }
    json!({"operation":v,"result":null})
}
fn run(steps: Vec<(String, Value)>, test: impl FnOnce(&Client)) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let client = Client::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        "fixture-token",
    )
    .unwrap();
    let worker = thread::spawn(move || {
        for (path, body) in steps {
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
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let lines: Vec<_> = BufReader::new(&socket)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .collect();
            assert_eq!(lines[0], format!("GET /api/operator/v2/{path} HTTP/1.1"));
            assert!(
                lines
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case("x-service-lasso-admin-token: fixture-token"))
            );
            let body = if path == "reconciliation-context" {
                body
            } else {
                json!({"contractVersion":"service-lasso-operator.v2","generatedAt":"2026-01-01T00:00:00.000Z","requestId":"read","data":body})
            };
            let data = serde_json::to_vec(&body).unwrap();
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",data.len()).unwrap();
            socket.write_all(&data).unwrap();
        }
    });
    test(&client);
    worker.join().unwrap();
}
fn steps(body: Value) -> Vec<(String, Value)> {
    vec![
        ("reconciliation-context".into(), context()),
        ("operations/root".into(), body),
        ("reconciliation-context".into(), context()),
    ]
}
#[test]
fn authoritative_service_and_runtime_roots_do_not_reconstruct_private_intent() {
    for runtime in [false, true] {
        for (status, phase, settled) in [
            ("succeeded", "completed", true),
            ("failed", "interrupted", false),
            ("unknown_after_crash", "unknown_after_crash", false),
            ("running", "executing", false),
        ] {
            let mut body = operation(runtime);
            body["operation"]["status"] = json!(status);
            body["operation"]["phase"] = json!(phase);
            body["operation"]["outcome"] = if status == "running" {
                Value::Null
            } else {
                json!(status)
            };
            let saved = record(runtime, "root");
            let raw = saved.original_record_bytes().to_vec();
            run(steps(body), |client| {
                let observed = client.saved_operation(&saved).unwrap();
                assert_eq!(observed.operation_id(), "root");
                assert_eq!(observed.status(), status);
                assert_eq!(observed.phase(), phase);
                assert_eq!(observed.settled(), settled);
                assert_eq!(
                    observed.scope(),
                    if runtime {
                        SavedScope::Runtime
                    } else {
                        SavedScope::Service
                    }
                );
                assert_eq!(
                    observed.service_id(),
                    if runtime { None } else { Some("app") }
                );
                assert!(!format!("{observed:?}").contains("slrc_"));
            });
            assert_eq!(saved.original_record_bytes(), raw);
        }
    }
}
#[test]
fn context_changes_refuse_before_or_after_the_exact_read() {
    for before in [false, true] {
        let mut sequence = steps(operation(false));
        let index = if before { 0 } else { 2 };
        sequence[index].1["context"]["actorBinding"] = json!(format!("slrc_{}", "5".repeat(64)));
        if before {
            sequence.truncate(1)
        }
        run(sequence, |client| {
            assert_eq!(
                client.saved_operation(&record(false, "root")).unwrap_err(),
                Error::Incomplete
            )
        });
    }
}
#[test]
fn incompatible_root_service_action_scope_and_result_are_refused() {
    for runtime in [false, true] {
        for field in ["operationId", "actionId", "scope", "serviceId", "result"] {
            let mut body = operation(runtime);
            if field == "result" {
                body[field] = json!({"private":"canary"})
            } else {
                body["operation"][field] = json!("foreign")
            };
            run(steps(body), |client| {
                assert_eq!(
                    client
                        .saved_operation(&record(runtime, "root"))
                        .unwrap_err(),
                    Error::InvalidResponse
                )
            });
        }
    }
}
#[test]
fn metadata_id_is_one_escaped_path_segment_and_legacy_never_dispatches() {
    let saved = record(false, "opaque/part?#%");
    let mut seq = steps(operation(false));
    seq[1].0 = "operations/opaque%2Fpart%3F%23%25".into();
    run(seq, |client| {
        assert_eq!(
            client.saved_operation(&saved).unwrap_err(),
            Error::InvalidResponse
        )
    });
    let b = format!("slrc1_{}", "a".repeat(64));
    let v = json!({"version":2,"operationId":"root","connectionName":"local","reconciliationContext":b});
    let saved = SavedOperation::decode(&serde_json::to_vec(&v).unwrap()).unwrap();
    run(vec![], |client| {
        assert_eq!(
            client.saved_operation(&saved).unwrap_err(),
            Error::Unsupported
        )
    });
    for id in [".", ".."] {
        run(vec![], |client| {
            assert_eq!(
                client.saved_operation(&record(false, id)).unwrap_err(),
                Error::Configuration
            )
        });
    }
}
#[test]
fn follow_preserves_root_identity_timestamp_and_terminal_outcome() {
    for runtime in [false, true] {
        for field in [
            "correlationId",
            "createdAt",
            "updatedAt",
            "outcome",
            "valid",
        ] {
            let mut first = operation(runtime);
            first["operation"]["updatedAt"] = json!("2026-01-02T00:00:00.000Z");
            let mut next = first.clone();
            match field {
                "correlationId" => next["operation"][field] = json!("foreign"),
                "createdAt" => next["operation"][field] = json!("2025-12-31T00:00:00.000Z"),
                "updatedAt" => next["operation"][field] = json!("2026-01-01T00:00:00.000Z"),
                "outcome" => {
                    next["operation"]["outcome"] = json!("failed");
                    next["operation"]["status"] = json!("failed");
                    next["operation"]["phase"] = json!("failed");
                }
                _ => next["operation"]["updatedAt"] = json!("2026-01-03T00:00:00.000Z"),
            }
            let mut sequence = steps(first);
            sequence.extend(steps(next));
            run(sequence, |client| {
                let saved = record(runtime, "root");
                let previous = client.saved_operation(&saved).unwrap();
                let result = client.saved_operation_follow(&saved, &previous);
                if field == "valid" {
                    assert!(result.unwrap().settled());
                } else {
                    assert_eq!(result.unwrap_err(), Error::InvalidResponse);
                }
            });
        }
    }
}
#[test]
fn follow_rejects_other_metadata_or_endpoint_without_request() {
    run(steps(operation(false)), |client| {
        let saved = record(false, "root");
        let previous = client.saved_operation(&saved).unwrap();
        for other in [record(false, "other"), record(true, "root")] {
            assert_eq!(
                client
                    .saved_operation_follow(&other, &previous)
                    .unwrap_err(),
                Error::Incomplete
            );
        }
        let mut value: Value = serde_json::from_slice(saved.original_record_bytes()).unwrap();
        value["context"]["actorBinding"] = json!(format!("slrc_{}", "5".repeat(64)));
        let changed = SavedOperation::decode(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(
            client
                .saved_operation_follow(&changed, &previous)
                .unwrap_err(),
            Error::Incomplete
        );
        run(vec![], |other| {
            assert_eq!(
                other.saved_operation_follow(&saved, &previous).unwrap_err(),
                Error::Incomplete
            )
        });
    });
}
