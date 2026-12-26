pub fn metadata(
    version: Option<String>,
    revision: Option<String>,
) -> Result<(String, String), &'static str> {
    match (version, revision) {
        (None, None) => Ok(("dev".to_owned(), "unknown".to_owned())),
        (Some(version), Some(revision)) => {
            if version.is_empty()
                || version.len() > 128
                || !version
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
                || revision.len() != 40
                || !revision
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err("Invalid product build metadata");
            }
            // Service Lasso release tags use YYYY.M.D-<seven-character revision>.
            // Do not allow a public tag and full revision to contradict each other.
            let (date, suffix) = version.split_once('-').unwrap_or((&version, ""));
            let parts: Vec<_> = date.split('.').collect();
            if parts.len() == 3
                && parts[0].len() == 4
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
                && (parts[1].len() > 2 || parts[2].len() > 2 || suffix != &revision[..7])
            {
                return Err("Release version must match the build revision");
            }
            Ok((version, revision))
        }
        _ => Err("Product build version and revision must be provided together"),
    }
}
