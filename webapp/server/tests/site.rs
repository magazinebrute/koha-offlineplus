//! The server only hands out the app's files, with headers that stop the page sending data anywhere.

use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use offlineplus::Config;
use tower::ServiceExt;

const INDEX: &str = "<!doctype html><script>fixSlash()</script><script type=\"module\" src=\"./assets/app.js\"></script>";

fn site(base: &str) -> (axum::Router, std::path::PathBuf) {
    // One folder per call: the tests run in parallel and must not rewrite each other's files.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("offlineplus-test-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("index.html"), INDEX).unwrap();
    std::fs::write(dir.join("sw.js"), "// worker").unwrap();
    std::fs::write(dir.join("assets/app.js"), "// app").unwrap();
    std::fs::write(dir.join("manifest.webmanifest"), "{}").unwrap();
    let cfg = Config { base_path: offlineplus::normalize_base_path(base) };
    (offlineplus::app(cfg, dir.to_str().unwrap()), dir)
}

async fn get(app: &axum::Router, path: &str) -> (u16, axum::http::HeaderMap, String) {
    let res = app.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
    let status = res.status().as_u16();
    let headers = res.headers().clone();
    (status, headers, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

#[tokio::test]
async fn page_cannot_send_data_anywhere() {
    let (app, _dir) = site("/");
    let (status, h, body) = get(&app, "/").await;
    assert_eq!(status, 200);
    assert_eq!(body, INDEX);
    let csp = h["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("connect-src 'none'"), "{csp}");
    assert!(csp.contains("form-action 'none'"), "{csp}");
    assert!(csp.contains("'sha256-"), "inline script allowed by hash: {csp}");
    assert_eq!(h["cache-control"], "no-cache");
}

#[tokio::test]
async fn worker_assets_and_health() {
    let (app, _dir) = site("/");
    let (_, h, _) = get(&app, "/sw.js").await;
    assert_eq!(h["content-security-policy"], "default-src 'none'; connect-src 'self'");
    let (status, h, _) = get(&app, "/assets/app.js").await;
    assert_eq!(status, 200);
    assert!(h["cache-control"].to_str().unwrap().contains("immutable"));
    let (status, _, body) = get(&app, "/api/health").await;
    assert_eq!((status, body.as_str()), (200, "ok"));
}

#[tokio::test]
async fn app_manifest_for_installing() {
    // Chromebooks and Chrome only offer "Install" when the manifest comes with this type.
    let (app, _dir) = site("/");
    let (status, h, body) = get(&app, "/manifest.webmanifest").await;
    assert_eq!((status, body.as_str()), (200, "{}"));
    assert_eq!(h["content-type"], "application/manifest+json");
}

#[tokio::test]
async fn no_data_endpoints_remain() {
    let (app, _dir) = site("/");
    for path in ["/api/load", "/api/dataset", "/api/transactions", "/api/export?workstation=all"] {
        let (_, _, body) = get(&app, path).await;
        assert_eq!(body, INDEX, "{path} is just the app page");
    }
}

#[tokio::test]
async fn works_under_a_base_path() {
    let (app, _dir) = site("/offlineplus");
    assert_eq!(get(&app, "/offlineplus/").await.2, INDEX);
    assert_eq!(get(&app, "/offlineplus/api/health").await.2, "ok");
    assert_eq!(get(&app, "/").await.0, 308);
}
