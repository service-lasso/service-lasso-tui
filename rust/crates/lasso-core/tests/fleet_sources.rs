use lasso_core::forms::{FleetAvailability, Recovery};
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
fn fleet_and_recovery_sources_match_unchanged_go_reference() {
    let cases: Cases = serde_json::from_str(include_str!("fixtures/fleet-go.json")).unwrap();
    assert_eq!(cases.cases.len(), 29);
    for c in cases.cases {
        let result = if c.kind == "fleet" {
            FleetAvailability::decode(&envelope(&c.data)).map(|_| ())
        } else {
            Recovery::decode(&envelope(&c.data), "api").map(|_| ())
        };
        assert_eq!(result.is_ok(), c.accepted, "{}", c.name);
    }
}
#[test]
fn source_bounds_never_grant_an_action() {
    assert!(FleetAvailability::decode(&vec![b' '; 262_145]).is_err());
    assert!(Recovery::decode(&vec![b' '; 262_145], "api").is_err());
}
