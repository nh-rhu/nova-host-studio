//! Validates saved website JSON and renders it to static, escaped HTML.
use crate::error::{AppError, AppResult};
use serde_json::{json, Value};
use std::fmt::Write;

const ALLOWED_TYPES: &[&str] =
    &["header", "navigation", "text", "image", "button", "footer", "section", "container"];
const CONTAINER_TYPES: &[&str] = &["section", "container"];
const MAX_COMPONENTS: usize = 500;
const MAX_DEPTH: usize = 8;

static NULL: Value = Value::Null;

pub fn empty_structure() -> Value {
    json!({ "version": 1, "components": [] })
}

fn bad(msg: &str) -> AppError {
    AppError::BadRequest(format!("invalid website structure: {msg}"))
}

pub fn validate_structure(v: &Value) -> AppResult<()> {
    let comps = v
        .get("components")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("`components` must be an array"))?;
    let mut count = 0;
    validate_nodes(comps, 1, &mut count)
}

fn validate_nodes(nodes: &[Value], depth: usize, count: &mut usize) -> AppResult<()> {
    if depth > MAX_DEPTH {
        return Err(bad("nesting is too deep"));
    }
    for node in nodes {
        *count += 1;
        if *count > MAX_COMPONENTS {
            return Err(bad("too many components"));
        }
        let obj = node.as_object().ok_or_else(|| bad("each component must be an object"))?;
        let id = obj.get("id").and_then(Value::as_str).ok_or_else(|| bad("component `id` must be a string"))?;
        if id.is_empty() || id.len() > 64 {
            return Err(bad("component `id` must be 1-64 characters"));
        }
        let ty = obj.get("type").and_then(Value::as_str).ok_or_else(|| bad("component `type` must be a string"))?;
        if !ALLOWED_TYPES.contains(&ty) {
            return Err(bad(&format!("unknown component type `{ty}`")));
        }
        if let Some(p) = obj.get("props") {
            if !p.is_object() {
                return Err(bad("`props` must be an object"));
            }
        }
        if let Some(children) = obj.get("children") {
            let arr = children.as_array().ok_or_else(|| bad("`children` must be an array"))?;
            if !arr.is_empty() && !CONTAINER_TYPES.contains(&ty) {
                return Err(bad(&format!("`{ty}` cannot have children")));
            }
            validate_nodes(arr, depth + 1, count)?;
        }
    }
    Ok(())
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

fn prop<'a>(props: &'a Value, key: &str) -> &'a str {
    props.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Allow only http(s), mailto, in-page anchors and site-relative paths.
pub fn safe_url(u: &str) -> String {
    let t = u.trim();
    let lower = t.to_lowercase();
    let ok = lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:")
        || t.starts_with('#')
        || (t.starts_with('/') && !t.starts_with("//"));
    if ok { esc(t) } else { "#".to_string() }
}

fn sanitize_anchor(a: &str) -> String {
    a.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect()
}

fn render_node(node: &Value, out: &mut String) {
    let ty = node.get("type").and_then(Value::as_str).unwrap_or("");
    let props = node.get("props").unwrap_or(&NULL);
    match ty {
        "header" => {
            let _ = write!(
                out,
                r#"<header class="py-5 text-center bg-light"><div class="container"><h1 class="display-5">{}</h1><p class="lead">{}</p></div></header>"#,
                esc(prop(props, "text")),
                esc(prop(props, "subtitle"))
            );
        }
        "navigation" => {
            let _ = write!(
                out,
                r##"<nav class="navbar navbar-expand navbar-light bg-light"><div class="container"><a class="navbar-brand" href="#">{}</a><ul class="navbar-nav ms-auto">"##,
                esc(prop(props, "brand"))
            );
            if let Some(links) = props.get("links").and_then(Value::as_array) {
                for l in links {
                    let _ = write!(
                        out,
                        r#"<li class="nav-item"><a class="nav-link" href="{}">{}</a></li>"#,
                        safe_url(prop(l, "href")),
                        esc(prop(l, "label"))
                    );
                }
            }
            out.push_str("</ul></div></nav>");
        }
        "text" => {
            let tag = match prop(props, "tag") {
                t @ ("p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6") => t,
                _ => "p",
            };
            let _ = write!(out, r#"<div class="container my-3"><{tag}>{}</{tag}></div>"#, esc(prop(props, "text")));
        }
        "image" => {
            let _ = write!(
                out,
                r#"<div class="container my-3 text-center"><img class="img-fluid" src="{}" alt="{}"></div>"#,
                safe_url(prop(props, "src")),
                esc(prop(props, "alt"))
            );
        }
        "button" => {
            let _ = write!(
                out,
                r#"<div class="container my-3 text-center"><a class="btn btn-primary" href="{}">{}</a></div>"#,
                safe_url(prop(props, "href")),
                esc(prop(props, "label"))
            );
        }
        "footer" => {
            let _ = write!(
                out,
                r#"<footer class="py-4 text-center text-muted border-top"><div class="container">{}</div></footer>"#,
                esc(prop(props, "text"))
            );
        }
        "section" | "container" => {
            let anchor = sanitize_anchor(prop(props, "anchor"));
            if anchor.is_empty() {
                out.push_str(r#"<section class="py-4">"#);
            } else {
                let _ = write!(out, r#"<section class="py-4" id="{anchor}">"#);
            }
            if let Some(children) = node.get("children").and_then(Value::as_array) {
                for c in children {
                    render_node(c, out);
                }
            }
            out.push_str("</section>");
        }
        _ => {}
    }
}

pub fn render_html(title: &str, structure: &Value) -> String {
    let mut body = String::new();
    if let Some(comps) = structure.get("components").and_then(Value::as_array) {
        for c in comps {
            render_node(c, &mut body);
        }
    }
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{}</title><link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/bootstrap@5.3.3/dist/css/bootstrap.min.css"></head><body>{}</body></html>"#,
        esc(title),
        body
    )
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed: String = out.trim_matches('-').chars().take(40).collect();
    let trimmed = trimmed.trim_end_matches('-').to_string();
    if trimmed.is_empty() { "site".to_string() } else { trimmed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_and_rejects_unknown_types() {
        let ok = json!({"components":[{"id":"a","type":"text","props":{"text":"hi"}}]});
        assert!(validate_structure(&ok).is_ok());
        let bad = json!({"components":[{"id":"a","type":"script"}]});
        assert!(validate_structure(&bad).is_err());
        assert!(validate_structure(&json!({})).is_err());
    }

    #[test]
    fn rejects_children_on_leaf_and_deep_nesting() {
        let leaf = json!({"components":[{"id":"a","type":"text","children":[{"id":"b","type":"text"}]}]});
        assert!(validate_structure(&leaf).is_err());
        let mut node = json!({"id":"x","type":"text"});
        for i in 0..10 {
            node = json!({"id": format!("s{i}"), "type":"section", "children":[node]});
        }
        assert!(validate_structure(&json!({"components":[node]})).is_err());
    }

    #[test]
    fn escapes_html_and_blocks_js_urls() {
        let s = json!({"components":[
            {"id":"a","type":"text","props":{"text":"<script>alert(1)</script>"}},
            {"id":"b","type":"button","props":{"label":"x","href":"javascript:alert(1)"}}
        ]});
        let html = render_html("<b>t</b>", &s);
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains(r##"href="#""##));
        assert!(html.contains("&lt;b&gt;t&lt;/b&gt;"));
    }

    #[test]
    fn slugify_works() {
        assert_eq!(slugify("My Great Site!!"), "my-great-site");
        assert_eq!(slugify("***"), "site");
    }
}
