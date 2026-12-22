use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{types::Json, FromRow};

#[derive(Debug, Serialize, FromRow)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub structure: Json<Value>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct UseTemplate {
    pub project_id: String,
    pub title: Option<String>,
}
