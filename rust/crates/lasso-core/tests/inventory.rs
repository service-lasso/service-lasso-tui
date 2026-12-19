use lasso_core::{Client, Error, Service};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

fn service(id: &str) -> Value {
    json!({
        "serviceId":id, "displayName":"Worker", "description":"Processes jobs",
        "definitionRevision":"r1","generation":"g1","modelEpoch":"epoch1",
        "installed":"yes","configured":"unknown","running":"yes",
        "healthStatus":"unhealthy","updateStatus":"not_checked",
        "inboxUnread":null,"queuePending":2,"capabilityIds":["read_overview","read_detail"]
    })
}

fn page(rows: Vec<Value>, cursor: Option<&str>) -> Value {
    json!({
        "contractVersion":"service-lasso-operator.v2","requestId":"r1",
        "generatedAt":"2026-01-01T00:00:00.000Z",
        "data":{"snapshotId":"s1","sourceRevision":"source","rows":rows,"nextCursor":cursor,
                "expiresAt":"2099-01-01T00:00:00.000Z","truncated":false}
    })
}

fn response(status: u16, body: impl ToString) -> String {
    let value = body.to_string();
    format!(
        "HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{value}",
        value.len()
    )
}

fn read(replies: Vec<String>) -> Result<Vec<Service>, Error> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let api = format!("http://{}/", listener.local_addr().unwrap());
    let worker = thread::spawn(move || {
        for (i, reply) in replies.iter().enumerate() {
            let end = std::time::Instant::now() + Duration::from_secs(4);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && std::time::Instant::now() < end =>
                    {
                        thread::sleep(Duration::from_millis(2))
                    }
                    Err(e) => panic!("Expected loopback request: {e}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let lines: Vec<_> = BufReader::new(&socket)
                .lines()
                .map(Result::unwrap)
                .take_while(|v| !v.is_empty())
                .collect();
            let cursor = if i == 0 {
                ""
            } else {
                "&cursor=opaque%2B%26%3D"
            };
            assert_eq!(
                lines[0],
                format!("GET /api/operator/v2/services?filter=all&limit=25{cursor} HTTP/1.1")
            );
            assert!(
                lines
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case("x-service-lasso-admin-token: fixture-only"))
            );
            assert!(
                !lines
                    .iter()
                    .any(|h| h.to_lowercase().starts_with("authorization:"))
            );
            let _ = socket.write_all(reply.as_bytes());
        }
    });
    let answer = Client::new(&api, "fixture-only").unwrap().services();
    worker.join().unwrap();
    answer
}

#[test]
fn loopback_credentials_only() {
    for api in [
        "http://127.0.0.1",
        "https://127.0.0.1:17883",
        "http://localhost:17883",
        "http://127.0.0.1:0",
        "http://192.0.2.1:17883",
        "http://user@127.0.0.1:17883",
        "http://127.0.0.1:1/secret",
        "http://127.0.0.1:1#note",
        "http://127.0.0.1:1?key=x",
        "http://127.0.0.1:7 ",
        "http://127.0.0.1:7\n",
        "http://[::]:17883",
        "http://[::1%2]:17883",
    ] {
        assert!(matches!(
            Client::new(api, "fixture-only"),
            Err(Error::Configuration)
        ));
    }
    for token in ["", "bad\r\nheader", " "] {
        assert!(matches!(
            Client::new("http://127.0.0.1:1", token),
            Err(Error::Authentication)
        ));
    }
    assert!(Client::new("http://[::1]:17883", "fixture-only").is_ok());
}

#[test]
fn ordered_pages_and_independent_state() {
    let first = page(vec![service("@cli")], Some("opaque+&="));
    let second = page(vec![service("worker")], None);
    let inventory = read(vec![response(200, first), response(200, second)]).unwrap();
    assert_eq!(inventory.len(), 2);
    assert_eq!(inventory[0].service_id, "@cli");
    let s = &inventory[1];
    assert_eq!(s.service_id, "worker");
    assert_eq!(s.running, "yes");
    assert_eq!(s.health_status, "unhealthy");
    assert_eq!(s.configured, "unknown");
    assert_eq!(s.inbox_unread, None);
    assert_eq!(s.queue_pending, Some(2));
    assert!(
        read(vec![response(200, page(vec![], None))])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn no_partial_inventory_on_changed_or_failed_continuation() {
    let first = response(200, page(vec![service("a")], Some("opaque+&=")));
    for (key, value) in [
        ("snapshotId", json!("s2")),
        ("sourceRevision", json!("other")),
        ("expiresAt", json!("2098-01-01T00:00:00.000Z")),
        ("rows", json!([service("a")])),
        ("nextCursor", json!("opaque+&=")),
        ("truncated", json!(true)),
    ] {
        let mut second = page(vec![service("b")], None);
        second["data"][key] = value;
        assert_eq!(
            read(vec![first.clone(), response(200, second)]),
            Err(Error::Incomplete)
        );
    }
    assert_eq!(
        read(vec![first, response(403, "sensitive")]),
        Err(Error::PermissionDenied)
    );
}

#[test]
fn reject_unknown_duplicate_malformed_or_sensitive_payloads() {
    let valid = page(vec![service("a")], None);
    for (key, value) in [
        ("serviceId", json!("AUX.txt")),
        ("serviceId", json!("bad/id")),
        ("description", json!("unsafe\u{001b}[2J")),
        ("displayName", json!("spoof\u{202e}")),
        ("inboxUnread", json!(-1)),
        ("queuePending", json!(0.7)),
        ("capabilityIds", json!(["read_logs", "read_logs"])),
        ("capabilityIds", json!(["future"])),
        ("running", json!("running")),
        ("healthStatus", json!("yes")),
        ("updateStatus", json!("ok")),
        ("token", json!("fixture-only")),
    ] {
        let mut bad = valid.clone();
        bad["data"]["rows"][0][key] = value;
        assert_eq!(read(vec![response(200, bad)]), Err(Error::InvalidResponse));
    }
    let raw = valid.to_string();
    for bad in [
        raw.replace("\"inboxUnread\":null,", ""),
        raw.replace("\"nextCursor\":null,", ""),
        raw.replace(
            "\"requestId\":",
            "\"requestId\":\"duplicate\",\"requestId\":",
        ),
        raw.replace("service-lasso-operator.v2", "unsupported"),
        raw.replace("01-01T00", "02-31T00"),
        raw + " trailing",
        "x".repeat(262145),
    ] {
        assert_eq!(read(vec![response(200, bad)]), Err(Error::InvalidResponse));
    }
}

#[test]
fn rejects_expired_and_ambiguous_legacy_caps() {
    let mut expired = page(vec![], None);
    expired["data"]["expiresAt"] = json!("2000-01-01T00:00:00.000Z");
    assert_eq!(read(vec![response(200, expired)]), Err(Error::Incomplete));
    let rows: Vec<_> = (0..100).map(|i| service(&format!("s{i}"))).collect();
    assert_eq!(
        read(vec![response(200, page(rows[..99].to_vec(), None))])
            .unwrap()
            .len(),
        99
    );
    assert_eq!(
        read(vec![response(200, page(rows[..26].to_vec(), Some("next")))]),
        Err(Error::Incomplete)
    );
    assert_eq!(
        read(vec![response(200, page(rows, None))]),
        Err(Error::Incomplete)
    );
}

#[test]
fn no_redirect_or_server_error_leakage() {
    let trap = TcpListener::bind("127.0.0.1:0").unwrap();
    trap.set_nonblocking(true).unwrap();
    let redirect = format!(
        "HTTP/1.1 302 Found\r\nLocation: http://{}/secret\r\nContent-Length: 0\r\n\r\n",
        trap.local_addr().unwrap()
    );
    assert_eq!(read(vec![redirect]), Err(Error::InvalidResponse));
    assert_eq!(
        trap.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    for (status, expected) in [
        (401, Error::Authentication),
        (403, Error::PermissionDenied),
        (404, Error::Unsupported),
        (409, Error::Incomplete),
        (503, Error::Unavailable),
        (200, Error::InvalidResponse),
    ] {
        let error = read(vec![response(status, "fixture-only")]).unwrap_err();
        assert_eq!(error, expected);
        assert!(!format!("{error} {error:?}").contains("fixture-only"));
    }
}
