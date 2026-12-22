use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use nova_host_studio::{config::Config, database, routes, state::AppState};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn app() -> Router {
    app_with_pool().await.0
}

async fn app_with_pool() -> (Router, database::Pool) {
    let dir = std::env::temp_dir().join(format!("nhs-test-{}", uuid::Uuid::new_v4()));
    let config = Config {
        database_url: "sqlite::memory:".into(),
        bind_addr: "127.0.0.1:0".into(),
        jwt_secret: "test-secret-test-secret-test-secret-1234".into(),
        jwt_ttl_hours: 1,
        publish_dir: dir,
        frontend_dir: "does-not-exist".into(),
        upload_dir: std::env::temp_dir().join(format!("nhs-up-{}", uuid::Uuid::new_v4())),
        doh_url: "http://127.0.0.1:1/dns".into(),
        allowed_origin: None,
        ai_api_key: None,
        ai_api_url: "http://127.0.0.1:1".into(),
        ai_model: "test".into(),
    };
    let pool = database::connect(&config.database_url, 1).await.unwrap();
    database::migrate(&pool).await.unwrap();
    (routes::build(AppState::new(config, pool.clone())), pool)
}

async fn call(app: &Router, method: &str, uri: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, String) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    let req = match body {
        Some(v) => b.header("content-type", "application/json").body(Body::from(v.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

fn j(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

async fn register(app: &Router, email: &str) -> String {
    let (st, body) = call(
        app, "POST", "/api/auth/register", None,
        Some(json!({"email": email, "password": "correct-horse-1", "display_name": "Tester"})),
    ).await;
    assert_eq!(st, StatusCode::CREATED, "{body}");
    j(&body)["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn requires_auth_and_validates_input() {
    let app = app().await;
    assert_eq!(call(&app, "GET", "/api/projects", None, None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, "GET", "/api/projects", Some("garbage"), None).await.0, StatusCode::UNAUTHORIZED);
    let (st, _) = call(&app, "POST", "/api/auth/register", None,
        Some(json!({"email":"nope","password":"short","display_name":"x"}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn register_login_duplicate() {
    let app = app().await;
    register(&app, "a@example.com").await;
    let (st, _) = call(&app, "POST", "/api/auth/register", None,
        Some(json!({"email":"A@example.com","password":"correct-horse-1","display_name":"Dup"}))).await;
    assert_eq!(st, StatusCode::CONFLICT);
    let (st, body) = call(&app, "POST", "/api/auth/login", None,
        Some(json!({"email":"a@example.com","password":"correct-horse-1"}))).await;
    assert_eq!(st, StatusCode::OK);
    let token = j(&body)["token"].as_str().unwrap().to_string();
    assert_eq!(call(&app, "GET", "/api/auth/me", Some(&token), None).await.0, StatusCode::OK);
    let (st, _) = call(&app, "POST", "/api/auth/login", None,
        Some(json!({"email":"a@example.com","password":"wrong-password"}))).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn website_json_roundtrip_publish_and_isolation() {
    let app = app().await;
    let t1 = register(&app, "one@example.com").await;
    let t2 = register(&app, "two@example.com").await;

    let (_, p) = call(&app, "POST", "/api/projects", Some(&t1), Some(json!({"name":"Shop"}))).await;
    let pid = j(&p)["id"].as_str().unwrap().to_string();

    let structure = json!({"version":1,"components":[
        {"id":"h","type":"header","props":{"text":"<img src=x onerror=alert(1)>","subtitle":"s"}},
        {"id":"b","type":"button","props":{"label":"Go","href":"javascript:alert(1)"}}
    ]});
    let (st, w) = call(&app, "POST", &format!("/api/projects/{pid}/websites"), Some(&t1),
        Some(json!({"title":"My Site","structure":structure}))).await;
    assert_eq!(st, StatusCode::CREATED, "{w}");
    let wid = j(&w)["id"].as_str().unwrap().to_string();

    // JSON comes back exactly as saved
    let (_, got) = call(&app, "GET", &format!("/api/websites/{wid}"), Some(&t1), None).await;
    assert_eq!(j(&got)["structure"], structure);

    // update, then invalid structure is rejected
    let (st, _) = call(&app, "PUT", &format!("/api/websites/{wid}"), Some(&t1),
        Some(json!({"structure":{"components":[{"id":"x","type":"script"}]}}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // another user cannot see or change it
    assert_eq!(call(&app, "GET", &format!("/api/websites/{wid}"), Some(&t2), None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(call(&app, "POST", &format!("/api/websites/{wid}/publish"), Some(&t2), None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(call(&app, "GET", &format!("/api/projects/{pid}"), Some(&t2), None).await.0, StatusCode::NOT_FOUND);

    // publish and fetch the public page; output is escaped
    let (st, pubr) = call(&app, "POST", &format!("/api/websites/{wid}/publish"), Some(&t1), None).await;
    assert_eq!(st, StatusCode::OK, "{pubr}");
    let url = j(&pubr)["url"].as_str().unwrap().to_string();
    let (st, html) = call(&app, "GET", &url, None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(html.contains("&lt;img src=x"));
    assert!(!html.contains("<img src=x"));
    assert!(!html.contains("javascript:"));

    // path traversal attempt is not served
    assert_eq!(call(&app, "GET", "/sites/..%2F..%2Fetc", None, None).await.0, StatusCode::NOT_FOUND);

    // unpublish removes it
    assert_eq!(call(&app, "DELETE", &format!("/api/websites/{wid}/publish"), Some(&t1), None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, "GET", &url, None, None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn templates_domains_and_ai_disabled() {
    let app = app().await;
    let t = register(&app, "tpl@example.com").await;
    let (_, p) = call(&app, "POST", "/api/projects", Some(&t), Some(json!({"name":"P"}))).await;
    let pid = j(&p)["id"].as_str().unwrap().to_string();

    let (st, list) = call(&app, "GET", "/api/templates", Some(&t), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(!j(&list).as_array().unwrap().is_empty());

    let (st, w) = call(&app, "POST", "/api/templates/starter-landing/use", Some(&t),
        Some(json!({"project_id": pid}))).await;
    assert_eq!(st, StatusCode::CREATED, "{w}");
    assert!(j(&w)["structure"]["components"].as_array().unwrap().len() >= 4);

    let (st, _) = call(&app, "POST", &format!("/api/projects/{pid}/domains"), Some(&t),
        Some(json!({"domain":"Example.com"}))).await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, _) = call(&app, "POST", &format!("/api/projects/{pid}/domains"), Some(&t),
        Some(json!({"domain":"bad_domain"}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = call(&app, "POST", "/api/ai/generate", Some(&t), Some(json!({"prompt":"a bakery site"}))).await;
    assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE);
}

async fn raw(app: &Router, method: &str, uri: &str, token: Option<&str>, host: Option<&str>, body: Vec<u8>) -> (StatusCode, Vec<u8>) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token { b = b.header("authorization", format!("Bearer {t}")); }
    if let Some(h) = host { b = b.header("host", h); }
    let resp = app.clone().oneshot(b.body(Body::from(body)).unwrap()).await.unwrap();
    let st = resp.status();
    (st, to_bytes(resp.into_body(), usize::MAX).await.unwrap().to_vec())
}

#[tokio::test]
async fn login_is_rate_limited() {
    let app = app().await;
    register(&app, "rl@example.com").await;
    for _ in 0..5 {
        let (st, _) = call(&app, "POST", "/api/auth/login", None, Some(json!({"email":"rl@example.com","password":"bad-password"}))).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    let (st, _) = call(&app, "POST", "/api/auth/login", None, Some(json!({"email":"rl@example.com","password":"correct-horse-1"}))).await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn uploads_validate_and_serve_images() {
    let app = app().await;
    let t = register(&app, "up@example.com").await;
    let other = register(&app, "up2@example.com").await;
    let (_, p) = call(&app, "POST", "/api/projects", Some(&t), Some(json!({"name":"P"}))).await;
    let pid = j(&p)["id"].as_str().unwrap().to_string();
    let uri = format!("/api/projects/{pid}/files?name=../../evil.png");

    let (st, _) = raw(&app, "POST", &uri, Some(&t), None, b"<svg onload=alert(1)>".to_vec()).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = raw(&app, "POST", &uri, Some(&other), None, vec![0x89,b'P',b'N',b'G',0x0D,0x0A,0x1A,0x0A,1,2,3]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let png = vec![0x89,b'P',b'N',b'G',0x0D,0x0A,0x1A,0x0A,1,2,3,4];
    let (st, body) = raw(&app, "POST", &uri, Some(&t), None, png.clone()).await;
    assert_eq!(st, StatusCode::CREATED);
    let f: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(f["original_name"], "evil.png");
    let fid = f["id"].as_str().unwrap();
    let (st, got) = raw(&app, "GET", &format!("/files/{fid}"), None, None, vec![]).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(got, png);
    assert_eq!(raw(&app, "DELETE", &format!("/api/files/{fid}"), Some(&other), None, vec![]).await.0, StatusCode::NOT_FOUND);
    assert_eq!(raw(&app, "DELETE", &format!("/api/files/{fid}"), Some(&t), None, vec![]).await.0, StatusCode::NO_CONTENT);
    assert_eq!(raw(&app, "GET", &format!("/files/{fid}"), None, None, vec![]).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn verified_domain_serves_published_site() {
    let (app, pool) = app_with_pool().await;
    let t = register(&app, "dom@example.com").await;
    let (_, p) = call(&app, "POST", "/api/projects", Some(&t), Some(json!({"name":"P"}))).await;
    let pid = j(&p)["id"].as_str().unwrap().to_string();
    let (_, w) = call(&app, "POST", &format!("/api/projects/{pid}/websites"), Some(&t),
        Some(json!({"title":"Home","structure":{"components":[{"id":"t","type":"text","props":{"text":"Hello domain"}}]}}))).await;
    let wid = j(&w)["id"].as_str().unwrap().to_string();
    call(&app, "POST", &format!("/api/websites/{wid}/publish"), Some(&t), None).await;
    let (_, d) = call(&app, "POST", &format!("/api/projects/{pid}/domains"), Some(&t), Some(json!({"domain":"mysite.example"}))).await;
    let did = j(&d)["id"].as_str().unwrap().to_string();
    assert!(!j(&d)["verify_token"].as_str().unwrap().is_empty());

    // unverified: not served; verify fails because the DNS service is unreachable in tests
    assert_eq!(raw(&app, "GET", "/", None, Some("mysite.example"), vec![]).await.0, StatusCode::NOT_FOUND);
    let (st, _) = call(&app, "POST", &format!("/api/domains/{did}/verify"), Some(&t), None).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY);

    sqlx::query("UPDATE domains SET verified = 1 WHERE id = ?").bind(&did).execute(&pool).await.unwrap();
    let (st, body) = raw(&app, "GET", "/", None, Some("mysite.example:443"), vec![]).await;
    assert_eq!(st, StatusCode::OK);
    assert!(String::from_utf8_lossy(&body).contains("Hello domain"));
}
