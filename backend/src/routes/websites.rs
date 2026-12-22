use crate::{
    error::AppResult,
    middleware::authentication::AuthUser,
    models::website::{CreateWebsite, UpdateWebsite, Website},
    routes::projects::ensure_project_owned,
    services::{publishing, website_builder},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Extension, Json, Router,
};
use serde_json::Value;
use sqlx::types::Json as SqlJson;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/projects/:id/websites", get(list).post(create))
        .route("/api/websites/:id", get(get_one).put(update).delete(remove))
}

pub async fn insert_website(s: &AppState, project_id: &str, title: &str, structure: Value) -> AppResult<Website> {
    website_builder::validate_structure(&structure)?;
    let now = chrono::Utc::now().to_rfc3339();
    let w = sqlx::query_as::<_, Website>(
        "INSERT INTO websites (id, project_id, title, structure, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(project_id)
    .bind(title.trim())
    .bind(SqlJson(structure))
    .bind(&now)
    .bind(&now)
    .fetch_one(&s.pool)
    .await?;
    Ok(w)
}

/// Fetches a website only if it belongs to a project owned by the user.
pub async fn fetch_owned_website(s: &AppState, website_id: &str, user_id: &str) -> AppResult<Website> {
    Ok(sqlx::query_as::<_, Website>(
        "SELECT w.* FROM websites w JOIN projects p ON p.id = w.project_id WHERE w.id = ? AND p.user_id = ?",
    )
    .bind(website_id)
    .bind(user_id)
    .fetch_one(&s.pool)
    .await?)
}

async fn list(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(project_id): Path<String>,
) -> AppResult<Json<Vec<Website>>> {
    ensure_project_owned(&s, &project_id, &a.id).await?;
    let rows = sqlx::query_as::<_, Website>("SELECT * FROM websites WHERE project_id = ? ORDER BY updated_at DESC")
        .bind(&project_id)
        .fetch_all(&s.pool)
        .await?;
    Ok(Json(rows))
}

async fn create(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(project_id): Path<String>,
    Json(req): Json<CreateWebsite>,
) -> AppResult<(StatusCode, Json<Website>)> {
    req.validate()?;
    ensure_project_owned(&s, &project_id, &a.id).await?;
    let structure = req.structure.unwrap_or_else(website_builder::empty_structure);
    let w = insert_website(&s, &project_id, &req.title, structure).await?;
    Ok((StatusCode::CREATED, Json(w)))
}

async fn get_one(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<Json<Website>> {
    Ok(Json(fetch_owned_website(&s, &id, &a.id).await?))
}

async fn update(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(req): Json<UpdateWebsite>,
) -> AppResult<Json<Website>> {
    req.validate()?;
    if let Some(st) = &req.structure {
        website_builder::validate_structure(st)?;
    }
    fetch_owned_website(&s, &id, &a.id).await?;
    let w = sqlx::query_as::<_, Website>(
        "UPDATE websites SET title = COALESCE(?, title), structure = COALESCE(?, structure), updated_at = ?
         WHERE id = ? RETURNING *",
    )
    .bind(req.title.as_deref().map(str::trim))
    .bind(req.structure.map(SqlJson))
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(&id)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(w))
}

async fn remove(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    fetch_owned_website(&s, &id, &a.id).await?;
    let slug: Option<(String,)> = sqlx::query_as("SELECT slug FROM publications WHERE website_id = ?")
        .bind(&id)
        .fetch_optional(&s.pool)
        .await?;
    sqlx::query("DELETE FROM websites WHERE id = ?").bind(&id).execute(&s.pool).await?;
    if let Some((slug,)) = slug {
        publishing::remove_site_files(&s.config.publish_dir, &slug).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
