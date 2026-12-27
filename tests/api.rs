use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sonarr_rs::bootstrap;
use sonarr_rs::build_app;
use sonarr_rs::db;
use tower::ServiceExt;

const API_KEY: &str = "test-api-key";

fn authed(builder: axum::http::request::Builder) -> axum::http::request::Builder {
    builder.header("x-api-key", API_KEY)
}

async fn test_app() -> axum::Router {
    let pool = db::connect_memory().await.expect("in-memory database");

    build_app(bootstrap::sqlite_state(pool, Some(API_KEY.to_string()), false).await)
}

async fn response_json(response: axum::response::Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body")
        .to_bytes();

    serde_json::from_slice(&bytes).expect("json response")
}

async fn send(
    app: &axum::Router,
    method: Method,
    uri: &str,
    body: Option<&str>,
) -> axum::response::Response {
    let mut builder = authed(Request::builder().method(method).uri(uri));
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    let body = match body {
        Some(body) => Body::from(body.to_string()),
        None => Body::empty(),
    };

    app.clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap()
}

fn field_value(resource: &Value, name: &str) -> Value {
    resource["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == name)
        .map(|field| field["value"].clone())
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn system_status_matches_sonarr_v3_resource() {
    let app = test_app().await;
    let response = app
        .oneshot(
            authed(Request::builder())
                .uri("/api/v3/system/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = response_json(response).await;
    assert_eq!(body["appName"], "Sonarr");
    assert_eq!(body["instanceName"], "sonarr-rs");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(body["databaseType"], "sqLite");
    assert_eq!(body["authentication"], "forms");
    assert_eq!(body["mode"], "console");
    assert_eq!(body["runtimeName"], "rust");
    assert_eq!(body["migrationVersion"], 3);
    assert_eq!(body["isLinux"], cfg!(target_os = "linux"));
    assert!(body["startTime"].is_string());
    assert!(body["packageVersion"].is_string());
}

#[tokio::test]
async fn series_crud_uses_sonarr_v3_shapes() {
    let app = test_app().await;

    let create_response = app
        .clone()
        .oneshot(
            authed(Request::post("/api/v3/series"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"tvdbId":73244,"title":"The Office","year":2005,"network":"NBC","runtime":22,"seriesType":"standard","status":"ended","ended":true,"firstAired":"2005-03-24","seasons":[{"seasonNumber":2,"monitored":true},{"seasonNumber":1,"monitored":true}],"tags":[4,2,4]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(create_response.status(), StatusCode::CREATED);
    let location = create_response
        .headers()
        .get(header::LOCATION)
        .expect("location header")
        .to_str()
        .unwrap()
        .to_string();

    let series = response_json(create_response).await;
    assert_eq!(series["title"], "The Office");
    assert_eq!(series["sortTitle"], "office");
    assert_eq!(series["titleSlug"], "the-office");
    assert_eq!(series["tvdbId"], 73244);
    assert_eq!(series["status"], "ended");
    assert_eq!(series["ended"], true);
    assert_eq!(series["seriesType"], "standard");
    assert_eq!(series["firstAired"], "2005-03-24");
    assert_eq!(series["monitored"], true);
    assert_eq!(series["seasonFolder"], true);
    assert_eq!(series["qualityProfileId"], 1);
    assert_eq!(series["languageProfileId"], 1);
    assert_eq!(series["seasons"][0]["seasonNumber"], 1);
    assert_eq!(series["seasons"][1]["seasonNumber"], 2);
    assert_eq!(series["tags"], serde_json::json!([2, 4]));
    let series_id = series["id"].as_i64().unwrap();
    assert_eq!(location, format!("/api/v3/series/{series_id}"));

    let duplicate_response = app
        .clone()
        .oneshot(
            authed(Request::post("/api/v3/series"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"tvdbId":73244,"title":"Duplicate"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(duplicate_response.status(), StatusCode::BAD_REQUEST);
    let duplicate_errors = response_json(duplicate_response).await;
    let duplicate_errors = duplicate_errors.as_array().unwrap();
    assert!(duplicate_errors.iter().any(|error| {
        error["propertyName"] == "tvdbId"
            && error["errorMessage"] == "This series has already been added to Sonarr"
            && error["severity"] == "error"
    }));

    let update_response = app
        .clone()
        .oneshot(
            authed(Request::put(format!("/api/v3/series/{series_id}")))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"title":"A Series","monitored":false,"seriesType":"anime","seasonFolder":false,"seasons":[{"seasonNumber":3,"monitored":true}]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(update_response.status(), StatusCode::ACCEPTED);
    let updated = response_json(update_response).await;
    assert_eq!(updated["title"], "A Series");
    assert_eq!(updated["sortTitle"], "series");
    assert_eq!(updated["titleSlug"], "a-series");
    assert_eq!(updated["year"], 2005);
    assert_eq!(updated["monitored"], false);
    assert_eq!(updated["seriesType"], "anime");
    assert_eq!(updated["seasonFolder"], false);
    assert_eq!(updated["seasons"].as_array().unwrap().len(), 1);
    assert_eq!(updated["seasons"][0]["seasonNumber"], 3);

    let list_response = app
        .clone()
        .oneshot(
            authed(Request::builder())
                .uri("/api/v3/series")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(list_response.status(), StatusCode::OK);
    assert_eq!(
        response_json(list_response).await.as_array().unwrap().len(),
        1
    );

    let by_tvdb_response = app
        .clone()
        .oneshot(
            authed(Request::builder())
                .uri("/api/v3/series?tvdbId=73244")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(by_tvdb_response.status(), StatusCode::OK);
    assert_eq!(
        response_json(by_tvdb_response)
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let unsupported_delete = app
        .clone()
        .oneshot(
            authed(Request::delete(format!(
                "/api/v3/series/{series_id}?deleteFiles=true"
            )))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(unsupported_delete.status(), StatusCode::NOT_IMPLEMENTED);

    let still_exists = app
        .clone()
        .oneshot(
            authed(Request::builder())
                .uri(format!("/api/v3/series/{series_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(still_exists.status(), StatusCode::OK);

    let delete_response = app
        .clone()
        .oneshot(
            authed(Request::delete(format!("/api/v3/series/{series_id}")))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(delete_response.status(), StatusCode::OK);

    let get_response = app
        .oneshot(
            authed(Request::builder())
                .uri(format!("/api/v3/series/{series_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(get_response.status(), StatusCode::NOT_FOUND);
    assert!(response_json(get_response).await["message"].is_string());
}

#[tokio::test]
async fn series_validation_returns_sonarr_v3_failure_array() {
    let app = test_app().await;
    let response = app
        .oneshot(
            authed(Request::post("/api/v3/series"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"tvdbId":0,"title":"  ","seriesType":"movie","status":"paused","firstAired":"2005-99-99","runtime":0,"qualityProfileId":0,"languageProfileId":0,"seasons":[{"seasonNumber":1,"monitored":true},{"seasonNumber":1,"monitored":false}],"tags":[-1]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let errors = response_json(response).await;
    let errors = errors.as_array().unwrap();

    for property in [
        "tvdbId",
        "title",
        "seriesType",
        "status",
        "firstAired",
        "runtime",
        "qualityProfileId",
        "languageProfileId",
        "seasons",
        "tags",
    ] {
        assert!(
            errors.iter().any(|error| {
                error["propertyName"] == property
                    && error["errorMessage"].is_string()
                    && error["severity"] == "error"
            }),
            "missing validation error for {property}"
        );
    }
}

#[tokio::test]
async fn queue_returns_sonarr_v3_paging_envelope() {
    let app = test_app().await;
    let response = app
        .oneshot(
            authed(Request::builder())
                .uri("/api/v3/queue")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = response_json(response).await;
    assert_eq!(body["page"], 1);
    assert_eq!(body["pageSize"], 10);
    assert_eq!(body["totalRecords"], 0);
    assert_eq!(body["records"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn indexer_crud_uses_provider_shapes_and_masks_secrets() {
    let app = test_app().await;

    let create_body = json!({
        "name": "NZB A (Prowlarr)",
        "implementation": "newznab",
        "configContract": "NewznabSettings",
        "priority": 25,
        "tags": [3, 1, 3],
        "fields": [
            {"order": 0, "name": "baseUrl", "value": "http://prowlarr:9696/1/"},
            {"order": 1, "name": "apiPath", "value": "/api"},
            {"order": 2, "name": "apiKey", "value": "raw-secret-key"},
            {"order": 3, "name": "categories", "value": [2000, 5000]}
        ]
    });
    let create_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&create_body.to_string()),
    )
    .await;

    assert_eq!(create_response.status(), StatusCode::CREATED);
    let location = create_response
        .headers()
        .get(header::LOCATION)
        .expect("location header")
        .to_str()
        .unwrap()
        .to_string();
    let created = response_json(create_response).await;
    let indexer_id = created["id"].as_i64().unwrap();
    assert_eq!(location, format!("/api/v3/indexer/{indexer_id}"));
    assert_eq!(created["name"], "NZB A (Prowlarr)");
    assert_eq!(created["implementation"], "Newznab");
    assert_eq!(created["implementationName"], "Newznab");
    assert_eq!(created["configContract"], "NewznabSettings");
    assert_eq!(created["infoLink"], "");
    assert_eq!(created["tags"], json!([1, 3]));
    assert_eq!(created["presets"], json!([]));
    assert_eq!(created["enableRss"], true);
    assert_eq!(created["enableAutomaticSearch"], true);
    assert_eq!(created["enableInteractiveSearch"], true);
    assert_eq!(created["supportsRss"], true);
    assert_eq!(created["supportsSearch"], true);
    assert_eq!(created["protocol"], "usenet");
    assert_eq!(created["priority"], 25);
    assert_eq!(created["downloadClientId"], 0);
    assert!(
        created["added"]
            .as_str()
            .is_some_and(|added| !added.is_empty())
    );
    assert_eq!(field_value(&created, "baseUrl"), "http://prowlarr:9696/1/");
    assert_eq!(field_value(&created, "apiPath"), "/api");
    assert_eq!(field_value(&created, "apiKey"), "********");
    assert_eq!(field_value(&created, "categories"), json!([2000, 5000]));
    assert!(!created.to_string().contains("raw-secret-key"));

    let get_response = send(
        &app,
        Method::GET,
        &format!("/api/v3/indexer/{indexer_id}"),
        None,
    )
    .await;
    assert_eq!(get_response.status(), StatusCode::OK);
    let fetched = response_json(get_response).await;
    assert_eq!(fetched["id"], indexer_id);
    assert_eq!(field_value(&fetched, "apiKey"), "********");

    let second_body = json!({
        "name": "AAA Torznab",
        "implementation": "TORZNAB",
        "fields": [
            {"name": "baseUrl", "value": "http://torznab/"},
            {"name": "apiKey", "value": "another-secret"}
        ]
    });
    let second_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&second_body.to_string()),
    )
    .await;
    assert_eq!(second_response.status(), StatusCode::CREATED);
    let second = response_json(second_response).await;
    assert_eq!(second["implementation"], "Torznab");
    assert_eq!(second["configContract"], "TorznabSettings");
    assert_eq!(second["protocol"], "torrent");
    assert_eq!(field_value(&second, "apiKey"), "********");

    let list_response = send(&app, Method::GET, "/api/v3/indexer", None).await;
    assert_eq!(list_response.status(), StatusCode::OK);
    let list = response_json(list_response).await;
    let names: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["AAA Torznab", "NZB A (Prowlarr)"]);

    let update_body = json!({
        "id": 9999,
        "name": "NZB A Updated",
        "priority": 30,
        "fields": [
            {"order": 0, "name": "baseUrl", "value": "http://prowlarr:9696/2/"},
            {"order": 1, "name": "apiKey", "value": "********"},
            {"order": 2, "name": "categories", "value": [5000]}
        ]
    });
    let update_response = send(
        &app,
        Method::PUT,
        &format!("/api/v3/indexer/{indexer_id}?forceSave=true"),
        Some(&update_body.to_string()),
    )
    .await;
    assert_eq!(update_response.status(), StatusCode::ACCEPTED);
    assert_eq!(
        update_response
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap(),
        format!("/api/v3/indexer/{indexer_id}")
    );
    let updated = response_json(update_response).await;
    assert_eq!(updated["id"], indexer_id);
    assert_eq!(updated["name"], "NZB A Updated");
    assert_eq!(updated["priority"], 30);
    assert_eq!(field_value(&updated, "baseUrl"), "http://prowlarr:9696/2/");
    assert_eq!(field_value(&updated, "apiKey"), "********");
    assert_eq!(field_value(&updated, "categories"), json!([5000]));

    let delete_response = send(
        &app,
        Method::DELETE,
        &format!("/api/v3/indexer/{indexer_id}"),
        None,
    )
    .await;
    assert_eq!(delete_response.status(), StatusCode::OK);
    assert_eq!(response_json(delete_response).await, json!({}));

    let missing_get = send(
        &app,
        Method::GET,
        &format!("/api/v3/indexer/{indexer_id}"),
        None,
    )
    .await;
    assert_eq!(missing_get.status(), StatusCode::NOT_FOUND);
    assert!(response_json(missing_get).await["message"].is_string());

    let missing_put = send(
        &app,
        Method::PUT,
        &format!("/api/v3/indexer/{indexer_id}"),
        Some(r#"{"name":"Missing"}"#),
    )
    .await;
    assert_eq!(missing_put.status(), StatusCode::NOT_FOUND);

    let missing_delete = send(
        &app,
        Method::DELETE,
        &format!("/api/v3/indexer/{indexer_id}"),
        None,
    )
    .await;
    assert_eq!(missing_delete.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn indexer_update_preserves_masked_secret_until_replaced() {
    let app = test_app().await;

    let create_body = json!({
        "name": "Secret Indexer",
        "implementation": "Newznab",
        "priority": 10,
        "fields": [
            {"order": 0, "name": "baseUrl", "value": "http://old/"},
            {"order": 1, "name": "apiKey", "value": "top-secret"},
            {"order": 2, "name": "categories", "value": [2000]}
        ]
    });
    let create_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&create_body.to_string()),
    )
    .await;
    assert_eq!(create_response.status(), StatusCode::CREATED);
    let indexer_id = response_json(create_response).await["id"].as_i64().unwrap();

    let masked_update = json!({
        "name": "Secret Indexer Updated",
        "priority": 20,
        "fields": [
            {"order": 0, "name": "baseUrl", "value": "http://new/"},
            {"order": 1, "name": "apiKey", "value": "********"},
            {"order": 2, "name": "categories", "value": [5000]}
        ]
    });
    let update_response = send(
        &app,
        Method::PUT,
        &format!("/api/v3/indexer/{indexer_id}"),
        Some(&masked_update.to_string()),
    )
    .await;
    assert_eq!(update_response.status(), StatusCode::ACCEPTED);
    let updated = response_json(update_response).await;
    assert_eq!(updated["name"], "Secret Indexer Updated");
    assert_eq!(updated["priority"], 20);
    assert_eq!(field_value(&updated, "baseUrl"), "http://new/");
    assert_eq!(field_value(&updated, "apiKey"), "********");
    assert_eq!(field_value(&updated, "categories"), json!([5000]));
    assert!(!updated.to_string().contains("top-secret"));

    let clear_secret = json!({
        "fields": [
            {"order": 0, "name": "apiKey", "value": ""}
        ]
    });
    let clear_response = send(
        &app,
        Method::PUT,
        &format!("/api/v3/indexer/{indexer_id}"),
        Some(&clear_secret.to_string()),
    )
    .await;
    assert_eq!(clear_response.status(), StatusCode::ACCEPTED);
    let cleared = response_json(clear_response).await;
    assert_eq!(field_value(&cleared, "apiKey"), "");

    let masked_after_clear = send(
        &app,
        Method::PUT,
        &format!("/api/v3/indexer/{indexer_id}"),
        Some(&masked_update.to_string()),
    )
    .await;
    assert_eq!(masked_after_clear.status(), StatusCode::BAD_REQUEST);
    let errors = response_json(masked_after_clear).await;
    let errors = errors.as_array().unwrap();
    assert!(errors.iter().any(|error| {
        error["propertyName"] == "fields[1].value"
            && error["errorMessage"] == "Field 'apiKey' requires a value"
            && error["severity"] == "error"
    }));
}

#[tokio::test]
async fn indexer_create_rejects_placeholder_secret_and_duplicate_names() {
    let app = test_app().await;

    let placeholder_body = json!({
        "name": "Placeholder Indexer",
        "implementation": "Newznab",
        "fields": [
            {"name": "apiKey", "value": "********"}
        ]
    });
    let placeholder_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&placeholder_body.to_string()),
    )
    .await;
    assert_eq!(placeholder_response.status(), StatusCode::BAD_REQUEST);
    let errors = response_json(placeholder_response).await;
    assert!(errors.as_array().unwrap().iter().any(|error| {
        error["propertyName"] == "fields[0].value"
            && error["errorMessage"] == "Field 'apiKey' requires a value"
            && error["severity"] == "error"
    }));

    let list_response = send(&app, Method::GET, "/api/v3/indexer", None).await;
    assert_eq!(response_json(list_response).await, json!([]));

    let first = json!({
        "name": "NZB A (Prowlarr)",
        "implementation": "Newznab"
    });
    let first_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&first.to_string()),
    )
    .await;
    assert_eq!(first_response.status(), StatusCode::CREATED);

    let duplicate = json!({
        "name": "nzb a (prowlarr)",
        "implementation": "Newznab"
    });
    let duplicate_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&duplicate.to_string()),
    )
    .await;
    assert_eq!(duplicate_response.status(), StatusCode::BAD_REQUEST);
    let duplicate_errors = response_json(duplicate_response).await;
    assert!(
        duplicate_errors
            .as_array()
            .unwrap()
            .iter()
            .any(|error| { error["propertyName"] == "name" && error["severity"] == "error" })
    );
}

#[tokio::test]
async fn indexer_validation_returns_validation_array() {
    let app = test_app().await;

    let invalid_body = json!({
        "name": "   ",
        "implementation": "",
        "priority": 99,
        "tags": [-1, 2],
        "fields": [
            {"name": "", "value": "x"},
            {"name": "apiKey", "value": "first"},
            {"name": "APIKEY", "value": "second"}
        ]
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&invalid_body.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let errors_json = response_json(response).await;
    let errors = errors_json.as_array().unwrap();
    for property in [
        "name",
        "implementation",
        "priority",
        "tags",
        "fields[0].name",
        "fields[2].name",
    ] {
        assert!(
            errors.iter().any(|error| {
                error["propertyName"] == property
                    && error["errorMessage"].is_string()
                    && error["severity"] == "error"
            }),
            "missing validation error for {property}"
        );
    }
    assert!(!errors_json.to_string().contains("first"));
    assert!(!errors_json.to_string().contains("second"));

    let bad_config = json!({
        "name": "Bad Config",
        "implementation": "Newznab",
        "configContract": ""
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&bad_config.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let errors = response_json(response).await;
    assert!(errors.as_array().unwrap().iter().any(|error| {
        error["propertyName"] == "configContract" && error["severity"] == "error"
    }));

    let bad_fields = json!({
        "name": "Bad Fields",
        "implementation": "Newznab",
        "fields": {}
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&bad_fields.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let errors = response_json(response).await;
    assert!(
        errors
            .as_array()
            .unwrap()
            .iter()
            .any(|error| { error["propertyName"] == "fields" && error["severity"] == "error" })
    );
}

#[tokio::test]
async fn indexer_rejects_generated_config_contract_over_limit() {
    let app = test_app().await;
    let implementation = "a".repeat(100);
    let payload = json!({
        "name": "Long Implementation",
        "implementation": implementation,
        "fields": [{"name": "baseUrl", "value": "http://example.invalid"}]
    });
    let create = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&payload.to_string()),
    )
    .await;
    assert_eq!(create.status(), StatusCode::BAD_REQUEST);
    let errors = response_json(create).await;
    assert!(errors.as_array().unwrap().iter().any(|error| {
        error["propertyName"] == "configContract"
            && error["errorMessage"] == "Config contract must be at most 100 characters"
    }));

    let probe = send(
        &app,
        Method::POST,
        "/api/v3/indexer/test",
        Some(&payload.to_string()),
    )
    .await;
    assert_eq!(probe.status(), StatusCode::BAD_REQUEST);

    let mut explicit = payload;
    explicit["configContract"] = json!("CustomSettings");
    let created = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&explicit.to_string()),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = response_json(created).await;
    assert_eq!(created["configContract"], "CustomSettings");
}

#[tokio::test]
async fn indexer_schema_returns_default_templates() {
    let app = test_app().await;

    let response = send(&app, Method::GET, "/api/v3/indexer/schema", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let templates = response_json(response).await;
    let templates = templates.as_array().unwrap();
    assert_eq!(templates.len(), 2);

    let newznab = &templates[0];
    assert_eq!(newznab["id"], 0);
    assert_eq!(newznab["name"], "Newznab");
    assert_eq!(newznab["implementation"], "Newznab");
    assert_eq!(newznab["implementationName"], "Newznab");
    assert_eq!(newznab["configContract"], "NewznabSettings");
    assert_eq!(newznab["protocol"], "usenet");
    assert_eq!(newznab["priority"], 25);
    assert_eq!(newznab["downloadClientId"], 0);
    assert_eq!(newznab["enableRss"], true);
    assert_eq!(newznab["enableAutomaticSearch"], true);
    assert_eq!(newznab["enableInteractiveSearch"], true);
    assert_eq!(newznab["supportsRss"], true);
    assert_eq!(newznab["supportsSearch"], true);
    assert_eq!(newznab["tags"], json!([]));
    assert_eq!(newznab["presets"], json!([]));
    assert_eq!(field_value(newznab, "baseUrl"), "");
    assert_eq!(field_value(newznab, "apiPath"), "/api");
    assert_eq!(field_value(newznab, "apiKey"), "");
    assert_eq!(field_value(newznab, "categories"), json!([]));

    let torznab = &templates[1];
    assert_eq!(torznab["id"], 0);
    assert_eq!(torznab["name"], "Torznab");
    assert_eq!(torznab["implementation"], "Torznab");
    assert_eq!(torznab["implementationName"], "Torznab");
    assert_eq!(torznab["configContract"], "TorznabSettings");
    assert_eq!(torznab["protocol"], "torrent");
    assert_eq!(field_value(torznab, "apiPath"), "/api");
    assert_eq!(field_value(torznab, "apiKey"), "");
}

#[tokio::test]
async fn indexer_test_endpoint_validates_without_persisting() {
    let app = test_app().await;

    let test_body = json!({
        "name": "Test Indexer",
        "implementation": "Newznab",
        "fields": [
            {"order": 0, "name": "baseUrl", "value": "http://example/"},
            {"order": 1, "name": "apiKey", "value": "secret-value"}
        ]
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer/test",
        Some(&test_body.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let tested = response_json(response).await;
    assert_eq!(tested["id"], 0);
    assert_eq!(tested["name"], "Test Indexer");
    assert_eq!(tested["implementation"], "Newznab");
    assert_eq!(tested["protocol"], "usenet");
    assert_eq!(field_value(&tested, "apiKey"), "********");
    assert!(
        tested["added"]
            .as_str()
            .is_some_and(|added| !added.is_empty())
    );
    assert!(!tested.to_string().contains("secret-value"));

    let list_response = send(&app, Method::GET, "/api/v3/indexer", None).await;
    assert_eq!(response_json(list_response).await, json!([]));

    let missing_id_body = json!({
        "id": 9999,
        "name": "Missing Test",
        "implementation": "Newznab",
        "fields": [
            {"name": "apiKey", "value": "********"}
        ]
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer/test",
        Some(&missing_id_body.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let errors = response_json(response).await;
    assert!(errors.as_array().unwrap().iter().any(|error| {
        error["propertyName"] == "fields[0].value"
            && error["errorMessage"] == "Field 'apiKey' requires a value"
    }));

    let create_body = json!({
        "name": "Existing Indexer",
        "implementation": "Newznab",
        "fields": [
            {"order": 0, "name": "apiKey", "value": "stored-secret"}
        ]
    });
    let create_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer",
        Some(&create_body.to_string()),
    )
    .await;
    assert_eq!(create_response.status(), StatusCode::CREATED);
    let created = response_json(create_response).await;
    let indexer_id = created["id"].as_i64().unwrap();

    let existing_test_body = json!({
        "id": indexer_id,
        "name": "Existing Indexer",
        "implementation": "Newznab",
        "fields": [
            {"order": 0, "name": "apiKey", "value": "********"},
            {"order": 1, "name": "categories", "value": [1000]}
        ]
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer/test",
        Some(&existing_test_body.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let tested = response_json(response).await;
    assert_eq!(tested["id"], indexer_id);
    assert_eq!(tested["added"], created["added"]);
    assert_eq!(field_value(&tested, "apiKey"), "********");
    assert_eq!(field_value(&tested, "categories"), json!([1000]));

    let partial_test_body = json!({
        "id": indexer_id,
        "priority": 33,
        "fields": [
            {"order": 0, "name": "apiKey", "value": "********"},
            {"order": 1, "name": "categories", "value": [2000]}
        ]
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer/test",
        Some(&partial_test_body.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let partial_tested = response_json(response).await;
    assert_eq!(partial_tested["id"], indexer_id);
    assert_eq!(partial_tested["name"], "Existing Indexer");
    assert_eq!(partial_tested["implementation"], "Newznab");
    assert_eq!(partial_tested["configContract"], "NewznabSettings");
    assert_eq!(partial_tested["priority"], 33);
    assert_eq!(field_value(&partial_tested, "apiKey"), "********");
    assert_eq!(field_value(&partial_tested, "categories"), json!([2000]));

    let unknown_test_body = json!({
        "id": 999,
        "name": "Unknown Test",
        "implementation": "Newznab"
    });
    let response = send(
        &app,
        Method::POST,
        "/api/v3/indexer/test",
        Some(&unknown_test_body.to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response_json(response).await["id"], 999);

    let list_response = send(&app, Method::GET, "/api/v3/indexer", None).await;
    assert_eq!(
        response_json(list_response).await.as_array().unwrap().len(),
        1
    );
}

#[tokio::test]
async fn indexer_accepts_prowlarr_payload_with_force_save() {
    let app = test_app().await;

    let prowlarr_body = json!({
        "id": 0,
        "name": "Prowlarr Torznab",
        "implementation": "Torznab",
        "implementationName": "Torznab",
        "configContract": "TorznabSettings",
        "infoLink": "https://ignored.example",
        "fields": [
            {"order": 0, "name": "baseUrl", "value": "http://prowlarr:9696/2/"},
            {"order": 1, "name": "apiPath", "value": "/api"},
            {"order": 2, "name": "apiKey", "value": "prowlarr-key"},
            {"order": 3, "name": "categories", "value": [1000, 2000]}
        ],
        "tags": [],
        "presets": [],
        "enableRss": true,
        "enableAutomaticSearch": true,
        "enableInteractiveSearch": true,
        "priority": 25,
        "downloadClientId": 0,
        "added": "2026-01-01T00:00:00Z",
        "protocol": "torrent",
        "supportsRss": true,
        "supportsSearch": true
    });
    let create_response = send(
        &app,
        Method::POST,
        "/api/v3/indexer?forceSave=true",
        Some(&prowlarr_body.to_string()),
    )
    .await;
    assert_eq!(create_response.status(), StatusCode::CREATED);
    let created = response_json(create_response).await;
    let indexer_id = created["id"].as_i64().unwrap();
    assert_ne!(indexer_id, 0);
    assert_eq!(created["name"], "Prowlarr Torznab");
    assert_eq!(created["implementation"], "Torznab");
    assert_eq!(created["protocol"], "torrent");
    assert_eq!(field_value(&created, "apiKey"), "********");
    assert_eq!(field_value(&created, "categories"), json!([1000, 2000]));

    let update_body = json!({
        "id": 0,
        "name": "Prowlarr Torznab Updated",
        "implementation": "Torznab",
        "configContract": "TorznabSettings",
        "fields": [
            {"order": 0, "name": "baseUrl", "value": "http://prowlarr:9696/3/"},
            {"order": 1, "name": "apiPath", "value": "/api"},
            {"order": 2, "name": "apiKey", "value": "********"},
            {"order": 3, "name": "categories", "value": [1000]}
        ],
        "priority": 15
    });
    let update_response = send(
        &app,
        Method::PUT,
        &format!("/api/v3/indexer/{indexer_id}?forceSave=true"),
        Some(&update_body.to_string()),
    )
    .await;
    assert_eq!(update_response.status(), StatusCode::ACCEPTED);
    let updated = response_json(update_response).await;
    assert_eq!(updated["id"], indexer_id);
    assert_eq!(updated["name"], "Prowlarr Torznab Updated");
    assert_eq!(updated["priority"], 15);
    assert_eq!(field_value(&updated, "baseUrl"), "http://prowlarr:9696/3/");
    assert_eq!(field_value(&updated, "apiKey"), "********");
    assert_eq!(field_value(&updated, "categories"), json!([1000]));
}

#[tokio::test]
async fn indexer_list_orders_by_name_case_insensitively_then_id() {
    let app = test_app().await;

    for name in ["zeta", "Alpha", "beta"] {
        let body = json!({"name": name, "implementation": "Newznab"});
        let response = send(
            &app,
            Method::POST,
            "/api/v3/indexer",
            Some(&body.to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
    }

    let response = send(&app, Method::GET, "/api/v3/indexer", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let list = response_json(response).await;
    let names: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["Alpha", "beta", "zeta"]);
}

#[tokio::test]
async fn auth_setup_login_and_protected_routes() {
    let app = test_app().await;

    let status_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v3/auth/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(status_response.status(), StatusCode::OK);
    let status = response_json(status_response).await;
    assert_eq!(status["setupRequired"], true);

    let unauthorized = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v3/series")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

    let setup_response = app
        .clone()
        .oneshot(
            Request::post("/api/v3/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"admin","password":"correct horse"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(setup_response.status(), StatusCode::CREATED);
    let cookie = setup_response
        .headers()
        .get(header::SET_COOKIE)
        .expect("session cookie")
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let setup = response_json(setup_response).await;
    assert_eq!(setup["username"], "admin");

    let me_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v3/auth/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(me_response.status(), StatusCode::OK);
    assert_eq!(response_json(me_response).await["username"], "admin");

    let series_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v3/series")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(series_response.status(), StatusCode::OK);

    let repeat_setup = app
        .clone()
        .oneshot(
            Request::post("/api/v3/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"other","password":"correct horse"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(repeat_setup.status(), StatusCode::CONFLICT);

    let wrong_login = app
        .clone()
        .oneshot(
            Request::post("/api/v3/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"username":"admin","password":"wrong"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(wrong_login.status(), StatusCode::UNAUTHORIZED);

    let login_response = app
        .clone()
        .oneshot(
            Request::post("/api/v3/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"admin","password":"correct horse"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(login_response.status(), StatusCode::OK);

    let logout_response = app
        .clone()
        .oneshot(
            Request::post("/api/v3/auth/logout")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(logout_response.status(), StatusCode::NO_CONTENT);

    let after_logout = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v3/auth/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(after_logout.status(), StatusCode::UNAUTHORIZED);

    let api_key_response = app
        .oneshot(
            Request::builder()
                .uri("/api/v3/series")
                .header("x-api-key", API_KEY)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(api_key_response.status(), StatusCode::OK);
}
