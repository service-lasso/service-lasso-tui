use std::ffi::OsString;

pub const USAGE: &str =
    "service-lasso-tui-rs [--connect] [--api http://127.0.0.1:17883] [--token-env NAME] [--no-mouse]
service-lasso-tui-rs --demo [--no-mouse]
Both modes accept --view NAME, --focus and --still.
--version prints product build identity; -h/--help prints this usage.
An optional leading --rust is accepted. This executable never invokes Go.

Live targets use --api, then SERVICE_LASSO_API_URL, then http://127.0.0.1:17883.
Use --token-env or SERVICE_LASSO_API_TOKEN_ENV to require a token variable.
Otherwise use SERVICE_LASSO_API_TOKEN if set, or Core's local identity.
--connect (also --setup) requests interactive setup.
Only numeric loopback HTTP endpoints with a port are accepted. No credentials in arguments.
1 Stack · 2 Dashboard · 3 Graph · 4 Activity · 5 Catalog · 6 Infrastructure · 7 Admin
d Details · l Logs · s Start · x Stop · r Restart · F3 Operations · F6 Core
F5 refresh · Space pause · / filter · ? help · q quit";

pub enum Command {
    Run(Options),
    Help,
    Version,
}

pub const VERSION: &str = concat!(
    env!("SERVICE_LASSO_TUI_BUILD_VERSION"),
    " ",
    env!("SERVICE_LASSO_TUI_BUILD_REVISION")
);

impl Command {
    pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Self, &'static str> {
        let mut args = args.peekable();
        if args.peek().is_some_and(|arg| arg == "--rust") {
            args.next();
        }
        let args: Vec<_> = args.collect();
        match args.as_slice() {
            [arg] if arg == "--version" => Ok(Self::Version),
            [arg] if arg == "--help" || arg == "-h" => Ok(Self::Help),
            _ if args
                .iter()
                .any(|arg| arg == "--version" || arg == "--help" || arg == "-h") =>
            {
                Err("Use --help or --version alone.")
            }
            _ => Options::parse(args.into_iter()).map(Self::Run),
        }
    }
}

pub struct Options {
    pub api: String,
    pub token_env: String,
    pub demo: bool,
    pub connect: bool,
    pub require_token: bool,
    pub mouse: bool,
    pub view: char,
    pub focus: bool,
    pub still: bool,
}

impl Options {
    pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Self, &'static str> {
        Self::parse_with(args, |key| std::env::var_os(key))
    }

    fn parse_with(
        args: impl Iterator<Item = OsString>,
        env: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, &'static str> {
        let mut api = None;
        let mut connect = false;
        let mut token_env = None;
        let mut demo = false;
        let mut mouse = true;
        let (mut view, mut focus, mut still) = (None, false, false);
        let mut args = args.map(|arg| arg.into_string().map_err(|_| "Arguments must be Unicode."));
        while let Some(arg) = args.next() {
            match arg?.as_str() {
                "--connect" | "--setup" if !connect => connect = true,
                "--demo" if !demo => demo = true,
                "--no-mouse" if mouse => mouse = false,
                "--focus" if !focus => focus = true,
                "--still" if !still => still = true,
                "--view" if view.is_none() => {
                    let label = args
                        .next()
                        .ok_or("Missing view name.")??
                        .to_ascii_lowercase();
                    let index = [
                        "stack",
                        "dashboard",
                        "graph",
                        "activity",
                        "catalog",
                        "infrastructure",
                        "administration",
                    ]
                    .iter()
                    .position(|v| *v == label)
                    .ok_or("Unknown workspace.")?;
                    view = Some((b'1' + index as u8) as char);
                }
                "--api" if api.is_none() => {
                    api = Some(args.next().ok_or("Missing API endpoint.")??)
                }
                "--token-env" if token_env.is_none() => {
                    token_env = Some(args.next().ok_or("Missing token variable name.")??);
                }
                _ => return Err("Unexpected or repeated argument. See --help."),
            }
        }
        let setting = |key: &str| -> Result<Option<String>, &'static str> {
            env(key)
                .map(|v| {
                    v.into_string()
                        .map_err(|_| "Connection settings must be Unicode.")
                })
                .transpose()
        };
        if !demo {
            if api.is_none() {
                api = setting("SERVICE_LASSO_API_URL")?
            }
            if token_env.is_none() {
                token_env = setting("SERVICE_LASSO_API_TOKEN_ENV")?
            }
        }
        let require_token = token_env.is_some();
        let explicit_api = api.is_some();
        let options = Self {
            api: api.unwrap_or_else(|| "http://127.0.0.1:17883".into()),
            token_env: token_env.unwrap_or_else(|| "SERVICE_LASSO_API_TOKEN".into()),
            require_token,
            connect,
            demo,
            mouse,
            view: view.unwrap_or('1'),
            focus,
            still,
        };
        if demo && (explicit_api || options.require_token || options.connect) {
            return Err("Choose --demo or a live connection.");
        }
        if options.token_env.is_empty()
            || !options
                .token_env
                .bytes()
                .enumerate()
                .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || i > 0 && b.is_ascii_digit())
        {
            return Err("Invalid token variable name.");
        }
        // Keep malformed URLs and embedded credentials off the setup screen.
        if !demo {
            lasso_core::Client::local_address(&options.api).map_err(lasso_core::connection_hint)?;
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Options, &'static str> {
        Options::parse_with(args.iter().map(OsString::from), |_| None)
    }
    #[test]
    fn live_options_precedence_and_isolation() {
        let env = |s: &str| {
            Some(OsString::from(match s {
                "SERVICE_LASSO_API_URL" => "http://127.0.0.1:17884",
                "SERVICE_LASSO_API_TOKEN_ENV" => "MY_ENV",
                _ => panic!("unexpected environment read"),
            }))
        };
        let args = |v: Vec<&str>| {
            v.into_iter()
                .map(OsString::from)
                .collect::<Vec<_>>()
                .into_iter()
        };
        let a = Options::parse_with(args(vec!["--connect"]), env).unwrap();
        assert_eq!(a.api, "http://127.0.0.1:17884");
        assert_eq!(a.token_env, "MY_ENV");
        assert!(a.connect && a.require_token);
        let b = Options::parse_with(
            args(vec![
                "--api",
                "http://[::1]:80",
                "--token-env",
                "LOCAL",
                "--setup",
            ]),
            |_| panic!(),
        )
        .unwrap();
        assert_eq!(b.api, "http://[::1]:80");
        assert_eq!(b.token_env, "LOCAL");
        assert!(b.require_token && b.connect);
        let d = Options::parse_with(args(vec!["--demo"]), |_| panic!()).unwrap();
        assert!(d.demo && !d.require_token);
        assert!(Options::parse_with(args(vec![]), |_| Some("invalid".into())).is_err());
    }
    #[test]
    fn explicit_sources_and_private_errors() {
        let o = parse(&[]).unwrap();
        assert!(!o.demo && o.mouse);
        assert_eq!(o.api, "http://127.0.0.1:17883");
        assert_eq!(o.token_env, "SERVICE_LASSO_API_TOKEN");
        let d = parse(&["--demo", "--no-mouse"]).unwrap();
        assert!(d.demo && !d.mouse);
        for args in [
            &["--demo", "--api", "raw-private"][..],
            &["--token-env", "raw-private"],
            &["--token", "raw-private"],
            &["--api"],
            &["--api", "http://raw-private@127.0.0.1:8080"],
            &["--demo", "--connect"],
            &["--connect", "--setup"],
            &["--demo", "--demo"],
        ] {
            assert!(!parse(args).err().unwrap().contains("raw-private"));
        }
    }
}
