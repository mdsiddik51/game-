use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use crate::errors::AppError;

/// Simple in-memory fixed-window rate limiter keyed by IP/subject.
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, (u32, Instant)>>,
    max_requests: u32,
    window: Duration,
}

impl RateLimiter {
    pub fn new(max_requests: u32, window_secs: u64) -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
            max_requests,
            window: Duration::from_secs(window_secs),
        }
    }

    pub fn check(&self, key: &str) -> Result<(), AppError> {
        let mut guard = self
            .buckets
            .lock()
            .map_err(|_| AppError::Internal("Rate limiter lock poisoned".to_string()))?;
        let now = Instant::now();
        let entry = guard.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) >= self.window {
            *entry = (1, now);
            return Ok(());
        }
        if entry.0 >= self.max_requests {
            return Err(AppError::TooManyRequests(
                "Too many requests; please wait a moment".to_string(),
            ));
        }
        entry.0 += 1;
        Ok(())
    }
}

pub fn validate_username(raw: &str) -> Result<String, AppError> {
    let s = raw.trim();
    if s.len() < 2 || s.len() > 24 {
        return Err(AppError::BadRequest(
            "Username must be between 2 and 24 characters".to_string(),
        ));
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(AppError::BadRequest(
            "Username may only contain letters, numbers, _ and -".to_string(),
        ));
    }
    Ok(s.to_string())
}
