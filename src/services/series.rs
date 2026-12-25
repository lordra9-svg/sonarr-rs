use std::sync::Arc;

use super::ServiceError;
use super::ValidationError;
use super::now_rfc3339;
use crate::models::{Season, Series};
use crate::repositories::{NewSeries, RepositoryError, SeriesChanges, SeriesRepository};

pub const DEFAULT_SERIES_TYPE: &str = "standard";
pub const DEFAULT_STATUS: &str = "continuing";
const SERIES_TYPES: &[&str] = &["standard", "daily", "anime"];
const SERIES_STATUSES: &[&str] = &["continuing", "ended", "upcoming"];

pub struct CreateSeriesInput {
    pub tvdb_id: i64,
    pub title: String,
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

pub struct UpdateSeriesInput {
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

pub struct SeriesService {
    repository: Arc<dyn SeriesRepository>,
}

impl SeriesService {
    pub fn new(repository: Arc<dyn SeriesRepository>) -> Self {
        Self { repository }
    }

    pub async fn list(&self, tvdb_id: Option<i64>) -> Result<Vec<Series>, ServiceError> {
        if let Some(tvdb_id) = tvdb_id {
            return Ok(self
                .repository
                .get_by_tvdb_id(tvdb_id)
                .await?
                .into_iter()
                .collect());
        }

        Ok(self.repository.list().await?)
    }

    pub async fn get(&self, id: i64) -> Result<Series, ServiceError> {
        self.repository
            .get(id)
            .await?
            .ok_or_else(|| ServiceError::NotFound(format!("series {id}")))
    }

    pub async fn create(&self, input: CreateSeriesInput) -> Result<Series, ServiceError> {
        let mut errors = Vec::new();

        if input.tvdb_id <= 0 {
            errors.push(
                ValidationError::new("tvdbId", "TvdbId must be greater than 0")
                    .with_attempted(input.tvdb_id),
            );
        } else if self
            .repository
            .get_by_tvdb_id(input.tvdb_id)
            .await?
            .is_some()
        {
            errors.push(
                ValidationError::new("tvdbId", "This series has already been added to Sonarr")
                    .with_attempted(input.tvdb_id),
            );
        }

        let title = input.title.trim();
        if title.is_empty() {
            errors.push(ValidationError::new("title", "Title is required"));
        }

        let series_type =
            match validate_series_type(input.series_type.as_deref().unwrap_or(DEFAULT_SERIES_TYPE))
            {
                Ok(value) => value,
                Err(error) => {
                    errors.push(error);
                    DEFAULT_SERIES_TYPE.to_string()
                }
            };
        let status = match validate_status(input.status.as_deref().unwrap_or(DEFAULT_STATUS)) {
            Ok(value) => value,
            Err(error) => {
                errors.push(error);
                DEFAULT_STATUS.to_string()
            }
        };
        let first_aired = match input.first_aired.as_deref().map(str::trim) {
            Some("") | None => None,
            Some(value) => match validate_first_aired(value) {
                Ok(value) => Some(value),
                Err(error) => {
                    errors.push(error);
                    None
                }
            },
        };
        let quality_profile_id = input.quality_profile_id.unwrap_or(1);
        if quality_profile_id <= 0 {
            errors.push(
                ValidationError::new(
                    "qualityProfileId",
                    "QualityProfileId must be greater than 0",
                )
                .with_attempted(quality_profile_id),
            );
        }
        let language_profile_id = input.language_profile_id.unwrap_or(1);
        if language_profile_id <= 0 {
            errors.push(
                ValidationError::new(
                    "languageProfileId",
                    "LanguageProfileId must be greater than 0",
                )
                .with_attempted(language_profile_id),
            );
        }
        if input.runtime.is_some_and(|value| value <= 0) {
            errors.push(
                ValidationError::new("runtime", "Runtime must be greater than 0")
                    .with_attempted(input.runtime.unwrap_or_default()),
            );
        }
        let seasons = match validate_seasons(input.seasons.as_deref().unwrap_or(&[])) {
            Ok(value) => value,
            Err(error) => {
                errors.push(error);
                Vec::new()
            }
        };
        let tags = match validate_tags(input.tags.as_deref().unwrap_or(&[])) {
            Ok(value) => value,
            Err(error) => {
                errors.push(error);
                Vec::new()
            }
        };

        if !errors.is_empty() {
            return Err(ServiceError::Validation(errors));
        }

        let tvdb_id = input.tvdb_id;
        let now = now_rfc3339();
        let series = NewSeries {
            tvdb_id,
            title: title.to_string(),
            sort_title: sort_title(title),
            year: input.year,
            overview: input.overview,
            network: input.network,
            runtime: input.runtime,
            series_type,
            status,
            ended: input.ended.unwrap_or(false),
            first_aired,
            monitored: input.monitored.unwrap_or(true),
            season_folder: input.season_folder.unwrap_or(true),
            quality_profile_id,
            language_profile_id,
            path: input.path,
            root_folder_path: input.root_folder_path,
            seasons,
            tags,
            added: now.clone(),
            created_at: now.clone(),
            updated_at: now,
        };

        match self.repository.create(series).await {
            Ok(series) => Ok(series),
            Err(RepositoryError::Conflict) => Err(ServiceError::Validation(vec![
                ValidationError::new("tvdbId", "This series has already been added to Sonarr")
                    .with_attempted(tvdb_id),
            ])),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn update(&self, id: i64, input: UpdateSeriesInput) -> Result<Series, ServiceError> {
        let _existing = self.get(id).await?;
        let UpdateSeriesInput {
            title,
            year,
            overview,
            network,
            runtime,
            series_type,
            status,
            ended,
            first_aired,
            monitored,
            season_folder,
            quality_profile_id,
            language_profile_id,
            path,
            root_folder_path,
            seasons,
            tags,
        } = input;
        let mut errors = Vec::new();

        let title = match title {
            Some(title) => {
                let title = title.trim();
                if title.is_empty() {
                    errors.push(ValidationError::new("title", "Title is required"));
                    None
                } else {
                    Some(title.to_string())
                }
            }
            None => None,
        };
        let sort_title = title.as_deref().map(sort_title);
        let series_type = match series_type {
            Some(value) => match validate_series_type(&value) {
                Ok(value) => Some(value),
                Err(error) => {
                    errors.push(error);
                    None
                }
            },
            None => None,
        };
        let status = match status {
            Some(value) => match validate_status(&value) {
                Ok(value) => Some(value),
                Err(error) => {
                    errors.push(error);
                    None
                }
            },
            None => None,
        };
        let first_aired = match first_aired {
            Some(value) => match validate_first_aired(&value) {
                Ok(value) => Some(value),
                Err(error) => {
                    errors.push(error);
                    None
                }
            },
            None => None,
        };
        let quality_profile_id = match quality_profile_id {
            Some(value) if value <= 0 => {
                errors.push(
                    ValidationError::new(
                        "qualityProfileId",
                        "QualityProfileId must be greater than 0",
                    )
                    .with_attempted(value),
                );
                None
            }
            other => other,
        };
        let language_profile_id = match language_profile_id {
            Some(value) if value <= 0 => {
                errors.push(
                    ValidationError::new(
                        "languageProfileId",
                        "LanguageProfileId must be greater than 0",
                    )
                    .with_attempted(value),
                );
                None
            }
            other => other,
        };
        if runtime.is_some_and(|value| value <= 0) {
            errors.push(
                ValidationError::new("runtime", "Runtime must be greater than 0")
                    .with_attempted(runtime.unwrap_or_default()),
            );
        }
        let seasons = match seasons {
            Some(seasons) => match validate_seasons(&seasons) {
                Ok(value) => Some(value),
                Err(error) => {
                    errors.push(error);
                    None
                }
            },
            None => None,
        };
        let tags = match tags {
            Some(tags) => match validate_tags(&tags) {
                Ok(value) => Some(value),
                Err(error) => {
                    errors.push(error);
                    None
                }
            },
            None => None,
        };

        if !errors.is_empty() {
            return Err(ServiceError::Validation(errors));
        }

        let changes = SeriesChanges {
            title,
            sort_title,
            year,
            overview,
            network,
            runtime,
            series_type,
            status,
            ended,
            first_aired,
            monitored,
            season_folder,
            quality_profile_id,
            language_profile_id,
            path,
            root_folder_path,
            seasons,
            tags,
            updated_at: now_rfc3339(),
        };

        self.repository
            .update(id, changes)
            .await?
            .ok_or_else(|| ServiceError::NotFound(format!("series {id}")))
    }

    pub async fn delete(&self, id: i64) -> Result<(), ServiceError> {
        if !self.repository.delete(id).await? {
            return Err(ServiceError::NotFound(format!("series {id}")));
        }

        Ok(())
    }
}

fn validate_series_type(value: &str) -> Result<String, ValidationError> {
    validate_choice("seriesType", "SeriesType", SERIES_TYPES, value)
}

fn validate_status(value: &str) -> Result<String, ValidationError> {
    validate_choice("status", "Status", SERIES_STATUSES, value)
}

fn validate_choice(
    property: &str,
    label: &str,
    choices: &[&str],
    value: &str,
) -> Result<String, ValidationError> {
    let value = value.trim();
    let Some(canonical) = choices
        .iter()
        .find(|candidate| candidate.eq_ignore_ascii_case(value))
    else {
        return Err(ValidationError::new(
            property,
            format!("{label} must be one of {}", choices.join(", ")),
        )
        .with_attempted(value));
    };

    Ok((*canonical).to_string())
}

fn validate_first_aired(value: &str) -> Result<String, ValidationError> {
    let value = value.trim();
    let parsed = (|| {
        let mut parts = value.split('-');
        let year: i32 = parts.next()?.parse().ok()?;
        let month: u8 = parts.next()?.parse().ok()?;
        let day: u8 = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let month = time::Month::try_from(month).ok()?;
        time::Date::from_calendar_date(year, month, day).ok()
    })();

    if parsed.is_none() {
        return Err(ValidationError::new(
            "firstAired",
            "FirstAired must be a valid date in YYYY-MM-DD format",
        )
        .with_attempted(value));
    }

    Ok(value.to_string())
}

fn validate_seasons(seasons: &[Season]) -> Result<Vec<Season>, ValidationError> {
    if let Some(invalid) = seasons
        .iter()
        .find(|season| !(0..=10_000).contains(&season.season_number))
    {
        return Err(
            ValidationError::new("seasons", "Season numbers must be between 0 and 10000")
                .with_attempted(invalid.season_number),
        );
    }

    let mut sorted = seasons.to_vec();
    sorted.sort_by_key(|season| season.season_number);
    if sorted
        .windows(2)
        .any(|pair| pair[0].season_number == pair[1].season_number)
    {
        return Err(ValidationError::new(
            "seasons",
            "Season numbers must be unique",
        ));
    }

    Ok(sorted)
}

fn validate_tags(tags: &[i64]) -> Result<Vec<i64>, ValidationError> {
    if let Some(invalid) = tags.iter().find(|tag| **tag < 0) {
        return Err(
            ValidationError::new("tags", "Tag ids must not be negative").with_attempted(*invalid)
        );
    }

    let mut sorted = tags.to_vec();
    sorted.sort_unstable();
    sorted.dedup();

    Ok(sorted)
}

pub(crate) fn sort_title(title: &str) -> String {
    let lower = title.trim().to_lowercase();

    for article in ["the ", "a ", "an "] {
        if let Some(rest) = lower.strip_prefix(article) {
            let rest = rest.trim();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }

    lower
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_title_strips_leading_articles() {
        assert_eq!(sort_title("The Office"), "office");
        assert_eq!(sort_title("A Series"), "series");
        assert_eq!(sort_title("An Anime"), "anime");
        assert_eq!(sort_title("The"), "the");
        assert_eq!(sort_title("Dark"), "dark");
    }

    #[test]
    fn validates_seasons_and_tags() {
        let seasons = validate_seasons(&[
            Season {
                season_number: 2,
                monitored: true,
            },
            Season {
                season_number: 0,
                monitored: false,
            },
        ])
        .unwrap();
        assert_eq!(seasons[0].season_number, 0);
        assert_eq!(seasons[1].season_number, 2);
        assert!(
            validate_seasons(&[
                Season {
                    season_number: 1,
                    monitored: true
                },
                Season {
                    season_number: 1,
                    monitored: false
                }
            ])
            .is_err()
        );
        assert_eq!(validate_tags(&[4, 2, 4]).unwrap(), vec![2, 4]);
        assert!(validate_tags(&[-1]).is_err());
    }
}
