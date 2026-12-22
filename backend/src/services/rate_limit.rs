use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Small in-memory sliding-window limiter. Fine for a single-process server.
#[derive(Clone, Default)]
pub struct RateLimiter(Arc<Mutex<HashMap<String, Vec<Instant>>>>);

impl RateLimiter {
    fn with<R>(&self, key: &str, window: Duration, f: impl FnOnce(&mut Vec<Instant>) -> R) -> R {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() > 10_000 {
            let now = Instant::now();
            map.retain(|_, v| v.iter().any(|t| now.duration_since(*t) < window));
        }
        let hits = map.entry(key.to_string()).or_default();
        let now = Instant::now();
        hits.retain(|t| now.duration_since(*t) < window);
        f(hits)
    }

    /// True when the key already has `max` or more hits inside the window.
    pub fn is_blocked(&self, key: &str, max: usize, window: Duration) -> bool {
        self.with(key, window, |h| h.len() >= max)
    }

    pub fn record(&self, key: &str, window: Duration) {
        self.with(key, window, |h| h.push(Instant::now()));
    }

    pub fn clear(&self, key: &str) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_max_and_clears() {
        let l = RateLimiter::default();
        let w = Duration::from_secs(60);
        for _ in 0..3 {
            assert!(!l.is_blocked("k", 3, w));
            l.record("k", w);
        }
        assert!(l.is_blocked("k", 3, w));
        l.clear("k");
        assert!(!l.is_blocked("k", 3, w));
    }
}
