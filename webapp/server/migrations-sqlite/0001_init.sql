-- SQLite version of migrations/0001_init.sql, used by the Windows desktop app.
-- Timestamps are RFC 3339 text written by the server, so they sort and compare correctly.
CREATE TABLE datasets (
    export_id       BLOB PRIMARY KEY,
    serial          TEXT NOT NULL,
    access_key_hash TEXT NOT NULL,
    branch_code     TEXT NOT NULL,
    branch_name     TEXT NOT NULL,
    library_name    TEXT NOT NULL,
    timezone        TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    expires_at      TEXT NOT NULL,
    loaded_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    counts          TEXT NOT NULL,
    payload_gz      BLOB NOT NULL
);
CREATE INDEX datasets_serial_idx ON datasets (serial, access_key_hash);
CREATE INDEX datasets_expiry_idx ON datasets (expires_at);

CREATE TABLE transactions (
    seq              INTEGER PRIMARY KEY AUTOINCREMENT,
    id               BLOB NOT NULL UNIQUE,
    export_id        BLOB NOT NULL REFERENCES datasets (export_id) ON DELETE CASCADE,
    workstation_id   BLOB NOT NULL,
    workstation_name TEXT NOT NULL,
    type             TEXT NOT NULL,
    at               TEXT NOT NULL,
    body             TEXT NOT NULL,
    received_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX transactions_export_idx ON transactions (export_id, seq);
