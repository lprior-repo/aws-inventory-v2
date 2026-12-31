CREATE SCHEMA IF NOT EXISTS inventory;
CREATE TABLE IF NOT EXISTS inventory.fleet_control_services (
    name text PRIMARY KEY CHECK (octet_length(name) BETWEEN 1 AND 64),
    contract bytea NOT NULL CHECK (octet_length(contract) = 32),
    owner text,
    epoch bigint NOT NULL DEFAULT 0 CHECK (epoch >= 0),
    lease_until timestamptz,
    accepting boolean NOT NULL DEFAULT false,
    CHECK ((owner IS NULL) = (lease_until IS NULL))
);
CREATE TABLE IF NOT EXISTS inventory.fleet_control_jobs (
    sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    service text NOT NULL REFERENCES inventory.fleet_control_services(name),
    id text NOT NULL CHECK (octet_length(id) = 36),
    idempotency_key text NOT NULL CHECK (octet_length(idempotency_key) = 36),
    label text NOT NULL CHECK (octet_length(label) <= 128),
    state smallint NOT NULL CHECK (state BETWEEN 0 AND 5),
    attempt smallint NOT NULL DEFAULT 0 CHECK (attempt BETWEEN 0 AND 10),
    owner text,
    owner_epoch bigint CHECK (owner_epoch >= 0),
    cancellation_requested boolean NOT NULL DEFAULT false,
    submitted_ms bigint NOT NULL DEFAULT (extract(epoch FROM clock_timestamp())*1000)::bigint,
    started_ms bigint,
    finished_ms bigint,
    error_code text CHECK (octet_length(error_code) BETWEEN 1 AND 64),
    report bytea,
    report_hash bytea CHECK (octet_length(report_hash) = 32),
    report_bytes integer NOT NULL DEFAULT 0 CHECK (report_bytes BETWEEN 0 AND 134217728),
    report_format smallint NOT NULL DEFAULT 1,
    UNIQUE(service,id),
    UNIQUE(service,idempotency_key),
    CHECK ((owner IS NULL) = (owner_epoch IS NULL)),
    CHECK ((state = 1) = (owner IS NOT NULL)),
    CHECK (finished_ms >= started_ms),
    CHECK ((state >= 2) = (finished_ms IS NOT NULL)),
    CHECK ((report IS NULL AND report_hash IS NULL AND report_bytes=0)
        OR (report IS NOT NULL AND report_hash IS NOT NULL AND report_bytes=octet_length(report))),
    CONSTRAINT fleet_control_jobs_report_format CHECK (report_format IN (1,2))
);
CREATE INDEX IF NOT EXISTS fleet_control_job_queue ON inventory.fleet_control_jobs(service,state,sequence);
CREATE INDEX IF NOT EXISTS fleet_control_job_service_sequence ON inventory.fleet_control_jobs(service,sequence);
CREATE INDEX IF NOT EXISTS fleet_control_job_terminal_sequence ON inventory.fleet_control_jobs(service,sequence) WHERE state >= 2;
CREATE UNIQUE INDEX IF NOT EXISTS fleet_control_one_running ON inventory.fleet_control_jobs(service) WHERE state=1;
ALTER TABLE inventory.fleet_control_jobs ALTER COLUMN report SET STORAGE EXTERNAL;
CREATE TABLE IF NOT EXISTS inventory.fleet_control_events (
    sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    service text NOT NULL,
    job text NOT NULL,
    at_ms bigint NOT NULL DEFAULT (extract(epoch FROM clock_timestamp())*1000)::bigint,
    kind text NOT NULL CHECK (octet_length(kind) BETWEEN 1 AND 32),
    attempt smallint NOT NULL CHECK (attempt BETWEEN 0 AND 10),
    FOREIGN KEY(service,job) REFERENCES inventory.fleet_control_jobs(service,id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS fleet_control_event_service ON inventory.fleet_control_events(service,sequence);
CREATE INDEX IF NOT EXISTS fleet_control_event_job ON inventory.fleet_control_events(service,job);
