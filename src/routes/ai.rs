use crate::{error::AppResult, models::check_len, services::ai_service, state::AppState};
use axum::{extract::State, routing::post, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/ai/generate", post(generate))
}

#[derive(Deserialize)]
struct GenerateRequest {
    prompt: String,
}

async fn generate(State(s): State<AppState>, Json(req): Json<GenerateRequest>) -> AppResult<Json<Value>> {
    check_len("prompt", &req.prompt, 1, 2000)?;
    let structure = ai_service::generate_structure(&s, req.prompt.trim()).await?;
    Ok(Json(json!({ "structure": structure })))
}
