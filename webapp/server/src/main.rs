//! Koha OfflinePlus web server: stores loaded KohaPlus exports for up to 7 days,
//! collects transactions from every workstation, and hands back transactions files.

mod api;
mod format;

use axum::Router;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::{net::SocketAddr, time::Duration};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

#[derive(Clone)]
pub struct Config {
    pub base_path: String,
    pub retention_days: i64,
    pub cookie_secure: bool,
}

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub cfg: Config,
}

fn env_or(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string())
}

fn base_path() -> String {
    let b = env_or("BASE_PATH", "/");
    let b = format!("/{}", b.trim_matches('/'));
    if b == "/" { b } else { format!("{b}/") }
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

    let cfg = Config {
        base_path: base_path(),
        retention_days: env_or("RETENTION_DAYS", "7").parse().expect("RETENTION_DAYS must be a number"),
        cookie_secure: env_or("COOKIE_SECURE", "true") != "false",
    };

    let opts = match std::env::var("DATABASE_URL") {
        Ok(url) if !url.is_empty() => url.parse::<PgConnectOptions>().expect("DATABASE_URL is not valid"),
        _ => PgConnectOptions::new(), // reads PGHOST, PGPORT, PGUSER, PGPASSWORD, PGDATABASE
    };
    let db = connect_with_retry(opts).await;
    sqlx::migrate!("./migrations").run(&db).await.expect("database migration failed");

    let state = AppState { db: db.clone(), cfg: cfg.clone() };
    tokio::spawn(cleanup_loop(db));

    let static_dir = env_or("STATIC_DIR", "/app/ui");
    let ui = ServeDir::new(&static_dir).fallback(ServeFile::new(format!("{static_dir}/index.html")));
    let app = Router::new().nest("/api", api::router()).fallback_service(ui).with_state(state);
    let app = if cfg.base_path == "/" {
        app
    } else {
        // nest() does not match "/prefix/" itself, so serve the page there and send "/" to it.
        let prefix = cfg.base_path.trim_end_matches('/').to_string();
        let to_base = axum::response::Redirect::permanent(&cfg.base_path);
        Router::new()
            .route_service(&cfg.base_path, ServeFile::new(format!("{static_dir}/index.html")))
            .route("/", axum::routing::get(move || async move { to_base }))
            .nest(&prefix, app)
    };
    let app = app.layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("listening on {addr}, base path {}", cfg.base_path);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("cannot bind port");
    axum::serve(listener, app).with_graceful_shutdown(shutdown()).await.expect("server error");
}

async fn connect_with_retry(opts: PgConnectOptions) -> sqlx::PgPool {
    for attempt in 1..=30 {
        match PgPoolOptions::new().max_connections(10).connect_with(opts.clone()).await {
            Ok(p) => return p,
            Err(e) => {
                tracing::warn!("database not ready (attempt {attempt}): {e}");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
    panic!("could not connect to the database");
}

/// Deletes expired exports and, through ON DELETE CASCADE, their transactions.
async fn cleanup_loop(db: sqlx::PgPool) {
    let mut tick = tokio::time::interval(Duration::from_secs(15 * 60));
    loop {
        tick.tick().await;
        match sqlx::query("DELETE FROM datasets WHERE expires_at < now()").execute(&db).await {
            Ok(r) if r.rows_affected() > 0 => tracing::info!("wiped {} expired export(s)", r.rows_affected()),
            Ok(_) => {}
            Err(e) => tracing::error!("cleanup failed: {e}"),
        }
    }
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
