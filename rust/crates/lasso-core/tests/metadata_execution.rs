use lasso_core::{Client, LifecycleError, forms::MetaReadback};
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
    GenerationDrift,
    Mismatch,
    DispatchFailure,
    ReadbackFailure,
    Denied,
}
#[derive(Default)]
struct State {
    reads: usize,
    details: usize,
    patches: usize,
    favorite: bool,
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
    json!({"metadataRevision":"metadata","modelEpoch":"epoch","supportedJourneys":["overview","graph"],"mutationSemantics":"legacy_serialized_current_model","limits":{"requestBytes":65536,"responseBytes":262144,"errorBytes":8192,"depth":16,"totalValues":8192,"propertyNameBytes":128,"publicStringBytes":4096,"idBytes":128,"summaryBytes":512,"displayNameBytes":256,"descriptionBytes":1024,"pageRows":100,"contextBytes":4096},"capabilities":[{"id":"read_overview","availability":available(),"requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]},{"id":"service_meta_patch","availability":if denied{json!({"supported":true,"available":false,"reasonCode":"permission_denied"})}else{available()},"requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:config:write"],"confirmationPolicy":"none","bindingRequirements":["metadata_revision"]}]})
}
fn detail(generation: &str) -> Value {
    json!({"summary":{"serviceId":"demo","displayName":"Demo","description":"Owned fixture","definitionRevision":"definition","generation":generation,"modelEpoch":"epoch","installed":"yes","configured":"yes","running":"no","healthStatus":"unknown","updateStatus":"not_checked","inboxUnread":null,"queuePending":null,"capabilityIds":[]},"provider":{"role":"service","availability":available()},"dependencies":[],"endpoints":[],"variableMetadata":[],"setupMetadata":[],"actionMetadata":[]})
}
fn meta(favorite: bool, revision: &str) -> Value {
    json!({"serviceId":"demo","sourceRevision":revision,"favorite":favorite,"position":null,"availability":available()})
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
                ("GET", "/api/operator/v2/reconciliation-context") => context(),
                ("GET", "/api/operator/v2/discovery?metadata=cas&mutations=cas&plans=queue") => {
                    envelope(discovery(matches!(mode, Mode::Denied)))
                }
                ("GET", "/api/operator/v2/services/demo") => {
                    s.details += 1;
                    envelope(detail(
                        if s.patches > 0 || matches!(mode, Mode::GenerationDrift) && s.details >= 3
                        {
                            "generation2"
                        } else {
                            "generation1"
                        },
                    ))
                }
                ("GET", "/api/operator/v2/services/demo/meta") => {
                    s.reads += 1;
                    if matches!(mode, Mode::ReadbackFailure) && s.patches > 0 {
                        status = 503;
                    }
                    envelope(meta(
                        s.favorite,
                        if s.patches > 0 || matches!(mode, Mode::RevisionDrift) && s.reads >= 3 {
                            "revision2"
                        } else {
                            "revision1"
                        },
                    ))
                }
                ("PATCH", "/api/operator/v2/services/demo/meta") => {
                    s.patches += 1;
                    let length = headers
                        .iter()
                        .find_map(|h| {
                            h.to_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|v| v.parse::<usize>().unwrap())
                        })
                        .unwrap();
                    assert!(length <= 65536);
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    assert_eq!(
                        serde_json::from_slice::<Value>(&body).unwrap(),
                        json!({"expectedRevision":"revision1","favorite":true})
                    );
                    if matches!(mode, Mode::DispatchFailure) {
                        status = 503;
                    }
                    s.favorite = !matches!(mode, Mode::Mismatch);
                    envelope(meta(s.favorite, "revision2"))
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
#[test]
fn metadata_consumes_source_bound_edit_and_verifies_projection_after_generation_change() {
    run(
        Mode::Good,
        |c| {
            let source = c.service_meta("demo").unwrap();
            let plan = c
                .meta_preview(source.edit(Some(true), None).unwrap())
                .unwrap();
            let receipt = c.meta_execute(plan).unwrap();
            assert_eq!(receipt.metadata().favorite(), Some(true));
            assert_eq!(receipt.readback(), MetaReadback::Verified);
        },
        1,
    )
}
#[test]
fn metadata_revision_generation_and_discovery_denials_never_patch() {
    for mode in [Mode::RevisionDrift, Mode::GenerationDrift, Mode::Denied] {
        run(
            mode,
            |c| {
                let source = c.service_meta("demo").unwrap();
                let plan = c.meta_preview(source.edit(Some(true), None).unwrap());
                if matches!(mode, Mode::Denied) {
                    assert!(matches!(plan, Err(LifecycleError::Denied(_))))
                } else {
                    assert!(matches!(
                        c.meta_execute(plan.unwrap()),
                        Err(LifecycleError::Stale)
                    ));
                }
            },
            0,
        )
    }
}
#[test]
fn metadata_dispatch_or_mismatched_response_remains_uncertain() {
    for mode in [Mode::Mismatch, Mode::DispatchFailure] {
        run(
            mode,
            |c| {
                let source = c.service_meta("demo").unwrap();
                let plan = c
                    .meta_preview(source.edit(Some(true), None).unwrap())
                    .unwrap();
                assert!(matches!(
                    c.meta_execute(plan),
                    Err(LifecycleError::Uncertain)
                ));
            },
            1,
        )
    }
}
#[test]
fn metadata_known_response_survives_unavailable_postcondition_source() {
    run(
        Mode::ReadbackFailure,
        |c| {
            let source = c.service_meta("demo").unwrap();
            let plan = c
                .meta_preview(source.edit(Some(true), None).unwrap())
                .unwrap();
            let receipt = c.meta_execute(plan).unwrap();
            assert_eq!(receipt.metadata().favorite(), Some(true));
            assert_eq!(receipt.readback(), MetaReadback::Unavailable);
        },
        1,
    )
}
