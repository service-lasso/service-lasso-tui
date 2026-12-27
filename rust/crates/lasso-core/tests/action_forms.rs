use lasso_core::forms::ActionForm;
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    form: String,
    action: String,
    payload: Option<String>,
    reference: Option<String>,
    accepted: bool,
    selected: bool,
}
fn fixture() -> Cases {
    serde_json::from_str(include_str!("fixtures/action-forms-go.json")).unwrap()
}
fn envelope(form: &str) -> Vec<u8> {
    format!(r#"{{"contractVersion":"service-lasso-operator.v2","requestId":"reference","generatedAt":"2026-12-26T00:00:00.000Z","data":{form}}}"#).into_bytes()
}
#[test]
fn action_policies_issued_references_and_mixed_inputs_match_actual_go() {
    let cases = fixture();
    assert_eq!(cases.cases.len(), 32);
    for c in cases.cases {
        let form = ActionForm::decode(&envelope(&c.form), "fixture");
        assert_eq!(form.is_ok(), c.accepted, "form: {}", c.name);
        if let Ok(form) = form {
            assert_eq!(
                form.select(
                    &c.action,
                    c.payload.as_deref().map(str::as_bytes),
                    c.reference.as_deref()
                )
                .is_ok(),
                c.selected,
                "input: {}",
                c.name
            );
        }
    }
}
#[test]
fn previous_input_is_immutable_and_withdrawn_grants_or_permission_policy_are_stale() {
    let c = fixture()
        .cases
        .into_iter()
        .find(|c| c.name == "mixed-valid")
        .unwrap();
    let form = ActionForm::decode(&envelope(&c.form), "fixture").unwrap();
    let input = form.select("run", Some(b"{}"), Some("issued-a")).unwrap();
    assert!(form.revalidate(&input));
    assert_eq!(
        input.private_input(),
        json!({"declaredActionId":"run","payload":{},"payloadRef":"issued-a"})
    );
    for key in [
        "expectedRevision",
        "requiredProfile",
        "declaredPermission",
        "payloadPolicy",
        "inputFields",
        "reference",
    ] {
        let mut value: Value = serde_json::from_str(&c.form).unwrap();
        let a = &mut value["actions"][0];
        match key {
            "payloadPolicy" => a[key]["required"] = json!(false),
            "inputFields" => a[key]["nodes"][1]["constraints"]["maxLength"] = json!(2048),
            "reference" => a["payloadReferences"][0]["payloadRef"] = json!("issued-b"),
            "requiredProfile" => a[key] = json!("maintainer"),
            _ => a[key] = json!("different"),
        }
        let current = ActionForm::decode(&envelope(&value.to_string()), "fixture").unwrap();
        assert!(!current.revalidate(&input), "{key}");
    }
}
#[test]
fn raw_bounds_and_private_literal_content_remain_owned() {
    let c = fixture()
        .cases
        .into_iter()
        .find(|c| c.name == "inline-valid")
        .unwrap();
    let form = ActionForm::decode(&envelope(&c.form), "fixture").unwrap();
    let payload = json!({"name":"line\n\t\u{0}\u{1b}"});
    let input = form
        .select("run", Some(payload.to_string().as_bytes()), None)
        .unwrap();
    assert_eq!(input.private_input()["payload"], payload);
    assert!(form.select("run", Some(&vec![b' '; 65_537]), None).is_err());
    assert!(ActionForm::decode(&vec![b' '; 262_145], "fixture").is_err());
    assert!(ActionForm::decode(&envelope(&c.form), "foreign").is_err());
}
