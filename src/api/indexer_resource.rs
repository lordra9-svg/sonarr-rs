use serde::Serialize;
use serde_json::Value;

use crate::models::{Indexer, IndexerField};
use crate::services::indexer::{MASKED_VALUE, is_secret_field};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerResource {
    pub id: i64,
    pub name: String,
    pub fields: Vec<IndexerField>,
    pub implementation_name: String,
    pub implementation: String,
    pub config_contract: String,
    pub info_link: String,
    pub tags: Vec<i64>,
    pub presets: Vec<Value>,
    pub enable_rss: bool,
    pub enable_automatic_search: bool,
    pub enable_interactive_search: bool,
    pub supports_rss: bool,
    pub supports_search: bool,
    pub protocol: String,
    pub priority: i64,
    pub download_client_id: i64,
    pub added: String,
}

impl IndexerResource {
    pub fn from_indexer(indexer: &Indexer) -> Self {
        Self {
            id: indexer.id,
            name: indexer.name.clone(),
            fields: masked_fields(&indexer.fields),
            implementation_name: indexer.implementation.clone(),
            implementation: indexer.implementation.clone(),
            config_contract: indexer.config_contract.clone(),
            info_link: String::new(),
            tags: indexer.tags.clone(),
            presets: Vec::new(),
            enable_rss: indexer.enable_rss,
            enable_automatic_search: indexer.enable_automatic_search,
            enable_interactive_search: indexer.enable_interactive_search,
            supports_rss: true,
            supports_search: true,
            protocol: protocol_for(&indexer.implementation, &indexer.config_contract).to_string(),
            priority: indexer.priority,
            download_client_id: indexer.download_client_id,
            added: indexer.added.clone(),
        }
    }
}

pub fn protocol_for(implementation: &str, config_contract: &str) -> &'static str {
    if implementation.eq_ignore_ascii_case("torznab") {
        return "torrent";
    }
    if implementation.eq_ignore_ascii_case("newznab") {
        return "usenet";
    }
    if config_contract.to_ascii_lowercase().contains("torznab") {
        "torrent"
    } else {
        "usenet"
    }
}

fn masked_fields(fields: &[IndexerField]) -> Vec<IndexerField> {
    fields
        .iter()
        .map(|field| {
            let value = if is_secret_field(&field.name) && has_non_empty_value(&field.value) {
                Value::String(MASKED_VALUE.to_string())
            } else {
                field.value.clone()
            };

            IndexerField {
                order: field.order,
                name: field.name.clone(),
                value,
            }
        })
        .collect()
}

fn has_non_empty_value(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(value) => !value.is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_protocol_from_implementation_and_config_contract() {
        assert_eq!(protocol_for("Torznab", "TorznabSettings"), "torrent");
        assert_eq!(protocol_for("torznab", ""), "torrent");
        assert_eq!(protocol_for("Newznab", "NewznabSettings"), "usenet");
        assert_eq!(protocol_for("Custom", "TorznabSettings"), "torrent");
        assert_eq!(protocol_for("Custom", "NewznabSettings"), "usenet");
        assert_eq!(protocol_for("Custom", "OtherSettings"), "usenet");
    }

    #[test]
    fn masks_normalized_secret_names_and_non_string_values() {
        let fields = vec![
            IndexerField {
                order: 0,
                name: "api_key".to_string(),
                value: serde_json::json!(12345),
            },
            IndexerField {
                order: 1,
                name: "api-key".to_string(),
                value: serde_json::json!({"nested": true}),
            },
            IndexerField {
                order: 2,
                name: "token".to_string(),
                value: Value::Null,
            },
        ];

        let masked = masked_fields(&fields);
        assert_eq!(masked[0].value, Value::String(MASKED_VALUE.to_string()));
        assert_eq!(masked[1].value, Value::String(MASKED_VALUE.to_string()));
        assert_eq!(masked[2].value, Value::Null);
    }

    #[test]
    fn masks_secret_field_values_only_when_non_empty() {
        let fields = vec![
            IndexerField {
                order: 0,
                name: "baseUrl".to_string(),
                value: Value::String("http://example".to_string()),
            },
            IndexerField {
                order: 1,
                name: "apiKey".to_string(),
                value: Value::String("secret".to_string()),
            },
            IndexerField {
                order: 2,
                name: "password".to_string(),
                value: Value::String(String::new()),
            },
        ];
        let masked = masked_fields(&fields);
        assert_eq!(masked[0].value, Value::String("http://example".to_string()));
        assert_eq!(masked[1].value, Value::String(MASKED_VALUE.to_string()));
        assert_eq!(masked[2].value, Value::String(String::new()));
    }
}
