use crate::{config::Config, database::Pool, services::rate_limit::RateLimiter};
use std::{sync::Arc, time::Duration};

#[derive(Clone)]
pub struct AppState {
    pub pool: Pool,
    pub config: Arc<Config>,
    pub http: reqwest::Client,
    pub limiter: RateLimiter,
}

impl AppState {
    pub fn new(config: Config, pool: Pool) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .expect("failed to build HTTP client");
        Self { pool, config: Arc::new(config), http, limiter: RateLimiter::default() }
    }
}
