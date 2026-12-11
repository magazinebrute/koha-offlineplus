//! Koha OfflinePlus for Windows, Mac and Linux. Serves the OfflinePlus app's files inside this app, on this computer
//! only, and shows it in the app's own window. The library's data is kept by the window itself
//! (its browser storage, in this user's app data folder), exactly as on the web.
//! Staff install it, double-click it, and load their KohaPlus file. Nothing else to set up.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use offlineplus::Config;
use std::{net::TcpListener, path::PathBuf};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
#[cfg(not(windows))]
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
#[cfg(not(windows))]
use tauri::webview::DownloadEvent;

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
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Koha OfflinePlus")
                .inner_size(1280.0, 860.0)
                .min_inner_size(800.0, 600.0)
                .center()
                // Let the page handle dropped export files itself.
                .disable_drag_drop_handler();
            // Windows handles downloads itself (its download bubble); Mac and Linux need this.
            #[cfg(not(windows))]
            let window = window.on_download(downloads());
            window.build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Koha OfflinePlus could not start");
}

/// Lets the page's downloads (the transactions file) happen on Mac and Linux: without a handler
/// the Mac window silently drops them. Files go to the Downloads folder, never overwriting one
/// already there, and the folder is then shown (Finder on a Mac, the file manager on Linux) so
/// staff can see where the file went.
#[cfg(not(windows))]
fn downloads() -> impl Fn(tauri::Webview, DownloadEvent<'_>) -> bool + Send + Sync + 'static {
    let pending: Arc<Mutex<HashMap<String, PathBuf>>> = Default::default();
    move |_webview, event| {
        match event {
            DownloadEvent::Requested { url, destination } => {
                tracing::info!("download to {}", destination.display());
                pending.lock().unwrap().insert(url.to_string(), destination.clone());
            }
            DownloadEvent::Finished { url, path, success } => {
                let path = path.or_else(|| pending.lock().unwrap().remove(url.as_str()));
                tracing::info!("download finished: {success}, {path:?}");
                if let (true, Some(path)) = (success, path) {
                    show_in_folder(&path);
                }
            }
            _ => {}
        }
        true
    }
}

#[cfg(target_os = "macos")]
fn show_in_folder(path: &std::path::Path) {
    let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn show_in_folder(path: &std::path::Path) {
    if let Some(dir) = path.parent() {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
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
