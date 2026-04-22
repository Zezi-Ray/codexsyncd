use crate::auth_json::read_json;
use crate::codexbar::CodexBarAccount;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub remaining5h: Option<f64>,
    pub remaining7d: Option<f64>,
}

pub type UsageMap = HashMap<String, Usage>;

pub fn load_usage_map(usage_file: Option<&Path>) -> Result<UsageMap> {
    let Some(path) = usage_file else {
        return Ok(HashMap::new());
    };
    if !path.exists() {
        return Ok(HashMap::new());
    }

    let data = read_json(path)?;
    let rows = data
        .get("accounts")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut map = HashMap::new();

    for (key, value) in rows {
        let Some(row) = value.as_object() else {
            continue;
        };
        map.insert(
            key.to_lowercase(),
            Usage {
                remaining5h: normalize_percent(row.get("remaining5h")),
                remaining7d: normalize_percent(row.get("remaining7d")),
            },
        );
    }

    Ok(map)
}

pub fn usage_for_account(usage_map: &UsageMap, account: &CodexBarAccount) -> Option<Usage> {
    if usage_map.is_empty() {
        return None;
    }

    account
        .email
        .as_ref()
        .and_then(|email| usage_map.get(&email.to_lowercase()).copied())
        .or_else(|| {
            account
                .account_id
                .as_ref()
                .and_then(|id| usage_map.get(&id.to_lowercase()).copied())
        })
}

fn normalize_percent(value: Option<&Value>) -> Option<f64> {
    let number = match value? {
        Value::Null => return None,
        Value::String(text) if text.is_empty() => return None,
        Value::String(text) => text.trim_end_matches('%').parse::<f64>().ok()?,
        other => other.as_f64()?,
    };

    if !number.is_finite() {
        return None;
    }
    Some(number.clamp(0.0, 100.0))
}
