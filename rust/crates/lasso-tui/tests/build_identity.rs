#[path = "../build_identity.rs"]
mod build_identity;
use build_identity::metadata;

#[test]
fn metadata_requires_a_coherent_public_pair() {
    let revision = "2881572f00bad000000000000000000000000000";
    assert_eq!(
        metadata(None, None).unwrap(),
        ("dev".into(), "unknown".into())
    );
    assert_eq!(
        metadata(Some("2026.12.26-2881572".into()), Some(revision.into())).unwrap(),
        ("2026.12.26-2881572".into(), revision.into())
    );
    for (version, sha) in [
        (Some("2026.12.26-2881572"), None),
        (None, Some(revision)),
        (Some("2026.12.26-deadbee"), Some(revision)),
        (Some("2026.12.26"), Some(revision)),
        (Some("2026.12.26-invalid"), Some(revision)),
        (Some(""), Some(revision)),
        (Some("private\nvalue"), Some(revision)),
        (Some("dev"), Some("short")),
        (
            Some("dev"),
            Some("2881572F00bad000000000000000000000000000"),
        ),
    ] {
        assert!(metadata(version.map(str::to_owned), sha.map(str::to_owned)).is_err());
    }
}
