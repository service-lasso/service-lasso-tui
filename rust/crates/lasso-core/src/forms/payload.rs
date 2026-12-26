//! Declared action payload topology is admitted from a fetched schema, never inferred.
use super::private_json::{parse, same};
use crate::{
    Error,
    wire::{self, rows},
};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Number, Value};
use std::collections::BTreeMap;
const SAFE: f64 = 9_007_199_254_740_991.;
const TYPES: [&str; 7] = [
    "string", "boolean", "integer", "number", "object", "array", "null",
];
#[derive(Clone, Copy)]
struct Index(usize);
impl<'de> Deserialize<'de> for Index {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let number = Number::deserialize(d)?
            .as_f64()
            .ok_or_else(|| de::Error::custom("invalid node index"))?;
        if number.fract() != 0. || !(0. ..=SAFE).contains(&number) {
            return Err(de::Error::custom("invalid node index"));
        }
        Ok(Self(number as usize))
    }
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Edge {
    name: String,
    node: Index,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: Index,
    types: Vec<String>,
    constraints: BTreeMap<String, Value>,
    #[serde(deserialize_with = "rows")]
    properties: Vec<Edge>,
    required: Vec<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    items: Option<Index>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    root: Index,
    #[serde(deserialize_with = "rows")]
    nodes: Vec<Node>,
}
#[derive(Clone)]
struct Limits {
    minimum: Option<f64>,
    maximum: Option<f64>,
    min_length: Option<f64>,
    max_length: Option<f64>,
    min_items: Option<f64>,
    max_items: Option<f64>,
    choices: Option<Vec<Value>>,
}
impl Node {
    fn has(&self, kind: &str) -> bool {
        self.types.iter().any(|s| s == kind)
    }
    fn limits(&self) -> Option<Limits> {
        let mut c = Limits {
            minimum: None,
            maximum: None,
            min_length: None,
            max_length: None,
            min_items: None,
            max_items: None,
            choices: None,
        };
        if self.has("string") {
            c.min_length = Some(0.);
            c.max_length = Some(4096.);
        }
        if self.has("number") || self.has("integer") {
            c.minimum = Some(-SAFE);
            c.maximum = Some(SAFE);
        }
        if self.has("array") {
            c.min_items = Some(0.);
            c.max_items = Some(128.);
        }
        let mut additional = false;
        for (key, value) in &self.constraints {
            match key.as_str() {
                "enum" => {
                    let values = value.as_array()?;
                    if values.is_empty() || values.len() > 32 {
                        return None;
                    }
                    c.choices = Some(values.clone());
                }
                "minimum" | "maximum" => {
                    c.minimum?;
                    let n = value.as_f64()?;
                    if !n.is_finite() || n.abs() > SAFE {
                        return None;
                    }
                    if key == "minimum" {
                        c.minimum = Some(n)
                    } else {
                        c.maximum = Some(n)
                    }
                }
                "minLength" | "maxLength" | "minItems" | "maxItems" => {
                    let n = value.as_f64()?;
                    if !n.is_finite() || n.fract() != 0. || !(0. ..=SAFE).contains(&n) {
                        return None;
                    }
                    match key.as_str() {
                        "minLength" if c.min_length.is_some() => c.min_length = Some(n),
                        "maxLength" if c.max_length.is_some() => c.max_length = Some(n),
                        "minItems" if c.min_items.is_some() => c.min_items = Some(n),
                        "maxItems" if c.max_items.is_some() => c.max_items = Some(n),
                        _ => return None,
                    }
                }
                "additionalProperties" => {
                    if !self.has("object") || value != &Value::Bool(false) {
                        return None;
                    }
                    additional = true;
                }
                _ => return None,
            }
        }
        if self.has("object") && !additional {
            return None;
        }
        if c.minimum.zip(c.maximum).is_some_and(|(a, b)| {
            a > b || !self.has("number") && (a.fract() != 0. || b.fract() != 0.)
        }) || c.min_length.zip(c.max_length).is_some_and(|(a, b)| a > b)
            || c.min_items
                .zip(c.max_items)
                .is_some_and(|(a, b)| a > b || b > 128.)
        {
            return None;
        }
        Some(c)
    }
}
/// Private payload content is available only through an explicit request projection.
/// ```compile_fail
/// fn diagnostic(value: lasso_core::forms::DeclaredPayload) { let _ = format!("{value:?}"); }
/// ```
/// ```compile_fail
/// fn receipt(value: lasso_core::forms::DeclaredPayload) { let _ = serde_json::to_string(&value); }
/// ```
#[derive(Clone)]
pub struct DeclaredPayload(Value);
impl DeclaredPayload {
    pub fn private_value(&self) -> &Value {
        &self.0
    }
}
/// Source-owned flat schema, with one admitted preordered tree and closed constraints.
#[derive(Clone)]
pub struct PayloadSchema {
    table: Table,
    limits: Vec<Limits>,
}
impl PayloadSchema {
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let value = parse(bytes, 262_144)?;
        if !value.is_object() {
            return Err(Error::Configuration);
        }
        let table: Table = serde_json::from_value(value).map_err(|_| Error::Configuration)?;
        if table.root.0 != 0 || table.nodes.is_empty() || table.nodes.len() > 512 {
            return Err(Error::Configuration);
        }
        let limits = table
            .nodes
            .iter()
            .map(Node::limits)
            .collect::<Option<Vec<_>>>()
            .ok_or(Error::Configuration)?;
        let schema = Self { table, limits };
        let mut next = 0;
        let mut properties = 0;
        if schema.table.nodes[0].types != ["object"]
            || !schema.walk(0, 1, &mut next, &mut properties)
            || next != schema.table.nodes.len()
        {
            return Err(Error::Configuration);
        }
        for (index, c) in schema.limits.iter().enumerate() {
            if let Some(choices) = &c.choices {
                for (i, value) in choices.iter().enumerate() {
                    if !schema.admits(index, value, false, false)
                        || choices[..i].iter().any(|a| same(a, value))
                    {
                        return Err(Error::Configuration);
                    }
                }
            }
        }
        Ok(schema)
    }
    fn walk(&self, index: usize, depth: usize, next: &mut usize, properties: &mut usize) -> bool {
        if depth > 8 || index != *next || index >= self.table.nodes.len() {
            return false;
        }
        let n = &self.table.nodes[index];
        *next += 1;
        if n.id.0 != index || n.types.is_empty() || n.types.len() > 7 {
            return false;
        }
        let mut previous = None;
        for kind in &n.types {
            let Some(position) = TYPES.iter().position(|s| s == kind) else {
                return false;
            };
            if previous.is_some_and(|p| position <= p) {
                return false;
            }
            previous = Some(position);
        }
        if !n.has("object") && (!n.properties.is_empty() || !n.required.is_empty()) {
            return false;
        }
        if n.has("array") != n.items.is_some() {
            return false;
        }
        let mut last = "";
        for edge in &n.properties {
            *properties += 1;
            if *properties > 64
                || edge.name.as_str() <= last
                || !wire::text(&edge.name, 128)
                || matches!(
                    edge.name.as_str(),
                    "__proto__" | "prototype" | "constructor"
                )
                || !self.walk(edge.node.0, depth + 1, next, properties)
            {
                return false;
            }
            last = &edge.name;
        }
        last = "";
        for name in &n.required {
            if name.as_str() <= last || !n.properties.iter().any(|p| p.name == *name) {
                return false;
            }
            last = name;
        }
        n.items
            .is_none_or(|child| self.walk(child.0, depth + 1, next, properties))
    }
    fn admits(&self, index: usize, value: &Value, check_enum: bool, overlay: bool) -> bool {
        let n = &self.table.nodes[index];
        let c = &self.limits[index];
        let accepted = match value {
            Value::Null => n.has("null"),
            Value::Bool(_) => n.has("boolean"),
            Value::String(s) => {
                n.has("string")
                    && s.len() <= 4096
                    && c.min_length
                        .zip(c.max_length)
                        .is_some_and(|(a, b)| (a..=b).contains(&(s.chars().count() as f64)))
            }
            Value::Number(number) => number.as_f64().is_some_and(|v| {
                v.is_finite()
                    && v.abs() <= SAFE
                    && (n.has("number") || n.has("integer") && v.fract() == 0.)
                    && c.minimum
                        .zip(c.maximum)
                        .is_some_and(|(a, b)| (a..=b).contains(&v))
            }),
            Value::Array(values) => {
                n.has("array")
                    && n.items.is_some_and(|child| {
                        c.min_items
                            .zip(c.max_items)
                            .is_some_and(|(a, b)| (a..=b).contains(&(values.len() as f64)))
                            && values.iter().all(|v| self.admits(child.0, v, true, false))
                    })
            }
            Value::Object(values) => {
                n.has("object")
                    && (overlay || n.required.iter().all(|key| values.contains_key(key)))
                    && values.iter().all(|(key, v)| {
                        n.properties
                            .iter()
                            .find(|p| p.name == *key)
                            .is_some_and(|p| self.admits(p.node.0, v, true, false))
                    })
            }
        };
        accepted
            && (!check_enum
                || overlay
                || c.choices
                    .as_ref()
                    .is_none_or(|choices| choices.iter().any(|choice| same(choice, value))))
    }
    /// Reference overlays omit root requirements/enum only; supplied subtrees stay complete.
    pub fn parse_payload(
        &self,
        bytes: &[u8],
        reference_overlay: bool,
    ) -> Result<DeclaredPayload, Error> {
        let value = parse(bytes, 65_536)?;
        if !self.admits(0, &value, true, reference_overlay) {
            return Err(Error::Configuration);
        }
        Ok(DeclaredPayload(value))
    }
}
