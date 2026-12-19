use lasso_core::Client;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

pub fn service(id: &str) -> Value {
    json!({
        "serviceId":id, "displayName":"Worker", "description":"Processes jobs",
        "definitionRevision":"r1","generation":"g1","modelEpoch":"epoch1",
        "installed":"yes","configured":"unknown","running":"yes",
        "healthStatus":"unhealthy","updateStatus":"not_checked",
        "inboxUnread":null,"queuePending":2,"capabilityIds":["read_overview","read_detail"]
    })
}

pub fn page(rows: Vec<Value>, cursor: Option<&str>) -> Value {
    json!({
        "contractVersion":"service-lasso-operator.v2","requestId":"r1",
        "generatedAt":"2026-01-01T00:00:00.000Z",
        "data":{"snapshotId":"s1","sourceRevision":"source","rows":rows,"nextCursor":cursor,
                "expiresAt":"2099-01-01T00:00:00.000Z","truncated":false}
    })
}

pub fn response(status: u16, body: impl ToString) -> String {
    let value = body.to_string();
    format!(
        "HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{value}",
        value.len()
    )
}

pub fn serve<T>(replies: Vec<(String, String)>, read: impl FnOnce(&Client) -> T) -> T {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let api = format!("http://{}/", listener.local_addr().unwrap());
    let worker = thread::spawn(move || {
        for (path, reply) in replies {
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
            assert_eq!(lines[0], format!("GET /api/operator/v2{path} HTTP/1.1"));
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
    let answer = read(&Client::new(&api, "fixture-only").unwrap());
    worker.join().unwrap();
    answer
}
