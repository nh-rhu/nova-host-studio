use crate::{error::{AppError, AppResult}, state::AppState};
use serde_json::Value;

pub fn txt_name(domain: &str) -> String {
    format!("_novahost-verify.{domain}")
}

/// True if any TXT answer in a DNS-over-HTTPS JSON reply contains the token.
pub fn txt_contains_token(reply: &Value, token: &str) -> bool {
    !token.is_empty()
        && reply
            .get("Answer")
            .and_then(Value::as_array)
            .map(|answers| {
                answers.iter().any(|a| {
                    a.get("data").and_then(Value::as_str).map(|d| d.trim_matches('"').trim() == token).unwrap_or(false)
                })
            })
            .unwrap_or(false)
}

pub async fn verify_txt(state: &AppState, domain: &str, token: &str) -> AppResult<bool> {
    let resp = state
        .http
        .get(&state.config.doh_url)
        .header("accept", "application/dns-json")
        .query(&[("name", txt_name(domain).as_str()), ("type", "TXT")])
        .send()
        .await
        .map_err(|_| AppError::BadGateway("could not reach the DNS lookup service".into()))?;
    if !resp.status().is_success() {
        return Err(AppError::BadGateway("DNS lookup service returned an error".into()));
    }
    let reply: Value = resp.json().await.map_err(|_| AppError::BadGateway("unreadable DNS reply".into()))?;
    Ok(txt_contains_token(&reply, token))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_quoted_txt_token() {
        let ok = json!({"Answer":[{"name":"x","type":16,"data":"\"abc123\""}]});
        assert!(txt_contains_token(&ok, "abc123"));
        assert!(!txt_contains_token(&ok, "other"));
        assert!(!txt_contains_token(&json!({"Status":3}), "abc123"));
        assert!(!txt_contains_token(&ok, ""));
    }
}
