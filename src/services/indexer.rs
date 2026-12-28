use std::collections::HashSet;
use std::sync::Arc;

use serde_json::Value;

use super::{ServiceError, ValidationError, now_rfc3339};
use crate::models::{Indexer, IndexerField};
use crate::repositories::RepositoryError;
use crate::repositories::indexer::{IndexerChanges, IndexerRepository, NewIndexer};

pub const MASKED_VALUE: &str = "********";
const MAX_NAME_LENGTH: usize = 200;
const MAX_IMPLEMENTATION_LENGTH: usize = 100;
const MAX_CONFIG_CONTRACT_LENGTH: usize = 100;
const MAX_FIELDS: usize = 200;
const MAX_FIELD_NAME_LENGTH: usize = 100;
const DEFAULT_PRIORITY: i64 = 25;
const SCHEMA_ADDED: &str = "0001-01-01T00:00:00Z";

#[derive(Debug, Default)]
pub struct IndexerInput {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub implementation: Option<String>,
    pub config_contract: Option<String>,
    pub enable_rss: Option<bool>,
    pub enable_automatic_search: Option<bool>,
    pub enable_interactive_search: Option<bool>,
    pub priority: Option<i64>,
    pub download_client_id: Option<i64>,
    pub tags: Option<Vec<i64>>,
    pub fields: Option<Value>,
}

pub struct IndexerService {
    repository: Arc<dyn IndexerRepository>,
}

impl IndexerService {
    pub fn new(repository: Arc<dyn IndexerRepository>) -> Self {
        Self { repository }
    }

    pub async fn list(&self) -> Result<Vec<Indexer>, ServiceError> {
        Ok(self.repository.list().await?)
    }

    pub async fn get(&self, id: i64) -> Result<Indexer, ServiceError> {
        self.repository
            .get(id)
            .await?
            .ok_or_else(|| ServiceError::NotFound(format!("indexer {id}")))
    }

    pub fn schema(&self) -> Vec<Indexer> {
        vec![
            schema_template("Newznab", "NewznabSettings"),
            schema_template("Torznab", "TorznabSettings"),
        ]
    }

    pub async fn create(&self, input: IndexerInput) -> Result<Indexer, ServiceError> {
        let mut errors = Vec::new();
        let name = validate_name(input.name.as_deref(), &mut errors);
        let implementation = validate_implementation(input.implementation.as_deref(), &mut errors);
        let config_contract = match input.config_contract.as_deref() {
            Some(value) => validate_config_contract(value, &mut errors),
            None => implementation.as_deref().and_then(|implementation| {
                let contract = default_config_contract(Some(implementation));
                validate_config_contract(&contract, &mut errors)
            }),
        };
        let priority = validate_priority(input.priority.unwrap_or(DEFAULT_PRIORITY), &mut errors);
        let tags =
            validate_tags(input.tags.as_deref().unwrap_or(&[]), &mut errors).unwrap_or_default();
        let (fields, field_errors) = match input.fields.as_ref() {
            None | Some(Value::Null) => (Vec::new(), Vec::new()),
            Some(raw) => parse_fields(raw, None),
        };
        errors.extend(field_errors);

        if let Some(name) = name.as_deref() {
            self.ensure_unique_name(name, None, &mut errors).await?;
        }

        if !errors.is_empty() {
            return Err(ServiceError::Validation(errors));
        }

        let name = name.unwrap_or_default();
        let now = now_rfc3339();
        let indexer = NewIndexer {
            name: name.clone(),
            implementation: implementation.unwrap_or_default(),
            config_contract: config_contract.unwrap_or_default(),
            enable_rss: input.enable_rss.unwrap_or(true),
            enable_automatic_search: input.enable_automatic_search.unwrap_or(true),
            enable_interactive_search: input.enable_interactive_search.unwrap_or(true),
            priority: priority.unwrap_or(DEFAULT_PRIORITY),
            download_client_id: input.download_client_id.unwrap_or(0),
            tags,
            fields,
            added: now.clone(),
            created_at: now.clone(),
            updated_at: now,
        };

        match self.repository.create(indexer).await {
            Ok(indexer) => Ok(indexer),
            Err(RepositoryError::Conflict) => {
                Err(ServiceError::Validation(vec![duplicate_name_error(&name)]))
            }
            Err(error) => Err(error.into()),
        }
    }

    pub async fn update(&self, id: i64, input: IndexerInput) -> Result<Indexer, ServiceError> {
        const MAX_ATTEMPTS: usize = 5;

        for attempt in 0..MAX_ATTEMPTS {
            let existing = match self.repository.get(id).await? {
                Some(existing) => existing,
                None => return Err(ServiceError::NotFound(format!("indexer {id}"))),
            };
            let mut errors = Vec::new();
            let name = match input.name.as_deref() {
                Some(value) => validate_name(Some(value), &mut errors),
                None => None,
            };
            let implementation = match input.implementation.as_deref() {
                Some(value) => validate_implementation(Some(value), &mut errors),
                None => None,
            };
            let config_contract = match input.config_contract.as_deref() {
                Some(value) => validate_config_contract(value, &mut errors),
                None => None,
            };
            let priority = match input.priority {
                Some(value) => validate_priority(value, &mut errors),
                None => None,
            };
            let tags = match input.tags.as_deref() {
                Some(tags) => validate_tags(tags, &mut errors),
                None => None,
            };
            let fields = match input.fields.as_ref() {
                None | Some(Value::Null) => None,
                Some(raw) => {
                    let (fields, field_errors) = parse_fields(raw, Some(&existing.fields));
                    errors.extend(field_errors);
                    Some(fields)
                }
            };

            if let Some(name) = name.as_deref() {
                self.ensure_unique_name(name, Some(existing.id), &mut errors)
                    .await?;
            }

            if !errors.is_empty() {
                return Err(ServiceError::Validation(errors));
            }

            let expected_fields = serde_json::to_string(&existing.fields).map_err(|error| {
                ServiceError::Internal(anyhow::anyhow!("serializing indexer fields: {error}"))
            })?;
            let changes = IndexerChanges {
                name: name.clone(),
                implementation,
                config_contract,
                enable_rss: input.enable_rss,
                enable_automatic_search: input.enable_automatic_search,
                enable_interactive_search: input.enable_interactive_search,
                priority,
                download_client_id: input.download_client_id,
                tags,
                fields,
                updated_at: now_rfc3339(),
            };

            match self
                .repository
                .update(id, changes, expected_fields, existing.updated_at.clone())
                .await
            {
                Ok(Some(indexer)) => return Ok(indexer),
                Ok(None) => {
                    if self.repository.get(id).await?.is_none() {
                        return Err(ServiceError::NotFound(format!("indexer {id}")));
                    }
                    if attempt + 1 == MAX_ATTEMPTS {
                        return Err(ServiceError::Conflict(
                            "indexer was changed concurrently; retry the update".to_string(),
                        ));
                    }
                }
                Err(RepositoryError::Conflict) => {
                    return Err(ServiceError::Validation(vec![duplicate_name_error(
                        name.as_deref().unwrap_or(&existing.name),
                    )]));
                }
                Err(error) => return Err(error.into()),
            }
        }

        Err(ServiceError::Conflict(
            "indexer was changed concurrently; retry the update".to_string(),
        ))
    }

    pub async fn delete(&self, id: i64) -> Result<(), ServiceError> {
        if !self.repository.delete(id).await? {
            return Err(ServiceError::NotFound(format!("indexer {id}")));
        }

        Ok(())
    }

    pub async fn test(&self, input: IndexerInput) -> Result<Indexer, ServiceError> {
        let existing = match input.id {
            Some(id) if id > 0 => self.repository.get(id).await?,
            _ => None,
        };
        let mut errors = Vec::new();
        let now = now_rfc3339();

        if let Some(existing) = existing {
            let name = match input.name.as_deref() {
                Some(value) => validate_name(Some(value), &mut errors),
                None => None,
            };
            let implementation = match input.implementation.as_deref() {
                Some(value) => validate_implementation(Some(value), &mut errors),
                None => None,
            };
            let config_contract = match input.config_contract.as_deref() {
                Some(value) => validate_config_contract(value, &mut errors),
                None => None,
            };
            let priority = match input.priority {
                Some(value) => validate_priority(value, &mut errors),
                None => None,
            };
            let tags = match input.tags.as_deref() {
                Some(tags) => validate_tags(tags, &mut errors),
                None => None,
            };
            let fields = match input.fields.as_ref() {
                None | Some(Value::Null) => existing.fields.clone(),
                Some(raw) => {
                    let (fields, field_errors) = parse_fields(raw, Some(&existing.fields));
                    errors.extend(field_errors);
                    fields
                }
            };

            if let Some(name) = name.as_deref() {
                self.ensure_unique_name(name, Some(existing.id), &mut errors)
                    .await?;
            }

            if !errors.is_empty() {
                return Err(ServiceError::Validation(errors));
            }

            return Ok(Indexer {
                id: existing.id,
                name: name.unwrap_or(existing.name),
                implementation: implementation.unwrap_or(existing.implementation),
                config_contract: config_contract.unwrap_or(existing.config_contract),
                enable_rss: input.enable_rss.unwrap_or(existing.enable_rss),
                enable_automatic_search: input
                    .enable_automatic_search
                    .unwrap_or(existing.enable_automatic_search),
                enable_interactive_search: input
                    .enable_interactive_search
                    .unwrap_or(existing.enable_interactive_search),
                priority: priority.unwrap_or(existing.priority),
                download_client_id: input
                    .download_client_id
                    .unwrap_or(existing.download_client_id),
                tags: tags.unwrap_or(existing.tags),
                fields,
                added: existing.added,
                created_at: existing.created_at,
                updated_at: existing.updated_at,
            });
        }

        let name = validate_name(input.name.as_deref(), &mut errors);
        let implementation = validate_implementation(input.implementation.as_deref(), &mut errors);
        let config_contract = match input.config_contract.as_deref() {
            Some(value) => validate_config_contract(value, &mut errors),
            None => implementation.as_deref().and_then(|implementation| {
                let contract = default_config_contract(Some(implementation));
                validate_config_contract(&contract, &mut errors)
            }),
        };
        let priority = validate_priority(input.priority.unwrap_or(DEFAULT_PRIORITY), &mut errors);
        let tags =
            validate_tags(input.tags.as_deref().unwrap_or(&[]), &mut errors).unwrap_or_default();
        let (fields, field_errors) = match input.fields.as_ref() {
            None | Some(Value::Null) => (Vec::new(), Vec::new()),
            Some(raw) => parse_fields(raw, None),
        };
        errors.extend(field_errors);

        if let Some(name) = name.as_deref() {
            self.ensure_unique_name(name, None, &mut errors).await?;
        }

        if !errors.is_empty() {
            return Err(ServiceError::Validation(errors));
        }

        Ok(Indexer {
            id: input.id.unwrap_or(0),
            name: name.unwrap_or_default(),
            implementation: implementation.unwrap_or_default(),
            config_contract: config_contract.unwrap_or_default(),
            enable_rss: input.enable_rss.unwrap_or(true),
            enable_automatic_search: input.enable_automatic_search.unwrap_or(true),
            enable_interactive_search: input.enable_interactive_search.unwrap_or(true),
            priority: priority.unwrap_or(DEFAULT_PRIORITY),
            download_client_id: input.download_client_id.unwrap_or(0),
            tags,
            fields,
            added: now.clone(),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    async fn ensure_unique_name(
        &self,
        name: &str,
        exclude_id: Option<i64>,
        errors: &mut Vec<ValidationError>,
    ) -> Result<(), ServiceError> {
        if let Some(existing) = self.repository.get_by_name(name).await?
            && Some(existing.id) != exclude_id
        {
            errors.push(duplicate_name_error(name));
        }

        Ok(())
    }
}

fn normalized_field_name(name: &str) -> String {
    name.to_ascii_lowercase().replace(['_', '-'], "")
}

fn find_matching_field<'a>(fields: &'a [IndexerField], name: &str) -> Option<&'a IndexerField> {
    if let Some(field) = fields
        .iter()
        .find(|field| field.name.eq_ignore_ascii_case(name))
    {
        return Some(field);
    }

    let normalized = normalized_field_name(name);
    let mut matches = fields
        .iter()
        .filter(|field| normalized_field_name(&field.name) == normalized);
    let candidate = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(candidate)
}

pub fn is_secret_field(name: &str) -> bool {
    let lower = normalized_field_name(name);

    lower.contains("apikey")
        || lower.contains("password")
        || lower.contains("token")
        || lower.contains("secret")
}

fn duplicate_name_error(name: &str) -> ValidationError {
    ValidationError::new("name", "An indexer with this name already exists").with_attempted(name)
}

fn validate_name(value: Option<&str>, errors: &mut Vec<ValidationError>) -> Option<String> {
    let Some(raw) = value else {
        errors.push(ValidationError::new("name", "Name is required"));
        return None;
    };
    let name = raw.trim();
    if name.is_empty() {
        errors.push(ValidationError::new("name", "Name is required"));
        return None;
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        errors.push(ValidationError::new(
            "name",
            format!("Name must be at most {MAX_NAME_LENGTH} characters"),
        ));
        return None;
    }

    Some(name.to_string())
}

fn validate_implementation(
    value: Option<&str>,
    errors: &mut Vec<ValidationError>,
) -> Option<String> {
    let Some(raw) = value else {
        errors.push(ValidationError::new(
            "implementation",
            "Implementation is required",
        ));
        return None;
    };
    let implementation = raw.trim();
    if implementation.is_empty() {
        errors.push(ValidationError::new(
            "implementation",
            "Implementation is required",
        ));
        return None;
    }
    if implementation.chars().count() > MAX_IMPLEMENTATION_LENGTH {
        errors.push(ValidationError::new(
            "implementation",
            format!("Implementation must be at most {MAX_IMPLEMENTATION_LENGTH} characters"),
        ));
        return None;
    }

    Some(canonical_implementation(implementation))
}

fn canonical_implementation(value: &str) -> String {
    if value.eq_ignore_ascii_case("newznab") {
        "Newznab".to_string()
    } else if value.eq_ignore_ascii_case("torznab") {
        "Torznab".to_string()
    } else {
        value.to_string()
    }
}

fn default_config_contract(implementation: Option<&str>) -> String {
    match implementation {
        Some(implementation) => format!("{implementation}Settings"),
        None => String::new(),
    }
}

fn validate_config_contract(value: &str, errors: &mut Vec<ValidationError>) -> Option<String> {
    let config_contract = value.trim();
    if config_contract.is_empty() {
        errors.push(ValidationError::new(
            "configContract",
            "Config contract is required",
        ));
        return None;
    }
    if config_contract.chars().count() > MAX_CONFIG_CONTRACT_LENGTH {
        errors.push(ValidationError::new(
            "configContract",
            format!("Config contract must be at most {MAX_CONFIG_CONTRACT_LENGTH} characters"),
        ));
        return None;
    }

    Some(config_contract.to_string())
}

fn validate_priority(value: i64, errors: &mut Vec<ValidationError>) -> Option<i64> {
    if (1..=50).contains(&value) {
        Some(value)
    } else {
        errors.push(
            ValidationError::new("priority", "Priority must be between 1 and 50")
                .with_attempted(value),
        );
        None
    }
}

fn validate_tags(tags: &[i64], errors: &mut Vec<ValidationError>) -> Option<Vec<i64>> {
    if let Some(invalid) = tags.iter().find(|tag| **tag < 0) {
        errors.push(
            ValidationError::new("tags", "Tag ids must not be negative").with_attempted(*invalid),
        );
        return None;
    }

    let mut sorted = tags.to_vec();
    sorted.sort_unstable();
    sorted.dedup();

    Some(sorted)
}

fn parse_fields(
    raw: &Value,
    existing: Option<&[IndexerField]>,
) -> (Vec<IndexerField>, Vec<ValidationError>) {
    let mut errors = Vec::new();
    let Some(items) = raw.as_array() else {
        errors.push(ValidationError::new(
            "fields",
            "Fields must be an array of objects",
        ));
        return (Vec::new(), errors);
    };
    if items.len() > MAX_FIELDS {
        errors.push(ValidationError::new(
            "fields",
            format!("Fields must contain at most {MAX_FIELDS} entries"),
        ));
    }

    let mut fields = Vec::with_capacity(items.len());
    let mut seen = HashSet::new();

    for (index, item) in items.iter().enumerate() {
        let Some(object) = item.as_object() else {
            errors.push(ValidationError::new(
                format!("fields[{index}]"),
                "Field must be an object",
            ));
            continue;
        };

        let Some(name) = object.get("name").and_then(Value::as_str) else {
            errors.push(ValidationError::new(
                format!("fields[{index}].name"),
                "Field name must be a non-empty string",
            ));
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            errors.push(ValidationError::new(
                format!("fields[{index}].name"),
                "Field name is required",
            ));
            continue;
        }
        if name.chars().count() > MAX_FIELD_NAME_LENGTH {
            errors.push(ValidationError::new(
                format!("fields[{index}].name"),
                format!("Field name must be at most {MAX_FIELD_NAME_LENGTH} characters"),
            ));
            continue;
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            errors.push(ValidationError::new(
                format!("fields[{index}].name"),
                format!("Duplicate field name '{name}'"),
            ));
        }

        let order = match object.get("order") {
            None | Some(Value::Null) => index as i64,
            Some(value) => match value.as_i64() {
                Some(order) => order,
                None => {
                    errors.push(ValidationError::new(
                        format!("fields[{index}].order"),
                        "Field order must be an integer",
                    ));
                    index as i64
                }
            },
        };
        let mut value = match object.get("value") {
            None | Some(Value::Null) => Value::Null,
            Some(value) => value.clone(),
        };

        if is_secret_field(name) && value.as_str() == Some(MASKED_VALUE) {
            let preserved = existing
                .and_then(|fields| find_matching_field(fields, name))
                .filter(|field| has_value(&field.value))
                .map(|field| field.value.clone());
            match preserved {
                Some(preserved) => value = preserved,
                None => errors.push(ValidationError::new(
                    format!("fields[{index}].value"),
                    format!("Field '{name}' requires a value"),
                )),
            }
        }

        fields.push(IndexerField {
            order,
            name: name.to_string(),
            value,
        });
    }

    (fields, errors)
}

fn has_value(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(value) => !value.is_empty(),
        _ => true,
    }
}

fn schema_template(implementation: &str, config_contract: &str) -> Indexer {
    Indexer {
        id: 0,
        name: implementation.to_string(),
        implementation: implementation.to_string(),
        config_contract: config_contract.to_string(),
        enable_rss: true,
        enable_automatic_search: true,
        enable_interactive_search: true,
        priority: DEFAULT_PRIORITY,
        download_client_id: 0,
        tags: Vec::new(),
        fields: vec![
            IndexerField {
                order: 0,
                name: "baseUrl".to_string(),
                value: Value::String(String::new()),
            },
            IndexerField {
                order: 1,
                name: "apiPath".to_string(),
                value: Value::String("/api".to_string()),
            },
            IndexerField {
                order: 2,
                name: "apiKey".to_string(),
                value: Value::String(String::new()),
            },
            IndexerField {
                order: 3,
                name: "categories".to_string(),
                value: Value::Array(Vec::new()),
            },
        ],
        added: SCHEMA_ADDED.to_string(),
        created_at: SCHEMA_ADDED.to_string(),
        updated_at: SCHEMA_ADDED.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_secret_field_names() {
        assert!(is_secret_field("apiKey"));
        assert!(is_secret_field("APIKEY"));
        assert!(is_secret_field("api_key"));
        assert!(is_secret_field("api-key"));
        assert!(is_secret_field("X-API-Key"));
        assert!(is_secret_field("prowlarrApiKey"));
        assert!(is_secret_field("password"));
        assert!(is_secret_field("passwordHash"));
        assert!(is_secret_field("accessToken"));
        assert!(is_secret_field("clientSecret"));
        assert!(!is_secret_field("baseUrl"));
        assert!(!is_secret_field("apiPath"));
        assert!(!is_secret_field("categories"));
    }

    #[test]
    fn parses_fields_with_defaults_and_rejects_duplicates() {
        let (fields, errors) = parse_fields(
            &serde_json::json!([
                {"name": "baseUrl", "value": "http://example"},
                {"name": "apiPath", "value": "/api", "order": 5}
            ]),
            None,
        );
        assert!(errors.is_empty());
        assert_eq!(fields[0].order, 0);
        assert_eq!(fields[1].order, 5);

        let (_, errors) = parse_fields(
            &serde_json::json!([
                {"name": "apiKey", "value": "a"},
                {"name": "APIKEY", "value": "b"},
                {"name": "", "value": "c"}
            ]),
            None,
        );
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].property_name, "fields[1].name");
        assert_eq!(errors[1].property_name, "fields[2].name");
    }

    #[test]
    fn masked_placeholder_requires_existing_value() {
        let (_, errors) = parse_fields(
            &serde_json::json!([{"name": "apiKey", "value": MASKED_VALUE}]),
            None,
        );
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].error_message, "Field 'apiKey' requires a value");

        let existing = vec![IndexerField {
            order: 0,
            name: "apiKey".to_string(),
            value: Value::String("stored".to_string()),
        }];
        let (fields, errors) = parse_fields(
            &serde_json::json!([{"name": "apiKey", "value": MASKED_VALUE}]),
            Some(&existing),
        );
        assert!(errors.is_empty());
        assert_eq!(fields[0].value, Value::String("stored".to_string()));
    }

    #[test]
    fn masked_placeholder_restores_non_string_secret_with_normalized_name() {
        let existing = vec![IndexerField {
            order: 0,
            name: "api_key".to_string(),
            value: serde_json::json!(12345),
        }];
        let (fields, errors) = parse_fields(
            &serde_json::json!([{"name": "apiKey", "value": MASKED_VALUE}]),
            Some(&existing),
        );
        assert!(errors.is_empty());
        assert_eq!(fields[0].value, serde_json::json!(12345));
    }

    #[test]
    fn ambiguous_normalized_secret_alias_is_rejected() {
        let existing = vec![
            IndexerField {
                order: 0,
                name: "api_key".to_string(),
                value: serde_json::json!("first"),
            },
            IndexerField {
                order: 1,
                name: "api-key".to_string(),
                value: serde_json::json!("second"),
            },
        ];
        let (fields, errors) = parse_fields(
            &serde_json::json!([{"name": "apiKey", "value": MASKED_VALUE}]),
            Some(&existing),
        );
        assert_eq!(fields[0].value.as_str(), Some(MASKED_VALUE));
        assert!(
            errors
                .iter()
                .any(|error| error.property_name == "fields[0].value")
        );
    }

    struct RacingRepository {
        inner: Arc<dyn IndexerRepository>,
        raced: std::sync::atomic::AtomicBool,
    }

    #[async_trait::async_trait]
    impl IndexerRepository for RacingRepository {
        async fn list(&self) -> Result<Vec<Indexer>, RepositoryError> {
            self.inner.list().await
        }

        async fn get(&self, id: i64) -> Result<Option<Indexer>, RepositoryError> {
            let snapshot = self.inner.get(id).await?;
            if !self.raced.swap(true, std::sync::atomic::Ordering::SeqCst)
                && let Some(existing) = snapshot.as_ref()
            {
                let mut fields = existing.fields.clone();
                for field in &mut fields {
                    if field.name.eq_ignore_ascii_case("apiKey") {
                        field.value = Value::String("new-key".to_string());
                    }
                }
                let expected_fields = serde_json::to_string(&existing.fields)
                    .map_err(|error| RepositoryError::Internal(error.into()))?;
                let changes = IndexerChanges {
                    name: None,
                    implementation: None,
                    config_contract: None,
                    enable_rss: None,
                    enable_automatic_search: None,
                    enable_interactive_search: None,
                    priority: None,
                    download_client_id: None,
                    tags: None,
                    fields: Some(fields),
                    updated_at: now_rfc3339(),
                };
                self.inner
                    .update(id, changes, expected_fields, existing.updated_at.clone())
                    .await?;
            }
            Ok(snapshot)
        }

        async fn get_by_name(&self, name: &str) -> Result<Option<Indexer>, RepositoryError> {
            self.inner.get_by_name(name).await
        }

        async fn create(&self, indexer: NewIndexer) -> Result<Indexer, RepositoryError> {
            self.inner.create(indexer).await
        }

        async fn update(
            &self,
            id: i64,
            changes: IndexerChanges,
            expected_fields: String,
            expected_updated_at: String,
        ) -> Result<Option<Indexer>, RepositoryError> {
            self.inner
                .update(id, changes, expected_fields, expected_updated_at)
                .await
        }

        async fn delete(&self, id: i64) -> Result<bool, RepositoryError> {
            self.inner.delete(id).await
        }
    }

    #[tokio::test]
    async fn masked_update_retries_when_secret_changes_concurrently() {
        let pool = crate::db::connect_memory().await.unwrap();
        let inner: Arc<dyn IndexerRepository> = Arc::new(
            crate::repositories::sqlite::SqliteIndexerRepository::new(pool),
        );
        let racing: Arc<dyn IndexerRepository> = Arc::new(RacingRepository {
            inner: inner.clone(),
            raced: std::sync::atomic::AtomicBool::new(false),
        });
        let service = IndexerService::new(racing);
        let created = service
            .create(IndexerInput {
                name: Some("Racing Indexer".to_string()),
                implementation: Some("Newznab".to_string()),
                fields: Some(serde_json::json!([
                    {"name": "baseUrl", "value": "http://example.invalid"},
                    {"name": "apiKey", "value": "old-key"}
                ])),
                ..Default::default()
            })
            .await
            .unwrap();
        let updated = service
            .update(
                created.id,
                IndexerInput {
                    fields: Some(serde_json::json!([
                        {"name": "baseUrl", "value": "http://example.invalid"},
                        {"name": "apiKey", "value": MASKED_VALUE}
                    ])),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let key = updated
            .fields
            .iter()
            .find(|field| field.name == "apiKey")
            .unwrap()
            .value
            .clone();
        assert_eq!(key, Value::String("new-key".to_string()));
        let stored = inner.get(created.id).await.unwrap().unwrap();
        let stored_key = stored
            .fields
            .iter()
            .find(|field| field.name == "apiKey")
            .unwrap()
            .value
            .clone();
        assert_eq!(stored_key, Value::String("new-key".to_string()));
    }
}
