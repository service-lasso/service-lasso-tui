use lasso_core::forms::{Position, ServiceMeta};
use serde::Deserialize;
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    data: String,
    accepted: bool,
}
#[test]
fn metadata_matches_actual_unchanged_go_reader() {
    let cases: Cases = serde_json::from_str(include_str!("fixtures/meta-go.json")).unwrap();
    assert_eq!(cases.cases.len(), 24);
    for c in cases.cases {
        let bytes = format!(
            r#"{{"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":{}}}"#,
            c.data
        );
        let r = ServiceMeta::decode(bytes.as_bytes(), "demo");
        assert_eq!(r.is_ok(), c.accepted, "{}", c.name);
        if let Ok(v) = r {
            assert!(
                v.edit(Some(true), None).is_err(),
                "raw metadata is not a generation-bound selection"
            );
        }
    }
}
#[test]
fn metadata_position_construction_is_bounded() {
    assert!(Position::new(-100000, 100000).is_ok());
    assert!(Position::new(100001, 0).is_err());
    assert!(Position::new(0, -100001).is_err());
    assert!(ServiceMeta::decode(&vec![b' '; 262145], "demo").is_err());
}
