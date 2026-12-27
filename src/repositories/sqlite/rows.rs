use sqlx::FromRow;

use crate::models::{Indexer, IndexerField, Season, Series};

#[derive(FromRow)]
pub struct UserRow {
    pub id: i64,
    pub identifier: String,
    pub username: String,
    pub password_hash: String,
}

#[derive(FromRow)]
pub struct SeriesRow {
    pub id: i64,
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
    pub seasons: String,
    pub tags: String,
    pub added: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(FromRow)]
pub struct IndexerRow {
    pub id: i64,
    pub name: String,
    pub implementation: String,
    pub config_contract: String,
    pub enable_rss: bool,
    pub enable_automatic_search: bool,
    pub enable_interactive_search: bool,
    pub priority: i64,
    pub download_client_id: i64,
    pub tags: String,
    pub fields: String,
    pub added: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<IndexerRow> for Indexer {
    fn from(row: IndexerRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            implementation: row.implementation,
            config_contract: row.config_contract,
            enable_rss: row.enable_rss,
            enable_automatic_search: row.enable_automatic_search,
            enable_interactive_search: row.enable_interactive_search,
            priority: row.priority,
            download_client_id: row.download_client_id,
            tags: serde_json::from_str::<Vec<i64>>(&row.tags).unwrap_or_default(),
            fields: serde_json::from_str::<Vec<IndexerField>>(&row.fields).unwrap_or_default(),
            added: row.added,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

impl From<SeriesRow> for Series {
    fn from(row: SeriesRow) -> Self {
        Self {
            id: row.id,
            tvdb_id: row.tvdb_id,
            title: row.title,
            sort_title: row.sort_title,
            year: row.year,
            overview: row.overview,
            network: row.network,
            runtime: row.runtime,
            series_type: row.series_type,
            status: row.status,
            ended: row.ended,
            first_aired: row.first_aired,
            monitored: row.monitored,
            season_folder: row.season_folder,
            quality_profile_id: row.quality_profile_id,
            language_profile_id: row.language_profile_id,
            path: row.path,
            root_folder_path: row.root_folder_path,
            seasons: serde_json::from_str::<Vec<Season>>(&row.seasons).unwrap_or_default(),
            tags: serde_json::from_str(&row.tags).unwrap_or_default(),
            added: row.added,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}
