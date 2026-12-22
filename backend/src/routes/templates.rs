use crate::{
    error::AppResult,
    middleware::authentication::AuthUser,
    models::{template::{Template, UseTemplate}, website::Website},
    routes::{projects::ensure_project_owned, websites::insert_website},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Extension, Json, Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/templates", get(list))
        .route("/api/templates/:id", get(get_one))
        .route("/api/templates/:id/use", post(use_template))
}

async fn list(State(s): State<AppState>) -> AppResult<Json<Vec<Template>>> {
    Ok(Json(sqlx::query_as::<_, Template>("SELECT * FROM templates ORDER BY name").fetch_all(&s.pool).await?))
}

async fn get_one(State(s): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Template>> {
    Ok(Json(sqlx::query_as::<_, Template>("SELECT * FROM templates WHERE id = ?").bind(&id).fetch_one(&s.pool).await?))
}

async fn use_template(
    State(s): State<AppState>,
    Extension(a): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(req): Json<UseTemplate>,
) -> AppResult<(StatusCode, Json<Website>)> {
    ensure_project_owned(&s, &req.project_id, &a.id).await?;
    let t = sqlx::query_as::<_, Template>("SELECT * FROM templates WHERE id = ?").bind(&id).fetch_one(&s.pool).await?;
    let title = req.title.as_deref().filter(|t| !t.trim().is_empty()).unwrap_or(&t.name).to_string();
    crate::models::check_len("title", &title, 1, 160)?;
    let w = insert_website(&s, &req.project_id, &title, t.structure.0).await?;
    Ok((StatusCode::CREATED, Json(w)))
}
