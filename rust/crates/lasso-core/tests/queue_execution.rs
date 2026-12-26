use lasso_core::{
    Client, LifecycleError,
    forms::{QueueChange, QueueFilter, QueueReadback},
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
    Denied,
    Truncated,
    Expired,
    PageDrift,
    RepeatedCursor,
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
    json!({"metadataRevision":"metadata","modelEpoch":"epoch","supportedJourneys":["overview","queue"],"mutationSemantics":"legacy_serialized_current_model","limits":{"requestBytes":65536,"responseBytes":262144,"errorBytes":8192,"depth":16,"totalValues":8192,"propertyNameBytes":128,"publicStringBytes":4096,"idBytes":128,"summaryBytes":512,"displayNameBytes":256,"descriptionBytes":1024,"pageRows":100,"contextBytes":4096},"capabilities":[{"id":"read_overview","availability":available(),"requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]},{"id":"read_queue","availability":available(),"requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]},{"id":"queue_acknowledge","availability":if denied{json!({"supported":true,"available":false,"reasonCode":"permission_denied"})}else{available()},"requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:config:write"],"confirmationPolicy":"none","bindingRequirements":["projection_revision"]}]})
}
fn row(read: bool) -> Value {
    json!({"rowId":"action-demo:manual:29","serviceId":"demo","kind":"manual","severity":"warning","status":if read{"acknowledged"}else{"open"},"createdAt":"2026-12-26T00:00:00.000Z","summary":"Owned failure","planId":null})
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
                    if matches!(mode, Mode::ActorDrift) && s.reads >= 2 {
                        c["context"]["actorBinding"] = json!(format!("slrc_{}", "f".repeat(64)));
                    }
                    c
                }
                ("GET", "/api/operator/v2/discovery?metadata=cas&mutations=cas&plans=queue") => {
                    envelope(discovery(matches!(mode, Mode::Denied)))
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
                    let mut page = queue(
                        s.read,
                        if s.patches > 0 || matches!(mode, Mode::RevisionDrift) && s.reads >= 3 {
                            "revision2"
                        } else {
                            "revision1"
                        },
                    );
                    if matches!(mode, Mode::Truncated) {
                        page["truncated"] = json!(true);
                    }
                    if matches!(mode, Mode::Expired) {
                        page["expiresAt"] = json!("2020-01-01T00:00:00.000Z");
                    }
                    if matches!(mode, Mode::PageDrift | Mode::RepeatedCursor) {
                        page["nextCursor"] = json!("next");
                        if s.reads > 1 {
                            page["rows"][0]["rowId"] = json!("second");
                            if matches!(mode, Mode::PageDrift) {
                                page["snapshotId"] = json!("different");
                            }
                        }
                    }
                    envelope(page)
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

fn plan(c: &Client) -> lasso_core::forms::QueueReview {
    let source = c.queue(Some("demo"), QueueFilter::All).unwrap();
    c.queue_preview(
        source
            .select("action-demo:manual:29", QueueChange::Acknowledge)
            .unwrap(),
    )
    .unwrap()
}
#[test]
fn source_bound_acknowledgement_verifies_fresh_projection() {
    run(
        Mode::Good,
        |c| {
            let r = c.queue_execute(plan(c)).unwrap();
            assert_eq!(r.status(), "acknowledged");
            assert_eq!(r.readback(), QueueReadback::Verified);
        },
        1,
    );
}
#[test]
fn revision_actor_and_permission_changes_cannot_dispatch() {
    for mode in [Mode::RevisionDrift, Mode::ActorDrift, Mode::Denied] {
        run(
            mode,
            |c| {
                let source = c.queue(Some("demo"), QueueFilter::All).unwrap();
                if matches!(mode, Mode::Denied) {
                    assert!(
                        source
                            .select("action-demo:manual:29", QueueChange::Acknowledge)
                            .is_err()
                    );
                    return;
                }
                let p = c.queue_preview(
                    source
                        .select("action-demo:manual:29", QueueChange::Acknowledge)
                        .unwrap(),
                );
                if matches!(mode, Mode::ActorDrift) {
                    assert!(p.is_err());
                } else {
                    assert!(matches!(
                        c.queue_execute(p.unwrap()),
                        Err(LifecycleError::Stale)
                    ));
                }
            },
            0,
        );
    }
}
#[test]
fn failed_or_mismatched_dispatch_is_uncertain() {
    for mode in [Mode::DispatchFailure, Mode::Mismatch] {
        run(
            mode,
            |c| {
                assert!(matches!(
                    c.queue_execute(plan(c)),
                    Err(LifecycleError::Uncertain)
                ));
            },
            1,
        );
    }
}
#[test]
fn known_acceptance_survives_unavailable_readback() {
    run(
        Mode::ReadbackFailure,
        |c| {
            let r = c.queue_execute(plan(c)).unwrap();
            assert_eq!(r.status(), "acknowledged");
            assert_eq!(r.readback(), QueueReadback::Unavailable);
        },
        1,
    );
}

#[test]
fn incomplete_expired_or_inconsistent_paging_never_becomes_snapshot() {
    for mode in [
        Mode::Truncated,
        Mode::Expired,
        Mode::PageDrift,
        Mode::RepeatedCursor,
    ] {
        run(
            mode,
            |c| assert!(c.queue(Some("demo"), QueueFilter::All).is_err()),
            0,
        );
    }
}
