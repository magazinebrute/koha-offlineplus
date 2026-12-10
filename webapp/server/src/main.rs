//! The hosted Koha OfflinePlus server: serves the app's files only. See lib.rs.

use offlineplus::Config;
use std::{net::SocketAddr, time::Duration};

fn env_or(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string())
}

fn base_path() -> String {
    offlineplus::normalize_base_path(&env_or("BASE_PATH", "/"))
}

#[tokio::main]
async fn main() {
    let port: u16 = env_or("PORT", "8080").parse().expect("PORT must be a number");

    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        std::process::exit(healthcheck(port, &base_path()).await);
    }

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into()))
        .init();

    let cfg = Config { base_path: base_path() };
    let base = cfg.base_path.clone();
    let app = offlineplus::app(cfg, &env_or("STATIC_DIR", "/app/ui"));
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("listening on {addr}, base path {base}");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("cannot bind port");
    axum::serve(listener, app).with_graceful_shutdown(shutdown()).await.expect("server error");
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
}

/// `offlineplus healthcheck`: used as the container's ready check, since the image has no curl.
async fn healthcheck(port: u16, base: &str) -> i32 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let run = async {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.ok()?;
        let req = format!("GET {base}api/health HTTP/1.0\r\nHost: localhost\r\n\r\n");
        s.write_all(req.as_bytes()).await.ok()?;
        let mut buf = vec![0u8; 64];
        let n = s.read(&mut buf).await.ok()?;
        Some(String::from_utf8_lossy(&buf[..n]).contains(" 200 "))
    };
    match tokio::time::timeout(Duration::from_secs(5), run).await {
        Ok(Some(true)) => 0,
        _ => 1,
    }
}
