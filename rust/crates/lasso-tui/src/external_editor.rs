//! Literal editor invocation. Credentials and forms never enter diagnostics.
use std::{env, ffi::OsString, path::Path};
const ENVIRONMENT: &[&str] = &[
    "PATH",
    "HOME",
    "USERPROFILE",
    "SYSTEMROOT",
    "WINDIR",
    "COMSPEC",
    "PATHEXT",
    "TEMP",
    "TMP",
    "TMPDIR",
    "TERM",
    "COLORTERM",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "USER",
    "LOGNAME",
];
pub fn words(text: &str) -> Result<Vec<String>, &'static str> {
    if text.contains('\0') {
        return Err("EDITOR is invalid");
    }
    let chars: Vec<_> = text.chars().collect();
    let (mut words, mut word, mut quote, mut started, mut i) =
        (vec![], String::new(), None, false, 0);
    while i < chars.len() {
        let c = chars[i];
        if c == '\\'
            && i + 1 < chars.len()
            && (quote.is_some_and(|q| q != '\'' && chars[i + 1] == q)
                || quote.is_none() && matches!(chars[i + 1], ' ' | '\t' | '"' | '\''))
        {
            i += 1;
            word.push(chars[i]);
            started = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
            started = true;
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
            started = true;
        } else if matches!(c, ' ' | '\t' | '\n') {
            if started {
                words.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(c);
            started = true;
        }
        i += 1;
    }
    if quote.is_some() {
        return Err("EDITOR has an incomplete quoted argument");
    }
    if started {
        words.push(word);
    }
    if words.first().is_none_or(String::is_empty) {
        return Err("Set EDITOR to an editor executable");
    }
    Ok(words)
}
pub fn environment() -> Vec<(OsString, OsString)> {
    ENVIRONMENT
        .iter()
        .filter_map(|key| env::var_os(key).map(|v| ((*key).into(), v)))
        .collect()
}
fn executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
pub fn resolve(text: &str) -> Result<Vec<OsString>, &'static str> {
    let mut args = words(text)?.into_iter();
    let command = args.next().unwrap();
    let path = Path::new(&command);
    let found = if path.is_absolute() || path.components().count() > 1 {
        path.canonicalize().ok().filter(|p| executable(p))
    } else {
        env::var_os("PATH").and_then(|paths| {
            env::split_paths(&paths).find_map(|directory| {
                if !directory.is_absolute() {
                    return None;
                }
                let candidate = directory.join(path);
                if executable(&candidate) {
                    return candidate.canonicalize().ok();
                }
                #[cfg(windows)]
                {
                    if candidate.extension().is_none() {
                        for extension in ["exe", "com"] {
                            let candidate = candidate.with_extension(extension);
                            if executable(&candidate) {
                                return candidate.canonicalize().ok();
                            }
                        }
                    }
                }
                None
            })
        })
    }
    .ok_or("EDITOR executable is unavailable")?;
    let mut out = vec![found.into_os_string()];
    out.extend(args.map(OsString::from));
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_arguments_are_literal_and_shell_syntax_is_not_evaluated() {
        assert_eq!(
            words(r#""/path with spaces/editor" --wait 'literal $TOKEN'"#).unwrap(),
            ["/path with spaces/editor", "--wait", "literal $TOKEN"]
        );
        assert_eq!(
            words(r#"'/opt/editor path/bin/edit' --flag="a b""#).unwrap(),
            ["/opt/editor path/bin/edit", "--flag=a b"]
        );
        assert_eq!(
            words(r#"/path\ with\ spaces/editor '' '$HOME' `id` ; echo nope"#).unwrap(),
            [
                "/path with spaces/editor",
                "",
                "$HOME",
                "`id`",
                ";",
                "echo",
                "nope"
            ]
        );
        for bad in ["", " ", "''", "editor 'unfinished", "editor\0"] {
            assert!(words(bad).is_err());
        }
    }
    #[test]
    fn absolute_editor_is_resolved_before_private_working_directory() {
        let executable = env::current_exe().unwrap();
        let text = format!("\"{}\" --wait 'literal value'", executable.display());
        let args = resolve(&text).unwrap();
        assert_eq!(args[0], executable.canonicalize().unwrap().into_os_string());
        assert_eq!(
            args[1..],
            [OsString::from("--wait"), OsString::from("literal value")]
        );
        assert!(resolve("/missing-generated-editor-374").is_err());
    }
    #[test]
    fn only_allowlisted_environment_names_can_cross_editor_boundary() {
        assert!(
            environment()
                .iter()
                .all(|(name, _)| ENVIRONMENT.iter().any(|allowed| name == allowed))
        );
        for denied in [
            "SERVICE_LASSO_API_TOKEN",
            "LASSO_OBSERVER_TOKEN",
            "AWS_SECRET_ACCESS_KEY",
            "EDITOR",
            "SSH_AUTH_SOCK",
            "LD_PRELOAD",
            "HTTP_PROXY",
        ] {
            assert!(!ENVIRONMENT.contains(&denied));
        }
    }
}
