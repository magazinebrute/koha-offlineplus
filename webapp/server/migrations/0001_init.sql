-- One row per export file loaded. Rows (and their transactions) are deleted when expires_at passes.
CREATE TABLE datasets (
    export_id       uuid PRIMARY KEY,
    serial          text NOT NULL,
    access_key_hash text NOT NULL,
    branch_code     text NOT NULL,
    branch_name     text NOT NULL,
    library_name    text NOT NULL,
    timezone        text NOT NULL,
    created_at      timestamptz NOT NULL,
    expires_at      timestamptz NOT NULL,
    loaded_at       timestamptz NOT NULL DEFAULT now(),
    counts          jsonb NOT NULL,
    payload_gz      bytea NOT NULL
);
CREATE INDEX datasets_serial_idx ON datasets (serial, access_key_hash);
CREATE INDEX datasets_expiry_idx ON datasets (expires_at);

-- Everything staff did offline, from every workstation that loaded the export.
CREATE TABLE transactions (
    seq              bigserial PRIMARY KEY,
    id               uuid NOT NULL UNIQUE,
    export_id        uuid NOT NULL REFERENCES datasets (export_id) ON DELETE CASCADE,
    workstation_id   uuid NOT NULL,
    workstation_name text NOT NULL,
    type             text NOT NULL,
    at               timestamptz NOT NULL,
    body             jsonb NOT NULL,
    received_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX transactions_export_idx ON transactions (export_id, seq);
