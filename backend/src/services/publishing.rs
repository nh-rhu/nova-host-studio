use crate::{
    error::{AppError, AppResult},
    models::website::{Publication, Website},
    services::website_builder,
    state::AppState,
};
use std::path::{Path, PathBuf};

fn slug_is_safe(slug: &str) -> bool {
    !slug.is_empty() && slug.len() <= 80 && slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Path of a published site's index.html, or None for an unsafe slug (blocks path traversal).
pub fn site_path(dir: &Path, slug: &str) -> Option<PathBuf> {
    slug_is_safe(slug).then(|| dir.join(slug).join("index.html"))
}

pub async fn publish(state: &AppState, website: &Website) -> AppResult<Publication> {
    website_builder::validate_structure(&website.structure.0)?;
    let html = website_builder::render_html(&website.title, &website.structure.0);

    let existing: Option<(String,)> = sqlx::query_as("SELECT slug FROM publications WHERE website_id = ?")
        .bind(&website.id)
        .fetch_optional(&state.pool)
        .await?;
    let slug = match existing {
        Some((slug,)) => slug,
        None => format!("{}-{}", website_builder::slugify(&website.title), &website.id[..8]),
    };

    let path = site_path(&state.config.publish_dir, &slug)
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("generated slug was unsafe")))?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, html).await?;

    let now = chrono::Utc::now().to_rfc3339();
    let publication = sqlx::query_as::<_, Publication>(
        "INSERT INTO publications (id, website_id, slug, published_at) VALUES (?, ?, ?, ?)
         ON CONFLICT(website_id) DO UPDATE SET published_at = excluded.published_at
         RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&website.id)
    .bind(&slug)
    .bind(&now)
    .fetch_one(&state.pool)
    .await?;
    Ok(publication)
}

pub async fn remove_site_files(dir: &Path, slug: &str) {
    if !slug_is_safe(slug) {
        return;
    }
    if let Err(e) = tokio::fs::remove_dir_all(dir.join(slug)).await {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(error = ?e, slug, "failed to remove published files");
        }
    }
}

pub async fn unpublish(state: &AppState, website_id: &str) -> AppResult<()> {
    let existing: Option<(String,)> = sqlx::query_as("SELECT slug FROM publications WHERE website_id = ?")
        .bind(website_id)
        .fetch_optional(&state.pool)
        .await?;
    let Some((slug,)) = existing else { return Err(AppError::NotFound) };
    sqlx::query("DELETE FROM publications WHERE website_id = ?").bind(website_id).execute(&state.pool).await?;
    remove_site_files(&state.config.publish_dir, &slug).await;
    Ok(())
}
