pub mod ai;
pub mod auth;
pub mod files;
pub mod projects;
pub mod publishing;
pub mod templates;
pub mod websites;

use crate::{config::Config, middleware::authentication::require_auth, state::AppState};
use axum::{
    http::{header, HeaderValue, Method},
    middleware::from_fn_with_state,
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use tower_http::{compression::CompressionLayer, cors::CorsLayer, services::ServeDir, trace::TraceLayer};

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

fn cors(config: &Config) -> CorsLayer {
    match config.allowed_origin.as_deref().and_then(|o| o.parse::<HeaderValue>().ok()) {
        Some(origin) => CorsLayer::new()
            .allow_origin(origin)
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]),
        None => CorsLayer::new(),
    }
}

pub fn build(state: AppState) -> Router {
    let protected = Router::new()
        .merge(auth::protected())
        .merge(projects::router())
        .merge(files::protected())
        .merge(websites::router())
        .merge(templates::router())
        .merge(publishing::protected())
        .merge(ai::router())
        .route_layer(from_fn_with_state(state.clone(), require_auth));

    let public = Router::new()
        .route("/api/health", get(health))
        .merge(auth::public())
        .merge(files::public())
        .merge(publishing::public());

    let mut app = Router::new().merge(public).merge(protected);
    if state.config.frontend_dir.is_dir() {
        app = app.fallback_service(ServeDir::new(&state.config.frontend_dir));
    }
    app.layer(cors(&state.config))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
