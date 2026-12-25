//! Fixed public validity fields only. No certificate material or arbitrary issuer strings.
use crate::{Client, Error, Record, wire};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    rows: Vec<Certificate>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Certificate {
    kind: String,
    status: String,
    days: Option<u32>,
    algorithm: Option<String>,
}
impl Inventory {
    fn admit(self) -> Result<Vec<Record>, Error> {
        if self.rows.is_empty() {
            return Ok(vec![]);
        }
        if self.rows.len() != 2 {
            return Err(Error::InvalidResponse);
        }
        self.rows
            .into_iter()
            .zip([("leaf", "Local TLS"), ("authority", "Local authority")])
            .map(|(row, (kind, name))| {
                if row.kind != kind {
                    return Err(Error::InvalidResponse);
                }
                let (value, algorithm) =
                    match (row.status.as_str(), row.days, row.algorithm.as_deref()) {
                        ("unavailable", None, None) => ("Not available".to_owned(), "Unavailable"),
                        (state, Some(days), Some(alg @ ("RSA" | "ECDSA" | "other")))
                            if days <= 3_660_000 =>
                        {
                            let value = match (state, days) {
                                ("pending", 1..) => "Not yet valid".to_owned(),
                                ("expired", 0) => "0 days".to_owned(),
                                ("expiring", 1) => "1 day".to_owned(),
                                ("expiring", 2..=30) | ("valid", 31..) => format!("{days} days"),
                                _ => return Err(Error::InvalidResponse),
                            };
                            (value, alg)
                        }
                        _ => return Err(Error::InvalidResponse),
                    };
                Ok(Record {
                    id: kind.into(),
                    name: name.into(),
                    service: Some("@localcert".into()),
                    state: row.status,
                    summary: value,
                    fields: vec![
                        ("Provider".into(), "@localcert".into()),
                        ("Algorithm".into(), algorithm.into()),
                    ],
                })
            })
            .collect()
    }
}
impl Client {
    pub fn certificates(&self) -> Result<Vec<Record>, Error> {
        self.bounded(async {
            let bytes = self.fetch(self.get("/certificates")).await?;
            wire::envelope::<Inventory>(&bytes)?.0.admit()
        })
    }
}
#[test]
fn only_coherent_public_lifetimes() {
    use serde_json::json;
    let leaf = json!({"kind":"leaf","status":"expiring","days":9,"algorithm":"RSA"});
    let ca = json!({"kind":"authority","status":"unavailable","days":null,"algorithm":null});
    let read = |rows| {
        serde_json::from_value::<Inventory>(json!({"rows":rows}))
            .map_err(|_| Error::InvalidResponse)
            .and_then(Inventory::admit)
    };
    let rows = read(vec![leaf.clone(), ca.clone()]).unwrap();
    assert_eq!(rows[0].summary, "9 days");
    assert_eq!(rows[1].state, "unavailable");
    assert!(read(vec![leaf.clone(), leaf.clone()]).is_err());
    for (key, value) in [
        ("days", json!(40)),
        ("algorithm", json!("secret")),
        ("status", json!("valid")),
        ("pem", json!("private")),
    ] {
        let mut bad = leaf.clone();
        bad[key] = value;
        assert!(read(vec![bad, ca.clone()]).is_err());
    }
}
