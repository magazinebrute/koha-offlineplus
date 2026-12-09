//! End-to-end API check on the SQLite storage used by the Windows desktop app.
//! Run with: cargo test --no-default-features --features sqlite
#![cfg(feature = "sqlite")]

use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use offlineplus::{AppState, Config};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tower::ServiceExt;

const EXAMPLE: &str = include_str!("../../../examples/export.example.kohaplus.json");

async fn app() -> (axum::Router, offlineplus::Pool) {
    let opts = SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
    let db = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
    offlineplus::migrate(&db).await.unwrap();
    let cfg = Config { base_path: "/".into(), retention_days: 7, cookie_secure: false };
    (offlineplus::app(AppState { db: db.clone(), cfg }, "/nonexistent"), db)
}

fn fresh_export() -> String {
    let mut d: Value = serde_json::from_str(EXAMPLE).unwrap();
    let now = chrono::Utc::now();
    d["created_at"] = now.to_rfc3339().into();
    d["expires_at"] = (now + chrono::Duration::days(3)).to_rfc3339().into();
    d.to_string()
}

async fn call(app: &axum::Router, req: Request<Body>) -> (u16, Option<String>, Vec<u8>) {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let cookie = res.headers().get("set-cookie").map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    (status, cookie, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

#[tokio::test]
async fn load_scan_export_and_expire() {
    let (app, db) = app().await;

    let (st, cookie, body) = call(&app, Request::post("/api/load").body(Body::from(fresh_export())).unwrap()).await;
    assert_eq!(st, 200, "{}", String::from_utf8_lossy(&body));
    let cookie = cookie.expect("session cookie");
    let s: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(s["branch"]["code"], "CPL");

    // Loading the same file again (a second desk) is fine.
    let (st, _, _) = call(&app, Request::post("/api/load").body(Body::from(fresh_export())).unwrap()).await;
    assert_eq!(st, 200);

    let (st, _, body) = call(&app, Request::get("/api/session").header("cookie", &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(st, 200, "{}", String::from_utf8_lossy(&body));

    let (st, _, _) = call(&app, Request::get("/api/dataset").header("cookie", &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(st, 200);

    let ws = "5f0c7d2e-1a3b-4c5d-8e9f-0a1b2c3d4e5f";
    let tx = json!({
        "workstation": { "id": ws, "name": "Front desk" },
        "transactions": [
            {"id":"1b2c3d4e-5f6a-4b7c-9d8e-0f1a2b3c4d5e","type":"checkout","at":"2026-12-09T09:14:02-06:00","cardnumber":"21000000012345","barcode":"31000000111111","due_date":"2026-12-23"},
            {"id":"0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d","type":"return","at":"2026-12-09T09:12:31-06:00","barcode":"31000000222222"}
        ]
    });
    let post = |b: String| Request::post("/api/transactions").header("cookie", &cookie).header("content-type", "application/json").body(Body::from(b)).unwrap();
    let (st, _, body) = call(&app, post(tx.to_string())).await;
    assert_eq!(st, 200, "{}", String::from_utf8_lossy(&body));
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["accepted"], 2);
    // Re-sending is idempotent.
    let (_, _, body) = call(&app, post(tx.to_string())).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["accepted"], 0);

    let (_, _, body) = call(&app, Request::get("/api/transactions?since=0").header("cookie", &cookie).body(Body::empty()).unwrap()).await;
    let list: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(list["transactions"].as_array().unwrap().len(), 2);
    assert_eq!(list["transactions"][0]["workstation"]["name"], "Front desk");

    let (st, _, body) = call(&app, Request::get(format!("/api/export?workstation={ws}")).header("cookie", &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(st, 200);
    let doc: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(doc["counts"]["checkout"], 1);
    // Ordered by time: the earlier return comes first.
    assert_eq!(doc["transactions"][0]["type"], "return");

    // Expired data disappears with its transactions.
    sqlx::query("UPDATE datasets SET expires_at = $1").bind(chrono::Utc::now() - chrono::Duration::hours(1)).execute(&db).await.unwrap();
    let (st, _, _) = call(&app, Request::get("/api/session").header("cookie", &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(st, 401);
    sqlx::query("DELETE FROM datasets WHERE expires_at < $1").bind(chrono::Utc::now()).execute(&db).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions").fetch_one(&db).await.unwrap();
    assert_eq!(n, 0);
}
