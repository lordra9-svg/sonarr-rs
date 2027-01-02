use std::sync::Arc;

use sqlx::SqlitePool;
use time::OffsetDateTime;

use crate::repositories::SeriesRepository;
use crate::repositories::auth::AuthRepository;
use crate::repositories::indexer::IndexerRepository;
use crate::repositories::sqlite::{
    SqliteAuthRepository, SqliteIndexerRepository, SqliteSeriesRepository,
};
use crate::services::{AuthService, IndexerService, SeriesService};
use crate::state::AppState;

pub async fn sqlite_state(
    pool: SqlitePool,
    api_key: Option<String>,
    secure_cookies: bool,
) -> AppState {
    let migration_version =
        sqlx::query_scalar::<_, i64>("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations")
            .fetch_one(&pool)
            .await
            .unwrap_or(0) as i32;
    let series_repository: Arc<dyn SeriesRepository> =
        Arc::new(SqliteSeriesRepository::new(pool.clone()));
    let indexer_repository: Arc<dyn IndexerRepository> =
        Arc::new(SqliteIndexerRepository::new(pool.clone()));
    let auth_repository: Arc<dyn AuthRepository> = Arc::new(SqliteAuthRepository::new(pool));

    let series = Arc::new(SeriesService::new(series_repository));
    let indexers = Arc::new(IndexerService::new(indexer_repository));
    let auth = Arc::new(AuthService::new(auth_repository, api_key, secure_cookies));

    AppState::new(
        series,
        indexers,
        auth,
        OffsetDateTime::now_utc(),
        migration_version,
    )
}
