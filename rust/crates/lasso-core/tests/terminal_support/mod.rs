use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use lasso_core::Client;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant, SystemTime},
};
pub fn key(byte: u8, len: usize) -> String {
    URL_SAFE_NO_PAD.encode(vec![byte; len])
}
pub fn time(seconds: i64) -> String {
    let now: chrono::DateTime<chrono::Utc> = SystemTime::now().into();
    (now + chrono::Duration::seconds(seconds))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}
pub fn envelope(data: Value) -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"r1","generatedAt":time(0),"data":data})
}
pub fn metadata() -> Value {
    json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","availability":{"supported":true,"available":true,"reasonCode":null},"rows":24,"cols":80,"sequence":0,"closed":false,"readOnly":true,"inputAllowed":true})
}
pub fn attach() -> Value {
    json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","leaseToken":key(8,32),"readOnly":true,"expiresAt":time(600),"rows":24,"cols":80})
}
pub fn output(after: i64, data: &[u8]) -> Value {
    json!({"serviceId":"demo","sessionId":key(7,24),"generation":"g1","frames":[{"sequence":after+1,"dataBase64Parts":[STANDARD.encode(data)]}],"sequence":after+1,"latestSequence":after+1,"retainedStart":1,"gap":false,"closed":false,"rows":24,"cols":80})
}
pub struct Step {
    pub method: &'static str,
    pub suffix: String,
    pub viewer: bool,
    pub data: Value,
    body: Option<Value>,
    controller: bool,
    before_reply: Option<Box<dyn FnOnce() + Send>>,
    path: Option<&'static str>,
    raw: bool,
    status: u16,
}
pub fn get() -> Step {
    Step {
        status: 200,
        path: None,
        raw: false,
        body: None,
        controller: false,
        method: "GET",
        suffix: "".into(),
        viewer: false,
        before_reply: None,
        data: metadata(),
    }
}
pub fn open(data: Value) -> Step {
    Step {
        status: 200,
        path: None,
        raw: false,
        body: None,
        controller: false,
        method: "POST",
        suffix: "/attach".into(),
        viewer: false,
        before_reply: None,
        data,
    }
}
pub fn page(after: i64, data: Value) -> Step {
    Step {
        status: 200,
        path: None,
        raw: false,
        body: None,
        controller: false,
        method: "GET",
        suffix: format!("/output?after={after}"),
        viewer: true,
        before_reply: None,
        data,
    }
}
pub fn close() -> Step {
    Step {
        status: 200,
        path: None,
        raw: false,
        body: None,
        controller: false,
        method: "POST",
        suffix: "/detach".into(),
        viewer: true,
        before_reply: None,
        data: json!({"serviceId":"demo","detached":true}),
    }
}
pub fn input_preview(data: Value) -> Step {
    Step {
        status: 200,
        path: None,
        raw: false,
        body: None,
        controller: false,
        method: "POST",
        suffix: "/input/preview".into(),
        viewer: true,
        data,
        before_reply: None,
    }
}
pub fn control(suffix: &str, body: Value, controller: bool, data: Value) -> Step {
    Step {
        status: 200,
        path: None,
        raw: false,
        method: "POST",
        suffix: format!("/{suffix}"),
        viewer: true,
        data,
        body: Some(body),
        controller,
        before_reply: None,
    }
}
pub fn delayed(mut step: Step, before_reply: impl FnOnce() + Send + 'static) -> Step {
    step.before_reply = Some(Box::new(before_reply));
    step
}
pub fn serve<T>(steps: Vec<Step>, run: impl FnOnce(&Client) -> T) -> T {
    serve_at(steps, |client, _| run(client))
}
pub fn serve_at<T>(steps: Vec<Step>, run: impl FnOnce(&Client, &str) -> T) -> T {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for step in steps {
            let until = Instant::now() + Duration::from_secs(5);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until =>
                    {
                        thread::sleep(Duration::from_millis(1))
                    }
                    Err(_) => panic!("expected owned terminal request"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(
                line == format!(
                    "{} {} HTTP/1.1\r\n",
                    step.method,
                    step.path
                        .map(|p| format!("/api/operator/v2{p}"))
                        .unwrap_or_else(|| format!(
                            "/api/operator/v2/services/demo/terminal{}",
                            step.suffix
                        ))
                ),
                "terminal route mismatch"
            );
            let mut headers = HashMap::new();
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                let (key, value) = line.split_once(':').unwrap();
                assert!(
                    headers
                        .insert(key.to_lowercase(), value.trim().to_owned())
                        .is_none(),
                    "duplicate owned header"
                );
            }
            assert!(
                headers
                    .get("x-service-lasso-admin-token")
                    .is_some_and(|v| v == "PRIVATE-ACTOR"),
                "actor credential routing"
            );
            assert!(
                !headers.contains_key("authorization")
                    && if step.controller {
                        headers
                            .get("x-service-lasso-terminal-controller")
                            .is_some_and(|v| v == &key(9, 32))
                    } else {
                        !headers.contains_key("x-service-lasso-terminal-controller")
                    },
                "unexpected credential routing"
            );
            assert!(
                if step.viewer {
                    headers
                        .get("x-service-lasso-terminal-viewer")
                        .is_some_and(|v| v == &key(8, 32))
                } else {
                    !headers.contains_key("x-service-lasso-terminal-viewer")
                },
                "viewer credential routing"
            );
            let length = headers
                .get("content-length")
                .map(|v| v.parse::<usize>().unwrap())
                .unwrap_or(0);
            assert!(length <= 65536);
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            if step.method == "POST" {
                assert!(
                    if let Some(expected) = step.body {
                        serde_json::from_slice::<Value>(&body).unwrap() == expected
                    } else {
                        body == b"{}"
                    } && headers
                        .get("content-type")
                        .is_some_and(|v| v == "application/json"),
                    "closed empty body"
                );
            } else {
                assert!(body.is_empty());
            }
            if let Some(before_reply) = step.before_reply {
                before_reply();
            }
            let data = if step.raw {
                step.data.to_string()
            } else {
                envelope(step.data).to_string()
            };
            let reply = format!(
                "HTTP/1.1 {} Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",
                step.status,
                data.len()
            );
            let _ = socket.write_all(reply.as_bytes());
        }
    });
    let client = Client::new(&origin, "PRIVATE-ACTOR").unwrap();
    let result = run(&client, &origin);
    server.join().unwrap();
    result
}

pub fn discovery() -> Value {
    json!({
        "contractVersion":"service-lasso-operator.v2","requestId":"read-1","generatedAt":"2026-01-01T00:00:00.000Z",
        "data":{"metadataRevision":"rev1","modelEpoch":"epoch1","supportedJourneys":["overview","detail","logs"],
        "mutationSemantics":"unavailable","limits":{
            "requestBytes":65536,"responseBytes":262144,"errorBytes":8192,"depth":16,
            "totalValues":8192,"propertyNameBytes":128,"publicStringBytes":4096,"idBytes":128,
            "summaryBytes":512,"displayNameBytes":256,"descriptionBytes":1024,"pageRows":100,"contextBytes":4096},
        "capabilities":[
           {"id":"read_overview","availability":{"supported":true,"available":true,"reasonCode":null},
            "requiredProfile":"observer","requiredScopes":["service-lasso:read"],"confirmationPolicy":"none","bindingRequirements":[]},
           {"id":"read_logs","availability":{"supported":true,"available":false,"reasonCode":"permission_denied"},
            "requiredProfile":"observer","requiredScopes":["service-lasso:read","service-lasso:logs:read"],"confirmationPolicy":"none","bindingRequirements":[]},
           {"id":"queue_plan_execute","availability":{"supported":true,"available":true,"reasonCode":null},
            "requiredProfile":"operator","requiredScopes":["service-lasso:read","service-lasso:lifecycle:write"],"confirmationPolicy":"required","bindingRequirements":["projection_revision"]}
        ]}
    })
}
pub fn context() -> Value {
    json!({"contractVersion":"service-lasso-durable-reconciliation-context.v1",
        "context":{"instanceBinding":format!("slrc_{}","a".repeat(64)),"workspaceBinding":format!("slrc_{}","b".repeat(64)),
        "actorBinding":format!("slrc_{}","c".repeat(64)),"clientBinding":format!("slrc_{}","d".repeat(64))}})
}

pub fn raw_get(path: &'static str, data: Value) -> Step {
    Step {
        status: 200,
        path: Some(path),
        raw: true,
        method: "GET",
        suffix: String::new(),
        viewer: false,
        data,
        body: None,
        controller: false,
        before_reply: None,
    }
}
pub fn admitted() -> Vec<Step> {
    vec![
        raw_get(
            "/discovery?metadata=cas&mutations=cas&plans=queue",
            discovery(),
        ),
        raw_get("/reconciliation-context", context()),
    ]
}

pub fn authentication_failure(mut step: Step) -> Step {
    step.status = 401;
    step.raw = true;
    step.data = json!({"contractVersion":"service-lasso-operator.v2","requestId":"r1","generatedAt":time(0),"error":{"code":"authentication_required","messageKey":"operator.error.authentication_required","retryability":"never","fieldErrors":[]}});
    step
}

// Exact public source replacement refusal for the closed-output cleanup race.
pub fn source_replaced(mut step: Step) -> Step {
    step.status = 409;
    step.raw = true;
    step.data = json!({"contractVersion":"service-lasso-operator.v2","requestId":"r1","generatedAt":time(0),"error":{"code":"source_replaced","messageKey":"operator.error.source_replaced","retryability":"read_retry","fieldErrors":[]}});
    step
}
