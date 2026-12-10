//! Koha OfflinePlus for Windows. Serves the OfflinePlus app's files inside this app, on this PC
//! only, and shows it in the app's own window. The library's data is kept by the window itself
//! (its browser storage, in this user's app data folder), exactly as on the web.
//! Staff install it, double-click it, and load their KohaPlus file. Nothing else to set up.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use offlineplus::Config;
use std::{net::TcpListener, path::PathBuf};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

/// A fixed port keeps the page's address the same between runs, so the data the window saved
/// in its own storage is still there next time. Another free port is used if it is taken.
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
            tracing::info!("logs in {}, ui from {}, port {port}", data_dir.display(), ui_dir.display());

            tauri::async_runtime::spawn(serve(listener, ui_dir));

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

async fn serve(listener: TcpListener, ui_dir: PathBuf) {
    let app = offlineplus::app(Config { base_path: "/".into() }, &ui_dir.to_string_lossy());
    let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
    if let Err(e) = axum::serve(listener, app).await {
        tracing::error!("server stopped: {e}");
    }
}

/// Writes a log in the app's data folder, for support.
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
