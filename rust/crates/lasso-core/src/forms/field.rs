//! Go operator/v2 field constraints, without public Debug/Serialize of private values.
use crate::{
    Availability, Error,
    wire::{self, Object, object, text},
};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Number, Value, json};
use std::collections::HashSet;
const SAFE: f64 = 9_007_199_254_740_991.;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Boolean,
    Integer,
    Number,
    String,
    Enum,
    StringArray,
    LogicalHandle,
    FileEntry,
    TemplateEntry,
    RootEntry,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Count(u32);
impl<'de> Deserialize<'de> for Count {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = Number::deserialize(d)?
            .as_f64()
            .ok_or_else(|| de::Error::custom("invalid count"))?;
        if n.is_finite() && n.fract() == 0. && (0. ..=u32::MAX as f64).contains(&n) {
            Ok(Self(n as u32))
        } else {
            Err(de::Error::custom("invalid count"))
        }
    }
}
#[derive(Clone, PartialEq, Eq, Default)]
enum Present<T> {
    #[default]
    Missing,
    Value(T),
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Present<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::deserialize(d).map(Self::Value)
    }
}
macro_rules! dto {($vis:vis $name:ident {$($field:ident:$typ:ty),* $(,)?})=>{
 #[derive(Clone,PartialEq,Deserialize)]
 #[serde(rename_all="camelCase",deny_unknown_fields)]
 $vis struct $name {$($field:$typ),*}
};}
dto!(pub(super) Empty {});
dto!(pub(super) Range {
    minimum: Number,
    maximum: Number
});
dto!(pub(super) TextLimit { max_bytes: Count });
dto!(pub(super) Choices{values:Vec<String>});
dto!(pub(super) ArrayLimit {
    max_items: Count,
    max_item_bytes: Count,
    unique: bool
});
dto!(pub(super) Handle {
    catalog_revision: String
});
#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CatalogLimit {
    catalog_revision: String,
    max_entries: Count,
    #[serde(default)]
    max_content_bytes: Present<Count>,
}
#[derive(Clone, PartialEq)]
pub(super) enum Constraints {
    Empty(Empty),
    Range(Range),
    Text(TextLimit),
    Choices(Choices),
    Array(ArrayLimit),
    Handle(Handle),
    Catalog(CatalogLimit),
}
impl<'de> Deserialize<'de> for Constraints {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Empty(Object<Empty>),
            Range(Object<Range>),
            Text(Object<TextLimit>),
            Choices(Object<Choices>),
            Array(Object<ArrayLimit>),
            Handle(Object<Handle>),
            Catalog(Object<CatalogLimit>),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Empty(v) => Self::Empty(v.0),
            Raw::Range(v) => Self::Range(v.0),
            Raw::Text(v) => Self::Text(v.0),
            Raw::Choices(v) => Self::Choices(v.0),
            Raw::Array(v) => Self::Array(v.0),
            Raw::Handle(v) => Self::Handle(v.0),
            Raw::Catalog(v) => Self::Catalog(v.0),
        })
    }
}
dto!(pub FileEntry {
    target_handle: String,
    content: String
});
dto!(pub TemplateEntry {
    source_handle: String,
    target_handle: String
});
dto!(pub RootEntry {
    label: String,
    mode: String,
    hidden: bool,
    protected: bool,
    path_handle: String
});
/// Private values require an explicit request/editor projection.
/// ```compile_fail
/// fn diagnostic(value: lasso_core::forms::ConfigValue) { let _ = format!("{value:?}"); }
/// ```
/// ```compile_fail
/// fn receipt(value: lasso_core::forms::ConfigValue) { let _ = serde_json::to_string(&value); }
/// ```
#[derive(Clone, PartialEq)]
pub enum ConfigValue {
    Boolean(bool),
    Number(Number),
    String(String),
    Strings(Vec<String>),
    File(FileEntry),
    Template(TemplateEntry),
    Root(RootEntry),
}
impl<'de> Deserialize<'de> for ConfigValue {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Boolean(bool),
            Number(Number),
            String(String),
            Strings(Vec<String>),
            File(Object<FileEntry>),
            Template(Object<TemplateEntry>),
            Root(Object<RootEntry>),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Boolean(v) => Self::Boolean(v),
            Raw::Number(v) => Self::Number(v),
            Raw::String(v) => Self::String(v),
            Raw::Strings(v) => Self::Strings(v),
            Raw::File(v) => Self::File(v.0),
            Raw::Template(v) => Self::Template(v.0),
            Raw::Root(v) => Self::Root(v.0),
        })
    }
}
impl ConfigValue {
    pub(super) fn target(&self) -> Option<&str> {
        match self {
            Self::File(v) => Some(&v.target_handle),
            Self::Template(v) => Some(&v.target_handle),
            Self::Root(v) => Some(&v.path_handle),
            _ => None,
        }
    }
    pub(super) fn source(&self) -> Option<&str> {
        if let Self::Template(v) = self {
            Some(&v.source_handle)
        } else {
            None
        }
    }
    /// Explicit private request/editor projection, never a receipt or diagnostic.
    pub fn private_value(&self) -> Value {
        match self {
            Self::Boolean(v) => json!(v),
            Self::Number(v) => json!(v),
            Self::String(v) => json!(v),
            Self::Strings(v) => json!(v),
            Self::File(v) => json!({"targetHandle":v.target_handle,"content":v.content}),
            Self::Template(v) => {
                json!({"sourceHandle":v.source_handle,"targetHandle":v.target_handle})
            }
            Self::Root(v) => {
                json!({"label":v.label,"mode":v.mode,"hidden":v.hidden,"protected":v.protected,"pathHandle":v.path_handle})
            }
        }
    }
}
fn content(s: &str, max: usize) -> bool {
    s.len() <= max
        && s.chars()
            .all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
}
fn integer(n: &Number) -> Option<f64> {
    let n = n.as_f64()?;
    (n.is_finite() && n.fract() == 0. && (-SAFE..=SAFE).contains(&n)).then_some(n)
}
impl Constraints {
    pub(super) fn catalog_meta(&self) -> Option<(&str, u32)> {
        if let Self::Catalog(c) = self {
            Some((&c.catalog_revision, c.max_entries.0))
        } else {
            None
        }
    }
    pub(super) fn private_json(&self) -> Value {
        match self {
            Self::Empty(_) => json!({}),
            Self::Range(c) => json!({"minimum":c.minimum,"maximum":c.maximum}),
            Self::Text(c) => json!({"maxBytes":c.max_bytes.0}),
            Self::Choices(c) => json!({"values":c.values}),
            Self::Array(c) => {
                json!({"maxItems":c.max_items.0,"maxItemBytes":c.max_item_bytes.0,"unique":c.unique})
            }
            Self::Handle(c) => json!({"catalogRevision":c.catalog_revision}),
            Self::Catalog(c) => {
                let mut value =
                    json!({"catalogRevision":c.catalog_revision,"maxEntries":c.max_entries.0});
                if let Present::Value(n) = c.max_content_bytes {
                    value["maxContentBytes"] = json!(n.0)
                }
                value
            }
        }
    }
    pub(super) fn admits(&self, kind: FieldKind, value: Option<&ConfigValue>) -> bool {
        use ConfigValue as V;
        use FieldKind as K;
        match (kind, self) {
            (K::Boolean, Self::Empty(_)) => value.is_none_or(|v| matches!(v, V::Boolean(_))),
            (K::Integer | K::Number, Self::Range(r)) => {
                let pair = if kind == K::Integer {
                    integer(&r.minimum).zip(integer(&r.maximum))
                } else {
                    r.minimum
                        .as_f64()
                        .zip(r.maximum.as_f64())
                        .filter(|(a, b)| a.is_finite() && b.is_finite())
                };
                let Some((min, max)) = pair else { return false };
                min <= max
                    && value.is_none_or(|v| {
                        if let V::Number(n) = v {
                            let n = if kind == K::Integer {
                                integer(n)
                            } else {
                                n.as_f64().filter(|v| v.is_finite())
                            };
                            n.is_some_and(|n| (min..=max).contains(&n))
                        } else {
                            false
                        }
                    })
            }
            (K::String, Self::Text(c)) => {
                c.max_bytes.0 <= 4096
                    && value
                        .is_none_or(|v| matches!(v,V::String(s) if text(s,c.max_bytes.0 as usize)))
            }
            (K::Enum, Self::Choices(c)) => {
                let mut seen = HashSet::new();
                !c.values.is_empty()
                    && c.values.len() <= 32
                    && c.values.iter().all(|s| text(s, 4096) && seen.insert(s))
                    && value.is_none_or(|v| matches!(v,V::String(s) if c.values.contains(s)))
            }
            (K::StringArray, Self::Array(c)) => {
                c.max_items.0 <= 128
                    && c.max_item_bytes.0 <= 4096
                    && value.is_none_or(|v| {
                        if let V::Strings(items) = v {
                            let mut seen = HashSet::new();
                            items.len() <= c.max_items.0 as usize
                                && items.iter().all(|s| {
                                    text(s, c.max_item_bytes.0 as usize)
                                        && (!c.unique || seen.insert(s))
                                })
                        } else {
                            false
                        }
                    })
            }
            (K::LogicalHandle, Self::Handle(c)) => {
                wire::id(&c.catalog_revision)
                    && value.is_none_or(|v| matches!(v,V::String(s) if wire::id(s)))
            }
            (K::FileEntry | K::TemplateEntry | K::RootEntry, Self::Catalog(c)) => {
                if !wire::id(&c.catalog_revision) || c.max_entries.0 > 128 {
                    return false;
                }
                let max = match (&c.max_content_bytes, kind) {
                    (Present::Missing, K::FileEntry) => 32768,
                    (Present::Value(n), K::FileEntry) if n.0 <= 32768 => n.0 as usize,
                    (Present::Missing, _) => 0,
                    _ => return false,
                };
                value.is_none_or(|v| match (kind, v) {
                    (K::FileEntry, V::File(v)) => {
                        wire::id(&v.target_handle) && content(&v.content, max)
                    }
                    (K::TemplateEntry, V::Template(v)) => {
                        wire::id(&v.source_handle) && wire::id(&v.target_handle)
                    }
                    (K::RootEntry, V::Root(v)) => {
                        text(&v.label, 256)
                            && matches!(v.mode.as_str(), "read-only" | "read-write")
                            && wire::id(&v.path_handle)
                    }
                    _ => false,
                })
            }
            _ => false,
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawField {
    selector: String,
    #[serde(rename = "type")]
    kind: FieldKind,
    #[serde(deserialize_with = "Option::deserialize")]
    value: Option<ConfigValue>,
    constraints: Constraints,
    readonly: bool,
    availability: Availability,
}
/// Validated metadata, not a mutation grant. Values intentionally lack Debug/Serialize.
#[derive(Clone)]
pub struct ConfigField(RawField);
impl<'de> Deserialize<'de> for ConfigField {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r: RawField = object(d)?;
        if r.constraints.private_json().to_string().len() > 8192
            || r.value
                .as_ref()
                .is_some_and(|v| v.private_value().to_string().len() > 65_536)
            || r.selector.is_empty()
            || !text(&r.selector, 128)
            || (!r.availability.available && r.value.is_some())
            || !r.constraints.admits(r.kind, r.value.as_ref())
        {
            return Err(de::Error::custom("invalid form field"));
        }
        Ok(Self(r))
    }
}
fn scalar(selector: &str) -> Option<(FieldKind, bool, f64)> {
    use FieldKind as K;
    Some(match selector {
        "enabled"
        | "autostart"
        | "monitoring.enabled"
        | "restartPolicy.enabled"
        | "restartPolicy.onCrash"
        | "restartPolicy.onUnhealthy"
        | "updates.enabled"
        | "files.enabled" => (K::Boolean, true, 0.),
        "serviceorder" => (K::Integer, true, -SAFE),
        "monitoring.intervalSeconds" | "monitoring.unhealthyThreshold" => (K::Integer, true, 1.),
        "monitoring.startupGraceSeconds"
        | "restartPolicy.maxAttempts"
        | "restartPolicy.backoffSeconds" => (K::Integer, true, 0.),
        "updates.checkIntervalSeconds" => (K::Integer, true, 60.),
        "updates.mode" | "updates.runningService" => (K::Enum, true, 0.),
        "updates.track" | "updates.installWindow.timezone" => (K::String, true, 0.),
        "updates.installWindow.start" | "updates.installWindow.end" => (K::String, false, 0.),
        "updates.installWindow.days" => (K::StringArray, true, 0.),
        _ => return None,
    })
}
fn source_value(selector: &str, value: &ConfigValue, minimum: f64) -> bool {
    match value {
        ConfigValue::Number(n) if integer(n).is_none_or(|n| n < minimum) => return false,
        ConfigValue::String(s) => match selector {
            "updates.mode" => {
                return matches!(s.as_str(), "disabled" | "notify" | "download" | "install");
            }
            "updates.runningService" => {
                return matches!(
                    s.as_str(),
                    "skip" | "require-stopped" | "stop-start" | "restart"
                );
            }
            "updates.track" => return !s.trim().is_empty(),
            "updates.installWindow.start" | "updates.installWindow.end" => {
                return s.len() == 5
                    && [0, 1, 3, 4]
                        .iter()
                        .all(|&i| s.as_bytes()[i].is_ascii_digit())
                    && s.as_bytes()[2] == b':'
                    && s[..2].parse::<u8>().is_ok_and(|v| v < 24)
                    && s[3..].parse::<u8>().is_ok_and(|v| v < 60);
            }
            _ => {}
        },
        ConfigValue::Strings(items) if selector == "updates.installWindow.days" => {
            let mut seen = HashSet::new();
            return items.iter().all(|s| {
                matches!(
                    s.as_str(),
                    "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun"
                ) && seen.insert(s)
            });
        }
        _ => {}
    }
    true
}
impl ConfigField {
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > 262_144 || !super::numbers::admitted(bytes) {
            return Err(Error::InvalidResponse);
        }
        serde_json::from_slice::<Self>(bytes).map_err(|_| Error::InvalidResponse)
    }
    pub(super) fn same_constraints(&self, c: &Constraints) -> bool {
        &self.0.constraints == c
    }
    pub(super) fn accepts_entry(&self, value: &ConfigValue) -> bool {
        !self.0.readonly
            && self.0.availability.available
            && self.0.constraints.admits(self.0.kind, Some(value))
    }
    pub fn selector(&self) -> &str {
        &self.0.selector
    }
    pub fn kind(&self) -> FieldKind {
        self.0.kind
    }
    pub fn readonly(&self) -> bool {
        self.0.readonly
    }
    pub fn availability(&self) -> &Availability {
        &self.0.availability
    }
    pub fn value(&self) -> Option<&ConfigValue> {
        self.0.value.as_ref()
    }
    pub fn choices(&self) -> Option<&[String]> {
        match &self.0.constraints {
            Constraints::Choices(c) => Some(&c.values),
            _ => None,
        }
    }
    pub fn editable_scalar(&self) -> bool {
        !self.0.readonly
            && self.0.availability.available
            && scalar(&self.0.selector).is_some_and(|(kind, _, _)| kind == self.0.kind)
    }
    pub fn accepts_scalar(&self, value: Option<&ConfigValue>) -> bool {
        if !self.editable_scalar() {
            return false;
        }
        let Some((_, optional, min)) = scalar(&self.0.selector) else {
            return false;
        };
        match value {
            None => optional,
            Some(v) => {
                self.0.constraints.admits(self.0.kind, Some(v))
                    && source_value(&self.0.selector, v, min)
            }
        }
    }
    pub fn parse_scalar(&self, bytes: &[u8]) -> Result<ConfigValue, Error> {
        if bytes.len() > 65_536 || !super::numbers::admitted(bytes) {
            return Err(Error::Configuration);
        }
        let value: ConfigValue = serde_json::from_slice(bytes).map_err(|_| Error::Configuration)?;
        if self.accepts_scalar(Some(&value)) {
            Ok(value)
        } else {
            Err(Error::Configuration)
        }
    }
}
