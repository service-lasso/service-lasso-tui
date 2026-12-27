#[allow(dead_code)]
mod common;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use lasso_core::{AuthMode, Client, Error, TerminalError, TerminalSize};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::mpsc,
    thread,
};

fn metadata() -> Value {
    json!({"serviceId":"demo","sessionId":URL_SAFE_NO_PAD.encode([7;24]),"generation":"g1",
        "availability":{"supported":true,"available":true,"reasonCode":null},
        "rows":24,"cols":80,"sequence":0,"closed":false,"readOnly":true,"inputAllowed":true})
}
fn envelope(value: Value) -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"r1","generatedAt":"2026-01-01T00:00:00.000Z","data":value})
}
fn read(raw: impl ToString) -> std::result::Result<lasso_core::TerminalMetadata, TerminalError> {
    common::serve(
        vec![("/services/demo/terminal".into(), common::response(200, raw))],
        |client| client.terminal_metadata("demo"),
    )
}
fn private_error(error: TerminalError) {
    use std::error::Error as _;
    assert!(!format!("{error:?} {error}").contains("PRIVATE-SENTINEL"));
    assert!(error.source().is_none());
}
#[test]
fn admitted_metadata_is_read_only_and_tied_to_original_actor_session() {
    common::serve(
        vec![(
            "/services/demo/terminal".into(),
            common::response(200, envelope(metadata())),
        )],
        |client| {
            let value = client.terminal_metadata("demo").unwrap();
            assert_eq!(value.service_id(), "demo");
            assert_eq!(value.generation(), "g1");
            assert!(
                value.session_id().is_some()
                    && value.availability().available
                    && value.input_allowed()
            );
            assert!(!value.closed());
            assert_eq!(value.size(), TerminalSize::new(24, 80).unwrap());
            assert_eq!(value.sequence(), 0);
            assert!(value.locally_current());
            client.retirement().retire();
            assert!(!value.locally_current());
            assert_eq!(format!("{value:?}"), "[managed terminal metadata]");
        },
    );
    let mut value = metadata();
    value["sessionId"] = Value::Null;
    value["closed"] = json!(true);
    value["inputAllowed"] = json!(false);
    value["availability"] =
        json!({"supported":false,"available":false,"reasonCode":"unsupported_capability"});
    let value = read(envelope(value)).unwrap();
    assert!(!value.availability().available && value.closed() && !value.input_allowed());
}
#[test]
fn invalid_metadata_has_no_partial_result_or_private_diagnostic_chain() {
    let mut cases = vec![];
    for (key, value) in [
        ("serviceId", json!("other")),
        ("generation", json!("bad\nPRIVATE-SENTINEL")),
        ("sessionId", json!("PRIVATE-SENTINEL")),
        ("sessionId", Value::Null),
        ("rows", json!(0)),
        ("cols", json!(1001)),
        ("sequence", json!(-1)),
        ("readOnly", json!(false)),
        ("closed", json!(true)),
    ] {
        let mut body = metadata();
        body[key] = value;
        cases.push(envelope(body).to_string());
    }
    for field in [
        "serviceId",
        "sessionId",
        "generation",
        "availability",
        "rows",
        "cols",
        "sequence",
        "closed",
        "readOnly",
        "inputAllowed",
    ] {
        let mut body = metadata();
        body.as_object_mut().unwrap().remove(field);
        cases.push(envelope(body).to_string());
    }
    let mut extra = metadata();
    extra["PRIVATE-SENTINEL"] = json!("PRIVATE-SENTINEL");
    cases.push(envelope(extra).to_string());
    cases.push(envelope(json!(["PRIVATE-SENTINEL"])).to_string());
    let mut unavailable = metadata();
    unavailable["availability"] =
        json!({"supported":true,"available":false,"reasonCode":"dependency_blocked"});
    cases.push(envelope(unavailable).to_string());
    let mut raw = envelope(metadata()).to_string();
    raw = raw.replacen(
        "\"serviceId\":\"demo\"",
        "\"serviceId\":\"demo\",\"serviceId\":\"demo\"",
        1,
    );
    cases.push(raw);
    let mut bad_time = envelope(metadata());
    bad_time["generatedAt"] = json!("PRIVATE-SENTINEL");
    cases.push(bad_time.to_string());
    cases.push(format!("{}{}", envelope(metadata()), " ".repeat(96 * 1024)));
    for raw in cases {
        let error = read(raw).unwrap_err();
        assert_eq!(error, TerminalError::Core(Error::InvalidResponse));
        private_error(error);
    }
}
fn error_body(code: &str, retry: &str) -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"r1","generatedAt":"2026-01-01T00:00:00.000Z","error":{"code":code,"messageKey":format!("operator.error.{code}"),"retryability":retry,"fieldErrors":[]}})
}
#[test]
fn terminal_error_policy_is_closed_and_bounded() {
    for (status, body, expected) in [
        (
            403,
            error_body("permission_denied", "never"),
            TerminalError::Core(Error::PermissionDenied),
        ),
        (
            422,
            error_body("dependency_blocked", "new_preview"),
            TerminalError::Denied("dependency_blocked"),
        ),
        (
            409,
            error_body("binding_stale", "new_preview"),
            TerminalError::Stale,
        ),
        (
            429,
            error_body("limit_exceeded", "read_retry"),
            TerminalError::Denied("limit_exceeded"),
        ),
        (
            403,
            error_body("permission_denied", "PRIVATE-SENTINEL"),
            TerminalError::Core(Error::InvalidResponse),
        ),
        (
            403,
            error_body("PRIVATE-SENTINEL", "never"),
            TerminalError::Core(Error::InvalidResponse),
        ),
    ] {
        let result = common::serve(
            vec![(
                "/services/demo/terminal".into(),
                common::response(status, body),
            )],
            |c| c.terminal_metadata("demo"),
        );
        let error = result.unwrap_err();
        assert_eq!(error, expected);
        private_error(error);
    }
    let mut extra = error_body("permission_denied", "never");
    extra["error"]["PRIVATE-SENTINEL"] = json!(true);
    let extra_error = common::serve(
        vec![(
            "/services/demo/terminal".into(),
            common::response(403, extra),
        )],
        |c| c.terminal_metadata("demo"),
    )
    .unwrap_err();
    assert_eq!(extra_error, TerminalError::Core(Error::InvalidResponse));
    private_error(extra_error);
    let raw = format!(
        "{}{}",
        error_body("permission_denied", "never"),
        " ".repeat(8193)
    );
    let error = common::serve(
        vec![("/services/demo/terminal".into(), common::response(403, raw))],
        |c| c.terminal_metadata("demo"),
    )
    .unwrap_err();
    assert_eq!(error, TerminalError::Core(Error::InvalidResponse));
    private_error(error);
}
#[test]
fn remote_alias_and_retired_actor_send_no_terminal_request() {
    for origin in ["https://remote.example.invalid", "https://127.1"] {
        let client = Client::authenticated(
            origin,
            "PRIVATE-SENTINEL",
            AuthMode::OauthBearer,
            &["service-lasso:read".into()],
        )
        .unwrap();
        assert_eq!(
            client.terminal_metadata("demo").unwrap_err(),
            TerminalError::Core(Error::PermissionDenied)
        );
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let client = Client::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        "PRIVATE-SENTINEL",
    )
    .unwrap();
    client.retirement().retire();
    assert_eq!(
        client.terminal_metadata("demo").unwrap_err(),
        TerminalError::Core(Error::Authentication)
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
#[test]
fn in_flight_retirement_cancels_metadata_before_delayed_response() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = Client::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        "PRIVATE-SENTINEL",
    )
    .unwrap();
    let retirement = client.retirement();
    let (seen_tx, seen_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(3)))
            .unwrap();
        let mut request = BufReader::new(&socket);
        let mut line = String::new();
        loop {
            line.clear();
            request.read_line(&mut line).unwrap();
            if line == "\r\n" {
                break;
            }
        }
        seen_tx.send(()).unwrap();
        release_rx.recv().unwrap();
        let _ = socket.write_all(common::response(200, envelope(metadata())).as_bytes());
    });
    let worker = thread::spawn(move || client.terminal_metadata("demo"));
    seen_rx
        .recv_timeout(std::time::Duration::from_secs(4))
        .unwrap();
    retirement.retire();
    assert_eq!(
        worker.join().unwrap().unwrap_err(),
        TerminalError::Core(Error::Authentication)
    );
    release_tx.send(()).unwrap();
    server.join().unwrap();
}

#[test]
fn terminal_metadata_never_redirects_credentials_to_another_recipient() {
    let destination = TcpListener::bind("127.0.0.1:0").unwrap();
    destination.set_nonblocking(true).unwrap();
    let response = format!(
        "HTTP/1.1 302 Found\r\nLocation: http://{}/capture\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        destination.local_addr().unwrap()
    );
    let error = common::serve(
        vec![("/services/demo/terminal".into(), response)],
        |client| client.terminal_metadata("demo"),
    )
    .unwrap_err();
    assert_eq!(error, TerminalError::Core(Error::InvalidResponse));
    assert_eq!(
        destination.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
