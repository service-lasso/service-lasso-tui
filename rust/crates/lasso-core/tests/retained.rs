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
