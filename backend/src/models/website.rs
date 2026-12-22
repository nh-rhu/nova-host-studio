use super::check_len;
use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{types::Json, FromRow};

#[derive(Debug, Serialize, FromRow)]
pub struct Website {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub structure: Json<Value>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateWebsite {
    pub title: String,
    pub structure: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateWebsite {
    pub title: Option<String>,
    pub structure: Option<Value>,
}

impl CreateWebsite {
    pub fn validate(&self) -> AppResult<()> {
        check_len("title", &self.title, 1, 160)
    }
}

impl UpdateWebsite {
    pub fn validate(&self) -> AppResult<()> {
        match &self.title {
            Some(t) => check_len("title", t, 1, 160),
            None => Ok(()),
        }
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct Publication {
    pub id: String,
    pub website_id: String,
    pub slug: String,
    pub published_at: String,
}
