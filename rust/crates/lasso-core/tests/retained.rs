use lasso_core::SavedOperation;
use serde::Deserialize;
#[derive(Deserialize)]
struct Case {
    name: String,
    raw: String,
    accepted: bool,
}
#[test]
fn retained_codec_matches_unchanged_go_and_preserves_original_bytes() {
    let cases: Vec<Case> = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/retained-cases.json"
    ))
    .unwrap();
    for case in cases {
        let result = SavedOperation::decode(case.raw.as_bytes());
        assert_eq!(result.is_ok(), case.accepted, "{}", case.name);
        if let Ok(record) = result {
            assert_eq!(record.original_record_bytes(), case.raw.as_bytes());
            assert_eq!(format!("{record:?}"), "[private retained operation]");
        } else {
            let error = result.err().unwrap();
            assert_eq!(format!("{error}"), "Invalid retained operation metadata");
            assert_eq!(format!("{error:?}"), "InvalidRetainedRecord");
        }
    }
}

#[test]
fn invalid_record_causes_stay_private_and_semantic_refusal_does_not_invent_one() {
    use std::error::Error;
    let syntax = SavedOperation::decode(b"{\"version\":@}").unwrap_err();
    assert!(syntax.source().is_some());
    let semantic = SavedOperation::decode(b"{\"version\":4}").unwrap_err();
    assert!(semantic.source().is_none());
    for error in [syntax, semantic] {
        assert_eq!(format!("{error}"), "Invalid retained operation metadata");
        assert_eq!(format!("{error:?}"), "InvalidRetainedRecord");
    }
}

#[test]
fn serde_diagnostics_cannot_publish_arbitrary_metadata_in_error_chains() {
    use std::error::Error;
    let cases: Vec<Case> = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/retained-cases.json"
    ))
    .unwrap();
    let mut valid: serde_json::Value =
        serde_json::from_str(&cases.iter().find(|c| c.accepted).unwrap().raw).unwrap();
    valid.as_object_mut().unwrap().insert(
        "PRIVATE_METADATA_SENTINEL".into(),
        serde_json::json!("PRIVATE_VALUE_SENTINEL"),
    );
    for raw in [
        serde_json::to_vec(&valid).unwrap(),
        br#"{"version":"PRIVATE_VALUE_SENTINEL"}"#.to_vec(),
    ] {
        let error = SavedOperation::decode(&raw).unwrap_err();
        let mut cause: Option<&dyn Error> = Some(&error);
        while let Some(e) = cause {
            for text in [format!("{e}"), format!("{e:?}")] {
                assert!(!text.contains("PRIVATE_METADATA_SENTINEL"));
                assert!(!text.contains("PRIVATE_VALUE_SENTINEL"));
            }
            cause = e.source();
        }
    }
}
