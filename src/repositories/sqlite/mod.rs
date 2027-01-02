mod auth;
mod indexer;
mod rows;
mod series;

pub use auth::SqliteAuthRepository;
pub use indexer::SqliteIndexerRepository;
pub use series::SqliteSeriesRepository;

use crate::repositories::RepositoryError;

pub(crate) fn map_sqlx(error: sqlx::Error) -> RepositoryError {
    match &error {
        sqlx::Error::RowNotFound => RepositoryError::NotFound,
        sqlx::Error::Database(database_error) if database_error.is_unique_violation() => {
            RepositoryError::Conflict
        }
        _ => RepositoryError::Internal(error.into()),
    }
}
