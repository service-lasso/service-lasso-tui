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
    form: String,
    operations: String,
    accepted: bool,
    batch: bool,
}
fn envelope(form: &str) -> Vec<u8> {
    format!(r#"{{"contractVersion":"service-lasso-operator.v2","requestId":"reference","generatedAt":"2026-12-26T00:00:00.000Z","data":{form}}}"#).into_bytes()
}
#[test]
fn complete_rosters_and_batches_match_unchanged_go_reference() {
    let cases: Cases = serde_json::from_str(include_str!("fixtures/config-forms-go.json")).unwrap();
    assert_eq!(cases.cases.len(), 80);
    for case in cases.cases {
        let decoded = ConfigForm::decode(&envelope(&case.form), "fixture");
        assert_eq!(decoded.is_ok(), case.accepted, "form: {}", case.name);
        if let Ok(form) = decoded {
            assert_eq!(
                form.parse_batch(case.operations.as_bytes()).is_ok(),
                case.batch,
                "batch: {}",
                case.name
            );
        }
    }
}
fn first() -> (ConfigForm, Value) {
    let cases: Cases = serde_json::from_str(include_str!("fixtures/config-forms-go.json")).unwrap();
    let value: Value = serde_json::from_str(&cases.cases[0].form).unwrap();
    (
        ConfigForm::decode(&envelope(&value.to_string()), "fixture").unwrap(),
        value,
    )
}
#[test]
fn original_identity_and_private_values_remain_bound_during_fresh_readback() {
    let (form, value) = first();
    let ops = json!([{"op":"set","selector":"config.templates[entry-a]","value":{"sourceHandle":"source-b","targetHandle":"target-a"}}]);
    let batch = form.parse_batch(ops.to_string().as_bytes()).unwrap();
    assert!(form.revalidate(&batch));
    assert_eq!(
        batch.private_body(),
        json!({"expectedRevision":"rev","operations":ops})
    );
    for key in ["definitionRevision", "modelEpoch", "serviceId"] {
        let mut changed = value.clone();
        changed[key] = json!("different");
        let current = ConfigForm::decode(
            &envelope(&changed.to_string()),
            if key == "serviceId" {
                "different"
            } else {
                "fixture"
            },
        )
        .unwrap();
        assert!(!current.revalidate(&batch), "identity changed: {key}");
    }
    let mut changed = value;
    changed["catalogs"][0]["entries"][0]["editTargets"][0]["sourceHandles"] = json!(["source-a"]);
    let current = ConfigForm::decode(&envelope(&changed.to_string()), "fixture").unwrap();
    assert!(!current.revalidate(&batch), "withdrawn source grant");
}
#[test]
fn malformed_batches_and_envelopes_are_refused() {
    let (form, value) = first();
    for input in [
        r#"[{"op":"set","op":"unset","selector":"enabled","value":true}]"#,
        r#"[{"op":"set","selector":"config.templates[entry-a]","value":{"sourceHandle":"source-a","targetHandle":"target-a"},"slotHandle":null}]"#,
        r#"[{"op":"unset","selector":"enabled","value":null}]"#,
        r#"[{"op":"remove_entry","selector":"config.templates","entryHandle":"entry-a","value":null}]"#,
        r#"[{"op":"add_entry","selector":"config.templates","slotHandle":null,"value":{}}]"#,
    ] {
        assert!(form.parse_batch(input.as_bytes()).is_err());
    }
    assert!(form.parse_batch(&vec![b' '; 65_537]).is_err());
    assert!(ConfigForm::decode(&vec![b' '; 262_145], "fixture").is_err());
    assert!(ConfigForm::decode(&envelope(&value.to_string()), "foreign").is_err());
    let mut malformed = value.clone();
    malformed["catalogs"][0]["entries"][0] =
        json!([null, "config.templates[entry-a]", null, [], false, {}]);
    assert!(ConfigForm::decode(&envelope(&malformed.to_string()), "fixture").is_err());
}

#[test]
fn readback_verifies_scalar_values_without_inferring_revision_bound_catalog_identity() {
    use lasso_core::forms::ConfigReadback::*;
    let ready = json!({"supported":true,"available":true,"reasonCode":null});
    let field = json!({"selector":"enabled","type":"boolean","value":false,"constraints":{},"readonly":false,"availability":ready});
    let mut value = json!({"serviceId":"fixture","definitionRevision":"before","modelEpoch":"epoch","fields":[field],"catalogs":[],"availability":ready});
    let before = ConfigForm::decode(&envelope(&value.to_string()), "fixture").unwrap();
    let batch = before
        .parse_batch(br#"[{"op":"set","selector":"enabled","value":true}]"#)
        .unwrap();
    assert_eq!(before.readback(&batch), Mismatch);
    value["definitionRevision"] = json!("after");
    value["fields"][0]["value"] = json!(true);
    let after = ConfigForm::decode(&envelope(&value.to_string()), "fixture").unwrap();
    assert_eq!(after.readback(&batch), VerifiedScalar);
    assert!(
        !after.revalidate(&batch),
        "post-write readback is not preexecute authority"
    );
    value["availability"] =
        json!({"supported":true,"available":false,"reasonCode":"permission_denied"});
    assert_eq!(
        ConfigForm::decode(&envelope(&value.to_string()), "fixture")
            .unwrap()
            .readback(&batch),
        UnverifiedSource
    );
    let (catalog, _) = first();
    let batch=catalog.parse_batch(br#"[{"op":"set","selector":"config.templates[entry-a]","value":{"sourceHandle":"source-a","targetHandle":"target-a"}}]"#).unwrap();
    assert_eq!(
        catalog.readback(&batch),
        UnverifiedCatalog,
        "same-looking values do not prove old target identity"
    );
}
