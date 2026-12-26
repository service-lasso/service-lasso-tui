//! Flat public scalar YAML projection, with no aliases or private collection values.
use super::{ConfigBatch, ConfigForm, FieldKind, private_json::same};
use crate::Error;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yaml_rust2::{
    parser::{Event, Parser, Tag},
    scanner::TScalarStyle,
};
type Result<T> = std::result::Result<T, Error>;
fn bad<T>() -> Result<T> {
    Err(Error::Configuration)
}
fn integer(text: &str) -> Option<i64> {
    let clean = text.replace('_', "");
    let (negative, digits) = if let Some(s) = clean.strip_prefix('-') {
        (true, s)
    } else {
        (false, clean.strip_prefix('+').unwrap_or(&clean))
    };
    let (base, digits) = if let Some(s) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        (16, s)
    } else if let Some(s) = digits
        .strip_prefix("0b")
        .or_else(|| digits.strip_prefix("0B"))
    {
        (2, s)
    } else if let Some(s) = digits
        .strip_prefix("0o")
        .or_else(|| digits.strip_prefix("0O"))
    {
        (8, s)
    } else if digits.len() > 1 && digits.starts_with('0') {
        (8, &digits[1..])
    } else {
        (10, digits)
    };
    let n = i128::from_str_radix(digits, base).ok()?;
    let n = if negative { -n } else { n };
    i64::try_from(n).ok()
}
fn timestamp(text: &str) -> bool {
    if text.len() < 6
        || !text.as_bytes()[..4].iter().all(u8::is_ascii_digit)
        || text.as_bytes()[4] != b'-'
    {
        return false;
    }
    if chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
        || chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f").is_ok()
    {
        return true;
    }
    let text = text.replace('t', "T");
    let text = if let Some(p) = text.strip_suffix('Z') {
        format!("{p}+00:00")
    } else {
        text
    };
    chrono::DateTime::parse_from_str(&text, "%Y-%m-%dT%H:%M:%S%.f%:z").is_ok()
}
fn scalar(text: String, style: TScalarStyle, tag: Option<Tag>) -> Result<Value> {
    let explicit = match tag {
        Some(t)
            if t.handle == "tag:yaml.org,2002:"
                && matches!(t.suffix.as_str(), "str" | "int" | "bool" | "null") =>
        {
            Some(t.suffix)
        }
        Some(_) => return bad(),
        None => None,
    };
    if explicit.as_deref() == Some("str") || explicit.is_none() && style != TScalarStyle::Plain {
        return Ok(Value::String(text));
    }
    let resolved = match text.as_str() {
        "" | "~" | "null" | "Null" | "NULL" => Some(("null", Value::Null)),
        "true" | "True" | "TRUE" => Some(("bool", json!(true))),
        "false" | "False" | "FALSE" => Some(("bool", json!(false))),
        _ => None,
    };
    if let Some((kind, value)) = resolved {
        if explicit.as_deref().is_none_or(|t| t == kind) {
            return Ok(value);
        }
        return bad();
    }
    if text
        .as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-'))
    {
        if explicit.is_none() && timestamp(&text) {
            return bad();
        }
        if let Some(n) = integer(&text) {
            if n.unsigned_abs() > 9_007_199_254_740_991
                || explicit.as_deref().is_some_and(|t| t != "int")
            {
                return bad();
            }
            return Ok(json!(n));
        }
    }
    if explicit.is_some() {
        return bad();
    }
    let clean = text.replace('_', "");
    if text
        .as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.'))
        && (clean.parse::<f64>().is_ok_and(f64::is_finite)
            || matches!(
                clean.to_ascii_lowercase().as_str(),
                ".inf" | "+.inf" | "-.inf" | ".nan"
            ))
    {
        return bad();
    }
    Ok(Value::String(text))
}
fn value(events: &mut impl Iterator<Item = Event>, first: Event) -> Result<Value> {
    match first {
        Event::Scalar(s, style, 0, tag) => scalar(s, style, tag),
        Event::SequenceStart(0, _) => {
            let mut values = vec![];
            for event in events.by_ref() {
                match event {
                    Event::SequenceEnd => return Ok(Value::Array(values)),
                    Event::Scalar(s, style, 0, tag) => {
                        let v = scalar(s, style, tag)?;
                        if !v.is_string() {
                            return bad();
                        }
                        values.push(v)
                    }
                    _ => return bad(),
                }
            }
            bad()
        }
        _ => bad(),
    }
}
fn document(bytes: &[u8]) -> Result<BTreeMap<String, Value>> {
    if bytes.len() > 65536 {
        return bad();
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Error::Configuration)?;
    let mut parser = Parser::new_from_str(text);
    let mut events = vec![];
    loop {
        let event = parser.next_token().map_err(|_| Error::Configuration)?.0;
        let done = event == Event::StreamEnd;
        events.push(event);
        if events.len() > 8192 {
            return bad();
        }
        if done {
            break;
        }
    }
    let mut events = events.into_iter();
    if events.next() != Some(Event::StreamStart)
        || events.next() != Some(Event::DocumentStart)
        || !matches!(events.next(), Some(Event::MappingStart(..)))
    {
        return bad();
    }
    let mut values = BTreeMap::new();
    loop {
        match events.next() {
            Some(Event::MappingEnd) => break,
            Some(Event::Scalar(s, style, _, tag)) => {
                let Value::String(key) = scalar(s, style, tag)? else {
                    return bad();
                };
                let first = events.next().ok_or(Error::Configuration)?;
                let v = value(&mut events, first)?;
                if values.insert(key, v).is_some() {
                    return bad();
                }
            }
            _ => return bad(),
        }
    }
    if events.next() != Some(Event::DocumentEnd)
        || events.next() != Some(Event::StreamEnd)
        || events.next().is_some()
    {
        return bad();
    }
    Ok(values)
}
impl ConfigForm {
    fn projection_fields(&self) -> BTreeMap<&str, &super::ConfigField> {
        self.fields()
            .iter()
            .filter(|f| {
                matches!(
                    f.kind(),
                    FieldKind::Boolean
                        | FieldKind::Integer
                        | FieldKind::String
                        | FieldKind::Enum
                        | FieldKind::StringArray
                ) && f.editable_scalar()
                    && (f.accepts_scalar(f.value()) || f.accepts_scalar(None))
            })
            .map(|f| (f.selector(), f))
            .collect()
    }
    pub fn external_scalar_yaml(&self, staged: &[u8]) -> Result<Vec<u8>> {
        let ops: Vec<Value> = serde_json::from_slice(staged).map_err(|_| Error::Configuration)?;
        if !ops.is_empty() {
            self.parse_batch(staged)?;
        }
        let mut out = String::new();
        for (selector, field) in self.projection_fields() {
            let mut v = field
                .value()
                .map(|v| v.private_value())
                .unwrap_or(Value::Null);
            for op in &ops {
                if op["selector"] == selector {
                    v = if op["op"] == "unset" {
                        Value::Null
                    } else {
                        op["value"].clone()
                    };
                }
            }
            if field.kind() == FieldKind::Integer
                && let Some(n) = v.as_f64()
            {
                v = json!(n as i64)
            }
            out.push_str(selector);
            out.push_str(": ");
            out.push_str(&v.to_string());
            out.push('\n');
        }
        if out.is_empty() {
            out.push_str("{}\n")
        }
        if out.len() > 65536 {
            return bad();
        }
        Ok(out.into_bytes())
    }
    pub fn parse_external_scalar_yaml(&self, bytes: &[u8]) -> Result<Option<ConfigBatch>> {
        let mut values = document(bytes)?;
        let fields = self.projection_fields();
        if values.len() != fields.len() {
            return bad();
        }
        let mut edits = vec![];
        for (selector, field) in fields {
            let value = values.remove(selector).ok_or(Error::Configuration)?;
            if value.is_null() {
                if !field.accepts_scalar(None) {
                    return bad();
                }
            } else {
                field.parse_scalar(value.to_string().as_bytes())?;
            }
            let old = field
                .value()
                .map(|v| v.private_value())
                .unwrap_or(Value::Null);
            if !same(&old, &value) {
                edits.push(if value.is_null() {
                    json!({"op":"unset","selector":selector})
                } else {
                    json!({"op":"set","selector":selector,"value":value})
                });
            }
        }
        if edits.is_empty() {
            Ok(None)
        } else {
            self.parse_batch(
                serde_json::to_vec(&edits)
                    .map_err(|_| Error::Configuration)?
                    .as_slice(),
            )
            .map(Some)
        }
    }
}
