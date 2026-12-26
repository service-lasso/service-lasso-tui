use lasso_core::forms::InboxPage;
use serde_json::{Value, json};
fn source() -> Value {
    json!({"contractVersion":"service-lasso-operator.v2","requestId":"fixture","generatedAt":"2026-12-26T00:00:00.000Z","data":{"snapshotId":"snapshot","sourceRevision":"revision","expiresAt":"2099-01-01T00:00:00.000Z","truncated":false,"nextCursor":null,"rows":[{"rowId":"row","serviceId":"demo","kind":"service","source":"runtime","severity":"error","status":"unread","visibility":"visible","createdAt":"2026-12-26T00:00:00.000Z","summary":"Owned event","capabilityIds":["inbox_mark_read"]}]}})
}
#[test]
fn closed_inbox_projection_preserves_valid_roster_without_granting_edits() {
    let original = source();
    assert!(InboxPage::decode(original.to_string().as_bytes(), Some("demo")).is_ok());
    for (pointer, value) in [
        ("/data/rows/0/kind", json!("unknown")),
        ("/data/rows/0/source", json!("private")),
        ("/data/rows/0/status", json!("acked")),
        ("/data/rows/0/visibility", json!("gone")),
        ("/data/rows/0/serviceId", json!("other")),
        (
            "/data/rows/0/capabilityIds",
            json!(["inbox_mark_read", "inbox_mark_read"]),
        ),
        ("/data/rows/0/capabilityIds", json!(["private_capability"])),
        ("/data/rows/0/createdAt", json!("invalid")),
        ("/data/snapshotId", json!("")),
    ] {
        let mut v = original.clone();
        *v.pointer_mut(pointer).unwrap() = value;
        assert!(
            InboxPage::decode(v.to_string().as_bytes(), Some("demo")).is_err(),
            "{pointer}"
        );
    }
    let mut foreign = original.clone();
    foreign["data"]["rows"][0]["privatePayload"] = json!("private");
    assert!(InboxPage::decode(foreign.to_string().as_bytes(), None).is_err());
    let mut excess = original.clone();
    excess["data"]["rows"] = json!(vec![original["data"]["rows"][0].clone(); 26]);
    assert!(InboxPage::decode(excess.to_string().as_bytes(), None).is_err());
    assert!(InboxPage::decode(&vec![b' '; 262145], None).is_err());
}
