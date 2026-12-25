use serde::Serialize;
use serde_json::Value;

use crate::models::{Season, Series};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesResource {
    pub id: i64,
    pub tvdb_id: i64,
    pub title: String,
    pub sort_title: String,
    pub status: String,
    pub ended: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overview: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    pub images: Vec<Value>,
    pub seasons: Vec<Season>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_profile_id: Option<i64>,
    pub language_profile_id: Option<i64>,
    pub season_folder: bool,
    pub monitored: bool,
    pub runtime: Option<i32>,
    pub series_type: String,
    pub tags: Vec<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_aired: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_folder_path: Option<String>,
    pub added: String,
    pub title_slug: String,
}

impl SeriesResource {
    pub fn from_series(series: &Series) -> Self {
        Self {
            id: series.id,
            tvdb_id: series.tvdb_id,
            title: series.title.clone(),
            sort_title: series.sort_title.clone(),
            status: series.status.clone(),
            ended: series.ended,
            overview: series.overview.clone(),
            network: series.network.clone(),
            images: Vec::new(),
            seasons: series.seasons.clone(),
            year: series.year,
            path: series.path.clone(),
            quality_profile_id: Some(series.quality_profile_id),
            language_profile_id: Some(series.language_profile_id),
            season_folder: series.season_folder,
            monitored: series.monitored,
            runtime: series.runtime,
            series_type: series.series_type.clone(),
            tags: series.tags.clone(),
            first_aired: series.first_aired.clone(),
            root_folder_path: series.root_folder_path.clone(),
            added: series.added.clone(),
            title_slug: title_slug(&series.title),
        }
    }
}

fn title_slug(title: &str) -> String {
    let mut slug = String::new();
    let mut pending_dash = false;

    for character in title.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
            pending_dash = false;
        } else if !slug.is_empty() && !pending_dash {
            slug.push('-');
            pending_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    if slug.is_empty() {
        "series".to_string()
    } else {
        slug
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_slug_normalizes_punctuation() {
        assert_eq!(title_slug("The Office (US)"), "the-office-us");
        assert_eq!(title_slug("  Dark  "), "dark");
        assert_eq!(title_slug("???"), "series");
    }
}
