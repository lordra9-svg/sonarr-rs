pub mod auth;
pub mod dto;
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
        .route("/queue", get(queue::list))
}
