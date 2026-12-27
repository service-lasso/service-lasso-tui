use lasso_core::forms::{ConfigBackups, ConfigDiff, ConfigDrift};
use serde::Deserialize;
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    kind: String,
    data: String,
    accepted: bool,
}
fn envelope(data: &str) -> Vec<u8> {
    format!(r#"{{"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":{data}}}"#).into_bytes()
}
#[test]
fn history_sources_match_unchanged_go_reference() {
    let cases: Cases = serde_json::from_str(include_str!("fixtures/history-go.json")).unwrap();
    assert_eq!(cases.cases.len(), 45);
    for c in cases.cases {
        let b = envelope(&c.data);
        let r = match c.kind.as_str() {
            "backups" => ConfigBackups::decode(&b, "demo").map(|_| ()),
            "diff" => ConfigDiff::decode(&b, "demo", "backup-1").map(|_| ()),
            "drift" => ConfigDrift::decode(&b, "demo").map(|_| ()),
            _ => panic!("unknown fixture"),
        };
        assert_eq!(r.is_ok(), c.accepted, "{}", c.name)
    }
}
#[test]
fn source_decode_is_bounded() {
    assert!(ConfigBackups::decode(&vec![b' '; 262145], "demo").is_err());
    assert!(ConfigDiff::decode(&vec![b' '; 262145], "demo", "backup-1").is_err());
    assert!(ConfigDrift::decode(&vec![b' '; 262145], "demo").is_err())
}
