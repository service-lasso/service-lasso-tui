use lasso_core::forms::{RemovalForm, SetupForm};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    kind: String,
    form: String,
    step: String,
    accepted: bool,
    selected: bool,
}
fn envelope(form: &str) -> Vec<u8> {
    format!(r#"{{"contractVersion":"service-lasso-operator.v2","requestId":"reference","generatedAt":"2026-12-26T00:00:00.000Z","data":{form}}}"#).into_bytes()
}
fn fixture() -> Cases {
    serde_json::from_str(include_str!("fixtures/service-forms-go.json")).unwrap()
}
#[test]
fn selected_setup_and_removal_match_the_unchanged_go_contract() {
    let cases = fixture();
    assert_eq!(cases.cases.len(), 37);
    for c in cases.cases {
        let bytes = envelope(&c.form);
        if c.kind == "setup" {
            let form = SetupForm::decode(&bytes, "fixture");
            assert_eq!(form.is_ok(), c.accepted, "{}", c.name);
            if let Ok(form) = form {
                assert_eq!(
                    form.select(&c.step, true, true).is_ok(),
                    c.selected,
                    "{}",
                    c.name
                );
            }
        } else {
            let form = RemovalForm::decode(&bytes, "fixture");
            assert_eq!(form.is_ok(), c.accepted, "{}", c.name);
            if let Ok(form) = form {
                assert_eq!(form.select().is_ok(), c.selected, "{}", c.name);
            }
        }
    }
}
#[test]
fn selected_setup_carries_only_declared_empty_values_and_original_grant() {
    let c = fixture()
        .cases
        .into_iter()
        .find(|c| c.name == "setup-valid")
        .unwrap();
    let form = SetupForm::decode(&envelope(&c.form), "fixture").unwrap();
    let input = form.select("step", true, true).unwrap();
    assert_eq!(
        input.private_input(),
        json!({"stepId":"step","values":{},"includeManual":true,"force":true})
    );
    assert_eq!(input.expected_revision(), "step-conditional");
    assert!(form.revalidate(&input));
    for key in ["definitionRevision", "serviceId", "expectedRevision"] {
        let mut v: Value = serde_json::from_str(&c.form).unwrap();
        if key == "expectedRevision" {
            v["steps"][0][key] = json!("different");
        } else {
            v[key] = json!("different");
        }
        let current = SetupForm::decode(
            &envelope(&v.to_string()),
            if key == "serviceId" {
                "different"
            } else {
                "fixture"
            },
        )
        .unwrap();
        assert!(!current.revalidate(&input), "{key}");
    }
}
#[test]
fn removal_retains_data_and_original_generation_without_force_controls() {
    let c = fixture()
        .cases
        .into_iter()
        .find(|c| c.name == "removal-valid")
        .unwrap();
    let form = RemovalForm::decode(&envelope(&c.form), "fixture").unwrap();
    let input = form.select().unwrap();
    assert_eq!(input.private_input(), json!({"retainData":true}));
    assert!(form.revalidate(&input));
    for key in [
        "definitionRevision",
        "serviceId",
        "expectedRevision",
        "generation",
    ] {
        let mut v: Value = serde_json::from_str(&c.form).unwrap();
        v[key] = json!("different");
        let current = RemovalForm::decode(
            &envelope(&v.to_string()),
            if key == "serviceId" {
                "different"
            } else {
                "fixture"
            },
        )
        .unwrap();
        assert!(!current.revalidate(&input), "{key}");
    }
    assert!(RemovalForm::decode(&envelope(&c.form), "foreign").is_err());
    assert!(SetupForm::decode(&vec![b' '; 262_145], "fixture").is_err());
    assert!(RemovalForm::decode(&vec![b' '; 262_145], "fixture").is_err());
}
