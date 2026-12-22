use super::check_len;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, FromRow)]
pub struct Project {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateProject {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProject {
    pub name: Option<String>,
    pub description: Option<String>,
}

impl CreateProject {
    pub fn validate(&self) -> AppResult<()> {
        check_len("name", &self.name, 1, 120)?;
        check_len_opt("description", self.description.as_deref())
    }
}

impl UpdateProject {
    pub fn validate(&self) -> AppResult<()> {
        if let Some(n) = &self.name {
            check_len("name", n, 1, 120)?;
        }
        check_len_opt("description", self.description.as_deref())
    }
}

fn check_len_opt(field: &str, v: Option<&str>) -> AppResult<()> {
    match v {
        Some(s) => check_len(field, s, 0, 1000),
        None => Ok(()),
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct Domain {
    pub id: String,
    pub project_id: String,
    pub domain: String,
    pub verified: bool,
    pub verify_token: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct AddDomain {
    pub domain: String,
}

/// Returns the normalised (lowercase) domain name or a validation error.
pub fn normalize_domain(input: &str) -> AppResult<String> {
    let d = input.trim().trim_end_matches('.').to_lowercase();
    let bad = || AppError::BadRequest("invalid domain name".into());
    if d.len() > 253 || !d.contains('.') {
        return Err(bad());
    }
    for label in d.split('.') {
        let ok = !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !ok {
            return Err(bad());
        }
    }
    Ok(d)
}
