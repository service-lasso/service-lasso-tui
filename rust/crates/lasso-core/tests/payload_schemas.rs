use lasso_core::forms::PayloadSchema;
use serde::Deserialize;
use serde_json::json;
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    schema: String,
    input: String,
    accepted: bool,
    full: bool,
    overlay: bool,
}
#[test]
fn topology_constraints_and_reference_overlays_match_the_real_go_decoder() {
    let cases: Cases =
        serde_json::from_str(include_str!("fixtures/payload-schemas-go.json")).unwrap();
    assert_eq!(cases.cases.len(), 50);
    for c in cases.cases {
        let schema = PayloadSchema::decode(c.schema.as_bytes());
        assert_eq!(schema.is_ok(), c.accepted, "schema: {}", c.name);
        if let Ok(schema) = schema {
            assert_eq!(
                schema.parse_payload(c.input.as_bytes(), false).is_ok(),
                c.full,
                "full: {}",
                c.name
            );
            assert_eq!(
                schema.parse_payload(c.input.as_bytes(), true).is_ok(),
                c.overlay,
                "overlay: {}",
                c.name
            );
        }
    }
}
fn leaf(id: usize) -> serde_json::Value {
    json!({"id":id,"types":["null"],"constraints":{},"properties":[],"required":[],"items":null})
}
#[test]
fn topology_depth_and_global_property_budgets_are_bounded() {
    let mut nodes = vec![];
    for i in 0..8 {
        nodes.push(json!({"id":i,"types":["object"],"constraints":{"additionalProperties":false},"properties":if i==7 {vec![]}else{vec![json!({"name":"next","node":i+1})]},"required":[],"items":null}));
    }
    assert!(PayloadSchema::decode(json!({"root":0,"nodes":nodes}).to_string().as_bytes()).is_ok());
    nodes[7]["properties"] = json!([{"name":"next","node":8}]);
    nodes.push(leaf(8));
    assert!(PayloadSchema::decode(json!({"root":0,"nodes":nodes}).to_string().as_bytes()).is_err());
    for count in [64, 65] {
        let mut nodes = vec![
            json!({"id":0,"types":["object"],"constraints":{"additionalProperties":false},"properties":(1..=count).map(|i|json!({"name":format!("p{i:02}"),"node":i})).collect::<Vec<_>>(),"required":[],"items":null}),
        ];
        nodes.extend((1..=count).map(leaf));
        assert_eq!(
            PayloadSchema::decode(json!({"root":0,"nodes":nodes}).to_string().as_bytes()).is_ok(),
            count == 64
        );
    }
}
#[test]
fn private_input_limits_duplicate_keys_and_literal_controls_are_preserved() {
    let schema=PayloadSchema::decode(br#"{"root":0,"nodes":[{"id":0,"types":["object"],"constraints":{"additionalProperties":false},"properties":[{"name":"value","node":1}],"required":[],"items":null},{"id":1,"types":["string"],"constraints":{},"properties":[],"required":[],"items":null}]}"#).unwrap();
    let original = json!({"value":"line\r\n\t\u{0}\u{7}\u{1b}\u{85}\u{2028}\u{2029}界"});
    let admitted = schema
        .parse_payload(original.to_string().as_bytes(), false)
        .unwrap();
    assert_eq!(admitted.private_value(), &original);
    for raw in [
        br#"{"value":"a","value":"b"}"#.as_slice(),
        br#"{"__proto__":{}}"#,
        br#"{"value":"\ud800"}"#,
    ] {
        assert!(schema.parse_payload(raw, false).is_err());
    }
    assert!(schema.parse_payload(&vec![b' '; 65_537], false).is_err());
    assert!(PayloadSchema::decode(&vec![b' '; 262_145]).is_err());
}

#[test]
fn long_decimal_projection_matches_go_and_node_rounding() {
    let cases: Cases =
        serde_json::from_str(include_str!("fixtures/payload-schemas-go.json")).unwrap();
    let case = cases
        .cases
        .into_iter()
        .find(|c| c.name == "long-numeric-private-projection")
        .unwrap();
    let schema = PayloadSchema::decode(case.schema.as_bytes()).unwrap();
    let payload = schema.parse_payload(case.input.as_bytes(), false).unwrap();
    assert_eq!(
        payload.private_value()["n"].as_f64(),
        Some(0.4162317740033691)
    );
    assert_eq!(
        payload.private_value().to_string(),
        r#"{"n":0.4162317740033691}"#
    );
}
