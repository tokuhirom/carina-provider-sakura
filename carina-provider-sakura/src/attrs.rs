//! Reading desired and persisted attributes.
//!
//! Desired attributes arrive as [`Value`]s and persisted ones as
//! [`PersistedValue`]s. Both serialize to the same JSON shape, so resources
//! read either through one JSON view instead of matching two enums.

use crate::PROVIDER_NAME;
use carina_plugin_sdk::types::{PersistedValue, ProviderError, Value};
use serde::Serialize;
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;

pub(crate) fn invalid(message: impl Into<String>) -> ProviderError {
    ProviderError::invalid_input(message.into()).for_provider(PROVIDER_NAME)
}

/// A JSON object view of a resource's attributes.
pub(crate) struct Attrs(Map<String, Json>);

impl Attrs {
    fn from_map<V: Serialize>(attributes: &BTreeMap<String, V>) -> Result<Self, ProviderError> {
        match serde_json::to_value(attributes) {
            Ok(Json::Object(map)) => Ok(Self(map)),
            Ok(_) => Err(invalid("attributes must be an object")),
            Err(error) => Err(invalid(format!(
                "attributes are not representable: {error}"
            ))),
        }
    }

    pub(crate) fn desired(attributes: &BTreeMap<String, Value>) -> Result<Self, ProviderError> {
        Self::from_map(attributes)
    }

    pub(crate) fn persisted(
        attributes: &BTreeMap<String, PersistedValue>,
    ) -> Result<Self, ProviderError> {
        Self::from_map(attributes)
    }

    fn get(&self, key: &str) -> Option<&Json> {
        self.0.get(key).filter(|value| !value.is_null())
    }

    pub(crate) fn string(&self, key: &str) -> Result<Option<String>, ProviderError> {
        match self.get(key) {
            None => Ok(None),
            Some(Json::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(invalid(format!("{key} must be a string"))),
        }
    }

    pub(crate) fn required_string(&self, key: &str) -> Result<String, ProviderError> {
        match self.string(key)? {
            Some(value) if !value.is_empty() => Ok(value),
            _ => Err(invalid(format!(
                "{key} is required and must be a non-empty string"
            ))),
        }
    }

    pub(crate) fn bool_or(&self, key: &str, default: bool) -> Result<bool, ProviderError> {
        match self.get(key) {
            None => Ok(default),
            Some(Json::Bool(value)) => Ok(*value),
            Some(_) => Err(invalid(format!("{key} must be a boolean"))),
        }
    }

    pub(crate) fn int(&self, key: &str) -> Result<Option<i64>, ProviderError> {
        match self.get(key) {
            None => Ok(None),
            Some(value) => value
                .as_i64()
                .map(Some)
                .ok_or_else(|| invalid(format!("{key} must be an integer"))),
        }
    }

    pub(crate) fn string_list(&self, key: &str) -> Result<Option<Vec<String>>, ProviderError> {
        match self.get(key) {
            None => Ok(None),
            Some(Json::Array(items)) => items
                .iter()
                .map(|item| match item {
                    Json::String(value) => Ok(value.clone()),
                    _ => Err(invalid(format!("{key} must be a list of strings"))),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some),
            Some(_) => Err(invalid(format!("{key} must be a list of strings"))),
        }
    }

    /// A map attribute, as a JSON object.
    pub(crate) fn object(&self, key: &str) -> Result<Option<Map<String, Json>>, ProviderError> {
        match self.get(key) {
            None => Ok(None),
            Some(Json::Object(map)) => Ok(Some(map.clone())),
            Some(_) => Err(invalid(format!("{key} must be a map"))),
        }
    }

    /// A nested block (struct attribute), prefixed with its key in errors.
    pub(crate) fn block(&self, key: &str) -> Result<Option<Attrs>, ProviderError> {
        match self.get(key) {
            None => Ok(None),
            Some(Json::Object(map)) => Ok(Some(Attrs(map.clone()))),
            Some(_) => Err(invalid(format!("{key} must be a block"))),
        }
    }

    /// A list of nested blocks (a list of struct attribute).
    pub(crate) fn object_list(&self, key: &str) -> Result<Option<Vec<Attrs>>, ProviderError> {
        match self.get(key) {
            None => Ok(None),
            Some(Json::Array(items)) => items
                .iter()
                .map(|item| match item {
                    Json::Object(map) => Ok(Attrs(map.clone())),
                    _ => Err(invalid(format!("{key} must be a list of blocks"))),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some),
            Some(_) => Err(invalid(format!("{key} must be a list of blocks"))),
        }
    }

    /// The raw JSON of `key`, when present and not null.
    pub(crate) fn json(&self, key: &str) -> Option<&Json> {
        self.get(key)
    }

    pub(crate) fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

/// Insert `value` under `key` when present.
pub(crate) fn put_some(map: &mut BTreeMap<String, Value>, key: &str, value: Option<Value>) {
    if let Some(value) = value {
        map.insert(key.into(), value);
    }
}

/// Convert observed attributes into their persisted form.
pub(crate) fn persisted(attributes: BTreeMap<String, Value>) -> BTreeMap<String, PersistedValue> {
    attributes
        .into_iter()
        .map(|(key, value)| (key, value.into()))
        .collect()
}

/// Reject patch keys outside `allowed`.
pub(crate) fn check_patch_keys(
    resource_type: &str,
    request: &carina_plugin_sdk::types::UpdateRequest,
    allowed: &[&str],
) -> Result<(), ProviderError> {
    for op in &request.patch.ops {
        if !allowed.contains(&op.key()) {
            return Err(invalid(format!(
                "{} cannot be updated in place on {resource_type}",
                op.key()
            )));
        }
    }
    Ok(())
}

/// The `tags` attribute observed from an API list, or `None` when there
/// are no tags (a missing, null and empty list all mean "no tags").
pub(crate) fn observed_tags<T: std::ops::Deref<Target = String>>(
    tags: Option<&Vec<T>>,
) -> Option<Value> {
    tags.filter(|tags| !tags.is_empty())
        .map(|tags| Value::StringList(tags.iter().map(|tag| (**tag).clone()).collect()))
}

/// A non-empty string, or `None` for an empty one.
pub(crate) fn non_empty(value: &str) -> Option<Value> {
    (!value.is_empty()).then(|| Value::String(value.to_string()))
}

/// Decode a request body built as JSON into a generated request type.
///
/// Generated types check the spec's constraints (lengths, patterns) while
/// they deserialize, so this is also where those violations surface as
/// invalid input.
pub(crate) fn request<T: serde::de::DeserializeOwned>(
    resource_type: &str,
    body: Json,
) -> Result<T, ProviderError> {
    serde_json::from_value(body)
        .map_err(|error| invalid(format!("invalid {resource_type} request: {error}")))
}
