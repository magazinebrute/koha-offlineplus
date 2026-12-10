//! Koha OfflinePlus web server. It only serves the app's files: library data never reaches it.
//! The app keeps everything in the browser (IndexedDB) and builds the transactions file there.
//!
//! Every page carries a Content-Security-Policy that forbids the app from sending data
//! anywhere (`connect-src 'none'`), so anyone can check in the browser that nothing leaves the PC.

use axum::{
    extract::Request,
    http::{header, HeaderValue},
    middleware::{self, Next},
    response::Response,
    routing::get,
    Router,
};
use sha2::{Digest, Sha256};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

#[derive(Clone)]
pub struct Config {
    pub base_path: String,
}

/// Normalises a base path to "/" or "/prefix/".
pub fn normalize_base_path(b: &str) -> String {
    let b = format!("/{}", b.trim_matches('/'));
    if b == "/" { b } else { format!("{b}/") }
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// CSP hashes for the inline scripts in index.html (the trailing-slash fix-up).
pub fn inline_script_hashes(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<script>") {
        let body = &rest[i + 8..];
        let Some(j) = body.find("</script>") else { break };
        out.push(format!("'sha256-{}'", base64(&Sha256::digest(body[..j].as_bytes()))));
        rest = &body[j..];
    }
    out
}

/// The policy for the app's pages. `connect-src 'none'`: the page cannot send data anywhere.
pub fn page_csp(script_hashes: &[String]) -> String {
    format!(
        "default-src 'self'; script-src 'self' {}; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         connect-src 'none'; worker-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        script_hashes.join(" ")
    )
}

/// The offline cache (sw.js) may fetch the app's own files, and nothing else.
const WORKER_CSP: &str = "default-src 'none'; connect-src 'self'";

/// The whole site: the built UI from `static_dir`, and `health` for the container's ready check.
pub fn app(cfg: Config, static_dir: &str) -> Router {
    let index = std::fs::read_to_string(format!("{static_dir}/index.html")).unwrap_or_default();
    let csp = HeaderValue::from_str(&page_csp(&inline_script_hashes(&index))).expect("valid CSP");
    let headers = middleware::from_fn(move |req: Request, next: Next| {
        let csp = csp.clone();
        async move {
            let path = req.uri().path().to_string();
            let mut res: Response = next.run(req).await;
            let h = res.headers_mut();
            let worker = path.ends_with("/sw.js");
            h.insert(header::CONTENT_SECURITY_POLICY, if worker { HeaderValue::from_static(WORKER_CSP) } else { csp });
            h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
            // Built assets have hashed names and never change; everything else is checked each time.
            let cache = if path.contains("/assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
            res
        }
    });

    let ui = ServeDir::new(static_dir).fallback(ServeFile::new(format!("{static_dir}/index.html")));
    let app = Router::new().route("/api/health", get(|| async { "ok" })).fallback_service(ui);
    let app = if cfg.base_path == "/" {
        app
    } else {
        // nest() does not match "/prefix/" itself, so serve the page there and send "/" to it.
        let prefix = cfg.base_path.trim_end_matches('/').to_string();
        let to_base = axum::response::Redirect::permanent(&cfg.base_path);
        Router::new()
            .route_service(&cfg.base_path, ServeFile::new(format!("{static_dir}/index.html")))
            .route("/", get(move || async move { to_base }))
            .nest(&prefix, app)
    };
    app.layer(headers).layer(TraceLayer::new_for_http())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn hashes_inline_scripts_only() {
        let h = inline_script_hashes("<script>a</script><script type=\"module\" src=\"x.js\"></script>");
        // sha256("a") = ypeBEsobvcr6wjGzmiPcTaeG7/gUfE5yuYB3ha/uSLs=
        assert_eq!(h, vec!["'sha256-ypeBEsobvcr6wjGzmiPcTaeG7/gUfE5yuYB3ha/uSLs='".to_string()]);
    }
}
