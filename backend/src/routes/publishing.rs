use crate::{
    error::{AppError, AppResult},
    middleware::authentication::AuthUser,
    models::project::{normalize_domain, AddDomain, Domain},
    routes::{projects::ensure_project_owned, websites::fetch_owned_website},
    services::{domains, publishing},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Extension, Json, Router,
};
use serde_json::{json, Value};

pub fn public() -> Router<AppState> {
    Router::new().route("/", get(root)).route("/sites/:slug", get(serve_site))
}

pub fn protected() -> Router<AppState> {
    Router::new()
        .route("/api/websites/:id/publish", post(publish).delete(unpublish))
        .route("/api/projects/:id/domains", get(list_domains).post(add_domain))
        .route("/api/domains/:id", delete(remove_domain))
        .route("/api/domains/:id/verify", post(verify_domain))
}

async fn serve_site(State(s): State<AppState>, Path(slug): Path<String>) -> Result<Response, AppError> {
    serve_slug(&s, &slug).await
}

/// `/` serves a verified custom domain's latest published site, or the studio frontend otherwise.
async fn root(State(s): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .map(|h| h.split(':').next().unwrap_or("").to_lowercase())
        .unwrap_or_default();
    if !host.is_empty() {
        let hit: Option<(String,)> = sqlx::query_as(
            "SELECT pu.slug FROM domains d
             JOIN websites w ON w.project_id = d.project_id
             JOIN publications pu ON pu.website_id = w.id
             WHERE d.domain = ? AND d.verified = 1
             ORDER BY pu.published_at DESC LIMIT 1",
        )
        .bind(&host)
        .fetch_optional(&s.pool)
        .await?;
        if let Some((slug,)) = hit {
            return serve_slug(&s, &slug).await;
        }
    }
    let html = tokio::fs::read_to_string(s.config.frontend_dir.join("index.html"))
        .await
        .map_err(|_| AppError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response())
}

async fn serve_slug(s: &AppState, slug: &str) -> Result<Response, AppError> {
    let path = publishing::site_path(&s.config.publish_dir, slug).ok_or(AppError::NotFound)?;
    let html = tokio::fs::read_to_string(path).await.map_err(|_| AppError::NotFound)?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src https://cdn.jsdelivr.net; img-src 'self' https: data:; font-src https://cdn.jsdelivr.net",
            ),
        ],
        html,
    )
        .into_response())
}

async fn publish(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    let website = fetch_owned_website(&s, &id, &a.id).await?;
    let p = publishing::publish(&s, &website).await?;
    Ok(Json(json!({
        "id": p.id, "website_id": p.website_id, "slug": p.slug,
        "published_at": p.published_at, "url": format!("/sites/{}", p.slug)
    })))
}

async fn unpublish(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    fetch_owned_website(&s, &id, &a.id).await?;
    publishing::unpublish(&s, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_domains(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(project_id): Path<String>,
) -> AppResult<Json<Vec<Domain>>> {
    ensure_project_owned(&s, &project_id, &a.id).await?;
    Ok(Json(
        sqlx::query_as::<_, Domain>("SELECT * FROM domains WHERE project_id = ? ORDER BY created_at")
            .bind(&project_id)
            .fetch_all(&s.pool)
            .await?,
    ))
}

async fn add_domain(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(project_id): Path<String>,
    Json(req): Json<AddDomain>,
) -> AppResult<(StatusCode, Json<Domain>)> {
    let domain = normalize_domain(&req.domain)?;
    ensure_project_owned(&s, &project_id, &a.id).await?;
    let d = sqlx::query_as::<_, Domain>(
        "INSERT INTO domains (id, project_id, domain, verified, verify_token, created_at) VALUES (?, ?, ?, 0, ?, ?) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&project_id)
    .bind(&domain)
    .bind(uuid::Uuid::new_v4().simple().to_string())
    .bind(chrono::Utc::now().to_rfc3339())
    .fetch_one(&s.pool)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("domain is already registered".into()),
        other => other,
    })?;
    Ok((StatusCode::CREATED, Json(d)))
}

async fn remove_domain(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let res = sqlx::query(
        "DELETE FROM domains WHERE id = ? AND project_id IN (SELECT id FROM projects WHERE user_id = ?)",
    )
    .bind(&id)
    .bind(&a.id)
    .execute(&s.pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Checks for a DNS TXT record `_novahost-verify.<domain>` containing the domain's token.
async fn verify_domain(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
) -> AppResult<Json<Domain>> {
    let d = sqlx::query_as::<_, Domain>(
        "SELECT d.* FROM domains d JOIN projects p ON p.id = d.project_id WHERE d.id = ? AND p.user_id = ?",
    )
    .bind(&id)
    .bind(&a.id)
    .fetch_one(&s.pool)
    .await?;
    if d.verified {
        return Ok(Json(d));
    }
    if !domains::verify_txt(&s, &d.domain, &d.verify_token).await? {
        return Err(AppError::BadRequest(format!(
            "TXT record not found yet. Add a TXT record named {} with value {} and try again (DNS can take a few minutes).",
            domains::txt_name(&d.domain),
            d.verify_token
        )));
    }
    let d = sqlx::query_as::<_, Domain>("UPDATE domains SET verified = 1 WHERE id = ? RETURNING *")
        .bind(&id)
        .fetch_one(&s.pool)
        .await?;
    Ok(Json(d))
}
