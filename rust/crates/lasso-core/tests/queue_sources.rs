use lasso_core::forms::QueuePage;
use serde_json::{Value, json};
fn source() -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":{"snapshotId":"snapshot","sourceRevision":"revision","expiresAt":"2099-01-01T00:00:00.000Z","truncated":false,"nextCursor":null,"rows":[{"rowId":"row","serviceId":"demo","kind":"manual","severity":"warning","status":"open","createdAt":"2026-12-26T00:00:00.000Z","summary":"Owned event","planId":null}]}})
}
#[test]
fn closed_queue_projection_preserves_valid_roster_without_granting_edits() {
    let original = source();
    assert!(QueuePage::decode(original.to_string().as_bytes(), Some("demo")).is_ok());
    for (pointer, value) in [
        ("/data/rows/0/kind", json!("unknown")),
        ("/data/rows/0/status", json!("read")),
        ("/data/rows/0/severity", json!("error")),
        ("/data/rows/0/serviceId", json!("other")),
        ("/data/rows/0/planId", json!("")),
        ("/data/rows/0/createdAt", json!("invalid")),
        ("/data/snapshotId", json!("")),
    ] {
        let mut v = original.clone();
        *v.pointer_mut(pointer).unwrap() = value;
        assert!(
            QueuePage::decode(v.to_string().as_bytes(), Some("demo")).is_err(),
            "{pointer}"
        );
    }
    let mut missing = original.clone();
    missing["data"]["rows"][0]
        .as_object_mut()
        .unwrap()
        .remove("planId");
    assert!(QueuePage::decode(missing.to_string().as_bytes(), None).is_err());
    let mut foreign = original.clone();
    foreign["data"]["rows"][0]["privatePayload"] = json!("private");
    assert!(QueuePage::decode(foreign.to_string().as_bytes(), None).is_err());
    let mut excess = original.clone();
    excess["data"]["rows"] = json!(vec![original["data"]["rows"][0].clone(); 26]);
    assert!(QueuePage::decode(excess.to_string().as_bytes(), None).is_err());
    assert!(QueuePage::decode(&vec![b' '; 262145], None).is_err());
}
