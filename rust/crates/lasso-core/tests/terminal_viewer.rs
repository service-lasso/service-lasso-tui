#[allow(dead_code)]
mod terminal_support;
use lasso_core::{Client, Error, TerminalCleanup, TerminalError};
use serde_json::json;
use terminal_support::*;

#[test]
fn read_only_viewer_drains_closed_output_and_detaches_once_without_exposing_tokens() {
    let mut first = output(0, b"PRIVATE_FRAME_ONE");
    first["closed"] = json!(true);
    first["latestSequence"] = json!(2);
    let mut last = output(1, b"PRIVATE_FRAME_FINAL");
    last["closed"] = json!(true);
    serve(
        vec![
            get(),
            open(attach()),
            page(0, first),
            page(1, last),
            close(),
        ],
        |client| {
            let owner = client.terminal_session("demo").unwrap();
            let metadata = owner.metadata().unwrap();
            let mut viewer = owner.attach(metadata).unwrap();
            let mut bytes = Vec::new();
            let first = viewer
                .read_output(0, |gap, raw| {
                    assert!(!gap);
                    bytes.extend_from_slice(raw)
                })
                .unwrap();
            assert!(first.closed && first.sequence < first.latest_sequence && viewer.closed());
            let last = viewer
                .read_output(first.sequence, |gap, raw| {
                    assert!(!gap);
                    bytes.extend_from_slice(raw)
                })
                .unwrap();
            assert!(last.closed && last.sequence == last.latest_sequence);
            assert!(
                bytes == b"PRIVATE_FRAME_ONEPRIVATE_FRAME_FINAL",
                "private output mismatch"
            );
            assert_eq!(format!("{viewer:?}"), "[private terminal viewer]");
            assert_eq!(viewer.detach().unwrap(), TerminalCleanup::Confirmed);
            assert_eq!(viewer.detach().unwrap(), TerminalCleanup::Confirmed);
            assert_eq!(
                viewer
                    .read_output(2, |_, _| panic!("retired output exposed"))
                    .unwrap_err(),
                TerminalError::Stale
            );
        },
    );
}
#[test]
fn gap_precedes_admitted_bytes_and_invalid_pages_expose_no_prefix() {
    let mut gap = output(2, b"AFTER_GAP");
    gap["retainedStart"] = json!(3);
    gap["gap"] = json!(true);
    serve(
        vec![get(), open(attach()), page(0, gap), close()],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            let mut events = vec![];
            let result = viewer
                .read_output(0, |gap, bytes| events.push((gap, bytes.to_vec())))
                .unwrap();
            assert!(result.gap && result.sequence == 3);
            assert!(events == [(true, vec![]), (false, b"AFTER_GAP".to_vec())]);
            viewer.detach().unwrap();
        },
    );
    let mut cases = vec![];
    for (key, value) in [
        ("serviceId", json!("other")),
        ("sessionId", json!(key(9, 24))),
        ("generation", json!("g2")),
        ("rows", json!(0)),
        ("retainedStart", json!(0)),
        ("gap", json!(true)),
        ("sequence", json!(2)),
        ("latestSequence", json!(0)),
        ("PRIVATE_FIELD", json!("PRIVATE_FRAME")),
    ] {
        let mut page = output(0, b"PRIVATE_PREFIX");
        page[key] = value;
        cases.push(page);
    }
    let mut bad_second = output(0, b"PRIVATE_PREFIX");
    bad_second["frames"]
        .as_array_mut()
        .unwrap()
        .push(json!({"sequence":3,"dataBase64Parts":["YQ=="]}));
    bad_second["sequence"] = json!(3);
    bad_second["latestSequence"] = json!(3);
    cases.push(bad_second);
    for parts in [
        json!([]),
        json!(["YR=="]),
        json!(["YQ==\n"]),
        json!(["YQ==", "YQ=="]),
        json!(["PRIVATE_FRAME"]),
        json!(null),
    ] {
        let mut page = output(0, b"PRIVATE_PREFIX");
        page["frames"][0]["dataBase64Parts"] = parts;
        cases.push(page);
    }
    let mut positional = output(0, b"PRIVATE_PREFIX");
    positional["frames"] = json!([[1, ["YQ=="]]]);
    cases.push(positional);
    let mut empty = output(0, b"PRIVATE_PREFIX");
    empty["frames"] = json!([]);
    cases.push(empty);
    for body in cases {
        serve(
            vec![get(), open(attach()), page(0, body), close()],
            |client| {
                let session = client.terminal_session("demo").unwrap();
                let meta = session.metadata().unwrap();
                let mut viewer = session.attach(meta).unwrap();
                let mut calls = 0;
                let error = viewer.read_output(0, |_, _| calls += 1).unwrap_err();
                assert_eq!(error, TerminalError::Core(Error::InvalidResponse));
                assert_eq!(calls, 0);
                assert!(!format!("{error:?} {error}").contains("PRIVATE"));
                viewer.detach().unwrap();
            },
        );
    }
}
#[test]
fn metadata_from_another_client_cannot_attach_even_for_identical_endpoint_and_actor() {
    serve_at(vec![get()], |client, origin| {
        let metadata = client.terminal_metadata("demo").unwrap();
        // Even an identical endpoint/credential cannot reconstruct the owner.
        let other = Client::new(origin, "PRIVATE-ACTOR").unwrap();
        assert_eq!(
            other
                .terminal_session("demo")
                .unwrap()
                .attach(metadata)
                .unwrap_err(),
            TerminalError::Stale
        );
    });
}
#[test]
fn private_retirement_allows_only_detach_and_keeps_original_actor_active() {
    serve(vec![get(), open(attach()), close(), get()], |client| {
        let session = client.terminal_session("demo").unwrap();
        let retirement = session.retirement();
        let metadata = session.metadata().unwrap();
        let mut viewer = session.attach(metadata).unwrap();
        retirement.retire();
        assert!(retirement.retired());
        assert_eq!(
            viewer
                .read_output(0, |_, _| panic!("retired bytes"))
                .unwrap_err(),
            TerminalError::Stale
        );
        assert_eq!(viewer.detach().unwrap(), TerminalCleanup::Confirmed);
        assert!(client.terminal_metadata("demo").unwrap().locally_current());
    });
    serve(vec![get(), open(attach())], |client| {
        let session = client.terminal_session("demo").unwrap();
        let metadata = session.metadata().unwrap();
        let mut viewer = session.attach(metadata).unwrap();
        client.retirement().retire();
        assert_eq!(viewer.detach().unwrap(), TerminalCleanup::LocalOnly);
        assert_eq!(viewer.detach().unwrap(), TerminalCleanup::LocalOnly);
    });
}

#[test]
fn attachment_response_limits_refuse_without_exposing_a_viewer_and_drift_is_detached() {
    let mut cases = vec![];
    for (field, value) in [
        ("serviceId", json!("other")),
        ("leaseToken", json!("PRIVATE_LEASE")),
        ("sessionId", json!("PRIVATE_SESSION")),
        ("readOnly", json!(false)),
        ("rows", json!(0)),
        ("expiresAt", json!(time(-1))),
        ("expiresAt", json!(time(3600))),
        ("PRIVATE_FIELD", json!("PRIVATE_LEASE")),
    ] {
        let mut body = attach();
        body[field] = value;
        cases.push(body);
    }
    for body in cases {
        serve(vec![get(), open(body)], |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let error = session.attach(meta).unwrap_err();
            assert_eq!(error, TerminalError::Core(Error::InvalidResponse));
            assert!(!format!("{error:?} {error}").contains("PRIVATE"));
        });
    }
    let mut drift = attach();
    drift["generation"] = json!("g2");
    serve(vec![get(), open(drift), close()], |client| {
        let session = client.terminal_session("demo").unwrap();
        let meta = session.metadata().unwrap();
        assert_eq!(session.attach(meta).unwrap_err(), TerminalError::Stale);
    });
}
#[test]
fn output_byte_and_frame_caps_are_enforced_before_callbacks() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let parts = |bytes: usize| {
        vec![b'x'; bytes]
            .chunks(3072)
            .map(|chunk| STANDARD.encode(chunk))
            .collect::<Vec<_>>()
    };
    let mut boundary = output(0, b"placeholder");
    boundary["frames"][0]["dataBase64Parts"] = json!(parts(65536));
    serve(
        vec![get(), open(attach()), page(0, boundary), close()],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            let mut bytes = 0;
            viewer
                .read_output(0, |gap, data| {
                    assert!(!gap);
                    bytes += data.len()
                })
                .unwrap();
            assert_eq!(bytes, 65536);
            viewer.detach().unwrap();
        },
    );
    let mut bytes = output(0, b"placeholder");
    bytes["frames"][0]["dataBase64Parts"] = json!(parts(65537));
    let mut frames = output(0, b"placeholder");
    frames["frames"] = json!(
        (1..=17)
            .map(|sequence| json!({"sequence":sequence,"dataBase64Parts":["YQ=="]}))
            .collect::<Vec<_>>()
    );
    frames["sequence"] = json!(17);
    frames["latestSequence"] = json!(17);
    let mut bad_second = output(0, b"PRIVATE_PREFIX");
    bad_second["frames"]
        .as_array_mut()
        .unwrap()
        .push(json!({"sequence":2,"dataBase64Parts":["YR=="]}));
    bad_second["sequence"] = json!(2);
    bad_second["latestSequence"] = json!(2);
    for body in [bytes, frames, bad_second] {
        serve(
            vec![get(), open(attach()), page(0, body), close()],
            |client| {
                let session = client.terminal_session("demo").unwrap();
                let meta = session.metadata().unwrap();
                let mut viewer = session.attach(meta).unwrap();
                let mut calls = 0;
                assert_eq!(
                    viewer.read_output(0, |_, _| calls += 1).unwrap_err(),
                    TerminalError::Core(Error::InvalidResponse)
                );
                assert_eq!(calls, 0);
                viewer.detach().unwrap();
            },
        );
    }
}

#[test]
fn attachment_local_retirement_cancels_waiting_metadata_without_retiring_actor() {
    use std::{sync::mpsc, thread, time::Duration};
    let (seen_tx, seen_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    serve(
        vec![
            delayed(get(), move || {
                seen_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            }),
            get(),
        ],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let retirement = session.retirement();
            let worker = thread::spawn(move || session.metadata());
            seen_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            retirement.retire();
            assert_eq!(worker.join().unwrap().unwrap_err(), TerminalError::Stale);
            release_tx.send(()).unwrap();
            assert!(client.terminal_metadata("demo").unwrap().locally_current());
        },
    );
}
#[test]
fn attachment_local_retirement_cancels_waiting_output_before_any_private_callback() {
    use std::{sync::mpsc, thread, time::Duration};
    let (seen_tx, seen_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    serve(
        vec![
            get(),
            open(attach()),
            delayed(page(0, output(0, b"PRIVATE_LATE_FRAME")), move || {
                seen_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            }),
            close(),
        ],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            let retirement = viewer.retirement();
            let worker = thread::spawn(move || {
                let mut calls = 0;
                let result = viewer.read_output(0, |_, _| calls += 1);
                (viewer, result, calls)
            });
            seen_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            retirement.retire();
            let (mut viewer, result, calls) = worker.join().unwrap();
            assert_eq!(result.unwrap_err(), TerminalError::Stale);
            assert_eq!(calls, 0);
            release_tx.send(()).unwrap();
            assert_eq!(viewer.detach().unwrap(), TerminalCleanup::Confirmed);
        },
    );
}

#[test]
fn unavailable_metadata_preserves_admitted_reason_without_attempting_attachment() {
    for (supported, reason) in [
        (true, "permission_denied"),
        (true, "source_unavailable"),
        (false, "unsupported_capability"),
    ] {
        let mut step = get();
        step.data["availability"] =
            json!({"supported":supported,"available":false,"reasonCode":reason});
        step.data["inputAllowed"] = json!(false);
        serve(vec![step], |client| {
            let session = client.terminal_session("demo").unwrap();
            let metadata = session.metadata().unwrap();
            assert!(
                matches!(session.attach(metadata),Err(TerminalError::Denied(code)) if code==reason)
            );
        });
    }
}
