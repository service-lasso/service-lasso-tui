//! Loopback operator contract tests. No installed service or remote credentials.
use lasso_core::{
    Client, Error,
    LifecycleAction::{self, *},
    LifecycleError,
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};

const NOW: &str = "2026-01-01T00:00:00.000Z";
const EXPIRY: &str = "2099-01-01T00:00:00.000Z";
const CTX: &str = "GET /reconciliation-context";
const GRANT: &str = "GET /services/app/lifecycle-availability";
const PREVIEW: &str = "POST /services/app/preview";
const EXECUTE: &str = "POST /services/app/execute";
const POLL: &str = "GET /operations/mcp-operation-001";
const CANCEL: &str = "POST /operations/mcp-operation-001/cancel";

fn context() -> Value {
    let binding = format!("slrc_{}", "4".repeat(64));
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":{
        "instanceBinding":binding,"workspaceBinding":binding,"actorBinding":binding,"clientBinding":binding
    }})
}
fn available() -> Value {
    json!({"supported":true,"available":true,"reasonCode":null})
}
fn grants() -> Value {
    let ids = [
        "service_install",
        "service_configure",
        "service_start",
        "service_stop",
        "service_restart",
        "update_check",
        "update_download",
        "service_reload",
    ];
    json!({"serviceId":"app","definitionRevision":"definition","generation":"gen","modelEpoch":"epoch",
        "capabilities":ids.map(|id|json!({"id":id,"availability":available(),"requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:lifecycle:write"],
            "confirmationPolicy":"required","bindingRequirements":["definition_revision","runtime_generation","model_epoch"]})),
        "mutationBindings":ids.map(|id|json!({"actionId":id,"availability":available(),"expectedRevision":"rev"})),
        "availability":available()})
}
fn action_id(a: LifecycleAction) -> String {
    if a == RecoveryDoctor {
        return "service_recovery_doctor".into();
    }
    format!(
        "{}_{}",
        if matches!(a, UpdateCheck | UpdateDownload | UpdateInstall) {
            "update"
        } else {
            "service"
        },
        a.verb()
    )
}
fn effect(a: LifecycleAction) -> String {
    match a {
        RecoveryDoctor => "run_recovery_doctor".into(),
        UpdateCheck => "check_update".into(),
        UpdateDownload => "download_update".into(),
        UpdateInstall => "install_update".into(),
        _ => format!("{}_runtime", a.verb()),
    }
}
fn phrase(a: LifecycleAction) -> String {
    format!(
        "confirm {} {}",
        action_id(a).replace('_', "-"),
        "a".repeat(32)
    )
}
fn preview(a: LifecycleAction) -> Value {
    let targets = if a == Start {
        vec!["db", "app"]
    } else {
        vec!["app"]
    };
    json!({"planId":"plan-1","serviceId":"app","actionId":action_id(a),"definitionRevision":"definition","expectedRevision":"rev","generation":"gen","modelEpoch":"epoch","targets":targets,"effects":[effect(a)],"availability":available(),
        "confirmation":if a==UpdateCheck {json!({"required":false,"id":null,"phraseKey":null,"expiresAt":null})}else{json!({"required":true,"id":"confirmation","phraseKey":phrase(a),"expiresAt":EXPIRY})},"expiresAt":EXPIRY})
}
fn operation(a: LifecycleAction) -> Value {
    json!({"operationId":"mcp-operation-001","actionId":action_id(a),"serviceId":"app","targets":["app"],"status":"queued","phase":"preflight","outcome":null,"correlationId":"correlation","createdAt":NOW,"updatedAt":NOW,"expiresAt":EXPIRY,"cancellationSupported":false})
}
type Step = (&'static str, u16, Value);
fn plan(a: LifecycleAction) -> Vec<Step> {
    vec![
        (CTX, 200, context()),
        (GRANT, 200, grants()),
        (PREVIEW, 200, preview(a)),
        (CTX, 200, context()),
    ]
}
fn submit(a: LifecycleAction) -> Vec<Step> {
    let mut steps = plan(a);
    steps.extend([
        (CTX, 200, context()),
        (GRANT, 200, grants()),
        (CTX, 200, context()),
        (
            EXECUTE,
            200,
            json!({"kind":"accepted","operation":operation(a)}),
        ),
    ]);
    steps
}
fn run(a: LifecycleAction, steps: Vec<Step>, test: impl FnOnce(&Client)) {
    run_as(a, steps, false, test)
}
fn run_as(a: LifecycleAction, steps: Vec<Step>, local: bool, test: impl FnOnce(&Client)) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let api = format!("http://{}", listener.local_addr().unwrap());
    let client = if local {
        Client::local(&api)
    } else {
        Client::new(&api, "test-credential")
    }
    .unwrap();
    let worker = thread::spawn(move || {
        for (expected, status, body) in steps {
            let deadline = Instant::now() + Duration::from_secs(4);
            let mut socket = loop {
                match listener.accept() {
                    Ok((s, _)) => break s,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(1))
                    }
                    _ => panic!("expected {expected}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let headers: Vec<_> = reader
                .by_ref()
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .collect();
            assert_eq!(
                headers[0],
                format!("{} HTTP/1.1", expected.replace(" /", " /api/operator/v2/"))
            );
            let tokens: Vec<_> = headers
                .iter()
                .filter(|s| s.to_lowercase().starts_with("x-service-lasso-admin-token:"))
                .collect();
            if local {
                assert!(tokens.is_empty())
            } else {
                assert_eq!(tokens.len(), 1);
                assert!(
                    tokens[0].eq_ignore_ascii_case("x-service-lasso-admin-token: test-credential")
                )
            }
            if expected.starts_with("POST") {
                let n = headers
                    .iter()
                    .find_map(|h| {
                        h.to_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|s| s.parse::<usize>().unwrap())
                    })
                    .unwrap();
                assert!(
                    headers
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case("content-type: application/json"))
                );
                let mut raw = vec![0; n];
                reader.read_exact(&mut raw).unwrap();
                let mut value: Value = serde_json::from_slice(&raw).unwrap();
                if expected == CANCEL {
                    assert_eq!(value, json!({}));
                } else if expected == PREVIEW {
                    let expected = if a == RecoveryDoctor {
                        json!({"actionId":action_id(a),"definitionRevision":"definition","expectedRevision":"definition"})
                    } else {
                        json!({"actionId":action_id(a),"definitionRevision":"definition","expectedRevision":"rev","input":if a==UpdateInstall {json!({"candidateId":"candidate"})}else{json!({})}})
                    };
                    assert_eq!(value, expected);
                } else {
                    let key = value
                        .as_object_mut()
                        .unwrap()
                        .remove("idempotencyKey")
                        .unwrap();
                    let key = key.as_str().unwrap();
                    assert!(key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()));
                    assert_eq!(
                        value,
                        if a == UpdateCheck {
                            json!({"planId":"plan-1","expectedRevision":"rev"})
                        } else {
                            json!({"planId":"plan-1","expectedRevision":if a==RecoveryDoctor {"definition"}else{"rev"},"confirmationId":"confirmation","confirmationResponse":phrase(a)})
                        }
                    );
                }
            }
            let data=if expected==CTX || status>=400 {
                body
            }else{
                json!({"contractVersion":"service-lasso-operator.v2","generatedAt":NOW,"requestId":"read","data":body})
            }.to_string();
            write!(
                socket,
                "HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",
                data.len()
            )
            .unwrap();
        }
    });
    test(&client);
    worker.join().unwrap();
}
#[test]
fn guarded_lifecycle_all_actions_and_durable_results() {
    for a in [Start, Stop, Restart] {
        let mut steps = submit(a);
        if a == Stop {
            steps[7].1 = 202
        }
        let mut op = operation(a);
        let (status, phase) = match a {
            Start => ("succeeded", "completed"),
            Stop => ("failed", "interrupted"),
            Restart => ("unknown_after_crash", "unknown_after_crash"),
            _ => unreachable!("bounded test action"),
        };
        op["status"] = json!(status);
        op["outcome"] = json!(status);
        op["phase"] = json!(phase);
        steps.extend([
            (CTX, 200, context()),
            (POLL, 200, json!({"operation":op})),
            (CTX, 200, context()),
        ]);
        run(a, steps, |c| {
            let p = c.preview("app", a).unwrap();
            assert_eq!(p.action(), a);
            assert_eq!(p.phrase(), phrase(a));
            assert_eq!(p.expires_at(), EXPIRY);
            assert_eq!(p.effects(), [format!("{}_runtime", a.verb())]);
            assert_eq!(p.targets().len(), if a == Start { 2 } else { 1 });
            assert!(!format!("{p:?}").contains(&phrase(a)));
            let r = c.execute(p, &phrase(a)).unwrap();
            assert!(!r.terminal());
            assert_eq!(r.status(), "queued");
            assert!(!format!("{r:?}").contains("slrc_"));
            let r = c.operation(&r).unwrap();
            assert_eq!(r.status(), status);
            assert_eq!(r.phase(), phase);
            assert!(r.terminal());
            assert_eq!(r.targets(), ["app"]);
        })
    }
}
#[test]
fn wrong_confirmation_and_bad_targets_fail_closed() {
    run(Start, plan(Start), |c| {
        assert_eq!(
            c.preview("../app", Start).unwrap_err(),
            LifecycleError::Core(Error::InvalidResponse)
        );
        let p = c.preview("app", Start).unwrap();
        assert_eq!(
            c.execute(p, &format!("{} ", phrase(Start))).unwrap_err(),
            LifecycleError::Confirmation
        );
    });
    for (path, value) in [
        ("/serviceId", json!("other")),
        ("/actionId", json!("service_stop")),
        ("/targets", json!(["db"])),
        ("/targets", json!(["app", "app"])),
        ("/effects", json!(["stop_runtime"])),
        ("/confirmation/phraseKey", json!(phrase(Stop))),
        ("/confirmation/expiresAt", json!(NOW)),
        ("/generation", json!("other")),
        ("/expectedRevision", json!("other")),
    ] {
        let mut steps = plan(Start);
        *steps[2].2.pointer_mut(path).unwrap() = value;
        run(Start, steps, |c| assert!(c.preview("app", Start).is_err()));
    }
}
#[test]
fn context_and_availability_cannot_change_before_dispatch() {
    for i in [4, 5, 6] {
        let mut steps = submit(Start);
        steps.truncate(if i == 4 { 5 } else { 7 });
        if i == 5 {
            steps[i].2["modelEpoch"] = json!("other")
        } else {
            steps[i].2["context"]["actorBinding"] = json!(format!("slrc_{}", "5".repeat(64)))
        }
        run(Start, steps, |c| {
            let p = c.preview("app", Start).unwrap();
            assert_eq!(
                c.execute(p, &phrase(Start)).unwrap_err(),
                LifecycleError::Stale
            )
        })
    }
    let mut steps = plan(Start);
    steps.truncate(2);
    steps[1].2["mutationBindings"][2] = json!({"actionId":"service_start","expectedRevision":null,"availability":{"supported":true,"available":false,"reasonCode":"permission_denied"}});
    run(Start, steps, |c| {
        assert_eq!(
            c.preview("app", Start).unwrap_err(),
            LifecycleError::Denied("permission denied")
        )
    });
}
#[test]
fn never_expose_error_payload_or_claim_a_failed_dispatch() {
    for status in [200, 403, 503] {
        let mut steps = submit(Restart);
        steps[7] = (EXECUTE, status, json!({"message":"private-canary"}));
        run(Restart, steps, |c| {
            let p = c.preview("app", Restart).unwrap();
            let e = c.execute(p, &phrase(Restart)).unwrap_err();
            assert_eq!(e, LifecycleError::Uncertain);
            assert!(!e.to_string().contains("private-canary"))
        })
    }
}
#[test]
fn operation_readback_cannot_switch_root_or_fake_success() {
    for key in [
        "correlationId",
        "operationId",
        "serviceId",
        "actionId",
        "status",
        "phase",
    ] {
        let mut steps = submit(Stop);
        let mut op = operation(Stop);
        op[key] = if key == "status" {
            json!("succeeded")
        } else {
            json!("other")
        };
        steps.extend([
            (CTX, 200, context()),
            (POLL, 200, json!({"operation":op})),
            (CTX, 200, context()),
        ]);
        run(Stop, steps, |c| {
            let p = c.preview("app", Stop).unwrap();
            let r = c.execute(p, &phrase(Stop)).unwrap();
            assert_eq!(
                c.operation(&r).unwrap_err(),
                LifecycleError::Core(Error::InvalidResponse)
            )
        })
    }
}

#[test]
fn local_actor_omits_credentials_and_requires_live_grants() {
    run_as(Stop, submit(Stop), true, |client| {
        let plan = client.preview("app", Stop).unwrap();
        let receipt = client.execute(plan, &phrase(Stop)).unwrap();
        assert!(!receipt.terminal());
    });
    let mut denied = submit(Stop);
    denied.truncate(6);
    denied[5] = (GRANT, 403, json!({"message":"private-canary"}));
    run_as(Stop, denied, true, |client| {
        let plan = client.preview("app", Stop).unwrap();
        let err = client.execute(plan, &phrase(Stop)).unwrap_err();
        assert_eq!(err, LifecycleError::Core(Error::PermissionDenied));
        assert!(!err.to_string().contains("private-canary"));
    });
}

fn update_form() -> Value {
    json!({"serviceId":"app","definitionRevision":"definition","mode":"install","runningService":"require-stopped","candidateId":"candidate","checkStatus":"update_available","availability":available(),"expectedRevision":"rev"})
}
#[test]
fn update_download_and_install_bind_grants_candidates_and_receipts() {
    for a in [UpdateDownload, UpdateInstall] {
        let mut steps = submit(a);
        if a == UpdateInstall {
            steps.insert(2, ("GET /services/app/update-form", 200, update_form()));
            steps.insert(7, ("GET /services/app/update-form", 200, update_form()));
        }
        run(a, steps, |c| {
            let p = c.preview("app", a).unwrap();
            let r = c.execute(p, &phrase(a)).unwrap();
            assert_eq!(r.action(), a);
        });
    }
}
#[test]
fn update_candidate_changes_require_a_new_preview() {
    let a = UpdateInstall;
    let mut steps = plan(a);
    steps.insert(2, ("GET /services/app/update-form", 200, update_form()));
    let mut changed = update_form();
    changed["candidateId"] = json!("other");
    steps.extend([
        (CTX, 200, context()),
        (GRANT, 200, grants()),
        ("GET /services/app/update-form", 200, changed),
        (CTX, 200, context()),
    ]);
    run(a, steps, |c| {
        let p = c.preview("app", a).unwrap();
        assert!(matches!(
            c.execute(p, &phrase(a)),
            Err(LifecycleError::Stale)
        ));
    });
}

#[test]
fn update_check_has_an_explicit_review_but_no_fabricated_core_confirmation() {
    run(UpdateCheck, submit(UpdateCheck), |c| {
        let p = c.preview("app", UpdateCheck).unwrap();
        assert_eq!(p.phrase(), "");
        let r = c.execute(p, "").unwrap();
        assert_eq!(r.action(), UpdateCheck);
    });
}

#[test]
fn successful_download_without_install_candidate_can_retire_live_metadata() {
    let mut steps = submit(UpdateDownload);
    let mut done = operation(UpdateDownload);
    done["status"] = json!("succeeded");
    done["phase"] = json!("completed");
    done["outcome"] = json!("succeeded");
    steps.extend([
        (CTX, 200, context()),
        (POLL, 200, json!({"operation":done})),
        (CTX, 200, context()),
    ]);
    run(UpdateDownload, steps, |client| {
        let plan = client.preview("app", UpdateDownload).unwrap();
        assert_eq!(plan.candidate_id(), None);
        let phrase = plan.phrase().to_owned();
        let receipt = client.execute(plan, &phrase).unwrap();
        let permit = client.saved_receipt_cleanup(&receipt).unwrap().unwrap();
        assert_eq!(
            permit.basis(),
            lasso_core::CleanupBasis::AuthoritativeReceipt
        );
        assert_eq!(
            permit.metadata_if_fresh().unwrap().operation_id(),
            receipt.operation_id()
        );
    });
}

#[test]
fn updates_read_typed_postconditions_and_accept_advertised_cancellation() {
    for a in [UpdateCheck, UpdateDownload, UpdateInstall] {
        let mut steps = submit(a);
        if a == UpdateInstall {
            steps.insert(2, ("GET /services/app/update-form", 200, update_form()));
            steps.insert(7, ("GET /services/app/update-form", 200, update_form()));
        }
        let mut done = operation(a);
        done["status"] = json!("succeeded");
        done["phase"] = json!("completed");
        done["outcome"] = json!("succeeded");
        done["cancellationSupported"] = json!(true);
        steps.extend([
            (CTX, 200, context()),
            (POLL, 200, json!({"operation":done})),
            (CTX, 200, context()),
        ]);
        match a {
            UpdateCheck => {
                let mut form = update_form();
                form["availability"] = json!({"supported":false,"available":false,"reasonCode":"unsupported_capability"});
                form["expectedRevision"] = Value::Null;
                form["candidateId"] = Value::Null;
                steps.extend([
                    (CTX, 200, context()),
                    ("GET /services/app/update-form", 200, form),
                    (CTX, 200, context()),
                ]);
            }
            UpdateInstall => {
                let installed = json!({"snapshotId":"snap","sourceRevision":"source","expiresAt":EXPIRY,"rows":[{"rowId":"app","serviceId":"app","name":"App","role":"service","declaredVersion":"old","installedVersion":"candidate","installed":true,"configured":false,"running":false}],"nextCursor":null,"truncated":false});
                steps.extend([
                    (CTX, 200, context()),
                    ("GET /installed?limit=25", 200, installed),
                    (CTX, 200, context()),
                ]);
            }
            _ => {}
        }
        run(a, steps, |c| {
            let p = c.preview("app", a).unwrap();
            if a == UpdateInstall {
                assert_eq!(p.candidate_id(), Some("candidate"));
            }
            let response = p.phrase().to_owned();
            let r = c.execute(p, &response).unwrap();
            let done = c.operation(&r).unwrap();
            assert_eq!(done.status(), "succeeded");
            let text = done.postconditions().join(" ");
            assert!(text.contains(match a {
                UpdateCheck => "check update_available",
                UpdateDownload => "download artifact not independently verified",
                UpdateInstall => "exact confirmed artifact tag candidate",
                _ => unreachable!(),
            }));
        });
    }
}

#[test]
fn update_install_refuses_a_different_installed_artifact_tag() {
    let a = UpdateInstall;
    let mut steps = submit(a);
    steps.insert(2, ("GET /services/app/update-form", 200, update_form()));
    steps.insert(7, ("GET /services/app/update-form", 200, update_form()));
    let mut done = operation(a);
    done["status"] = json!("succeeded");
    done["phase"] = json!("completed");
    done["outcome"] = json!("succeeded");
    let installed = json!({"snapshotId":"snap","sourceRevision":"source","expiresAt":EXPIRY,"rows":[{"rowId":"app","serviceId":"app","name":"App","role":"service","declaredVersion":"candidate","installedVersion":"different","installed":true,"configured":false,"running":false}],"nextCursor":null,"truncated":false});
    steps.extend([
        (CTX, 200, context()),
        (POLL, 200, json!({"operation":done})),
        (CTX, 200, context()),
        (CTX, 200, context()),
        ("GET /installed?limit=25", 200, installed),
    ]);
    run(a, steps, |c| {
        let p = c.preview("app", a).unwrap();
        let r = c.execute(p, &phrase(a)).unwrap();
        let known = c.operation(&r).unwrap();
        assert_eq!(known.operation_id(), r.operation_id());
        assert_eq!(known.status(), "succeeded");
        assert!(matches!(
            known.postcondition_error(),
            Some(LifecycleError::Denied(
                "installed artifact tag differs from confirmed update candidate"
            ))
        ));
        assert!(
            known
                .postconditions()
                .iter()
                .any(|v| v.contains("Postcondition mismatch") && v.contains("no retry"))
        );
        assert!(
            !known
                .postconditions()
                .iter()
                .any(|v| v.contains("exact confirmed artifact tag"))
        );
    });
}

fn configured_inventory(configured: &str) -> Value {
    json!({"snapshotId":"fresh","sourceRevision":"source","expiresAt":EXPIRY,"nextCursor":null,"truncated":false,"rows":[{
      "serviceId":"app","displayName":"Worker","description":"Processes jobs","definitionRevision":"definition","generation":"gen","modelEpoch":"epoch",
      "installed":"yes","configured":configured,"running":"yes","healthStatus":"healthy","updateStatus":"not_checked","inboxUnread":null,"queuePending":null,"capabilityIds":[]
    }]})
}
#[test]
fn configure_and_reload_consume_exact_plans_then_observe_fresh_inventory() {
    for a in [Configure, Reload] {
        let mut steps = submit(a);
        if a == Configure {
            steps[2].2["effects"] = json!(["materialize_config"]);
        }
        let mut op = operation(a);
        op["status"] = json!("succeeded");
        op["phase"] = json!("completed");
        op["outcome"] = json!("succeeded");
        steps.extend([
            (CTX, 200, context()),
            (POLL, 200, json!({"operation":op})),
            (CTX, 200, context()),
            (CTX, 200, context()),
            (
                "GET /services?filter=all&limit=25",
                200,
                configured_inventory("yes"),
            ),
            (CTX, 200, context()),
        ]);
        run(a, steps, |client| {
            let plan = client.preview("app", a).unwrap();
            let receipt = client.execute(plan, &phrase(a)).unwrap();
            assert!(!receipt.terminal());
            let receipt = client.operation(&receipt).unwrap();
            assert!(receipt.terminal());
            assert_eq!(receipt.status(), "succeeded");
            assert!(
                receipt
                    .postconditions()
                    .iter()
                    .any(|s| s.contains("Fresh Core inventory") && s.contains("configured yes"))
            );
        });
    }
}
#[test]
fn configure_refuses_false_postcondition_and_wrong_effect_without_replay() {
    let a = Configure;
    let mut steps = submit(a);
    steps[2].2["effects"] = json!(["materialize_config"]);
    let mut op = operation(a);
    op["status"] = json!("succeeded");
    op["phase"] = json!("completed");
    op["outcome"] = json!("succeeded");
    steps.extend([
        (CTX, 200, context()),
        (POLL, 200, json!({"operation":op})),
        (CTX, 200, context()),
        (CTX, 200, context()),
        (
            "GET /services?filter=all&limit=25",
            200,
            configured_inventory("no"),
        ),
    ]);
    run(a, steps, |client| {
        let plan = client.preview("app", a).unwrap();
        let receipt = client.execute(plan, &phrase(a)).unwrap();
        let known = client.operation(&receipt).unwrap();
        assert_eq!(known.operation_id(), receipt.operation_id());
        assert!(matches!(
            known.postcondition_error(),
            Some(LifecycleError::Denied(
                "configuration postcondition not observed"
            ))
        ));
        assert!(
            !known
                .postconditions()
                .iter()
                .any(|v| v.contains("Fresh Core inventory"))
        );
        assert!(
            known
                .postconditions()
                .iter()
                .any(|v| v.contains("Postcondition mismatch") && v.contains("no retry"))
        );
    });
    // Existing helper's generic configure_runtime is deliberately invalid here.
    run(a, plan(a), |client| {
        assert!(matches!(
            client.preview("app", a),
            Err(LifecycleError::Core(Error::InvalidResponse))
        ));
    });
}
#[test]
fn configure_permission_refusal_never_previews_or_executes() {
    let mut value = grants();
    value["capabilities"][1]["availability"] =
        json!({"supported":true,"available":false,"reasonCode":"permission_denied"});
    value["mutationBindings"][1]["availability"] = value["capabilities"][1]["availability"].clone();
    value["mutationBindings"][1]["expectedRevision"] = Value::Null;
    run(
        Configure,
        vec![(CTX, 200, context()), (GRANT, 200, value)],
        |client| {
            assert!(matches!(
                client.preview("app", Configure),
                Err(LifecycleError::Denied("permission denied"))
            ));
        },
    );
}

#[test]
fn immediately_terminal_update_keeps_root_when_readback_fails_and_can_read_it_again() {
    let a = UpdateInstall;
    let mut steps = submit(a);
    steps.insert(2, ("GET /services/app/update-form", 200, update_form()));
    steps.insert(7, ("GET /services/app/update-form", 200, update_form()));
    let mut done = operation(a);
    done["status"] = json!("succeeded");
    done["phase"] = json!("completed");
    done["outcome"] = json!("succeeded");
    let execute = steps.iter_mut().find(|s| s.0 == EXECUTE).unwrap();
    execute.2 = json!({"kind":"accepted","operation":done});
    steps.extend([(CTX,200,context()),("GET /installed?limit=25",503,json!({"error":"private ignored fixture"})),(CTX,200,context()),(POLL,200,json!({"operation":done})),(CTX,200,context()),(CTX,200,context()),("GET /installed?limit=25",200,json!({"snapshotId":"snap","sourceRevision":"source","expiresAt":EXPIRY,"rows":[{"rowId":"app","serviceId":"app","name":"App","role":"service","declaredVersion":"old","installedVersion":"candidate","installed":true,"configured":false,"running":false}],"nextCursor":null,"truncated":false})),(CTX,200,context())]);
    run(a, steps, |c| {
        let p = c.preview("app", a).unwrap();
        let known = c.execute(p, &phrase(a)).unwrap();
        assert_eq!(known.operation_id(), "mcp-operation-001");
        assert_eq!(known.status(), "succeeded");
        assert_eq!(
            known.postcondition_error(),
            Some(LifecycleError::Core(Error::Unavailable))
        );
        assert!(
            known
                .postconditions()
                .iter()
                .any(|v| v.contains("Postcondition unverified") && v.contains("no retry"))
        );
        let fresh = c.operation(&known).unwrap();
        assert_eq!(fresh.operation_id(), known.operation_id());
        assert_eq!(fresh.postcondition_error(), None);
        assert!(
            fresh
                .postconditions()
                .iter()
                .any(|v| v.contains("exact confirmed artifact tag candidate"))
        );
    });
}

const RECOVERY: &str = "GET /services/app/recovery?limit=25";
fn doctor_source() -> Value {
    json!({"serviceId":"app","definitionRevision":"definition","generation":"gen","modelEpoch":"epoch",
        "doctor":{"id":"service_recovery_doctor","availability":available(),"requiredProfile":"operator",
        "requiredScopes":["service-lasso:read","service-lasso:logs:read","service-lasso:lifecycle:write"],
        "confirmationPolicy":"required","bindingRequirements":["definition_revision","runtime_generation","artifact_revision"],"expectedRevision":"definition"},
        "history":{"snapshotId":"snapshot","sourceRevision":"source","expiresAt":EXPIRY,"rows":[],"nextCursor":null,"truncated":false}})
}
fn doctor_steps() -> Vec<Step> {
    let mut p = preview(RecoveryDoctor);
    p["expectedRevision"] = json!("definition");
    vec![
        (CTX, 200, context()),
        (RECOVERY, 200, doctor_source()),
        (PREVIEW, 200, p),
        (CTX, 200, context()),
    ]
}
#[test]
fn doctor_uses_recovery_grant_exact_three_field_preview_and_five_field_execute() {
    let mut steps = doctor_steps();
    steps.extend([
        (CTX, 200, context()),
        (RECOVERY, 200, doctor_source()),
        (CTX, 200, context()),
        (
            EXECUTE,
            200,
            json!({"kind":"accepted","operation":operation(RecoveryDoctor)}),
        ),
        (CTX, 200, context()),
        (POLL, 200, json!({"operation":operation(RecoveryDoctor)})),
        (CTX, 200, context()),
    ]);
    run(RecoveryDoctor, steps, |client| {
        let p = client.preview("app", RecoveryDoctor).unwrap();
        assert_eq!(p.effects(), ["run_recovery_doctor"]);
        let r = client.execute(p, &phrase(RecoveryDoctor)).unwrap();
        assert_eq!(r.operation_id(), "mcp-operation-001");
        assert_eq!(
            client.operation(&r).unwrap().operation_id(),
            r.operation_id()
        );
    });
}
#[test]
fn doctor_refuses_changed_generation_before_dispatch() {
    let mut steps = doctor_steps();
    let mut changed = doctor_source();
    changed["generation"] = json!("changed");
    steps.extend([
        (CTX, 200, context()),
        (RECOVERY, 200, changed),
        (CTX, 200, context()),
    ]);
    run(RecoveryDoctor, steps, |client| {
        let p = client.preview("app", RecoveryDoctor).unwrap();
        assert!(matches!(
            client.execute(p, &phrase(RecoveryDoctor)),
            Err(LifecycleError::Stale)
        ));
    });
}
#[test]
fn doctor_refuses_permission_and_wrong_phrase_without_dispatch() {
    let mut denied = doctor_source();
    denied["doctor"]["availability"] =
        json!({"supported":true,"available":false,"reasonCode":"permission_denied"});
    denied["doctor"]["expectedRevision"] = Value::Null;
    run(
        RecoveryDoctor,
        vec![(CTX, 200, context()), (RECOVERY, 200, denied)],
        |client| {
            assert!(matches!(
                client.preview("app", RecoveryDoctor),
                Err(LifecycleError::Denied(_))
            ));
        },
    );
    run(RecoveryDoctor, doctor_steps(), |client| {
        let p = client.preview("app", RecoveryDoctor).unwrap();
        assert!(matches!(
            client.execute(p, "wrong"),
            Err(LifecycleError::Confirmation)
        ));
    });
}

#[test]
fn doctor_default_contract_refuses_cancellation_extension_and_wrong_effect() {
    let mut steps = doctor_steps();
    let mut op = operation(RecoveryDoctor);
    op["cancellationSupported"] = json!(true);
    steps.extend([
        (CTX, 200, context()),
        (RECOVERY, 200, doctor_source()),
        (CTX, 200, context()),
        (EXECUTE, 200, json!({"kind":"accepted","operation":op})),
    ]);
    run(RecoveryDoctor, steps, |client| {
        let p = client.preview("app", RecoveryDoctor).unwrap();
        assert!(matches!(
            client.execute(p, &phrase(RecoveryDoctor)),
            Err(LifecycleError::Uncertain)
        ));
    });
    let mut steps = doctor_steps();
    steps[2].2["effects"] = json!(["restart_runtime"]);
    run(RecoveryDoctor, steps, |client| {
        assert!(matches!(
            client.preview("app", RecoveryDoctor),
            Err(LifecycleError::Core(Error::InvalidResponse))
        ));
    });
}

fn cancellation_operation() -> Value {
    let mut op = operation(UpdateCheck);
    op["cancellationSupported"] = json!(true);
    op
}
fn cancellable_submission() -> Vec<Step> {
    let mut steps = submit(UpdateCheck);
    steps[7].2["operation"] = cancellation_operation();
    steps
}
fn cancellation_read() -> Vec<Step> {
    vec![
        (CTX, 200, context()),
        (POLL, 200, json!({"operation":cancellation_operation()})),
        (CTX, 200, context()),
    ]
}
fn accepted_cancellable(client: &Client) -> lasso_core::LifecycleReceipt {
    let p = client.preview("app", UpdateCheck).unwrap();
    client.execute(p, "").unwrap()
}
#[test]
fn cancel_acknowledgements_keep_original_root_and_share_single_attempt_across_clones() {
    use lasso_core::CancellationStatus as S;
    for (status, body, expected) in [
        (
            200,
            json!({"operationId":"mcp-operation-001","actionId":"update_check","status":"requested"}),
            S::Requested,
        ),
        (
            200,
            json!({"operationId":"mcp-operation-001","actionId":"update_check","status":"unsupported"}),
            S::Unsupported,
        ),
        (
            200,
            json!({"operationId":"mcp-operation-001","actionId":"update_check","status":"too_late"}),
            S::TooLate,
        ),
        (
            200,
            json!({"operationId":"foreign-root","actionId":"update_check","status":"requested"}),
            S::Uncertain,
        ),
        (
            200,
            json!({"operationId":"mcp-operation-001","actionId":"service_stop","status":"requested"}),
            S::Uncertain,
        ),
        (
            200,
            json!({"operationId":"mcp-operation-001","actionId":"update_check","status":"cancelled"}),
            S::Uncertain,
        ),
        (
            200,
            json!({"operationId":"mcp-operation-001","actionId":"update_check","status":"requested","extra":true}),
            S::Uncertain,
        ),
        (
            503,
            json!({"private":"must not be displayed"}),
            S::Uncertain,
        ),
    ] {
        let mut steps = cancellable_submission();
        steps.extend(cancellation_read());
        steps.extend(cancellation_read());
        steps.extend(cancellation_read());
        steps.push((CTX, 200, context()));
        steps.push((CANCEL, status, body));
        steps.extend(cancellation_read());
        run(UpdateCheck, steps, |client| {
            let original = accepted_cancellable(client);
            let clone = original.clone();
            let first = client.cancellation_review(&original).unwrap();
            let second = client.cancellation_review(&clone).unwrap();
            let outcome = client.request_cancellation(first).unwrap();
            assert_eq!(outcome.status(), expected);
            assert_eq!(outcome.receipt().operation_id(), original.operation_id());
            assert!(!outcome.receipt().terminal());
            assert!(original.cancellation_attempted() && clone.cancellation_attempted());
            assert!(client.request_cancellation(second).is_err());
            assert!(client.cancellation_review(&original).is_err());
            let read = client.operation(outcome.receipt()).unwrap();
            assert_eq!(read.operation_id(), original.operation_id());
            assert!(!read.can_request_cancellation());
        });
    }
}
#[test]
fn cancellation_rechecks_actor_root_and_current_eligibility_before_post() {
    let mut foreign = context();
    foreign["context"]["actorBinding"] = json!(format!("slrc_{}", "f".repeat(64)));
    for point in 0..6 {
        let mut steps = cancellable_submission();
        steps.extend(cancellation_read());
        match point {
            0 => steps.push((CTX, 200, foreign.clone())),
            1 => steps.extend([
                (CTX, 200, context()),
                (POLL, 200, json!({"operation":cancellation_operation()})),
                (CTX, 200, foreign.clone()),
            ]),
            2 => {
                steps.extend(cancellation_read());
                steps.push((CTX, 200, foreign.clone()));
            }
            3 => {
                let mut op = cancellation_operation();
                op["correlationId"] = json!("foreign-correlation");
                steps.extend([
                    (CTX, 200, context()),
                    (POLL, 200, json!({"operation":op})),
                    (CTX, 200, context()),
                ]);
            }
            4 => {
                let mut op = cancellation_operation();
                op["cancellationSupported"] = json!(false);
                steps.extend([
                    (CTX, 200, context()),
                    (POLL, 200, json!({"operation":op})),
                    (CTX, 200, context()),
                ]);
            }
            _ => {
                let mut op = cancellation_operation();
                op["status"] = json!("cancelled");
                op["phase"] = json!("cancelled");
                op["outcome"] = json!("cancelled");
                op["cancellationSupported"] = json!(false);
                steps.extend([
                    (CTX, 200, context()),
                    (POLL, 200, json!({"operation":op})),
                    (CTX, 200, context()),
                ]);
            }
        }
        run(UpdateCheck, steps, |client| {
            let original = accepted_cancellable(client);
            let review = client.cancellation_review(&original).unwrap();
            assert!(client.request_cancellation(review).is_err());
            assert!(!original.cancellation_attempted());
        });
    }
    run(UpdateCheck, submit(UpdateCheck), |client| {
        let p = client.preview("app", UpdateCheck).unwrap();
        let original = client.execute(p, "").unwrap();
        assert!(!original.can_request_cancellation());
        assert!(client.cancellation_review(&original).is_err());
    });
}

#[test]
fn lifecycle_runtime_actions_do_not_admit_unnegotiated_cancellation_flags() {
    for action in [Start, Stop, Restart] {
        let mut steps = submit(action);
        steps[7].2["operation"]["cancellationSupported"] = json!(true);
        run(action, steps, |client| {
            let p = client.preview("app", action).unwrap();
            assert!(matches!(
                client.execute(p, &phrase(action)),
                Err(LifecycleError::Uncertain)
            ));
        });
    }
}
