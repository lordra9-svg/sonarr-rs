use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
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
    assert_eq!(body["migrationVersion"], 2);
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
