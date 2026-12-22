use anyhow::{bail, Context, Result};
use std::{env, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub jwt_secret: String,
    pub jwt_ttl_hours: i64,
    pub publish_dir: PathBuf,
    pub frontend_dir: PathBuf,
    pub upload_dir: PathBuf,
    pub doh_url: String,
    pub allowed_origin: Option<String>,
    pub ai_api_key: Option<String>,
    pub ai_api_url: String,
    pub ai_model: String,
}

fn var_or(key: &str, default: &str) -> String {
    env::var(key).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| default.to_string())
}

fn opt(key: &str) -> Option<String> {
    env::var(key).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let jwt_secret = env::var("JWT_SECRET").context("JWT_SECRET must be set")?;
        if jwt_secret.len() < 32 {
            bail!("JWT_SECRET must be at least 32 characters");
        }
        Ok(Self {
            database_url: var_or("DATABASE_URL", "sqlite://novahost-studio.db"),
            bind_addr: var_or("BIND_ADDR", "127.0.0.1:8080"),
            jwt_secret,
            jwt_ttl_hours: var_or("JWT_TTL_HOURS", "24").parse().context("JWT_TTL_HOURS must be a number")?,
            publish_dir: PathBuf::from(var_or("PUBLISH_DIR", "./published")),
            frontend_dir: PathBuf::from(var_or("FRONTEND_DIR", "../frontend")),
            upload_dir: PathBuf::from(var_or("UPLOAD_DIR", "./uploads")),
            doh_url: var_or("DOH_URL", "https://cloudflare-dns.com/dns-query"),
            allowed_origin: opt("ALLOWED_ORIGIN"),
            ai_api_key: opt("AI_API_KEY"),
            ai_api_url: var_or("AI_API_URL", "https://api.anthropic.com/v1/messages"),
            ai_model: var_or("AI_MODEL", "claude-sonnet-5-5"),
        })
    }
}
