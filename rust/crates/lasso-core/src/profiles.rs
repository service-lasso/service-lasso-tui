//! Shared metadata-only profiles. Credential values are never selected from config or persisted.
use crate::{AuthMode, Client, Error};
use serde::{
    Deserialize, Deserializer,
    de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor},
};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fmt,
    fs::File,
    io::Read,
    path::Path,
};

fn null_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}
// Match Go's profile JSON admission before its metadata-only struct decode:
// duplicate keys, depth/container/string bounds and trailing values are refused,
// while extension metadata is ignored and never rewritten.
struct Bounded(usize);
impl<'de> DeserializeSeed<'de> for Bounded {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        if self.0 > 16 {
            return Err(de::Error::custom("profile depth"));
        }
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Bounded {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("bounded profile metadata")
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<(), M::Error> {
        let mut keys = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if keys.len() >= 1024 || key.len() > 128 || !keys.insert(key) {
                return Err(de::Error::custom("profile object"));
            }
            map.next_value_seed(Bounded(self.0 + 1))?;
        }
        Ok(())
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<(), S::Error> {
        let mut count = 0;
        while seq.next_element_seed(Bounded(self.0 + 1))?.is_some() {
            count += 1;
            if count > 1024 {
                return Err(de::Error::custom("profile array"));
            }
        }
        Ok(())
    }
    fn visit_str<E: de::Error>(self, value: &str) -> Result<(), E> {
        if value.len() > 4096 {
            Err(E::custom("profile string"))
        } else {
            Ok(())
        }
    }
    fn visit_string<E: de::Error>(self, value: String) -> Result<(), E> {
        self.visit_str(&value)
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }
}
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionProfile {
    #[serde(default, deserialize_with = "null_default")]
    pub url: String,
    #[serde(default, deserialize_with = "null_default")]
    pub token_env: String,
    #[serde(default, deserialize_with = "null_default")]
    pub auth_mode: AuthMode,
    #[serde(default, deserialize_with = "null_default")]
    pub scopes: Vec<String>,
    #[serde(default, deserialize_with = "null_default")]
    pub theme: String,
    #[serde(default, deserialize_with = "null_default")]
    pub service_admin_origin: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileFile {
    #[serde(default, deserialize_with = "null_default")]
    default_profile: String,
    #[serde(default, deserialize_with = "null_default")]
    theme: String,
    #[serde(deserialize_with = "unique_profiles")]
    profiles: BTreeMap<String, ConnectionProfile>,
}
fn unique_profiles<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, ConnectionProfile>, D::Error> {
    struct Unique;
    impl<'de> Visitor<'de> for Unique {
        type Value = BTreeMap<String, ConnectionProfile>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("unique profiles")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut result = BTreeMap::new();
            while let Some((key, value)) =
                map.next_entry::<String, crate::wire::Object<ConnectionProfile>>()?
            {
                if result.len() >= 32 || result.insert(key, value.0).is_some() {
                    return Err(de::Error::custom("profile bounds"));
                }
            }
            Ok(result)
        }
    }
    d.deserialize_map(Unique)
}
#[derive(Default)]
pub struct ProfileOptions {
    pub interactive: bool,
    pub config_path: Option<String>,
    pub profile: Option<String>,
    pub api: Option<String>,
    pub token_env: Option<String>,
}
#[derive(Clone)]
pub struct ConnectionProfiles {
    profiles: BTreeMap<String, ConnectionProfile>,
    current: String,
    require_token: bool,
    stored: bool,
}
fn identifier(s: &str, limit: usize) -> bool {
    !s.is_empty()
        && s.len() <= limit
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}
pub fn token_variable(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && !s.contains(['\0', '='])
}

impl ConnectionProfiles {
    pub fn resolve(
        options: ProfileOptions,
        env: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, Error> {
        let setting = |key| {
            env(key)
                .map(|v| v.into_string().map_err(|_| Error::Configuration))
                .transpose()
        };
        let pick = |values: Vec<Option<String>>| {
            values
                .into_iter()
                .flatten()
                .map(|v| v.trim().to_owned())
                .find(|v| !v.is_empty())
        };
        let first = |explicit: Option<String>,
                     key,
                     fallback: Option<String>|
         -> Result<Option<String>, Error> {
            if let Some(value) = pick(vec![explicit]) {
                return Ok(Some(value));
            }
            Ok(pick(vec![setting(key)?, fallback]))
        };
        let path = first(
            options.config_path,
            "SERVICE_LASSO_CONNECTIONS_CONFIG",
            None,
        )?;
        let stored = path.is_some();
        let mut profiles = BTreeMap::new();
        let mut default = String::new();
        if let Some(path) = path {
            let mut bytes = vec![];
            File::open(Path::new(&path))
                .map_err(|_| Error::Configuration)?
                .take(1_048_577)
                .read_to_end(&mut bytes)
                .map_err(|_| Error::Configuration)?;
            if bytes.len() > 1_048_576 {
                return Err(Error::Configuration);
            }
            let mut decoder = serde_json::Deserializer::from_slice(&bytes);
            Bounded(0)
                .deserialize(&mut decoder)
                .map_err(|_| Error::Configuration)?;
            decoder.end().map_err(|_| Error::Configuration)?;
            let crate::wire::Object(config) =
                serde_json::from_slice::<crate::wire::Object<ProfileFile>>(&bytes)
                    .map_err(|_| Error::Configuration)?;
            if config.profiles.is_empty() || config.theme.len() > 4096 {
                return Err(Error::Configuration);
            }
            for (name, p) in &config.profiles {
                if !identifier(name, 80)
                    || (!p.token_env.is_empty() && !token_variable(&p.token_env))
                    || p.scopes.len() > 16
                    || p.scopes.iter().any(|s| s.len() > 4096)
                    || p.theme.len() > 4096
                    || p.service_admin_origin.len() > 4096
                {
                    return Err(Error::Configuration);
                }
                if !p.url.is_empty() {
                    Client::validate_target(&p.url, p.auth_mode, &p.scopes)?;
                }
            }
            profiles = config.profiles;
            default = config.default_profile;
        }
        let selected = first(options.profile, "SERVICE_LASSO_API_PROFILE", Some(default))?;
        let mut profile = match selected.as_ref() {
            Some(name) => profiles.get(name).cloned().ok_or(Error::Configuration)?,
            None => profiles.get("default").cloned().unwrap_or_default(),
        };
        profile.url = first(options.api, "SERVICE_LASSO_API_URL", Some(profile.url))?
            .unwrap_or_else(|| "http://127.0.0.1:17883".into());
        let token_env = first(
            options.token_env,
            "SERVICE_LASSO_API_TOKEN_ENV",
            Some(profile.token_env),
        )?;
        let require_token =
            token_env.is_some() || selected.is_some() || profile.auth_mode == AuthMode::OauthBearer;
        profile.token_env = token_env.unwrap_or_else(|| "SERVICE_LASSO_API_TOKEN".into());
        if !token_variable(&profile.token_env) {
            return Err(Error::Configuration);
        }
        if options.interactive && !stored {
            // Prefill only: setup still requires explicit OAuth before reading a credential.
            Client::validate_target(
                &profile.url,
                AuthMode::OauthBearer,
                &["service-lasso:read".into()],
            )?;
        } else {
            Client::validate_target(&profile.url, profile.auth_mode, &profile.scopes)?;
        }
        let current = selected.unwrap_or_else(|| "default".into());
        profiles.insert(current.clone(), profile);
        Ok(Self {
            profiles,
            current,
            require_token,
            stored,
        })
    }
    pub fn stored(&self) -> bool {
        self.stored
    }
    pub fn current(&self) -> &ConnectionProfile {
        &self.profiles[&self.current]
    }
    pub fn current_name(&self) -> &str {
        &self.current
    }
    pub fn require_token(&self) -> bool {
        self.require_token
    }
    pub fn names(&self) -> Vec<&str> {
        self.profiles.keys().map(String::as_str).collect()
    }
    pub fn next_profile(&mut self) -> Result<(), Error> {
        let names: Vec<_> = self.profiles.keys().cloned().collect();
        let index = names
            .iter()
            .position(|n| n == &self.current)
            .ok_or(Error::Configuration)?;
        let next = &names[(index + 1) % names.len()];
        let p = &self.profiles[next];
        if !token_variable(&p.token_env) {
            return Err(Error::Configuration);
        }
        Client::validate_target(&p.url, p.auth_mode, &p.scopes)?;
        self.current = next.clone();
        self.require_token = true;
        Ok(())
    }
}
