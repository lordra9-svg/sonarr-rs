use std::sync::Arc;

use time::OffsetDateTime;

use crate::services::{AuthService, IndexerService, SeriesService};

#[derive(Clone)]
pub struct AppState {
    pub series: Arc<SeriesService>,
    pub indexers: Arc<IndexerService>,
    pub auth: Arc<AuthService>,
    pub started_at: OffsetDateTime,
    pub migration_version: i32,
}

impl AppState {
    pub fn new(
        series: Arc<SeriesService>,
        indexers: Arc<IndexerService>,
        auth: Arc<AuthService>,
        started_at: OffsetDateTime,
        migration_version: i32,
    ) -> Self {
        Self {
            series,
            indexers,
            auth,
            started_at,
            migration_version,
        }
    }
}
