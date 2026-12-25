use async_trait::async_trait;
use sqlx::SqlitePool;

use super::map_sqlx;
use super::rows::SeriesRow;
use crate::models::Series;
use crate::repositories::{NewSeries, RepositoryError, SeriesChanges, SeriesRepository};

pub struct SqliteSeriesRepository {
    pool: SqlitePool,
}

impl SqliteSeriesRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SeriesRepository for SqliteSeriesRepository {
    async fn list(&self) -> Result<Vec<Series>, RepositoryError> {
        let rows = sqlx::query_as::<_, SeriesRow>(
            "SELECT id, tvdb_id, title, sort_title, year, overview, network, runtime, series_type, status, ended, first_aired, monitored, season_folder, quality_profile_id, language_profile_id, path, root_folder_path, seasons, tags, added, created_at, updated_at FROM series ORDER BY sort_title COLLATE NOCASE, title COLLATE NOCASE",
        )
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        Ok(rows.into_iter().map(Series::from).collect())
    }

    async fn get(&self, id: i64) -> Result<Option<Series>, RepositoryError> {
        let row = sqlx::query_as::<_, SeriesRow>(
            "SELECT id, tvdb_id, title, sort_title, year, overview, network, runtime, series_type, status, ended, first_aired, monitored, season_folder, quality_profile_id, language_profile_id, path, root_folder_path, seasons, tags, added, created_at, updated_at FROM series WHERE id = ?",
        )
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        Ok(row.map(Series::from))
    }

    async fn get_by_tvdb_id(&self, tvdb_id: i64) -> Result<Option<Series>, RepositoryError> {
        let row = sqlx::query_as::<_, SeriesRow>(
            "SELECT id, tvdb_id, title, sort_title, year, overview, network, runtime, series_type, status, ended, first_aired, monitored, season_folder, quality_profile_id, language_profile_id, path, root_folder_path, seasons, tags, added, created_at, updated_at FROM series WHERE tvdb_id = ?",
        )
            .bind(tvdb_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        Ok(row.map(Series::from))
    }

    async fn create(&self, series: NewSeries) -> Result<Series, RepositoryError> {
        let seasons = serde_json::to_string(&series.seasons).unwrap_or_else(|_| "[]".to_string());
        let tags = serde_json::to_string(&series.tags).unwrap_or_else(|_| "[]".to_string());
        let row = sqlx::query_as::<_, SeriesRow>(
            "INSERT INTO series (tvdb_id, title, sort_title, year, overview, network, runtime, series_type, status, ended, first_aired, monitored, season_folder, quality_profile_id, language_profile_id, path, root_folder_path, seasons, tags, added, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             RETURNING id, tvdb_id, title, sort_title, year, overview, network, runtime, series_type, status, ended, first_aired, monitored, season_folder, quality_profile_id, language_profile_id, path, root_folder_path, seasons, tags, added, created_at, updated_at",
        )
            .bind(series.tvdb_id)
            .bind(series.title)
            .bind(series.sort_title)
            .bind(series.year)
            .bind(series.overview)
            .bind(series.network)
            .bind(series.runtime)
            .bind(series.series_type)
            .bind(series.status)
            .bind(series.ended)
            .bind(series.first_aired)
            .bind(series.monitored)
            .bind(series.season_folder)
            .bind(series.quality_profile_id)
            .bind(series.language_profile_id)
            .bind(series.path)
            .bind(series.root_folder_path)
            .bind(seasons)
            .bind(tags)
            .bind(series.added)
            .bind(series.created_at)
            .bind(series.updated_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx)?;

        Ok(row.into())
    }

    async fn update(
        &self,
        id: i64,
        changes: SeriesChanges,
    ) -> Result<Option<Series>, RepositoryError> {
        let seasons = changes
            .seasons
            .as_ref()
            .map(|seasons| serde_json::to_string(seasons).unwrap_or_else(|_| "[]".to_string()));
        let tags = changes
            .tags
            .as_ref()
            .map(|tags| serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string()));
        let row = sqlx::query_as::<_, SeriesRow>(
            "UPDATE series
             SET title = COALESCE(?, title),
                 sort_title = COALESCE(?, sort_title),
                 year = COALESCE(?, year),
                 overview = COALESCE(?, overview),
                 network = COALESCE(?, network),
                 runtime = COALESCE(?, runtime),
                 series_type = COALESCE(?, series_type),
                 status = COALESCE(?, status),
                 ended = COALESCE(?, ended),
                 first_aired = COALESCE(?, first_aired),
                 monitored = COALESCE(?, monitored),
                 season_folder = COALESCE(?, season_folder),
                 quality_profile_id = COALESCE(?, quality_profile_id),
                 language_profile_id = COALESCE(?, language_profile_id),
                 path = COALESCE(?, path),
                 root_folder_path = COALESCE(?, root_folder_path),
                 seasons = COALESCE(?, seasons),
                 tags = COALESCE(?, tags),
                 updated_at = ?
             WHERE id = ?
             RETURNING id, tvdb_id, title, sort_title, year, overview, network, runtime, series_type, status, ended, first_aired, monitored, season_folder, quality_profile_id, language_profile_id, path, root_folder_path, seasons, tags, added, created_at, updated_at",
        )
            .bind(changes.title)
            .bind(changes.sort_title)
            .bind(changes.year)
            .bind(changes.overview)
            .bind(changes.network)
            .bind(changes.runtime)
            .bind(changes.series_type)
            .bind(changes.status)
            .bind(changes.ended)
            .bind(changes.first_aired)
            .bind(changes.monitored)
            .bind(changes.season_folder)
            .bind(changes.quality_profile_id)
            .bind(changes.language_profile_id)
            .bind(changes.path)
            .bind(changes.root_folder_path)
            .bind(seasons)
            .bind(tags)
            .bind(changes.updated_at)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        Ok(row.map(Series::from))
    }

    async fn delete(&self, id: i64) -> Result<bool, RepositoryError> {
        let result = sqlx::query("DELETE FROM series WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx)?;

        Ok(result.rows_affected() > 0)
    }
}
