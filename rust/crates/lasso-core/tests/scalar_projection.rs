use lasso_core::forms::ConfigForm;
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    form: Value,
    document: String,
    accepted: bool,
    operations: Value,
    projection: String,
    #[serde(rename = "projectionAccepted")]
    projection_accepted: bool,
}
fn envelope(data: Value) -> Vec<u8> {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":data}).to_string().into_bytes()
}
#[test]
fn scalar_yaml_matches_actual_unchanged_go_projection() {
    let cases: Cases = serde_json::from_str(include_str!("fixtures/projection-go.json")).unwrap();
    assert_eq!(cases.cases.len(), 60);
    assert!(cases.cases[0].accepted);
    for c in cases.cases {
        let f = ConfigForm::decode(&envelope(c.form), "fixture").unwrap();
        let r = f.parse_external_scalar_yaml(c.document.as_bytes());
        assert_eq!(r.is_ok(), c.accepted, "{}", c.name);
        if let Ok(v) = r {
            let ops = v
                .map(|v| v.private_body()["operations"].clone())
                .unwrap_or(json!([]));
            assert_eq!(ops, c.operations, "{} operations", c.name);
        }
        assert_eq!(
            f.parse_external_scalar_yaml(c.projection.as_bytes())
                .is_ok(),
            c.projection_accepted,
            "{} Go emission",
            c.name
        );
        let yaml = f.external_scalar_yaml(b"[]").unwrap();
        assert!(
            f.parse_external_scalar_yaml(&yaml).unwrap().is_none(),
            "{} Rust emission",
            c.name
        );
    }
}
#[test]
fn projection_excludes_unadmitted_content_and_staged_values_stay_typed() {
    let cases: Cases = serde_json::from_str(include_str!("fixtures/projection-go.json")).unwrap();
    let mut source = cases.cases[0].form.clone();
    source["fields"].as_array_mut().unwrap().push(json!({"selector":"private.token","type":"string","value":"private-projection-canary","constraints":{"maxBytes":4096},"readonly":false,"availability":{"supported":true,"available":true,"reasonCode":null}}));
    let f = ConfigForm::decode(&envelope(source), "fixture").unwrap();
    let yaml = f
        .external_scalar_yaml(br#"[{"op":"set","selector":"enabled","value":true}]"#)
        .unwrap();
    assert!(!yaml.windows(b"private".len()).any(|s| s == b"private"));
    let batch = f.parse_external_scalar_yaml(&yaml).unwrap().unwrap();
    assert_eq!(
        batch.private_body()["operations"],
        json!([{"op":"set","selector":"enabled","value":true}])
    );
    assert!(f.parse_external_scalar_yaml(&vec![b' '; 65537]).is_err());
    assert!(f.parse_external_scalar_yaml(&[255]).is_err());
}
