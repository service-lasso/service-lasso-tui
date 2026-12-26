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
    for seconds in [-1, 61] {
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
