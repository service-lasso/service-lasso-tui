//! Bounded private JSON with duplicate/reserved keys preserved as refusals.
use crate::Error;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Number, Value};
use std::fmt;
struct Strict(Value);
fn key(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && !matches!(s, "__proto__" | "prototype" | "constructor")
}
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Strict;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("bounded private JSON")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Strict, E> {
                Ok(Strict(Value::Bool(v)))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Strict, E> {
                Ok(Strict(Value::Number(v.into())))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Strict, E> {
                Ok(Strict(Value::Number(v.into())))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Strict, E> {
                Number::from_f64(v)
                    .map(|n| Strict(Value::Number(n)))
                    .ok_or_else(|| E::custom("invalid private number"))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Strict, E> {
                if v.len() > 4096 {
                    return Err(E::custom("private string limit"));
                }
                Ok(Strict(Value::String(v.into())))
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Strict, E> {
                self.visit_str(&v)
            }
            fn visit_unit<E: de::Error>(self) -> Result<Strict, E> {
                Ok(Strict(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
                let mut values = Vec::new();
                while let Some(Strict(v)) = seq.next_element()? {
                    if values.len() >= 8192 {
                        return Err(de::Error::custom("private container limit"));
                    }
                    values.push(v);
                }
                Ok(Strict(Value::Array(values)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
                let mut values = Map::new();
                while let Some(k) = map.next_key::<String>()? {
                    if !key(&k) || values.contains_key(&k) {
                        return Err(de::Error::custom("invalid private key"));
                    }
                    let Strict(value) = map.next_value()?;
                    values.insert(k, value);
                }
                Ok(Strict(Value::Object(values)))
            }
        }
        d.deserialize_any(Read)
    }
}
fn bounded(v: &Value, depth: usize, count: &mut usize) -> bool {
    *count += 1;
    if depth > 16 || *count > 8192 {
        return false;
    }
    match v {
        Value::Array(a) => a.iter().all(|v| bounded(v, depth + 1, count)),
        Value::Object(o) => o.values().all(|v| bounded(v, depth + 1, count)),
        _ => true,
    }
}
pub(super) fn parse(bytes: &[u8], maximum: usize) -> Result<Value, Error> {
    if bytes.is_empty() || bytes.len() > maximum || !super::numbers::admitted(bytes) {
        return Err(Error::Configuration);
    }
    let Strict(value) = serde_json::from_slice(bytes).map_err(|_| Error::Configuration)?;
    if !bounded(&value, 0, &mut 0) {
        return Err(Error::Configuration);
    }
    Ok(value)
}
pub(super) fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

pub(super) fn optional<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Ok(Option::<Strict>::deserialize(d)?.map(|v| v.0))
}
