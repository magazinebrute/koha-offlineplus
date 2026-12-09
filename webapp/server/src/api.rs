//! JSON API under /api. A library's data is reached only with its serial and the access key
//! from an export file, kept in an HttpOnly cookie, so staff never log in.

use crate::{format, AppState};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequestParts, Query, State},
    http::{header, request::Parts, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

const COOKIE: &str = "kp_session";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/load", post(load).layer(DefaultBodyLimit::max(128 * 1024 * 1024)))
        .route("/session", get(session))
        .route("/dataset", get(dataset))
        .route("/transactions", get(list_transactions).post(add_transactions))
        .route("/export", get(export))
        .route("/forget", post(forget))
}

pub struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    tracing::error!("{e}");
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server. Please try again.".into())
}

/// The export this browser is working from.
pub struct Session {
    export_id: Uuid,
    serial: String,
    branch_code: String,
    branch_name: String,
    library_name: String,
    timezone: String,
    expires_at: DateTime<Utc>,
    counts: Value,
}

impl FromRequestParts<AppState> for Session {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let unauth = || ApiError(StatusCode::UNAUTHORIZED, "Load a KohaPlus file to start.".into());
        let jar = CookieJar::from_headers(&parts.headers);
        let raw = jar.get(COOKIE).map(|c| c.value().to_string()).ok_or_else(unauth)?;
        let (serial, key) = raw.split_once('.').ok_or_else(unauth)?;
        if !format::is_serial(serial) || !format::is_access_key(key) {
            return Err(unauth());
        }
        let row = sqlx::query(
            "SELECT export_id, serial, branch_code, branch_name, library_name, timezone, expires_at, counts
             FROM datasets WHERE serial = $1 AND access_key_hash = $2 AND expires_at > $3
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(serial)
        .bind(format::sha256_hex(key))
        .bind(Utc::now())
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?
        .ok_or_else(unauth)?;
        Ok(Session {
            export_id: row.get("export_id"),
            serial: row.get("serial"),
            branch_code: row.get("branch_code"),
            branch_name: row.get("branch_name"),
            library_name: row.get("library_name"),
            timezone: row.get("timezone"),
            expires_at: row.get("expires_at"),
            counts: row.get("counts"),
        })
    }
}

fn session_json(s: &Session) -> Value {
    json!({
        "export_id": s.export_id,
        "serial": s.serial,
        "branch": { "code": s.branch_code, "name": s.branch_name },
        "library_name": s.library_name,
        "timezone": s.timezone,
        "expires_at": s.expires_at,
        "counts": s.counts,
    })
}

async fn health(State(st): State<AppState>) -> Result<&'static str, ApiError> {
    sqlx::query("SELECT 1").execute(&st.db).await.map_err(internal)?;
    Ok("ok")
}

/// Upload an export file (gzip or plain JSON). Several workstations may load the same file.
async fn load(State(st): State<AppState>, jar: CookieJar, body: Bytes) -> Result<impl IntoResponse, ApiError> {
    let e = format::parse_export(&body).map_err(bad)?;
    let now = Utc::now();
    let cap = now + chrono::Duration::days(st.cfg.retention_days);
    let expires = e.expires_at.with_timezone(&Utc).min(cap);
    if expires <= now {
        return Err(bad("This file has expired. Export a fresh one from Koha."));
    }

    let mut doc = e.doc;
    if let Some(o) = doc.as_object_mut() {
        o.remove("access_key");
    }
    let payload = format::gzip(&serde_json::to_vec(&doc).map_err(internal)?);

    sqlx::query(
        "INSERT INTO datasets (export_id, serial, access_key_hash, branch_code, branch_name, library_name, timezone,
                               created_at, expires_at, counts, payload_gz)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
         ON CONFLICT (export_id) DO NOTHING",
    )
    .bind(e.export_id)
    .bind(&e.serial)
    .bind(format::sha256_hex(&e.access_key))
    .bind(&e.branch_code)
    .bind(&e.branch_name)
    .bind(&e.library_name)
    .bind(&e.timezone)
    .bind(e.created_at.with_timezone(&Utc))
    .bind(expires)
    .bind(&e.counts)
    .bind(&payload)
    .execute(&st.db)
    .await
    .map_err(internal)?;

    // The serial must match the one stored for this export id (guards against a doctored file).
    let stored: (String, String) = sqlx::query_as("SELECT serial, access_key_hash FROM datasets WHERE export_id = $1")
        .bind(e.export_id)
        .fetch_one(&st.db)
        .await
        .map_err(internal)?;
    if stored.0 != e.serial || stored.1 != format::sha256_hex(&e.access_key) {
        return Err(bad("This file does not match the copy already loaded. Export a fresh one from Koha."));
    }

    let max_age = (expires - now).num_seconds().max(60);
    let cookie = Cookie::build((COOKIE, format!("{}.{}", e.serial, e.access_key)))
        .path(st.cfg.base_path.clone())
        .http_only(true)
        .secure(st.cfg.cookie_secure)
        .same_site(SameSite::Strict)
        .max_age(time_duration(max_age))
        .build();
    let session = Session {
        export_id: e.export_id,
        serial: e.serial,
        branch_code: e.branch_code,
        branch_name: e.branch_name,
        library_name: e.library_name,
        timezone: e.timezone,
        expires_at: expires,
        counts: e.counts,
    };
    Ok((jar.add(cookie), Json(session_json(&session))))
}

fn time_duration(secs: i64) -> time::Duration {
    time::Duration::seconds(secs)
}

async fn session(s: Session) -> Json<Value> {
    Json(session_json(&s))
}

/// The whole export (without its access key), already gzipped in the database.
async fn dataset(State(st): State<AppState>, s: Session) -> Result<Response, ApiError> {
    let gz: Vec<u8> = sqlx::query_scalar("SELECT payload_gz FROM datasets WHERE export_id = $1")
        .bind(s.export_id)
        .fetch_one(&st.db)
        .await
        .map_err(internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/json")),
            (header::CONTENT_ENCODING, HeaderValue::from_static("gzip")),
            (header::CACHE_CONTROL, HeaderValue::from_static("private, no-store")),
        ],
        gz,
    )
        .into_response())
}

#[derive(Deserialize)]
struct Since {
    since: Option<i64>,
}

/// Transactions from every workstation on this export, so each desk sees the others' work.
async fn list_transactions(State(st): State<AppState>, s: Session, Query(q): Query<Since>) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT seq, workstation_id, workstation_name, body FROM transactions
         WHERE export_id = $1 AND seq > $2 ORDER BY seq LIMIT 5000",
    )
    .bind(s.export_id)
    .bind(q.since.unwrap_or(0))
    .fetch_all(&st.db)
    .await
    .map_err(internal)?;
    let mut last = q.since.unwrap_or(0);
    let list: Vec<Value> = rows
        .iter()
        .map(|r| {
            let seq: i64 = r.get("seq");
            last = last.max(seq);
            let mut b: Value = r.get("body");
            b["seq"] = seq.into();
            b["workstation"] = json!({ "id": r.get::<Uuid, _>("workstation_id"), "name": r.get::<String, _>("workstation_name") });
            b
        })
        .collect();
    Ok(Json(json!({ "transactions": list, "last_seq": last })))
}

#[derive(Deserialize)]
struct Workstation {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct NewTransactions {
    workstation: Workstation,
    transactions: Vec<Value>,
}

async fn add_transactions(State(st): State<AppState>, s: Session, Json(req): Json<NewTransactions>) -> Result<Json<Value>, ApiError> {
    if !format::is_uuid(&req.workstation.id) {
        return Err(bad("The workstation id is not valid."));
    }
    let ws_id = Uuid::parse_str(&req.workstation.id).unwrap();
    let ws_name: String = req.workstation.name.trim().chars().take(80).collect();
    if ws_name.is_empty() {
        return Err(bad("Give this workstation a name first."));
    }
    if req.transactions.len() > 2000 {
        return Err(bad("Too many transactions at once."));
    }
    let mut cleaned = Vec::with_capacity(req.transactions.len());
    for t in &req.transactions {
        cleaned.push(format::clean_transaction(t).map_err(bad)?);
    }
    let mut tx = st.db.begin().await.map_err(internal)?;
    let mut accepted = 0u64;
    for (id, ty, at, body) in cleaned {
        accepted += sqlx::query(
            "INSERT INTO transactions (id, export_id, workstation_id, workstation_name, type, at, body)
             VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (id) DO NOTHING",
        )
        .bind(id)
        .bind(s.export_id)
        .bind(ws_id)
        .bind(&ws_name)
        .bind(ty)
        .bind(at.with_timezone(&Utc))
        .bind(body)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    }
    tx.commit().await.map_err(internal)?;
    Ok(Json(json!({ "accepted": accepted })))
}

#[derive(Deserialize)]
struct ExportQuery {
    workstation: String,
}

/// A transactions file for one workstation, or for all of them ("all"), ready for the Koha plugin.
async fn export(State(st): State<AppState>, s: Session, Query(q): Query<ExportQuery>) -> Result<Response, ApiError> {
    let all = q.workstation == "all";
    if !all && !format::is_uuid(&q.workstation) {
        return Err(bad("Unknown workstation."));
    }
    let rows = if all {
        sqlx::query("SELECT workstation_id, workstation_name, type, body FROM transactions WHERE export_id = $1 ORDER BY at, seq")
            .bind(s.export_id)
            .fetch_all(&st.db)
            .await
    } else {
        sqlx::query(
            "SELECT workstation_id, workstation_name, type, body FROM transactions
             WHERE export_id = $1 AND workstation_id = $2 ORDER BY at, seq",
        )
        .bind(s.export_id)
        .bind(Uuid::parse_str(&q.workstation).unwrap())
        .fetch_all(&st.db)
        .await
    }
    .map_err(internal)?;

    let mut counts = json!({ "checkout": 0, "return": 0, "renew": 0, "payment": 0 });
    let mut ws_name = String::from("All workstations");
    let mut ws_id = Uuid::new_v4();
    let list: Vec<Value> = rows
        .iter()
        .map(|r| {
            let ty: String = r.get("type");
            counts[&ty] = (counts[&ty].as_i64().unwrap_or(0) + 1).into();
            if !all {
                ws_name = r.get("workstation_name");
                ws_id = r.get("workstation_id");
            }
            r.get::<Value, _>("body")
        })
        .collect();
    if !all && list.is_empty() {
        ws_id = Uuid::parse_str(&q.workstation).unwrap();
        ws_name = "Workstation".into();
    }

    let now = Utc::now();
    let doc = json!({
        "format": format::TX_FORMAT,
        "version": 1,
        "serial": s.serial,
        "export_id": s.export_id,
        "branch": { "code": s.branch_code, "name": s.branch_name },
        "workstation": { "id": ws_id, "name": ws_name },
        "generated_at": now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "generator": { "name": "Koha OfflinePlus web", "version": env!("CARGO_PKG_VERSION") },
        "transactions": list,
        "counts": counts,
    });
    let slug: String = ws_name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let branch: String = s.branch_code.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let filename = format!("{}-{}-{}.kohaplus-tx.json", branch, slug, now.format("%Y-%m-%d"));
    let body = serde_json::to_vec_pretty(&doc).map_err(internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/json")),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")).map_err(internal)?,
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("private, no-store")),
        ],
        body,
    )
        .into_response())
}

/// Forget this library on this browser. The data itself stays until it expires,
/// because other workstations may still be using it.
async fn forget(State(st): State<AppState>, jar: CookieJar) -> impl IntoResponse {
    let c = Cookie::build((COOKIE, "")).path(st.cfg.base_path.clone()).build();
    (jar.remove(c), StatusCode::NO_CONTENT)
}
