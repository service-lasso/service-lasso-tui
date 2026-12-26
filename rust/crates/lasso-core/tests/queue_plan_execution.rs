use lasso_core::{
    Client, LifecycleError,
    forms::{QueueFilter, QueueReadback},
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
    RevisionDrift,
    ActorDrift,
    Mismatch,
    DispatchFailure,
    ReadbackFailure,
    WrongPhrase,
    EffectMismatch,
    ExpiredPreview,
    SubmissionMismatch,
    PriorPhrase,
}
#[derive(Default)]
struct State {
    reads: usize,
    patches: usize,
    read: bool,
}
fn available() -> Value {
    json!({"supported":true,"available":true,"reasonCode":null})
}
fn envelope(data: Value) -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":data})
}
fn context() -> Value {
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1","context":{"instanceBinding":format!("slrc_{}","a".repeat(64)),"workspaceBinding":format!("slrc_{}","b".repeat(64)),"actorBinding":format!("slrc_{}","c".repeat(64)),"clientBinding":format!("slrc_{}","d".repeat(64))}})
}
fn discovery(denied: bool) -> Value {
    json!({"metadataRevision":"metadata","modelEpoch":"epoch","supportedJourneys":["overview","queue"],"mutationSemantics":"legacy_serialized_current_model","limits":{"requestBytes":65536,"responseBytes":262144,"errorBytes":8192,"depth":16,"totalValues":8192,"propertyNameBytes":128,"publicStringBytes":4096,"idBytes":128,"summaryBytes":512,"displayNameBytes":256,"descriptionBytes":1024,"pageRows":100,"contextBytes":4096},"capabilities":[{"id":"queue_plan_execute","availability":available(),"requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:lifecycle:write"],"confirmationPolicy":"required","bindingRequirements":["projection_revision"]},{"id":"read_overview","availability":available(),"requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]},{"id":"read_queue","availability":available(),"requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]},{"id":"queue_acknowledge","availability":if denied{json!({"supported":true,"available":false,"reasonCode":"permission_denied"})}else{available()},"requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:config:write"],"confirmationPolicy":"none","bindingRequirements":["projection_revision"]}]})
}
fn row(read: bool) -> Value {
    json!({"rowId":"action-demo:manual:29","serviceId":"demo","kind":"blocked_start","severity":"warning","status":if read{"acknowledged"}else{"open"},"createdAt":"2026-12-26T00:00:00.000Z","summary":"Owned failure","planId":"source-plan"})
}
fn queue(read: bool, revision: &str) -> Value {
    json!({"snapshotId":"snapshot","sourceRevision":revision,"expiresAt":"2099-01-01T00:00:00.000Z","nextCursor":null,"truncated":false,"rows":[row(read)]})
}
fn run(mode: Mode, test: impl FnOnce(&Client), expected: usize) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let client = Client::new(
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
            assert!(
                headers
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case("x-service-lasso-admin-token: fixture"))
            );
            let first = headers[0].split_whitespace().collect::<Vec<_>>();
            let method = first[0];
            let path = first[1];
            let mut s = observed.lock().unwrap();
            let mut status = 200;
            let data = match (method, path) {
                ("GET", "/api/operator/v2/reconciliation-context") => {
                    let mut c = context();
                    if matches!(mode, Mode::ActorDrift) && s.reads >= 3 {
                        c["context"]["actorBinding"] = json!(format!("slrc_{}", "f".repeat(64)));
                    }
                    c
                }
                ("GET", "/api/operator/v2/discovery?metadata=cas&mutations=cas&plans=queue") => {
                    envelope(discovery(false))
                }
                ("GET", p) if p.starts_with("/api/operator/v2/queue?") => {
                    assert!(
                        p == "/api/operator/v2/queue?status=all&limit=25&serviceId=demo"
                            || p == "/api/operator/v2/queue?cursor=next&status=all&limit=25&serviceId=demo"
                    );
                    s.reads += 1;
                    if matches!(mode, Mode::ReadbackFailure) && s.patches > 0 {
                        status = 503;
                    }
                    let page = queue(
                        s.read,
                        if s.patches > 0 || matches!(mode, Mode::RevisionDrift) && s.reads >= 4 {
                            "revision2"
                        } else {
                            "revision1"
                        },
                    );
                    envelope(page)
                }
                ("POST", "/api/operator/v2/queue/action-demo:manual:29/preview") => {
                    let length = headers
                        .iter()
                        .find_map(|h| {
                            h.to_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|v| v.parse::<usize>().unwrap())
                        })
                        .unwrap();
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    assert_eq!(
                        serde_json::from_slice::<Value>(&body).unwrap(),
                        json!({"expectedRevision":"revision1"})
                    );
                    envelope(
                        json!({"planId":"queue-plan-fixture","serviceId":if matches!(mode,Mode::Mismatch){"other"}else{"demo"},"actionId":"queue_plan_execute","definitionRevision":"definition","expectedRevision":"revision1","generation":"generation","modelEpoch":"epoch","targets":["demo"],"effects":[if matches!(mode,Mode::EffectMismatch){"check_update"}else{"start_runtime"},"acknowledge_queue"],"availability":available(),"confirmation":{"required":true,"id":"confirmation","phraseKey":if matches!(mode,Mode::PriorPhrase){"confirm queue-plan aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}else{"confirm queue-plan-execute aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"expiresAt":if matches!(mode,Mode::ExpiredPreview){"2020-01-01T00:00:00.000Z"}else{"2099-01-01T00:00:00.000Z"}},"expiresAt":if matches!(mode,Mode::ExpiredPreview){"2020-01-01T00:00:00.000Z"}else{"2099-01-01T00:00:00.000Z"}}),
                    )
                }
                ("POST", "/api/operator/v2/services/demo/execute") => {
                    s.patches += 1;
                    let length = headers
                        .iter()
                        .find_map(|h| {
                            h.to_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|v| v.parse::<usize>().unwrap())
                        })
                        .unwrap();
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    let body: Value = serde_json::from_slice(&body).unwrap();
                    assert_eq!(body.as_object().unwrap().len(), 5);
                    assert_eq!(body["planId"], "queue-plan-fixture");
                    assert_eq!(body["expectedRevision"], "revision1");
                    assert_eq!(body["confirmationId"], "confirmation");
                    assert_eq!(
                        body["confirmationResponse"],
                        "confirm queue-plan-execute aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    );
                    let key = body["idempotencyKey"].as_str().unwrap();
                    assert_eq!(key.len(), 32);
                    assert!(key.bytes().all(|b| b.is_ascii_hexdigit()));
                    s.read = true;
                    if matches!(mode, Mode::DispatchFailure) {
                        status = 503;
                    }
                    let mut operation = operation();
                    if matches!(mode, Mode::SubmissionMismatch) {
                        operation["actionId"] = json!("service_start");
                    }
                    envelope(json!({"kind":"accepted","operation":operation}))
                }
                ("GET", "/api/operator/v2/operations/queue-operation-fixture") => {
                    envelope(json!({"operation":operation()}))
                }
                ("GET", "/api/operator/v2/services/demo") => {
                    if matches!(mode, Mode::ReadbackFailure) {
                        status = 503;
                    }
                    envelope(
                        json!({"summary":{"serviceId":"demo","displayName":"Demo","description":"Owned fixture","definitionRevision":"definition","generation":"generation","modelEpoch":"epoch","installed":"yes","configured":"yes","running":"yes","healthStatus":"unknown","updateStatus":"not_checked","inboxUnread":null,"queuePending":null,"capabilityIds":[]},"provider":{"role":"service","availability":available()},"dependencies":[],"endpoints":[],"variableMetadata":[],"setupMetadata":[],"actionMetadata":[]}),
                    )
                }
                ("POST", "/api/operator/v2/queue/action-demo:manual:29/acknowledge") => {
                    s.patches += 1;
                    let length = headers
                        .iter()
                        .find_map(|h| {
                            h.to_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|v| v.parse::<usize>().unwrap())
                        })
                        .unwrap();
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    assert_eq!(
                        serde_json::from_slice::<Value>(&body).unwrap(),
                        json!({"expectedRevision":"revision1"})
                    );
                    if matches!(mode, Mode::DispatchFailure) {
                        status = 503;
                    }
                    s.read = true;
                    envelope(
                        json!({"rowId":if matches!(mode,Mode::Mismatch){"wrong"}else{"action-demo:manual:29"},"sourceRevision":"revision2","status":"acknowledged"}),
                    )
                }
                _ => panic!("unexpected {method} {path}"),
            };
            let body = data.to_string();
            write!(
                socket,
                "HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    test(&client);
    stop.store(true, Ordering::SeqCst);
    worker.join().unwrap();
    assert_eq!(state.lock().unwrap().patches, expected);
}

fn operation() -> Value {
    json!({"operationId":"queue-operation-fixture","actionId":"queue_plan_execute","serviceId":"demo","targets":["demo"],"status":"succeeded","phase":"completed","outcome":"succeeded","correlationId":"correlation","createdAt":"2026-12-26T00:00:00.000Z","updatedAt":"2026-12-26T00:00:00.000Z","expiresAt":"2099-01-01T00:00:00.000Z","cancellationSupported":false})
}
fn choice(c: &Client) -> lasso_core::forms::QueuePlanChoice {
    c.queue(Some("demo"), QueueFilter::All)
        .unwrap()
        .select_plan("action-demo:manual:29")
        .unwrap()
}
#[test]
fn guarded_queue_plan_executes_once_and_independently_checks_both_postconditions() {
    run(
        Mode::Good,
        |c| {
            let p = c.queue_plan_preview(choice(c)).unwrap();
            let r = c
                .queue_plan_execute(
                    p,
                    "confirm queue-plan-execute aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                )
                .unwrap();
            assert_eq!(r.readback(), QueueReadback::Verified);
            assert_eq!(r.runtime_verified(), Some(true));
            let fresh = c.queue_plan_operation(&r).unwrap();
            assert_eq!(fresh.operation_id(), r.operation_id());
            assert_eq!(fresh.status(), "succeeded");
        },
        1,
    );
}
#[test]
fn queue_plan_drift_and_malformed_preview_cannot_dispatch() {
    for mode in [
        Mode::RevisionDrift,
        Mode::ActorDrift,
        Mode::Mismatch,
        Mode::WrongPhrase,
        Mode::EffectMismatch,
        Mode::ExpiredPreview,
        Mode::PriorPhrase,
    ] {
        run(
            mode,
            |c| {
                let p = c.queue_plan_preview(choice(c));
                if matches!(
                    mode,
                    Mode::ActorDrift
                        | Mode::Mismatch
                        | Mode::EffectMismatch
                        | Mode::ExpiredPreview
                        | Mode::PriorPhrase
                ) {
                    assert!(p.is_err());
                } else {
                    assert!(
                        c.queue_plan_execute(
                            p.unwrap(),
                            if matches!(mode, Mode::WrongPhrase) {
                                "wrong"
                            } else {
                                "confirm queue-plan-execute aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                            }
                        )
                        .is_err()
                    );
                }
            },
            0,
        );
    }
}
#[test]
fn lost_queue_submission_stays_uncertain() {
    run(
        Mode::DispatchFailure,
        |c| {
            let p = c.queue_plan_preview(choice(c)).unwrap();
            assert!(matches!(
                c.queue_plan_execute(
                    p,
                    "confirm queue-plan-execute aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                ),
                Err(LifecycleError::Uncertain)
            ));
        },
        1,
    );
}
#[test]
fn accepted_queue_operation_survives_unavailable_postconditions() {
    run(
        Mode::ReadbackFailure,
        |c| {
            let p = c.queue_plan_preview(choice(c)).unwrap();
            let r = c
                .queue_plan_execute(
                    p,
                    "confirm queue-plan-execute aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                )
                .unwrap();
            assert_eq!(r.status(), "succeeded");
            assert_eq!(r.readback(), QueueReadback::Unavailable);
            assert_eq!(r.runtime_verified(), None);
        },
        1,
    );
}

#[test]
fn mismatched_accepted_operation_cannot_donate_custody() {
    run(
        Mode::SubmissionMismatch,
        |c| {
            let p = c.queue_plan_preview(choice(c)).unwrap();
            assert!(matches!(
                c.queue_plan_execute(
                    p,
                    "confirm queue-plan-execute aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                ),
                Err(LifecycleError::Uncertain)
            ));
        },
        1,
    );
}
