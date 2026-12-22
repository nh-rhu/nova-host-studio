use crate::{
    error::{AppError, AppResult},
    middleware::authentication::AuthUser,
    models::file::{clean_name, sniff_image, StoredFile},
    routes::projects::ensure_project_owned,
    state::AppState,
};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get},
    Extension, Json, Router,
};
use serde::Deserialize;

const MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;
const MAX_PROJECT_BYTES: i64 = 100 * 1024 * 1024;

pub fn public() -> Router<AppState> {
    Router::new().route("/files/:id", get(serve_file))
}

pub fn protected() -> Router<AppState> {
    Router::new()
        .route(
            "/api/projects/:id/files",
            get(list).post(upload).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES + 1024)),
        )
        .route("/api/files/:id", delete(remove))
}

#[derive(Deserialize)]
struct UploadQuery {
    name: Option<String>,
}

async fn list(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(project_id): Path<String>,
) -> AppResult<Json<Vec<StoredFile>>> {
    ensure_project_owned(&s, &project_id, &a.id).await?;
    Ok(Json(
        sqlx::query_as::<_, StoredFile>("SELECT * FROM files WHERE project_id = ? ORDER BY created_at DESC")
            .bind(&project_id)
            .fetch_all(&s.pool)
            .await?,
    ))
}

/// Raw-body upload: `POST /api/projects/:id/files?name=photo.png` with the image bytes as the body.
async fn upload(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(project_id): Path<String>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> AppResult<(StatusCode, Json<StoredFile>)> {
    ensure_project_owned(&s, &project_id, &a.id).await?;
    if body.is_empty() {
        return Err(AppError::BadRequest("empty upload".into()));
    }
    let (content_type, ext) = sniff_image(&body)
        .ok_or_else(|| AppError::BadRequest("only PNG, JPEG, GIF and WebP images are allowed".into()))?;
    let used: (i64,) = sqlx::query_as("SELECT COALESCE(SUM(size_bytes), 0) FROM files WHERE project_id = ?")
        .bind(&project_id)
        .fetch_one(&s.pool)
        .await?;
    if used.0 + body.len() as i64 > MAX_PROJECT_BYTES {
        return Err(AppError::BadRequest("project storage limit (100 MB) reached".into()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    tokio::fs::create_dir_all(&s.config.upload_dir).await?;
    tokio::fs::write(s.config.upload_dir.join(format!("{id}.{ext}")), &body).await?;
    let file = sqlx::query_as::<_, StoredFile>(
        "INSERT INTO files (id, project_id, original_name, content_type, ext, size_bytes, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING *",
    )
    .bind(&id)
    .bind(&project_id)
    .bind(clean_name(q.name.as_deref().unwrap_or("")))
    .bind(content_type)
    .bind(ext)
    .bind(body.len() as i64)
    .bind(chrono::Utc::now().to_rfc3339())
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(file)))
}

async fn remove(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let file = sqlx::query_as::<_, StoredFile>(
        "SELECT f.* FROM files f JOIN projects p ON p.id = f.project_id WHERE f.id = ? AND p.user_id = ?",
    )
    .bind(&id)
    .bind(&a.id)
    .fetch_one(&s.pool)
    .await?;
    sqlx::query("DELETE FROM files WHERE id = ?").bind(&file.id).execute(&s.pool).await?;
    let _ = tokio::fs::remove_file(s.config.upload_dir.join(format!("{}.{}", file.id, file.ext))).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn serve_file(State(s): State<AppState>, Path(id): Path<String>) -> Result<Response, AppError> {
    let file = sqlx::query_as::<_, StoredFile>("SELECT * FROM files WHERE id = ?").bind(&id).fetch_one(&s.pool).await?;
    let bytes = tokio::fs::read(s.config.upload_dir.join(format!("{}.{}", file.id, file.ext)))
        .await
        .map_err(|_| AppError::NotFound)?;
    Ok((
        [
            (header::CONTENT_TYPE, file.content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'".to_string()),
        ],
        bytes,
    )
        .into_response())
}
