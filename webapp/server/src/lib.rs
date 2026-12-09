//! Koha OfflinePlus web server: stores loaded KohaPlus exports for up to 7 days,
//! collects transactions from every workstation, and hands back transactions files.
//!
//! Storage is PostgreSQL for the hosted app (feature `postgres`, the default) or a single
//! SQLite file for the Windows desktop app (feature `sqlite`). The SQL is the same for both.

pub mod api;
pub mod format;

use axum::Router;
use std::time::Duration;
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

#[cfg(all(feature = "postgres", feature = "sqlite"))]
compile_error!("choose one storage feature: `postgres` or `sqlite`");
#[cfg(not(any(feature = "postgres", feature = "sqlite")))]
compile_error!("choose a storage feature: `postgres` or `sqlite`");

#[cfg(feature = "postgres")]
pub type Db = sqlx::Postgres;
#[cfg(feature = "sqlite")]
pub type Db = sqlx::Sqlite;
pub type Pool = sqlx::Pool<Db>;

#[derive(Clone)]
pub struct Config {
    pub base_path: String,
    pub retention_days: i64,
    pub cookie_secure: bool,
}

#[derive(Clone)]
pub struct AppState {
    pub db: Pool,
    pub cfg: Config,
}

/// Normalises a base path to "/" or "/prefix/".
pub fn normalize_base_path(b: &str) -> String {
    let b = format!("/{}", b.trim_matches('/'));
    if b == "/" { b } else { format!("{b}/") }
}

/// Runs the schema migrations for the chosen storage.
pub async fn migrate(db: &Pool) -> Result<(), sqlx::migrate::MigrateError> {
    #[cfg(feature = "postgres")]
    return sqlx::migrate!("./migrations").run(db).await;
    #[cfg(feature = "sqlite")]
    return sqlx::migrate!("./migrations-sqlite").run(db).await;
}

/// The whole app: the JSON API under /api and the built UI from `static_dir`.
pub fn app(state: AppState, static_dir: &str) -> Router {
    let cfg = state.cfg.clone();
    let ui = ServeDir::new(static_dir).fallback(ServeFile::new(format!("{static_dir}/index.html")));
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
    app.layer(TraceLayer::new_for_http())
}

/// Deletes expired exports and, through ON DELETE CASCADE, their transactions.
pub async fn cleanup_loop(db: Pool) {
    let mut tick = tokio::time::interval(Duration::from_secs(15 * 60));
    loop {
        tick.tick().await;
        match sqlx::query("DELETE FROM datasets WHERE expires_at < $1").bind(chrono::Utc::now()).execute(&db).await {
            Ok(r) if r.rows_affected() > 0 => tracing::info!("wiped {} expired export(s)", r.rows_affected()),
            Ok(_) => {}
            Err(e) => tracing::error!("cleanup failed: {e}"),
        }
    }
}
