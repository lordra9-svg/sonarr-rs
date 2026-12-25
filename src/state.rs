use std::sync::Arc;

use time::OffsetDateTime;

use crate::services::{AuthService, SeriesService};

#[derive(Clone)]
pub struct AppState {
    pub series: Arc<SeriesService>,
    pub auth: Arc<AuthService>,
    pub started_at: OffsetDateTime,
    pub migration_version: i32,
}

impl AppState {
    pub fn new(
        series: Arc<SeriesService>,
        auth: Arc<AuthService>,
        started_at: OffsetDateTime,
        migration_version: i32,
    ) -> Self {
        Self {
            series,
            auth,
            started_at,
            migration_version,
        }
    }
}
