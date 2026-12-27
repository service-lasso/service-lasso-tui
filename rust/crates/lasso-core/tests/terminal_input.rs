#[allow(dead_code)]
mod terminal_support;
use serde_json::{Value, json};
use terminal_support::*;
fn preview() -> Value {
    let expires = time(40);
    json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","actionId":"terminal_input_enable","planId":format!("terminal-plan-{}",key(1,32)),"effects":["enable_terminal_input"],"expiresAt":expires,"confirmation":{"required":true,"id":format!("terminal-confirm-{}",key(2,32)),"phraseKey":"ENABLE TERMINAL INPUT 0123456789abcdef","expiresAt":expires}})
}
#[test]
fn private_preview_is_bound_and_does_not_enable_input() {
    serve(
        vec![get(), open(attach()), input_preview(preview()), close()],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            viewer.preview_input().unwrap();
            assert_eq!(format!("{viewer:?}"), "[private terminal viewer]");
            viewer.detach().unwrap();
            assert!(viewer.preview_input().is_err());
        },
    );
}
#[test]
fn preview_rejects_binding_challenge_effect_and_deadline_drift() {
    let mut cases = Vec::new();
    for (key, value) in [
        ("serviceId", json!("other")),
        ("sessionId", json!(key(9, 24))),
        ("generation", json!("g2")),
        ("actionId", json!("other")),
        ("planId", json!("terminal-plan-bad")),
        ("effects", json!(["enable_terminal_input", "other"])),
        ("extra", json!("PRIVATE")),
    ] {
        let mut v = preview();
        v[key] = value;
        cases.push(v);
    }
    for (key, value) in [
        ("required", json!(false)),
        ("id", json!("bad")),
        ("phraseKey", json!("ENABLE TERMINAL INPUT 0123456789abcdeF")),
        ("expiresAt", json!(time(39))),
    ] {
        let mut v = preview();
        v["confirmation"][key] = value;
        cases.push(v);
    }
    // These replies precede several HTTP cases. Keep the invalid future
    // deadline beyond their bounded runtime; exact 60/61-second arithmetic
    // is checked independently of HTTP scheduling in wire.rs.
    for seconds in [-1, 3600] {
        let mut v = preview();
        v["expiresAt"] = json!(time(seconds));
        v["confirmation"]["expiresAt"] = v["expiresAt"].clone();
        cases.push(v);
    }
    for v in cases {
        serve(
            vec![get(), open(attach()), input_preview(v), close()],
            |client| {
                let session = client.terminal_session("demo").unwrap();
                let meta = session.metadata().unwrap();
                let mut viewer = session.attach(meta).unwrap();
                assert!(viewer.preview_input().is_err());
                viewer.detach().unwrap();
            },
        );
    }
}
fn enabled() -> Value {
    json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","controllerToken":key(9,32),"readOnly":false,"expiresAt":time(200)})
}
fn enable_body() -> Value {
    json!({"planId":format!("terminal-plan-{}",key(1,32)),"confirmationId":format!("terminal-confirm-{}",key(2,32)),"confirmationResponse":"ENABLE TERMINAL INPUT 0123456789abcdef"})
}
fn disable() -> Step {
    control(
        "input/disable",
        json!({}),
        false,
        json!({"serviceId":"demo","readOnly":true}),
    )
}
#[test]
fn explicit_enable_routes_private_controller_and_disables_locally_first() {
    serve(
        vec![
            get(),
            open(attach()),
            input_preview(preview()),
            control("input/enable", enable_body(), false, enabled()),
            control(
                "input",
                json!({"dataBase64":"cHJpdmF0ZVxu"}),
                true,
                json!({"serviceId":"demo","accepted":true,"byteLength":9}),
            ),
            control(
                "resize",
                json!({"rows":36,"cols":120}),
                true,
                json!({"serviceId":"demo","resized":true,"rows":36,"cols":120}),
            ),
            disable(),
            close(),
        ],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            assert!(!viewer.input_enabled());
            assert!(viewer.enable_input().is_err());
            viewer.preview_input().unwrap();
            assert!(!viewer.input_enabled());
            viewer.enable_input().unwrap();
            assert!(viewer.input_enabled());
            assert!(viewer.enable_input().is_err());
            assert!(viewer.preview_input().is_err());
            assert!(viewer.input(&[]).is_err());
            assert!(viewer.input(&vec![b'x'; 48001]).is_err());
            viewer.input(b"private\\n").unwrap();
            viewer
                .resize(lasso_core::TerminalSize::new(36, 120).unwrap())
                .unwrap();
            assert_eq!(
                viewer.disable_input().unwrap(),
                lasso_core::TerminalCleanup::Confirmed
            );
            assert!(!viewer.input_enabled());
            assert!(viewer.input(b"no").is_err());
            viewer.detach().unwrap();
        },
    );
}
#[test]
fn malformed_enable_consumes_approval_and_cannot_resend() {
    for (key, value) in [
        ("serviceId", json!("other")),
        ("generation", json!("g2")),
        ("sessionId", json!(key(1, 24))),
        ("controllerToken", json!(key(8, 32))),
        ("readOnly", json!(true)),
        // Earlier HTTP cases must not age this negative into the 300s bound.
        ("expiresAt", json!(time(3600))),
        ("extra", json!("PRIVATE")),
    ] {
        let mut bad = enabled();
        bad[key] = value;
        serve(
            vec![
                get(),
                open(attach()),
                input_preview(preview()),
                control("input/enable", enable_body(), false, bad),
                disable(),
                close(),
            ],
            |client| {
                let session = client.terminal_session("demo").unwrap();
                let meta = session.metadata().unwrap();
                let mut viewer = session.attach(meta).unwrap();
                viewer.preview_input().unwrap();
                assert_eq!(
                    viewer.enable_input().unwrap_err(),
                    lasso_core::TerminalError::Uncertain
                );
                assert!(!viewer.input_enabled());
                assert_eq!(
                    viewer.enable_input().unwrap_err(),
                    lasso_core::TerminalError::Confirmation
                );
                viewer.detach().unwrap();
            },
        );
    }
}
#[test]
fn wrong_input_ack_discards_control_without_resending_bytes() {
    serve(
        vec![
            get(),
            open(attach()),
            input_preview(preview()),
            control("input/enable", enable_body(), false, enabled()),
            control(
                "input",
                json!({"dataBase64":"eA=="}),
                true,
                json!({"serviceId":"demo","accepted":true,"byteLength":2}),
            ),
            disable(),
            close(),
        ],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            viewer.preview_input().unwrap();
            viewer.enable_input().unwrap();
            assert_eq!(
                viewer.input(b"x").unwrap_err(),
                lasso_core::TerminalError::Uncertain
            );
            assert!(!viewer.input_enabled());
            assert!(viewer.input(b"x").is_err());
            viewer.detach().unwrap();
        },
    );
}
#[test]
fn actor_retirement_during_input_prevents_cleanup_with_previous_credential() {
    use std::sync::{Arc, Mutex};
    let actor = Arc::new(Mutex::new(None::<lasso_core::SessionRetirement>));
    let pending = actor.clone();
    let input = delayed(
        control(
            "input",
            json!({"dataBase64":"eA=="}),
            true,
            json!({"serviceId":"demo","accepted":true,"byteLength":1}),
        ),
        move || {
            pending.lock().unwrap().as_ref().unwrap().retire();
            std::thread::sleep(std::time::Duration::from_millis(30));
        },
    );
    serve(
        vec![
            get(),
            open(attach()),
            input_preview(preview()),
            control("input/enable", enable_body(), false, enabled()),
            input,
        ],
        |client| {
            *actor.lock().unwrap() = Some(client.retirement());
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            viewer.preview_input().unwrap();
            viewer.enable_input().unwrap();
            assert!(viewer.input(b"x").is_err());
            assert!(!viewer.input_enabled());
            assert_eq!(
                viewer.disable_input().unwrap(),
                lasso_core::TerminalCleanup::LocalOnly
            );
            assert_eq!(
                viewer.detach().unwrap(),
                lasso_core::TerminalCleanup::LocalOnly
            );
        },
    );
}
#[test]
fn attachment_retirement_during_input_allows_only_cleanup_not_resend() {
    use std::sync::{Arc, Mutex};
    let view = Arc::new(Mutex::new(None::<lasso_core::TerminalRetirement>));
    let pending = view.clone();
    let input = delayed(
        control(
            "input",
            json!({"dataBase64":"eA=="}),
            true,
            json!({"serviceId":"demo","accepted":true,"byteLength":1}),
        ),
        move || {
            pending.lock().unwrap().as_ref().unwrap().retire();
            std::thread::sleep(std::time::Duration::from_millis(30));
        },
    );
    serve(
        vec![
            get(),
            open(attach()),
            input_preview(preview()),
            control("input/enable", enable_body(), false, enabled()),
            input,
            disable(),
            close(),
        ],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            *view.lock().unwrap() = Some(session.retirement());
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            viewer.preview_input().unwrap();
            viewer.enable_input().unwrap();
            assert!(viewer.input(b"x").is_err());
            assert!(!viewer.input_enabled());
            assert!(viewer.input(b"x").is_err());
            assert_eq!(
                viewer.detach().unwrap(),
                lasso_core::TerminalCleanup::Confirmed
            );
            assert!(client.terminal_session("demo").is_ok());
        },
    );
}
#[test]
fn maximum_single_input_is_once_and_bad_resize_ack_removes_control() {
    use base64::Engine;
    let raw = vec![b'x'; 48000];
    serve(
        vec![
            get(),
            open(attach()),
            input_preview(preview()),
            control("input/enable", enable_body(), false, enabled()),
            control(
                "input",
                json!({"dataBase64":base64::engine::general_purpose::STANDARD.encode(&raw)}),
                true,
                json!({"serviceId":"demo","accepted":true,"byteLength":48000}),
            ),
            control(
                "resize",
                json!({"rows":24,"cols":80}),
                true,
                json!({"serviceId":"demo","resized":true,"rows":24,"cols":81}),
            ),
            disable(),
            close(),
        ],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            viewer.preview_input().unwrap();
            viewer.enable_input().unwrap();
            viewer.input(&raw).unwrap();
            assert_eq!(
                viewer
                    .resize(lasso_core::TerminalSize::new(24, 80).unwrap())
                    .unwrap_err(),
                lasso_core::TerminalError::Uncertain
            );
            assert!(!viewer.input_enabled());
            assert!(
                viewer
                    .resize(lasso_core::TerminalSize::new(24, 80).unwrap())
                    .is_err()
            );
            viewer.detach().unwrap();
        },
    );
}
#[test]
fn authoritative_authentication_refusal_retires_actor_before_any_cleanup_request() {
    serve(
        vec![
            get(),
            open(attach()),
            input_preview(preview()),
            control("input/enable", enable_body(), false, enabled()),
            authentication_failure(control(
                "input",
                json!({"dataBase64":"eA=="}),
                true,
                json!({}),
            )),
        ],
        |client| {
            let session = client.terminal_session("demo").unwrap();
            let meta = session.metadata().unwrap();
            let mut viewer = session.attach(meta).unwrap();
            viewer.preview_input().unwrap();
            viewer.enable_input().unwrap();
            assert_eq!(
                viewer.input(b"x").unwrap_err(),
                lasso_core::TerminalError::Core(lasso_core::Error::Authentication)
            );
            assert!(!viewer.input_enabled());
            assert!(client.terminal_session("demo").is_err());
            assert_eq!(
                client.services().unwrap_err(),
                lasso_core::Error::Authentication
            );
            assert_eq!(
                viewer.disable_input().unwrap(),
                lasso_core::TerminalCleanup::LocalOnly
            );
            assert_eq!(
                viewer.detach().unwrap(),
                lasso_core::TerminalCleanup::LocalOnly
            );
        },
    );
}
