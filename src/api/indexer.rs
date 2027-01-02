use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use serde_json::{Value, json};

use crate::AppState;
use crate::api::dto::IndexerInput;
use crate::api::indexer_resource::IndexerResource;
use crate::error::ApiError;

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<IndexerResource>>, ApiError> {
    let indexers = state.indexers.list().await?;
    let resources = indexers.iter().map(IndexerResource::from_indexer).collect();

    Ok(Json(resources))
}

pub async fn schema(State(state): State<AppState>) -> Result<Json<Vec<IndexerResource>>, ApiError> {
    let templates = state.indexers.schema();
    let resources = templates
        .iter()
        .map(IndexerResource::from_indexer)
        .collect();

    Ok(Json(resources))
}

pub async fn get(
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Json<IndexerResource>, ApiError> {
    let indexer = state.indexers.get(id).await?;

    Ok(Json(IndexerResource::from_indexer(&indexer)))
}

#[allow(clippy::type_complexity)]
pub async fn create(
    State(state): State<AppState>,
    Json(input): Json<IndexerInput>,
) -> Result<
    (
        StatusCode,
        [(header::HeaderName, String); 1],
        Json<IndexerResource>,
    ),
    ApiError,
> {
    let indexer = state.indexers.create(input.into_service()).await?;
    let location = format!("/api/v3/indexer/{}", indexer.id);

    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(IndexerResource::from_indexer(&indexer)),
    ))
}

#[allow(clippy::type_complexity)]
pub async fn update(
    Path(id): Path<i64>,
    State(state): State<AppState>,
    Json(input): Json<IndexerInput>,
) -> Result<
    (
        StatusCode,
        [(header::HeaderName, String); 1],
        Json<IndexerResource>,
    ),
    ApiError,
> {
    let indexer = state.indexers.update(id, input.into_service()).await?;
    let location = format!("/api/v3/indexer/{}", indexer.id);

    Ok((
        StatusCode::ACCEPTED,
        [(header::LOCATION, location)],
        Json(IndexerResource::from_indexer(&indexer)),
    ))
}

pub async fn delete(
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    state.indexers.delete(id).await?;

    Ok(Json(json!({})))
}

pub async fn test(
    State(state): State<AppState>,
    Json(input): Json<IndexerInput>,
) -> Result<Json<IndexerResource>, ApiError> {
    let indexer = state.indexers.test(input.into_service()).await?;

    Ok(Json(IndexerResource::from_indexer(&indexer)))
}
