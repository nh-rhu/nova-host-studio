use crate::{
    error::{AppError, AppResult},
    middleware::authentication::AuthUser,
    models::user::{normalize_email, AuthResponse, LoginRequest, RegisterRequest, User, UserResponse},
    services::authentication,
    state::AppState,
};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Extension, Json, Router,
};
use std::time::Duration;

const LOGIN_MAX_FAILURES: usize = 5;
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);
const REGISTER_MAX: usize = 10;
const REGISTER_WINDOW: Duration = Duration::from_secs(60 * 60);

/// Client address as set by the reverse proxy. Make sure your proxy overwrites X-Forwarded-For.
fn client_key(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().chars().take(64).collect())
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn public() -> Router<AppState> {
    Router::new().route("/api/auth/register", post(register)).route("/api/auth/login", post(login))
}

pub fn protected() -> Router<AppState> {
    Router::new().route("/api/auth/me", get(me))
}

async fn register(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let email = req.validate()?;
    let rl_key = format!("register:{}", client_key(&headers));
    if s.limiter.is_blocked(&rl_key, REGISTER_MAX, REGISTER_WINDOW) {
        return Err(AppError::TooManyRequests("too many sign-ups from this address, try again later".into()));
    }
    s.limiter.record(&rl_key, REGISTER_WINDOW);
    let hash = authentication::hash_password(req.password).await?;
    let user = sqlx::query_as::<_, User>(
        "INSERT INTO users (id, email, password_hash, display_name, created_at) VALUES (?, ?, ?, ?, ?) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&email)
    .bind(&hash)
    .bind(req.display_name.trim())
    .bind(chrono::Utc::now().to_rfc3339())
    .fetch_one(&s.pool)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("email is already registered".into()),
        other => other,
    })?;
    let token = authentication::issue_token(&s.config, &user.id)?;
    Ok((StatusCode::CREATED, Json(AuthResponse { token, user: user.into() })))
}

async fn login(State(s): State<AppState>, Json(req): Json<LoginRequest>) -> AppResult<Json<AuthResponse>> {
    let email = normalize_email(&req.email).map_err(|_| AppError::Unauthorized)?;
    let rl_key = format!("login:{email}");
    if s.limiter.is_blocked(&rl_key, LOGIN_MAX_FAILURES, LOGIN_WINDOW) {
        return Err(AppError::TooManyRequests("too many failed logins, try again in 15 minutes".into()));
    }
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = ?")
        .bind(&email)
        .fetch_optional(&s.pool)
        .await?;
    let Some(user) = user else {
        s.limiter.record(&rl_key, LOGIN_WINDOW);
        return Err(AppError::Unauthorized);
    };
    if !authentication::verify_password(req.password, user.password_hash.clone()).await? {
        s.limiter.record(&rl_key, LOGIN_WINDOW);
        return Err(AppError::Unauthorized);
    }
    s.limiter.clear(&rl_key);
    let token = authentication::issue_token(&s.config, &user.id)?;
    Ok(Json(AuthResponse { token, user: user.into() }))
}

async fn me(State(s): State<AppState>, Extension(a): Extension<AuthUser>) -> AppResult<Json<UserResponse>> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(&a.id)
        .fetch_optional(&s.pool)
        .await?
        .ok_or(AppError::Unauthorized)?;
    Ok(Json(user.into()))
}
