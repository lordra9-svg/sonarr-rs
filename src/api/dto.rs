use serde::Deserialize;
use serde_json::Value;

use crate::models::Season;
use crate::services::indexer::IndexerInput as IndexerServiceInput;
use crate::services::series::{CreateSeriesInput, UpdateSeriesInput};

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SeriesInput {
    pub id: Option<i64>,
    pub tvdb_id: Option<i64>,
    pub title: Option<String>,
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
}

impl SeriesInput {
    pub fn into_create(self) -> CreateSeriesInput {
        CreateSeriesInput {
            tvdb_id: self.tvdb_id.unwrap_or(0),
            title: self.title.unwrap_or_default(),
            year: self.year,
            overview: self.overview,
            network: self.network,
            runtime: self.runtime,
            series_type: self.series_type,
            status: self.status,
            ended: self.ended,
            first_aired: self.first_aired,
            monitored: self.monitored,
            season_folder: self.season_folder,
            quality_profile_id: self.quality_profile_id,
            language_profile_id: self.language_profile_id,
            path: self.path,
            root_folder_path: self.root_folder_path,
            seasons: self.seasons,
            tags: self.tags,
        }
    }

    pub fn into_update(self) -> UpdateSeriesInput {
        UpdateSeriesInput {
            title: self.title,
            year: self.year,
            overview: self.overview,
            network: self.network,
            runtime: self.runtime,
            series_type: self.series_type,
            status: self.status,
            ended: self.ended,
            first_aired: self.first_aired,
            monitored: self.monitored,
            season_folder: self.season_folder,
            quality_profile_id: self.quality_profile_id,
            language_profile_id: self.language_profile_id,
            path: self.path,
            root_folder_path: self.root_folder_path,
            seasons: self.seasons,
            tags: self.tags,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSeriesQuery {
    pub tvdb_id: Option<i64>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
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

impl IndexerInput {
    pub fn into_service(self) -> IndexerServiceInput {
        IndexerServiceInput {
            id: self.id,
            name: self.name,
            implementation: self.implementation,
            config_contract: self.config_contract,
            enable_rss: self.enable_rss,
            enable_automatic_search: self.enable_automatic_search,
            enable_interactive_search: self.enable_interactive_search,
            priority: self.priority,
            download_client_id: self.download_client_id,
            tags: self.tags,
            fields: self.fields,
        }
    }
}
