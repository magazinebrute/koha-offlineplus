//! Koha OfflinePlus for Windows. Starts the OfflinePlus server inside this app, on this PC only,
//! with a local SQLite file for storage, and shows the web app in the app's own window.
//! Staff install it, double-click it, and load their KohaPlus file. Nothing else to set up.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use offlineplus::{AppState, Config};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use std::{net::TcpListener, path::PathBuf, time::Duration};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

/// A fixed port keeps the page's address the same between runs, so scans the window saved
/// in its own storage are still there next time. Another free port is used if it is taken.
const PREFERRED_PORT: u16 = 47_615;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Opening the app again just brings the open window forward.
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            init_logging(&data_dir);

            let ui_dir = app.path().resource_dir()?.join("ui");
            let listener = TcpListener::bind(("127.0.0.1", PREFERRED_PORT))
                .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))?;
            listener.set_nonblocking(true)?;
            let port = listener.local_addr()?.port();
            tracing::info!("data in {}, ui from {}, port {port}", data_dir.display(), ui_dir.display());

            let db = tauri::async_runtime::block_on(open_db(data_dir.join("offlineplus.db")))?;
            tauri::async_runtime::spawn(serve(db, listener, ui_dir));

            let url = format!("http://127.0.0.1:{port}/").parse()?;
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Koha OfflinePlus")
                .inner_size(1280.0, 860.0)
                .min_inner_size(800.0, 600.0)
                .center()
                // Let the page handle dropped export files itself.
                .disable_drag_drop_handler()
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Koha OfflinePlus could not start");
}

async fn open_db(path: PathBuf) -> Result<offlineplus::Pool, Box<dyn std::error::Error>> {
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(10));
    let db = SqlitePoolOptions::new().max_connections(4).connect_with(opts).await?;
    offlineplus::migrate(&db).await?;
    Ok(db)
}

async fn serve(db: offlineplus::Pool, listener: TcpListener, ui_dir: PathBuf) {
    tokio::spawn(offlineplus::cleanup_loop(db.clone()));
    let cfg = Config {
        base_path: "/".into(),
        retention_days: 7,
        // Plain http on this PC only.
        cookie_secure: false,
    };
    let app = offlineplus::app(AppState { db, cfg }, &ui_dir.to_string_lossy());
    let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
    if let Err(e) = axum::serve(listener, app).await {
        tracing::error!("server stopped: {e}");
    }
}

/// Writes a log next to the database, for support.
fn init_logging(data_dir: &std::path::Path) {
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir.join("offlineplus.log")) else {
        return;
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("info"))
        .with_ansi(false)
        .with_writer(std::sync::Mutex::new(file))
        .try_init();
}
