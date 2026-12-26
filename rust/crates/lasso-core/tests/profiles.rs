#[allow(dead_code)]
mod common;
use common::{page, response, service};
use lasso_core::{AuthMode, Client, ConnectionProfiles, Error, ProfileOptions};
use std::{
    cell::RefCell,
    ffi::OsString,
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
fn file(contents: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "lasso-profile-{}-{}.json",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::write(&path, contents).unwrap();
    path
}
#[test]
fn shared_schema_resolution_switching_and_private_refusals() {
    let path = file(
        r#"{"defaultProfile":"a","theme":"light","profiles":{"a":{"url":"http://127.0.0.1:80","tokenEnv":"TOKEN_A","theme":"default"},"b":{"url":"https://remote.example","authMode":"oauth-bearer","scopes":["service-lasso:read"],"tokenEnv":"TOKEN_B","serviceAdminOrigin":"https://admin.example"}}}"#,
    );
    let read = RefCell::new(vec![]);
    let mut p = ConnectionProfiles::resolve(
        ProfileOptions {
            config_path: Some(path.to_string_lossy().into()),
            ..Default::default()
        },
        |key| {
            read.borrow_mut().push(key.to_owned());
            None
        },
    )
    .unwrap();
    assert_eq!(p.current_name(), "a");
    assert_eq!(p.current().url, "http://127.0.0.1:80");
    assert_eq!(p.current().token_env, "TOKEN_A");
    assert!(p.require_token());
    p.next_profile().unwrap();
    assert_eq!(p.current_name(), "b");
    assert_eq!(p.current().token_env, "TOKEN_B");
    assert!(p.current().auth_mode == AuthMode::OauthBearer);
    assert!(
        !read
            .borrow()
            .iter()
            .any(|key| key == "TOKEN_A" || key == "TOKEN_B")
    );
    let p = ConnectionProfiles::resolve(
        ProfileOptions {
            config_path: Some(path.to_string_lossy().into()),
            profile: Some("b".into()),
            api: Some("https://override.example".into()),
            token_env: Some("OVERRIDE".into()),
            interactive: false,
        },
        |_| None,
    )
    .unwrap();
    assert_eq!(p.current().url, "https://override.example");
    assert_eq!(p.current().token_env, "OVERRIDE");
    let invalid = ConnectionProfiles::resolve(
        ProfileOptions {
            config_path: Some(path.to_string_lossy().into()),
            profile: Some("missing-private-name".into()),
            ..Default::default()
        },
        |_| None,
    );
    assert!(matches!(invalid, Err(Error::Configuration)));
    fs::remove_file(path).unwrap();
    for json in [
        r#"{"profiles":{"a":{"url":"https://private.example","tokenEnv":"PRIVATE"}}}"#,
        r#"{"profiles":{"a":{"url":"http://remote.example","authMode":"oauth-bearer","scopes":["service-lasso:read"],"tokenEnv":"PRIVATE"}}}"#,
        r#"{"profiles":{"a":{},"a":{}}}"#,
        r#"{"profiles":{"a":{"unknown":1,"unknown":2}}}"#,
        r#"["","",{}]"#,
        r#"{"defaultProfile":"a","profiles":{"a":["http://127.0.0.1:80","TOKEN","local-admin",[],"",""]}}"#,
    ] {
        let path = file(json);
        let result = ConnectionProfiles::resolve(
            ProfileOptions {
                config_path: Some(path.to_string_lossy().into()),
                ..Default::default()
            },
            |key| {
                assert_ne!(key, "PRIVATE");
                None
            },
        );
        assert!(matches!(result, Err(Error::Configuration)));
        fs::remove_file(path).unwrap();
    }
}
#[test]
fn go_extension_metadata_colon_names_and_environment_references_remain_usable() {
    let path = file(
        r#"{"defaultProfile":"local:one","theme":null,"extension":{"nested":["metadata",null]},"profiles":{"local:one":{"url":"http://127.0.0.1:17883","tokenEnv":"PRIVATE-TOKEN.REFERENCE","authMode":"","scopes":null,"extension":"retained"}}}"#,
    );
    let original = fs::read(&path).unwrap();
    let p = ConnectionProfiles::resolve(
        ProfileOptions {
            config_path: Some(path.to_string_lossy().into()),
            ..Default::default()
        },
        |_| None,
    )
    .unwrap();
    assert_eq!(p.current_name(), "local:one");
    assert_eq!(p.current().token_env, "PRIVATE-TOKEN.REFERENCE");
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_file(path).unwrap();
    let p = ConnectionProfiles::resolve(
        ProfileOptions {
            interactive: true,
            api: Some("https://remote.example".into()),
            ..Default::default()
        },
        |_| None,
    )
    .unwrap();
    assert!(p.current().auth_mode == AuthMode::LocalAdmin);
    assert!(
        Client::validate_target(&p.current().url, p.current().auth_mode, &p.current().scopes)
            .is_err()
    );
}
#[test]
fn precedence_and_target_admission() {
    let p = ConnectionProfiles::resolve(ProfileOptions::default(), |key| match key {
        "SERVICE_LASSO_API_URL" => Some(OsString::from("http://127.0.0.1:17884")),
        "SERVICE_LASSO_API_TOKEN_ENV" => Some("CUSTOM".into()),
        _ => None,
    })
    .unwrap();
    assert_eq!(p.current().url, "http://127.0.0.1:17884");
    assert_eq!(p.current().token_env, "CUSTOM");
    let read = vec!["service-lasso:read".into()];
    assert!(
        Client::validate_target("https://remote.example", AuthMode::OauthBearer, &read).is_ok()
    );
    for (url, mode, scopes) in [
        ("http://remote.example", AuthMode::OauthBearer, &read[..]),
        ("https://remote.example", AuthMode::LocalAdmin, &read[..]),
        ("https://remote.example", AuthMode::OauthBearer, &[][..]),
        (
            "https://private@remote.example",
            AuthMode::OauthBearer,
            &read[..],
        ),
        ("https://@remote.example", AuthMode::OauthBearer, &read[..]),
        (
            "https://remote.example?private",
            AuthMode::OauthBearer,
            &read[..],
        ),
        ("http://127.1:80", AuthMode::LocalAdmin, &[][..]),
    ] {
        assert!(
            matches!(
                Client::validate_target(url, mode, scopes),
                Err(Error::Configuration)
            ),
            "target should be rejected"
        );
    }
}
fn request(stream: &mut std::net::TcpStream) -> String {
    let mut reader = BufReader::new(stream);
    let mut headers = String::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if line == "\r\n" {
            break;
        }
        assert!(!line.is_empty());
        headers.push_str(&line);
    }
    headers.to_ascii_lowercase()
}
#[test]
fn bearer_header_retirement_and_fresh_credentials_are_isolated() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for token in ["private-first", "private-second"] {
            let (mut stream, _) = listener.accept().unwrap();
            let headers = request(&mut stream);
            assert!(headers.contains(&format!("authorization: bearer {token}")));
            assert!(!headers.contains("x-service-lasso-admin-token"));
            stream
                .write_all(response(200, page(vec![service("fixture")], None)).as_bytes())
                .unwrap();
        }
    });
    let old = Client::authenticated(&origin, "private-first", AuthMode::OauthBearer, &[]).unwrap();
    old.services().unwrap();
    old.retirement().retire();
    assert!(matches!(old.services(), Err(Error::Authentication)));
    Client::authenticated(&origin, "private-second", AuthMode::OauthBearer, &[])
        .unwrap()
        .services()
        .unwrap();
    server.join().unwrap();
}
#[test]
fn retirement_interrupts_an_inflight_read_without_another_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let (ready, received) = mpsc::channel();
    let (close, closed) = mpsc::channel();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        request(&mut stream);
        ready.send(()).unwrap();
        closed.recv().unwrap();
    });
    let client = Client::new(&origin, "private-inflight").unwrap();
    let retirement = client.retirement();
    let worker = thread::spawn(move || client.services());
    received.recv_timeout(Duration::from_secs(5)).unwrap();
    let began = Instant::now();
    retirement.retire();
    assert!(matches!(worker.join().unwrap(), Err(Error::Authentication)));
    assert!(began.elapsed() < Duration::from_secs(1));
    close.send(()).unwrap();
    server.join().unwrap();
}
