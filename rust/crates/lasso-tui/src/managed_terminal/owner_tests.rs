use super::*;
use crate::terminal_fixtures::*;
use std::{sync::mpsc, time::Instant};
fn until(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !ready() {
        assert!(Instant::now() < deadline, "owned terminal deadline");
        thread::sleep(Duration::from_millis(2));
    }
}
#[test]
fn private_output_stays_owned_and_retirement_clears_before_confirmed_join() {
    serve(
        vec![
            get(),
            open(attach()),
            page(0, output(0, b"PRIVATE OWNED CELLS")),
            close(),
        ],
        |client| {
            let mut owner = Owner::spawn(client.terminal_session("demo").unwrap(), 17).unwrap();
            until(|| {
                let mut found = false;
                owner.visit(80, 24, |_, _, c| found |= c.text.contains('P'));
                found
            });
            let snapshot = owner.snapshot();
            assert_eq!(snapshot.epoch, 17);
            assert!(snapshot.version > 0);
            assert!(snapshot.phase == Phase::ReadOnly);
            owner.retire();
            let mut cells = 0;
            owner.visit(80, 24, |_, _, _| cells += 1);
            assert_eq!(cells, 0);
            assert!(owner.join());
            assert_eq!(owner.snapshot().cleanup, Some(TerminalCleanup::Confirmed));
            assert!(client.terminal_session("demo").is_ok());
        },
    );
}
#[test]
fn retirement_cancels_real_delayed_metadata_and_joins_without_waiting_for_reply() {
    let (entered, waiting) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    serve(
        vec![delayed(get(), move || {
            entered.send(()).unwrap();
            gate.recv().unwrap();
        })],
        |client| {
            let mut owner = Owner::spawn(client.terminal_session("demo").unwrap(), 18).unwrap();
            waiting.recv_timeout(Duration::from_secs(2)).unwrap();
            let start = Instant::now();
            assert!(owner.join());
            assert!(start.elapsed() < Duration::from_secs(1));
            assert!(owner.snapshot().phase == Phase::Detached);
            release.send(()).unwrap();
        },
    );
}
#[test]
fn retirement_during_delayed_output_never_recreates_cells_or_actor_authority() {
    let (entered, waiting) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    serve(
        vec![
            get(),
            open(attach()),
            delayed(page(0, output(0, b"LATE PRIVATE FRAME")), move || {
                entered.send(()).unwrap();
                gate.recv().unwrap();
            }),
            close(),
        ],
        |client| {
            let mut owner = Owner::spawn(client.terminal_session("demo").unwrap(), 19).unwrap();
            waiting.recv_timeout(Duration::from_secs(2)).unwrap();
            owner.retire();
            release.send(()).unwrap();
            assert!(owner.join());
            let mut cells = 0;
            owner.visit(80, 24, |_, _, _| cells += 1);
            assert_eq!(cells, 0);
            assert_eq!(owner.snapshot().cleanup, Some(TerminalCleanup::Confirmed));
            assert!(client.terminal_session("demo").is_ok());
        },
    );
}
#[test]
fn disable_during_inflight_enable_prevents_stale_control_publication() {
    use serde_json::json;
    let expires = time(40);
    let preview = json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","actionId":"terminal_input_enable","planId":format!("terminal-plan-{}",key(1,32)),"effects":["enable_terminal_input"],"expiresAt":expires,"confirmation":{"required":true,"id":format!("terminal-confirm-{}",key(2,32)),"phraseKey":"ENABLE TERMINAL INPUT 0123456789abcdef","expiresAt":expires}});
    let enabled = json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","controllerToken":key(9,32),"readOnly":false,"expiresAt":time(200)});
    let body = json!({"planId":format!("terminal-plan-{}",key(1,32)),"confirmationId":format!("terminal-confirm-{}",key(2,32)),"confirmationResponse":"ENABLE TERMINAL INPUT 0123456789abcdef"});
    let (entered, waiting) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    let (disabled, ack) = mpsc::sync_channel(1);
    serve(
        vec![
            get(),
            open(attach()),
            input_preview(preview),
            delayed(control("input/enable", body, false, enabled), move || {
                entered.send(()).unwrap();
                gate.recv().unwrap();
            }),
            delayed(
                control(
                    "input/disable",
                    json!({}),
                    false,
                    json!({"serviceId":"demo","readOnly":true}),
                ),
                move || {
                    disabled.send(()).unwrap();
                },
            ),
            close(),
        ],
        |client| {
            let mut owner = Owner::spawn(client.terminal_session("demo").unwrap(), 20).unwrap();
            until(|| owner.snapshot().phase == Phase::ReadOnly);
            assert!(owner.command(Action::Preview));
            until(|| owner.snapshot().phase == Phase::Preview);
            assert!(owner.command(Action::Enable));
            waiting.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(owner.command(Action::Disable));
            assert!(owner.snapshot().phase == Phase::ReadOnly);
            release.send(()).unwrap();
            ack.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(!owner.input(&Event::Paste("MUST NOT SEND".into())));
            assert!(owner.join());
            assert_eq!(owner.snapshot().cleanup, Some(TerminalCleanup::Confirmed));
        },
    );
}
#[test]
fn cleanup_without_remote_ack_is_bounded_and_does_not_retain_private_cells() {
    serve(
        vec![
            get(),
            open(attach()),
            delayed(close(), || thread::sleep(Duration::from_secs(3))),
        ],
        |client| {
            let mut owner = Owner::spawn(client.terminal_session("demo").unwrap(), 21).unwrap();
            until(|| owner.snapshot().phase == Phase::ReadOnly);
            let start = Instant::now();
            assert!(owner.join());
            assert!(start.elapsed() < Duration::from_secs(4));
            assert_eq!(owner.snapshot().cleanup, None);
            assert_eq!(
                owner.snapshot().error,
                Some(TerminalError::Core(lasso_core::Error::Timeout))
            );
            let mut cells = 0;
            owner.visit(80, 24, |_, _, _| cells += 1);
            assert_eq!(cells, 0);
        },
    );
}
#[test]
fn bound_pending_checks_context_before_and_after_attach() {
    use super::super::pending::Pending;
    use serde_json::json;
    for after_attach in [false, true] {
        let mut changed = context();
        changed["context"]["workspaceBinding"] = json!(format!("slrc_{}", "f".repeat(64)));
        let mut steps = admitted();
        if after_attach {
            steps.extend([
                raw_get("/reconciliation-context", context()),
                get(),
                open(attach()),
                raw_get("/reconciliation-context", changed),
                close(),
            ]);
        } else {
            steps.push(raw_get("/reconciliation-context", changed));
        }
        serve(steps, |client| {
            let binding = client.connect().unwrap();
            let pending = Pending::new("demo", 30);
            assert!(pending.start(client, &binding));
            until(|| pending.snapshot().phase == Phase::Failed);
            assert_eq!(pending.snapshot().error, Some(TerminalError::Stale));
            assert_eq!(pending.snapshot().attached, after_attach);
            assert_eq!(
                pending.snapshot().cleanup,
                after_attach.then_some(TerminalCleanup::Confirmed)
            );
            let mut cells = 0;
            pending.visit(80, 24, |_, _, _| cells += 1);
            assert_eq!(cells, 0);
            pending.close();
            assert!(!pending.start(client, &binding));
        });
    }
}
#[test]
fn pending_retirement_before_start_never_opens_a_terminal() {
    use super::super::pending::Pending;
    serve(admitted(), |client| {
        let binding = client.connect().unwrap();
        let pending = Pending::new("demo", 31);
        let stale = pending.clone();
        pending.retire();
        assert!(!stale.start(client, &binding));
        assert!(pending.snapshot().phase == Phase::Detached);
        assert!(!stale.command(Action::Preview));
        pending.close();
    });
}
#[test]
fn pending_context_is_locally_cancellable_before_metadata() {
    use super::super::pending::Pending;
    let (entered, waiting) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    let mut steps = admitted();
    steps.push(delayed(
        raw_get("/reconciliation-context", context()),
        move || {
            entered.send(()).unwrap();
            gate.recv().unwrap();
        },
    ));
    serve(steps, |client| {
        let binding = client.connect().unwrap();
        let pending = Pending::new("demo", 32);
        assert!(pending.start(client, &binding));
        waiting.recv_timeout(Duration::from_secs(2)).unwrap();
        let start = Instant::now();
        pending.retire();
        pending.close();
        assert!(start.elapsed() < Duration::from_secs(1));
        release.send(()).unwrap();
    });
}
#[test]
fn pending_shares_only_private_owner_and_cannot_restart_after_close() {
    use super::super::pending::Pending;
    let mut steps = admitted();
    steps.extend([
        raw_get("/reconciliation-context", context()),
        get(),
        open(attach()),
        raw_get("/reconciliation-context", context()),
        page(0, output(0, b"PRIVATE BOUND CELLS")),
        close(),
    ]);
    serve(steps, |client| {
        let binding = client.connect().unwrap();
        let pending = Pending::new("demo", 33);
        let stale = pending.clone();
        assert_eq!(pending.service(), "demo");
        assert_eq!(pending.epoch(), 33);
        assert!(pending.start(client, &binding));
        until(|| {
            let mut found = false;
            pending.visit(80, 24, |_, _, c| found |= c.text.contains('P'));
            found
        });
        assert_eq!(pending.close().cleanup, Some(TerminalCleanup::Confirmed));
        assert!(!stale.start(client, &binding));
        assert!(!stale.input(&Event::Paste("MUST NOT SEND".into())));
        assert_eq!(stale.close().cleanup, Some(TerminalCleanup::Confirmed));
    });
}
#[test]
fn unrelated_output_cannot_complete_preview_and_cancel_waits_for_disable_ack() {
    use serde_json::json;
    let expires = time(40);
    let preview = json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","actionId":"terminal_input_enable","planId":format!("terminal-plan-{}",key(1,32)),"effects":["enable_terminal_input"],"expiresAt":expires,"confirmation":{"required":true,"id":format!("terminal-confirm-{}",key(2,32)),"phraseKey":"ENABLE TERMINAL INPUT 0123456789abcdef","expiresAt":expires}});
    let (read_seen, read_wait) = mpsc::sync_channel(1);
    let (read_release, read_gate) = mpsc::sync_channel(1);
    let (preview_seen, preview_wait) = mpsc::sync_channel(1);
    let (preview_release, preview_gate) = mpsc::sync_channel(1);
    let (disable_seen, disable_wait) = mpsc::sync_channel(1);
    let (disable_release, disable_gate) = mpsc::sync_channel(1);
    serve(
        vec![
            get(),
            open(attach()),
            delayed(
                page(0, output(0, b"PRIVATE INTERVENING OUTPUT")),
                move || {
                    read_seen.send(()).unwrap();
                    read_gate.recv().unwrap();
                },
            ),
            delayed(input_preview(preview.clone()), move || {
                preview_seen.send(()).unwrap();
                preview_gate.recv().unwrap();
            }),
            delayed(
                control(
                    "input/disable",
                    json!({}),
                    false,
                    json!({"serviceId":"demo","readOnly":true}),
                ),
                move || {
                    disable_seen.send(()).unwrap();
                    disable_gate.recv().unwrap();
                },
            ),
            input_preview(preview),
            close(),
        ],
        |client| {
            let mut owner = Owner::spawn(client.terminal_session("demo").unwrap(), 34).unwrap();
            read_wait.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(owner.command(Action::Preview));
            assert_eq!(owner.snapshot().issued, 1);
            assert_eq!(owner.snapshot().completed, 0);
            read_release.send(()).unwrap();
            preview_wait.recv_timeout(Duration::from_secs(2)).unwrap();
            assert_eq!(owner.snapshot().completed, 0);
            assert!(!owner.command(Action::Preview));
            assert!(owner.command(Action::Disable));
            assert_eq!(owner.snapshot().issued, 2);
            preview_release.send(()).unwrap();
            disable_wait.recv_timeout(Duration::from_secs(2)).unwrap();
            assert_eq!(owner.snapshot().completed, 0);
            assert!(!owner.command(Action::Preview));
            assert!(!owner.command(Action::Enable));
            assert!(owner.command(Action::Disable));
            assert_eq!(owner.snapshot().issued, 2);
            disable_release.send(()).unwrap();
            until(|| owner.snapshot().completed == 2);
            assert!(owner.snapshot().phase == Phase::ReadOnly);
            assert!(owner.command(Action::Preview));
            until(|| owner.snapshot().completed == 3);
            assert!(owner.snapshot().phase == Phase::Preview);
            assert!(owner.join());
        },
    );
}

#[test]
fn closed_output_is_erased_if_cleanup_loses_original_attachment_authority() {
    for case in 0..3 {
        let mut final_page = output(0, b"PRIVATE FINAL BEFORE CLEANUP");
        final_page["closed"] = serde_json::json!(true);
        let (entered, waiting) = mpsc::sync_channel(1);
        let (release, gate) = mpsc::sync_channel(1);
        let cleanup = if case == 1 {
            source_replaced(close())
        } else {
            close()
        };
        serve(
            vec![
                get(),
                open(attach()),
                page(0, final_page),
                delayed(cleanup, move || {
                    entered.send(()).unwrap();
                    gate.recv().unwrap();
                }),
            ],
            |client| {
                let mut owner = Owner::spawn(client.terminal_session("demo").unwrap(), 81).unwrap();
                waiting.recv_timeout(Duration::from_secs(2)).unwrap();
                until(|| owner.snapshot().phase == Phase::Closed);
                let mut before = 0;
                owner.visit(80, 24, |_, _, _| before += 1);
                assert!(before > 0);
                if case == 2 {
                    client.retirement().retire();
                }
                release.send(()).unwrap();
                until(|| owner.snapshot().cleanup.is_some() || owner.snapshot().error.is_some());
                let snapshot = owner.snapshot();
                let mut after = 0;
                owner.visit(80, 24, |_, _, _| after += 1);
                if case != 0 {
                    assert!(snapshot.phase == Phase::Failed);
                    assert_eq!(
                        snapshot.error,
                        Some(if case == 1 {
                            TerminalError::Stale
                        } else {
                            TerminalError::Core(lasso_core::Error::Authentication)
                        })
                    );
                    assert_eq!(after, 0);
                    assert!(!owner.command(Action::Preview));
                } else {
                    assert!(snapshot.phase == Phase::Closed);
                    assert_eq!(snapshot.cleanup, Some(TerminalCleanup::Confirmed));
                    assert!(after > 0);
                }
                assert!(owner.join());
            },
        );
    }
}
