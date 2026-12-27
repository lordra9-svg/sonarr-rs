pub mod auth;
pub mod dto;
pub mod indexer;
pub mod indexer_resource;
pub mod queue;
pub mod series;
pub mod series_resource;
pub mod system;

use axum::Router;
use axum::routing::{get, post};

use crate::AppState;

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/auth/status", get(auth::status))
        .route("/auth/setup", post(auth::setup))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
}

pub fn protected_router() -> Router<AppState> {
    Router::new()
        .route("/auth/me", get(auth::me))
        .route("/system/status", get(system::status))
        .route("/series", get(series::list).post(series::create))
        .route(
            "/series/{id}",
            get(series::get).put(series::update).delete(series::delete),
        )
        .route("/indexer", get(indexer::list).post(indexer::create))
        .route("/indexer/schema", get(indexer::schema))
        .route("/indexer/test", post(indexer::test))
        .route(
            "/indexer/{id}",
            get(indexer::get)
                .put(indexer::update)
                .delete(indexer::delete),
        )
        .route("/queue", get(queue::list))
}
