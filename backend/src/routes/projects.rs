use crate::{
    error::{AppError, AppResult},
    middleware::authentication::AuthUser,
    models::project::{CreateProject, Project, UpdateProject},
    services::publishing,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Extension, Json, Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/projects", get(list).post(create))
        .route("/api/projects/:id", get(get_one).put(update).delete(remove))
}

/// Returns NotFound unless the project exists and belongs to the user.
pub async fn ensure_project_owned(s: &AppState, project_id: &str, user_id: &str) -> AppResult<()> {
    sqlx::query_as::<_, (i64,)>("SELECT 1 FROM projects WHERE id = ? AND user_id = ?")
        .bind(project_id)
        .bind(user_id)
        .fetch_optional(&s.pool)
        .await?
        .map(|_| ())
        .ok_or(AppError::NotFound)
}

async fn list(State(s): State<AppState>, Extension(a): Extension<AuthUser>) -> AppResult<Json<Vec<Project>>> {
    let rows = sqlx::query_as::<_, Project>("SELECT * FROM projects WHERE user_id = ? ORDER BY updated_at DESC")
        .bind(&a.id)
        .fetch_all(&s.pool)
        .await?;
    Ok(Json(rows))
}

async fn create(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Json(req): Json<CreateProject>,
) -> AppResult<(StatusCode, Json<Project>)> {
    req.validate()?;
    let now = chrono::Utc::now().to_rfc3339();
    let p = sqlx::query_as::<_, Project>(
        "INSERT INTO projects (id, user_id, name, description, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&a.id)
    .bind(req.name.trim())
    .bind(req.description.as_deref().unwrap_or("").trim())
    .bind(&now)
    .bind(&now)
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(p)))
}

async fn get_one(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<Json<Project>> {
    let p = sqlx::query_as::<_, Project>("SELECT * FROM projects WHERE id = ? AND user_id = ?")
        .bind(&id)
        .bind(&a.id)
        .fetch_one(&s.pool)
        .await?;
    Ok(Json(p))
}

async fn update(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(req): Json<UpdateProject>,
) -> AppResult<Json<Project>> {
    req.validate()?;
    let p = sqlx::query_as::<_, Project>(
        "UPDATE projects SET name = COALESCE(?, name), description = COALESCE(?, description), updated_at = ?
         WHERE id = ? AND user_id = ? RETURNING *",
    )
    .bind(req.name.as_deref().map(str::trim))
    .bind(req.description.as_deref().map(str::trim))
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(&id)
    .bind(&a.id)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(p))
}

async fn remove(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    ensure_project_owned(&s, &id, &a.id).await?;
    let slugs: Vec<(String,)> = sqlx::query_as(
        "SELECT p.slug FROM publications p JOIN websites w ON w.id = p.website_id WHERE w.project_id = ?",
    )
    .bind(&id)
    .fetch_all(&s.pool)
    .await?;
    sqlx::query("DELETE FROM projects WHERE id = ? AND user_id = ?").bind(&id).bind(&a.id).execute(&s.pool).await?;
    for (slug,) in slugs {
        publishing::remove_site_files(&s.config.publish_dir, &slug).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
