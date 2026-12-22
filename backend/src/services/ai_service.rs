use crate::{
    error::{AppError, AppResult},
    services::website_builder,
    state::AppState,
};
use serde::Deserialize;
use serde_json::{json, Value};

const SYSTEM_PROMPT: &str = r##"You generate website structures for a drag-and-drop builder.
Reply with ONLY one JSON object: no prose, no code fences.
Schema: {"version":1,"components":[{"id":"unique-string","type":"header|navigation|text|image|button|footer|section|container","props":{},"children":[]}]}
Props by type: header{text,subtitle}; navigation{brand,links:[{label,href}]}; text{text,tag:"p"|"h1".."h6"}; image{src,alt}; button{label,href}; footer{text}; section/container{anchor} and may hold children.
Only section and container may have children. Use https URLs or #anchors for links."##;

#[derive(Deserialize)]
struct AiResponse {
    content: Vec<AiBlock>,
}

#[derive(Deserialize)]
struct AiBlock {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

/// Calls the AI provider server-side (the API key never reaches the browser).
pub async fn generate_structure(state: &AppState, prompt: &str) -> AppResult<Value> {
    let key = state
        .config
        .ai_api_key
        .as_deref()
        .ok_or_else(|| AppError::Unavailable("AI is not configured on this server".into()))?;

    let resp = state
        .http
        .post(&state.config.ai_api_url)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .json(&json!({
            "model": state.config.ai_model,
            "max_tokens": 4096,
            "system": SYSTEM_PROMPT,
            "messages": [{ "role": "user", "content": prompt }],
        }))
        .send()
        .await?;

    if !resp.status().is_success() {
        tracing::warn!(status = %resp.status(), "AI provider returned an error");
        return Err(AppError::BadGateway("the AI provider returned an error".into()));
    }
    let body: AiResponse = resp.json().await.map_err(|_| AppError::BadGateway("unreadable AI response".into()))?;
    let text: String = body.content.iter().filter(|b| b.kind == "text").filter_map(|b| b.text.as_deref()).collect();
    parse_structure(&text)
}

fn parse_structure(text: &str) -> AppResult<Value> {
    let bad = || AppError::BadGateway("the AI did not return a valid website structure".into());
    let (start, end) = (text.find('{').ok_or_else(bad)?, text.rfind('}').ok_or_else(bad)?);
    if end < start {
        return Err(bad());
    }
    let value: Value = serde_json::from_str(&text[start..=end]).map_err(|_| bad())?;
    website_builder::validate_structure(&value).map_err(|_| bad())?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_json_from_noisy_text() {
        let t = "Sure!\n```json\n{\"version\":1,\"components\":[]}\n```";
        assert!(parse_structure(t).is_ok());
        assert!(parse_structure("no json here").is_err());
        assert!(parse_structure("{\"components\":[{\"id\":\"a\",\"type\":\"evil\"}]}").is_err());
    }
}
