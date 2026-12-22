pub mod file;
pub mod project;
pub mod template;
pub mod user;
pub mod website;

use crate::error::{AppError, AppResult};

pub fn check_len(field: &str, value: &str, min: usize, max: usize) -> AppResult<()> {
    let n = value.trim().chars().count();
    if n < min || n > max {
        return Err(AppError::BadRequest(format!("{field} must be between {min} and {max} characters")));
    }
    Ok(())
}
