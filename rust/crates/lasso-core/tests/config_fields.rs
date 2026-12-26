//! Golden values were observed through the unchanged Go client's real HTTP decoder.
use lasso_core::forms::ConfigField;
use serde::Deserialize;
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    field: String,
    input: String,
    accepted: bool,
    set: bool,
    unset: bool,
}
#[test]
fn scalar_and_private_entry_shapes_match_the_reference_go_contract() {
    let cases: Cases =
        serde_json::from_str(include_str!("fixtures/config-fields-go.json")).unwrap();
    assert_eq!(cases.cases.len(), 40);
    for case in cases.cases {
        let result = ConfigField::decode(case.field.as_bytes());
        assert_eq!(
            result.is_ok(),
            case.accepted,
            "field admission: {}",
            case.name
        );
        if let Ok(field) = result {
            assert_eq!(
                field.parse_scalar(case.input.as_bytes()).is_ok(),
                case.set,
                "set admission: {}",
                case.name
            );
            assert_eq!(
                field.accepts_scalar(None),
                case.unset,
                "unset admission: {}",
                case.name
            );
        }
    }
}
#[test]
fn malformed_and_oversized_private_input_never_produces_a_value() {
    let field=ConfigField::decode(br#"{"selector":"enabled","type":"boolean","value":true,"constraints":{},"readonly":false,"availability":{"supported":true,"available":true,"reasonCode":null}}"#).unwrap();
    assert!(field.parse_scalar(b"null").is_err());
    assert!(field.parse_scalar(b"true false").is_err());
    assert!(field.parse_scalar(&vec![b' '; 65_537]).is_err());
    assert!(ConfigField::decode(&vec![b' '; 262_145]).is_err());
}
