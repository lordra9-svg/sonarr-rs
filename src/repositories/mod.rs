use async_trait::async_trait;

use crate::models::{Season, Series};

pub mod auth;
pub mod indexer;
pub mod sqlite;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("not found")]
    NotFound,
    #[error("conflict")]
    Conflict,
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub struct NewSeries {
    pub tvdb_id: i64,
    pub title: String,
    pub sort_title: String,
    pub year: Option<i32>,
    pub overview: Option<String>,
    pub network: Option<String>,
    pub runtime: Option<i32>,
    pub series_type: String,
    pub status: String,
    pub ended: bool,
    pub first_aired: Option<String>,
    pub monitored: bool,
    pub season_folder: bool,
    pub quality_profile_id: i64,
    pub language_profile_id: i64,
    pub path: Option<String>,
    pub root_folder_path: Option<String>,
    pub seasons: Vec<Season>,
    pub tags: Vec<i64>,
    pub added: String,
    pub created_at: String,
    pub updated_at: String,
}

pub struct SeriesChanges {
    pub title: Option<String>,
    pub sort_title: Option<String>,
    pub year: Option<i32>,
    pub overview: Option<String>,
    pub network: Option<String>,
    pub runtime: Option<i32>,
    pub series_type: Option<String>,
    pub status: Option<String>,
    pub ended: Option<bool>,
    pub first_aired: Option<String>,
    pub monitored: Option<bool>,
    pub season_folder: Option<bool>,
    pub quality_profile_id: Option<i64>,
    pub language_profile_id: Option<i64>,
    pub path: Option<String>,
    pub root_folder_path: Option<String>,
    pub seasons: Option<Vec<Season>>,
    pub tags: Option<Vec<i64>>,
    pub updated_at: String,
}

#[async_trait]
pub trait SeriesRepository: Send + Sync {
    async fn list(&self) -> Result<Vec<Series>, RepositoryError>;
    async fn get(&self, id: i64) -> Result<Option<Series>, RepositoryError>;
    async fn get_by_tvdb_id(&self, tvdb_id: i64) -> Result<Option<Series>, RepositoryError>;
    async fn create(&self, series: NewSeries) -> Result<Series, RepositoryError>;
    async fn update(
        &self,
        id: i64,
        changes: SeriesChanges,
    ) -> Result<Option<Series>, RepositoryError>;
    async fn delete(&self, id: i64) -> Result<bool, RepositoryError>;
}
