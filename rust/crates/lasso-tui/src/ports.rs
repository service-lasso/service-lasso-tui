//! Optional, allocated Core ports. An allocation is not a listening witness.
use lasso_core::{Client, Collection, Error, Record};
use std::collections::HashMap;

pub(super) fn allocated(client: &Client) -> Result<HashMap<String, u16>, Error> {
    project(client.records(Collection::Network))
}
fn project(result: Result<Vec<Record>, Error>) -> Result<HashMap<String, u16>, Error> {
    let rows = match result {
        Ok(rows) => rows,
        Err(Error::Authentication) => return Err(Error::Authentication),
        Err(_) => return Ok(HashMap::new()),
    };
    let mut ports = HashMap::new();
    for row in rows {
        if row.state != "allocated" {
            continue;
        }
        if let Some(id) = row.service
            && let Some(port) = row
                .fields
                .iter()
                .find(|(key, _)| key == "port")
                .and_then(|(_, value)| value.parse::<u16>().ok())
                .filter(|port| *port != 0)
        {
            ports.entry(id).or_insert(port);
        }
    }
    Ok(ports)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_failure_clears_ports_but_authentication_revokes() {
        assert_eq!(
            project(Err(Error::Authentication)),
            Err(Error::Authentication)
        );
        for error in [
            Error::Unsupported,
            Error::Unavailable,
            Error::PermissionDenied,
            Error::InvalidResponse,
        ] {
            assert!(project(Err(error)).unwrap().is_empty());
        }
    }
    #[test]
    fn only_first_valid_allocated_port_per_service_is_selected() {
        let row = |id: Option<&str>, state: &str, port: &str| Record {
            id: "record".into(),
            service: id.map(str::to_owned),
            name: String::new(),
            state: state.into(),
            summary: String::new(),
            fields: vec![("port".into(), port.into())],
        };
        let ports = project(Ok(vec![
            row(Some("api"), "declared", "90"),
            row(Some("api"), "allocated", "0"),
            row(Some("api"), "allocated", "65536"),
            row(None, "allocated", "8080"),
            row(Some("api"), "allocated", "8080"),
            row(Some("api"), "allocated", "8081"),
        ]))
        .unwrap();
        assert_eq!(ports, HashMap::from([("api".into(), 8080)]));
    }
}
