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
    run_pair(steps, |first, _second| test(first))
}
fn run_pair(steps: Vec<(String, Value)>, test: impl FnOnce(&Client, &Client)) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let client = Client::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        "fixture-token",
    )
    .unwrap();
    let second = Client::new(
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
            socket.set_nonblocking(false).unwrap();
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
    test(&client, &second);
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

fn legacy() -> SavedOperation {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/legacy-context-cases.json"
    ))
    .unwrap();
    let record = json!({"version":2,"operationId":"root","connectionName":"local","reconciliationContext":cases[0]["digest"]});
    SavedOperation::decode(&serde_json::to_vec(&record).unwrap()).unwrap()
}
#[test]
fn legacy_exact_root_brackets_context_and_returns_only_readonly_migration_proposal() {
    for runtime in [false, true] {
        let saved = legacy();
        let original = saved.original_record_bytes().to_vec();
        let body = operation(runtime);
        run(
            steps(body.clone()).into_iter().chain(steps(body)).collect(),
            |client| {
                let recovered = client.saved_legacy_operation(&saved, "local").unwrap();
                let proposal = recovered.migration_proposal();
                assert_eq!(proposal.operation_id(), "root");
                assert_eq!(
                    proposal.scope(),
                    if runtime {
                        SavedScope::Runtime
                    } else {
                        SavedScope::Service
                    }
                );
                assert_eq!(recovered.observation().scope(), proposal.scope());
                assert!(!saved.same_owner(proposal));
                assert_eq!(saved.original_record_bytes(), original);
                let followed = client
                    .saved_operation_follow(proposal, recovered.observation())
                    .unwrap();
                assert_eq!(followed.operation_id(), "root");
                assert!(followed.settled());
            },
        )
    }
}
#[test]
fn legacy_wrong_profile_digest_or_rotated_context_never_returns_proposal() {
    let saved = legacy();
    let original = saved.original_record_bytes().to_vec();
    run(vec![], |client| {
        assert!(matches!(
            client.saved_legacy_operation(&saved, "other"),
            Err(Error::Incomplete)
        ))
    });
    let mut changed = context();
    changed["context"]["actorBinding"] = json!(format!("slrc_{}", "a".repeat(64)));
    run(
        vec![("reconciliation-context".into(), changed.clone())],
        |client| {
            assert!(matches!(
                client.saved_legacy_operation(&saved, "local"),
                Err(Error::Incomplete)
            ))
        },
    );
    let mut after = steps(operation(false));
    after[2].1 = changed;
    run(after, |client| {
        assert!(matches!(
            client.saved_legacy_operation(&saved, "local"),
            Err(Error::Incomplete)
        ))
    });
    assert_eq!(saved.original_record_bytes(), original);
    run(vec![], |client| {
        assert!(matches!(
            client.saved_legacy_operation(&record(false, "root"), "local"),
            Err(Error::Unsupported)
        ))
    });
}
#[test]
fn legacy_foreign_root_unknown_action_and_wrong_scope_refuse_without_rewriting_v2() {
    let saved = legacy();
    let original = saved.original_record_bytes().to_vec();
    for runtime in [false, true] {
        for field in ["operationId", "actionId", "scope"] {
            let mut body = operation(runtime);
            body["operation"][field] = json!(match field {
                "operationId" => "foreign",
                "actionId" => "unknown_action",
                _ => "workspace",
            });
            run(steps(body), |client| {
                assert!(matches!(
                    client.saved_legacy_operation(&saved, "local"),
                    Err(Error::InvalidResponse)
                ))
            })
        }
    }
    assert_eq!(saved.original_record_bytes(), original);
}
#[test]
fn legacy_unknown_and_interrupted_stay_unsettled_without_cleanup_authority() {
    let saved = legacy();
    for (status, phase) in [
        ("unknown_after_crash", "unknown_after_crash"),
        ("failed", "interrupted"),
    ] {
        let mut body = operation(false);
        body["operation"]["status"] = json!(status);
        body["operation"]["phase"] = json!(phase);
        body["operation"]["outcome"] = json!(status);
        run(steps(body), |client| {
            assert!(
                !client
                    .saved_legacy_operation(&saved, "local")
                    .unwrap()
                    .observation()
                    .settled()
            )
        })
    }
}

#[test]
fn reviewed_local_retirement_is_explicit_readonly_and_works_without_reconstructed_intent() {
    for runtime in [false, true] {
        for (status, phase) in [
            ("succeeded", "completed"),
            ("failed", "failed"),
            ("cancelled", "cancelled"),
        ] {
            let saved = record(runtime, "root");
            let original = saved.original_record_bytes().to_vec();
            let mut body = operation(runtime);
            body["operation"]["status"] = json!(status);
            body["operation"]["phase"] = json!(phase);
            body["operation"]["outcome"] = json!(status);
            run(
                steps(body.clone())
                    .into_iter()
                    .chain(steps(body.clone()))
                    .chain(steps(body))
                    .collect(),
                |client| {
                    let observed = client.saved_operation(&saved).unwrap();
                    let review = client.saved_retirement_review(&saved, &observed).unwrap();
                    assert_eq!(review.phrase(), "retire local record root");
                    let response = review.phrase().to_owned();
                    let permit = client.confirm_saved_retirement(review, &response).unwrap();
                    assert_eq!(
                        permit.basis(),
                        lasso_core::CleanupBasis::ReviewedLocalRetirement
                    );
                    assert!(permit.metadata_if_fresh().unwrap().same_owner(&saved));
                    assert_eq!(saved.original_record_bytes(), original)
                },
            )
        }
    }
}
#[test]
fn wrong_phrase_retired_session_and_unknown_root_never_provide_reviewed_local_clear() {
    let saved = record(false, "root");
    let body = operation(false);
    run(
        steps(body.clone())
            .into_iter()
            .chain(steps(body.clone()))
            .collect(),
        |client| {
            let observed = client.saved_operation(&saved).unwrap();
            let review = client.saved_retirement_review(&saved, &observed).unwrap();
            assert!(matches!(
                client.confirm_saved_retirement(review, "wrong"),
                Err(lasso_core::LifecycleError::Confirmation)
            ))
        },
    );
    run(
        steps(body.clone()).into_iter().chain(steps(body)).collect(),
        |client| {
            let observed = client.saved_operation(&saved).unwrap();
            let review = client.saved_retirement_review(&saved, &observed).unwrap();
            let response = review.phrase().to_owned();
            client.retirement().retire();
            assert!(matches!(
                client.confirm_saved_retirement(review, &response),
                Err(lasso_core::LifecycleError::Stale)
            ))
        },
    );
    for (status, phase) in [
        ("unknown_after_crash", "unknown_after_crash"),
        ("failed", "interrupted"),
    ] {
        let mut body = operation(false);
        body["operation"]["status"] = json!(status);
        body["operation"]["phase"] = json!(phase);
        body["operation"]["outcome"] = json!(status);
        run(steps(body), |client| {
            let observed = client.saved_operation(&saved).unwrap();
            assert!(matches!(
                client.saved_retirement_review(&saved, &observed),
                Err(lasso_core::LifecycleError::Denied(_))
            ))
        })
    }
}
#[test]
fn changed_actor_or_root_at_local_retirement_confirmation_preserves_record() {
    let saved = record(false, "root");
    for actor in [false, true] {
        let body = operation(false);
        let mut confirm = steps(body.clone());
        if actor {
            confirm.last_mut().unwrap().1["context"]["actorBinding"] =
                json!(format!("slrc_{}", "a".repeat(64)))
        } else {
            confirm[1].1["operation"]["correlationId"] = json!("foreign")
        }
        run(
            steps(body.clone())
                .into_iter()
                .chain(steps(body))
                .chain(confirm)
                .collect(),
            |client| {
                let observed = client.saved_operation(&saved).unwrap();
                let review = client.saved_retirement_review(&saved, &observed).unwrap();
                let response = review.phrase().to_owned();
                assert!(client.confirm_saved_retirement(review, &response).is_err())
            },
        )
    }
}

#[test]
fn another_active_client_cannot_take_over_same_endpoint_actor_retirement_review() {
    let saved = record(false, "root");
    let body = operation(false);
    run_pair(
        steps(body.clone()).into_iter().chain(steps(body)).collect(),
        |first, second| {
            let observed = first.saved_operation(&saved).unwrap();
            let review = first.saved_retirement_review(&saved, &observed).unwrap();
            let response = review.phrase().to_owned();
            assert!(matches!(
                second.confirm_saved_retirement(review, &response),
                Err(lasso_core::LifecycleError::Stale)
            ));
        },
    );
}
