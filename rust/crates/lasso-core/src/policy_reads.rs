//! Public read-only facts. No revision, mutation binding or credential leaves this module.
use crate::{Availability, Client, Error, wire};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Registration {
    availability: Availability,
    expected_revision: String,
    allowlist: Vec<Repository>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Repository {
    repo: String,
}

impl Registration {
    fn admit(self) -> Result<(bool, Vec<String>), Error> {
        if !wire::id(&self.expected_revision) || self.allowlist.len() > 256 {
            return Err(Error::InvalidResponse);
        }
        let mut seen = HashSet::new();
        let mut rows = vec![];
        for item in self.allowlist {
            let repo = item.repo;
            let Some((owner, name)) = repo.split_once('/') else {
                return Err(Error::InvalidResponse);
            };
            if repo.len() > 200
                || ![owner, name].iter().all(|s| {
                    !matches!(*s, "" | "." | "..")
                        && s.bytes()
                            .all(|v| v.is_ascii_alphanumeric() || b"_.-".contains(&v))
                })
                || !seen.insert(repo.clone())
            {
                return Err(Error::InvalidResponse);
            }
            rows.push(repo);
        }
        Ok((self.availability.available, rows))
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fleet {
    availability: Availability,
    startup: Option<Startup>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Startup {
    autostart: bool,
}
impl Client {
    pub fn approved_repositories(&self) -> Result<(bool, Vec<String>), Error> {
        self.bounded(async {
            let bytes = self.fetch(self.get("/register/availability")).await?;
            wire::envelope::<Registration>(&bytes)?.0.admit()
        })
    }
    pub fn automatic_startup(&self) -> Result<bool, Error> {
        self.bounded(async {
            let bytes = self
                .fetch(
                    self.get("/runtime/availability")
                        .query(&[("actions", "extended")]),
                )
                .await?;
            let fleet = wire::envelope::<Fleet>(&bytes)?.0;
            if !fleet.availability.supported {
                return Err(Error::Unsupported);
            }
            Ok(fleet.startup.ok_or(Error::Unsupported)?.autostart)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repository_names_are_unique_public_identifiers() {
        let read = |ids: Vec<&str>| {
            serde_json::from_value::<Registration>(serde_json::json!({
                "availability":{"supported":true,"available":true,"reasonCode":null},
                "expectedRevision":"revision",
                "allowlist":ids.into_iter().map(|repo|serde_json::json!({"repo":repo})).collect::<Vec<_>>()
            })).unwrap().admit()
        };
        assert_eq!(read(vec!["org/tool"]).unwrap().1, ["org/tool"]);
        for bad in [
            vec!["org/tool", "org/tool"],
            vec!["../tool"],
            vec!["https://host/private"],
            vec!["org/repo/key"],
            vec!["x/y"; 257],
        ] {
            assert!(read(bad).is_err());
        }
    }
}
