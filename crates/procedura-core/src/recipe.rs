//! The recipe: template, seed and generator parameters.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A parameter value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    /// Real number, usually metres.
    Float(f64),
    /// Integer, e.g. a count of levels.
    Int(i64),
    /// Switch.
    Bool(bool),
    /// Free text or an enum-like choice such as a wall technique.
    Text(String),
}

/// What to generate: a template of a style pack, a seed and the parameters of each stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// Template name inside the style pack.
    pub template: String,
    /// Version of the style pack the document was generated with.
    pub style_version: u32,
    /// Seed for hashed randomness.
    pub seed: u32,
    /// Parameters, keyed by name.
    pub params: BTreeMap<String, Value>,
}

impl Recipe {
    /// Creates a recipe with no parameters.
    pub fn new(template: impl Into<String>, seed: u32) -> Self {
        Self {
            template: template.into(),
            style_version: 1,
            seed,
            params: BTreeMap::new(),
        }
    }

    /// Returns the value of `key`, if set.
    pub fn param(&self, key: &str) -> Option<&Value> {
        self.params.get(key)
    }

    /// Returns `key` as a float, accepting integers too.
    pub fn float(&self, key: &str) -> Option<f64> {
        match self.params.get(key)? {
            Value::Float(value) => Some(*value),
            #[expect(clippy::cast_precision_loss, reason = "parameter integers are small")]
            Value::Int(value) => Some(*value as f64),
            Value::Bool(_) | Value::Text(_) => None,
        }
    }

    /// Returns `key` as an integer.
    pub fn int(&self, key: &str) -> Option<i64> {
        match self.params.get(key)? {
            Value::Int(value) => Some(*value),
            Value::Float(_) | Value::Bool(_) | Value::Text(_) => None,
        }
    }
}
