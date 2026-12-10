//! KohaPlus file format checks (see docs/format.md).

use chrono::{DateTime, FixedOffset, NaiveDate};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde_json::{Map, Value};
use std::io::{Read, Write};

pub const EXPORT_FORMAT: &str = "kohaplus-export";
pub const TX_FORMAT: &str = "kohaplus-transactions";
pub const VERSION_MAX: i64 = 1;
const MAX_UNPACKED: u64 = 512 * 1024 * 1024;

pub fn gunzip_if_needed(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut out = Vec::new();
        GzDecoder::new(bytes)
            .take(MAX_UNPACKED)
            .read_to_end(&mut out)
            .map_err(|_| "The file looks compressed but could not be unpacked.".to_string())?;
        Ok(out)
    } else {
        Ok(bytes.to_vec())
    }
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(bytes).expect("in-memory write");
    enc.finish().expect("in-memory gzip")
}

pub fn sha256_hex(s: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(s.as_bytes()))
}

pub fn is_uuid(s: &str) -> bool {
    uuid::Uuid::parse_str(s).map(|u| u.get_version_num() == 4 && s == u.hyphenated().to_string()).unwrap_or(false)
}

pub fn is_serial(s: &str) -> bool {
    s.strip_prefix("kp-").map(is_uuid).unwrap_or(false)
}

pub fn is_access_key(s: &str) -> bool {
    s.len() == 43 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn parse_ts(s: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(s).ok().filter(|_| s.contains('T'))
}

fn is_date(s: &str) -> bool {
    s.len() == 10 && NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

fn is_money(s: &str) -> bool {
    let (int, frac) = match s.split_once('.') {
        Some(p) => p,
        None => return false,
    };
    let int = int.strip_prefix('-').unwrap_or(int);
    !int.is_empty() && int.bytes().all(|b| b.is_ascii_digit()) && frac.len() == 2 && frac.bytes().all(|b| b.is_ascii_digit())
}

fn str_field<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// The parts of an export file the server needs. The full document is kept too.
pub struct Export {
    pub doc: Value,
    pub serial: String,
    pub access_key: String,
    pub export_id: uuid::Uuid,
    pub created_at: DateTime<FixedOffset>,
    pub expires_at: DateTime<FixedOffset>,
    pub branch_code: String,
    pub branch_name: String,
    pub library_name: String,
    pub timezone: String,
    pub counts: Value,
}

pub fn parse_export(bytes: &[u8]) -> Result<Export, String> {
    let plain = gunzip_if_needed(bytes)?;
    let doc: Value = serde_json::from_slice(&plain).map_err(|_| "This is not a KohaPlus file (it is not valid JSON).".to_string())?;
    match doc.get("format").and_then(Value::as_str) {
        Some(EXPORT_FORMAT) => {}
        Some(TX_FORMAT) => return Err("This is a transactions file. Import it in Koha with the OfflinePlus plugin.".into()),
        _ => return Err("This is not a KohaPlus export file.".into()),
    }
    if doc.get("version").and_then(Value::as_i64).unwrap_or(0) > VERSION_MAX {
        return Err("This file was made by a newer plugin. Please update OfflinePlus.".into());
    }
    let serial = str_field(&doc, "serial").filter(|s| is_serial(s)).ok_or("The file has no valid serial.")?;
    let access_key = str_field(&doc, "access_key").filter(|s| is_access_key(s)).ok_or("The file has no valid access key.")?;
    let export_id = str_field(&doc, "export_id")
        .filter(|s| is_uuid(s))
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .ok_or("The file has no valid export id.")?;
    let created_at = str_field(&doc, "created_at").and_then(parse_ts).ok_or("The file has no valid creation time.")?;
    let expires_at = str_field(&doc, "expires_at").and_then(parse_ts).ok_or("The file has no valid expiry time.")?;
    let branch = doc.get("branch").ok_or("The file names no branch.")?;
    let branch_code = str_field(branch, "code").ok_or("The file names no branch.")?.to_string();
    let branch_name = str_field(branch, "name").unwrap_or(&branch_code).to_string();
    for k in ["patrons", "items"] {
        if !doc.get(k).map(Value::is_array).unwrap_or(false) {
            return Err(format!("The file has no {k} list."));
        }
    }
    let counts = serde_json::json!({
        "patrons": doc["patrons"].as_array().map(Vec::len).unwrap_or(0),
        "items": doc["items"].as_array().map(Vec::len).unwrap_or(0),
    });
    Ok(Export {
        serial: serial.to_string(),
        access_key: access_key.to_string(),
        export_id,
        created_at,
        expires_at,
        library_name: str_field(&doc, "library_name").unwrap_or(&branch_name).to_string(),
        timezone: str_field(&doc, "timezone").unwrap_or("UTC").to_string(),
        branch_code,
        branch_name,
        counts,
        doc,
    })
}

pub const TX_TYPES: [&str; 4] = ["checkout", "return", "renew", "payment"];
const WARNINGS: [&str; 6] =
    ["patron_blocked", "item_on_hold_for_other", "unknown_barcode", "unknown_patron", "item_not_available", "payment_over_balance"];

/// Validates one transaction and returns it with only the fields the format defines.
pub fn clean_transaction(t: &Value) -> Result<(uuid::Uuid, String, DateTime<FixedOffset>, Value), String> {
    let id = str_field(t, "id").filter(|s| is_uuid(s)).ok_or("A transaction has no valid id.")?;
    let ty = str_field(t, "type").filter(|s| TX_TYPES.contains(s)).ok_or("A transaction has an unknown type.")?;
    let at_s = str_field(t, "at").ok_or("A transaction has no time.")?;
    let at = parse_ts(at_s).ok_or("A transaction has an invalid time.")?;
    let need = |k: &str| str_field(t, k).map(str::to_string).ok_or(format!("A {ty} is missing {k}."));

    let mut out = Map::new();
    out.insert("id".into(), id.into());
    out.insert("type".into(), ty.into());
    out.insert("at".into(), at_s.into());
    if matches!(ty, "checkout" | "renew" | "payment") {
        out.insert("cardnumber".into(), need("cardnumber")?.into());
    }
    if matches!(ty, "checkout" | "return" | "renew") {
        out.insert("barcode".into(), need("barcode")?.into());
    }
    if matches!(ty, "checkout" | "renew") {
        let d = need("due_date")?;
        if !is_date(&d) {
            return Err("A due date is not a valid date.".into());
        }
        out.insert("due_date".into(), d.into());
    }
    if ty == "payment" {
        let amount = need("amount")?;
        if !is_money(&amount) || amount.starts_with('-') || amount == "0.00" {
            return Err("A payment amount is not valid.".into());
        }
        out.insert("amount".into(), amount.into());
        out.insert("payment_type".into(), need("payment_type")?.into());
        if let Some(ids) = t.get("charge_ids").and_then(Value::as_array) {
            let ids: Vec<Value> = ids.iter().filter(|v| v.as_i64().is_some()).cloned().collect();
            if !ids.is_empty() {
                out.insert("charge_ids".into(), Value::Array(ids));
            }
        }
    }
    if let Some(note) = str_field(t, "note") {
        out.insert("note".into(), note.chars().take(255).collect::<String>().into());
    }
    if t.get("override").and_then(Value::as_bool) == Some(true) {
        out.insert("override".into(), true.into());
    }
    if let Some(w) = t.get("warnings").and_then(Value::as_array) {
        let w: Vec<Value> = w.iter().filter(|v| v.as_str().map(|s| WARNINGS.contains(&s)).unwrap_or(false)).cloned().collect();
        if !w.is_empty() {
            out.insert("warnings".into(), Value::Array(w));
        }
    }
    Ok((uuid::Uuid::parse_str(id).unwrap(), ty.to_string(), at, Value::Object(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE_GZ: &[u8] = include_bytes!("../../../examples/CPL-2026-12-08.kohaplus.json.gz");
    const EXAMPLE_TX: &str = include_str!("../../../examples/transactions.example.kohaplus-tx.json");

    #[test]
    fn reads_example_export() {
        let e = parse_export(EXAMPLE_GZ).expect("example parses");
        assert_eq!(e.branch_code, "CPL");
        assert_eq!(e.counts["patrons"], 2);
        assert!(is_serial(&e.serial));
    }

    #[test]
    fn rejects_transactions_file_as_export() {
        let err = parse_export(EXAMPLE_TX.as_bytes()).err().unwrap();
        assert!(err.contains("transactions file"));
    }

    #[test]
    fn cleans_example_transactions() {
        let doc: Value = serde_json::from_str(EXAMPLE_TX).unwrap();
        for t in doc["transactions"].as_array().unwrap() {
            let (_, _, _, clean) = clean_transaction(t).expect("valid");
            assert_eq!(&clean["id"], &t["id"]);
        }
    }

    #[test]
    fn rejects_bad_transactions() {
        let base = serde_json::json!({"id":"1b2c3d4e-5f6a-4b7c-9d8e-0f1a2b3c4d5e","type":"checkout","at":"2026-12-09T09:14:02-06:00","cardnumber":"1","barcode":"2","due_date":"2026-12-23"});
        assert!(clean_transaction(&base).is_ok());
        let mut t = base.clone();
        t["due_date"] = "12/23/2026".into();
        assert!(clean_transaction(&t).is_err());
        let mut t = base.clone();
        t["id"] = "not-a-uuid".into();
        assert!(clean_transaction(&t).is_err());
        let pay = serde_json::json!({"id":"3d4e5f6a-7b8c-4d9e-bf0a-2b3c4d5e6f7a","type":"payment","at":"2026-12-09T10:41:30-06:00","cardnumber":"1","amount":"0.00","payment_type":"CASH"});
        assert!(clean_transaction(&pay).is_err());
        let mut t = base;
        t["evil"] = "<script>".into();
        assert!(clean_transaction(&t).unwrap().3.get("evil").is_none(), "unknown fields dropped");
    }

    #[test]
    fn money_and_keys() {
        assert!(is_money("3.50") && !is_money("3.5") && !is_money("abc"));
        assert!(is_access_key("q3Vh9xL0bN7cR2tY5wZ8aD1fG4jK6mP0sU3vX6yB9eH"));
        assert!(!is_access_key("short"));
    }
}
