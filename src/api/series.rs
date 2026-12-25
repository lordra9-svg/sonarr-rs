use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use serde::Deserialize;

use crate::AppState;
use crate::api::dto::{ListSeriesQuery, SeriesInput};
use crate::api::series_resource::SeriesResource;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSeriesQuery {
    pub delete_files: Option<bool>,
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListSeriesQuery>,
) -> Result<Json<Vec<SeriesResource>>, ApiError> {
    let series = state.series.list(query.tvdb_id).await?;
    let resources = series.iter().map(SeriesResource::from_series).collect();

    Ok(Json(resources))
}

pub async fn get(
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Json<SeriesResource>, ApiError> {
    let series = state.series.get(id).await?;

    Ok(Json(SeriesResource::from_series(&series)))
}

#[allow(clippy::type_complexity)]
pub async fn create(
    State(state): State<AppState>,
    Json(input): Json<SeriesInput>,
) -> Result<
    (
        StatusCode,
        [(header::HeaderName, String); 1],
        Json<SeriesResource>,
    ),
    ApiError,
> {
    let series = state.series.create(input.into_create()).await?;
    let location = format!("/api/v3/series/{}", series.id);

    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(SeriesResource::from_series(&series)),
    ))
}

#[allow(clippy::type_complexity)]
pub async fn update(
    Path(id): Path<i64>,
    State(state): State<AppState>,
    Json(input): Json<SeriesInput>,
) -> Result<
    (
        StatusCode,
        [(header::HeaderName, String); 1],
        Json<SeriesResource>,
    ),
    ApiError,
> {
    let series = state.series.update(id, input.into_update()).await?;
    let location = format!("/api/v3/series/{}", series.id);

    Ok((
        StatusCode::ACCEPTED,
        [(header::LOCATION, location)],
        Json(SeriesResource::from_series(&series)),
    ))
}

pub async fn delete(
    Path(id): Path<i64>,
    State(state): State<AppState>,
    Query(query): Query<DeleteSeriesQuery>,
) -> Result<StatusCode, ApiError> {
    if query.delete_files.unwrap_or(false) {
        return Err(ApiError::NotImplemented(
            "deleteFiles is not supported".to_string(),
        ));
    }

    state.series.delete(id).await?;

    Ok(StatusCode::OK)
}
