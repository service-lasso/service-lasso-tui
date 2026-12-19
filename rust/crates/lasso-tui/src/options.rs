use std::ffi::OsString;

pub const USAGE: &str =
    "service-lasso-tui-rs [--api http://127.0.0.1:17883] [--token-env NAME] [--no-mouse]
service-lasso-tui-rs --demo [--no-mouse]

Read-only Stack, Dashboard, Graph, service details and logs. Live mode reads SERVICE_LASSO_API_TOKEN by default.
Only numeric loopback HTTP endpoints with a port are accepted. No credentials in arguments.
1 Stack · 2 Dashboard · 3 Graph · d Details · 4 Logs
F5 refresh · Space pause · / filter · ? help · q quit";

pub struct Options {
    pub api: String,
    pub token_env: String,
    pub demo: bool,
    pub mouse: bool,
}

impl Options {
    pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Option<Self>, &'static str> {
        let mut api = None;
        let mut token_env = None;
        let mut demo = false;
        let mut mouse = true;
        let mut args = args.map(|arg| arg.into_string().map_err(|_| "Arguments must be Unicode."));
        while let Some(arg) = args.next() {
            match arg?.as_str() {
                "-h" | "--help" => return Ok(None),
                "--demo" if !demo => demo = true,
                "--no-mouse" if mouse => mouse = false,
                "--api" if api.is_none() => {
                    api = Some(args.next().ok_or("Missing API endpoint.")??)
                }
                "--token-env" if token_env.is_none() => {
                    let name = args.next().ok_or("Missing token variable name.")??;
                    if name.is_empty()
                        || !name.bytes().enumerate().all(|(i, b)| {
                            b == b'_' || b.is_ascii_alphabetic() || i > 0 && b.is_ascii_digit()
                        })
                    {
                        return Err("Invalid token variable name.");
                    }
                    token_env = Some(name);
                }
                _ => return Err("Unexpected or repeated argument. See --help."),
            }
        }
        if demo && (api.is_some() || token_env.is_some()) {
            return Err("Choose --demo or a live connection.");
        }
        Ok(Some(Self {
            api: api.unwrap_or_else(|| "http://127.0.0.1:17883".into()),
            token_env: token_env.unwrap_or_else(|| "SERVICE_LASSO_API_TOKEN".into()),
            demo,
            mouse,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Option<Options>, &'static str> {
        Options::parse(args.iter().map(OsString::from))
    }
    #[test]
    fn explicit_sources_and_private_errors() {
        let o = parse(&[]).unwrap().unwrap();
        assert!(!o.demo && o.mouse);
        assert_eq!(o.api, "http://127.0.0.1:17883");
        assert_eq!(o.token_env, "SERVICE_LASSO_API_TOKEN");
        let d = parse(&["--demo", "--no-mouse"]).unwrap().unwrap();
        assert!(d.demo && !d.mouse);
        for args in [
            &["--demo", "--api", "raw-private"][..],
            &["--token-env", "raw-private"],
            &["--token", "raw-private"],
            &["--api"],
            &["--demo", "--demo"],
        ] {
            assert!(!parse(args).err().unwrap().contains("raw-private"));
        }
    }
}
