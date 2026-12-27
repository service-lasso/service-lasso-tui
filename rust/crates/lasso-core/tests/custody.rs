//! Private format/reference cases. No native owner or file publication claim.
use lasso_core::SavedCustody;
use serde::Deserialize;
use sha2::{Digest, Sha256};
const SLOT: usize = 65536;
#[derive(Deserialize)]
struct Case {
    name: String,
    first: Option<String>,
    second: Option<String>,
    current: Option<String>,
    corrupt: String,
    empty: bool,
    accepted: bool,
    unresolved: bool,
    generation: Option<u64>,
    matches: bool,
}
fn slot(body: Option<&str>) -> Vec<u8> {
    let mut raw = vec![0; SLOT];
    let Some(body) = body else { return raw };
    raw[..8].copy_from_slice(b"SLARC001");
    raw[8..12].copy_from_slice(&(body.len() as u32).to_le_bytes());
    raw[16..48].copy_from_slice(&Sha256::digest(body));
    let n = body.len().min(SLOT - 48);
    raw[48..48 + n].copy_from_slice(&body.as_bytes()[..n]);
    raw
}
#[test]
fn private_custody_format_matches_unchanged_go_without_numeric_rounding_or_torn_fallback() {
    use std::error::Error;
    let cases: Vec<Case> = serde_json::from_str(include_str!(
        "../../../../.governance/project/evidence/374/custody-cases.json"
    ))
    .unwrap();
    for c in cases {
        let mut raw = slot(c.first.as_deref());
        raw.extend(slot(c.second.as_deref()));
        match c.corrupt.as_str() {
            "firstMagic" => raw[0] ^= 1,
            "firstDigest" => raw[16] ^= 1,
            "firstReserved" => raw[12] = 1,
            "firstPadding" => raw[SLOT - 1] = 1,
            "firstLength" => raw[8..12].copy_from_slice(&65536u32.to_le_bytes()),
            "secondDigest" => raw[SLOT + 16] ^= 1,
            "truncate" => {
                raw.pop();
            }
            "" => (),
            _ => panic!("unknown case"),
        }
        if c.empty {
            raw.clear()
        }
        let result = SavedCustody::decode(&raw);
        assert_eq!(result.is_ok(), c.accepted, "{}", c.name);
        match result {
            Ok(snapshot) => {
                assert_eq!(snapshot.generation(), c.generation, "{}", c.name);
                assert_eq!(
                    snapshot.current_record_matches(c.current.as_deref().map(str::as_bytes)),
                    c.matches,
                    "{}",
                    c.name
                );
                assert_eq!(snapshot.original_custody_bytes(), raw);
                assert_eq!(format!("{snapshot:?}"), "[private retained custody]");
            }
            Err(error) => {
                assert_eq!(error.unresolved(), c.unresolved, "{}", c.name);
                let mut next: Option<&dyn Error> = Some(&error);
                while let Some(e) = next {
                    for text in [format!("{e}"), format!("{e:?}")] {
                        assert!(!text.contains("PRIVATE_CUSTODY_SENTINEL"));
                        assert!(!text.contains("PRIVATE_VALUE_SENTINEL"));
                    }
                    next = e.source();
                }
            }
        }
    }
}
