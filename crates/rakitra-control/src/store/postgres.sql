-- SPDX-License-Identifier: AGPL-3.0-only
-- Schema version 5 for PostgreSQL. A later version of SQLite gets its change here too, as a
-- script of its own. All numbers are 64-bit. Times are milliseconds since 1970, in UTC.

-- SQLite's json_each, for a list and for an object that arrive as text.
CREATE FUNCTION json_each(source TEXT) RETURNS TABLE (key TEXT, value TEXT)
LANGUAGE sql IMMUTABLE AS $$
    SELECT o.key, o.value FROM pg_catalog.json_each_text(
        CASE WHEN pg_catalog.json_typeof(source::json) = 'object' THEN source::json
             ELSE '{}'::json END) AS o
    UNION ALL
    SELECT NULL, a.value FROM pg_catalog.json_array_elements_text(
        CASE WHEN pg_catalog.json_typeof(source::json) = 'array' THEN source::json
             ELSE '[]'::json END) AS a
$$;

CREATE TABLE events (
    id BIGSERIAL PRIMARY KEY,
    code TEXT NOT NULL,
    time BIGINT NOT NULL,
    app TEXT NOT NULL,
    blocked BIGINT NOT NULL,
    status BIGINT,
    client TEXT,
    country TEXT,
    asn BIGINT,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    place TEXT NOT NULL,
    score BIGINT NOT NULL,
    threshold BIGINT NOT NULL,
    error TEXT
);
CREATE INDEX events_code ON events (code);
CREATE INDEX events_time ON events (time);

CREATE TABLE hits (
    rowid BIGSERIAL,
    event BIGINT NOT NULL REFERENCES events (id) ON DELETE CASCADE,
    rule TEXT NOT NULL,
    location TEXT NOT NULL
);
CREATE INDEX hits_event ON hits (event);

CREATE TABLE requests (
    id BIGSERIAL PRIMARY KEY,
    time BIGINT NOT NULL,
    event BIGINT REFERENCES events (id) ON DELETE SET NULL,
    app TEXT NOT NULL,
    client TEXT,
    country TEXT,
    asn BIGINT,
    method TEXT NOT NULL,
    target BYTEA NOT NULL,
    headers BYTEA NOT NULL,
    body BYTEA
);
CREATE INDEX requests_event ON requests (event);
CREATE INDEX requests_time ON requests (time);

CREATE TABLE traffic (
    app TEXT NOT NULL,
    day BIGINT NOT NULL,
    requests BIGINT NOT NULL,
    blocked BIGINT NOT NULL,
    flagged BIGINT NOT NULL,
    PRIMARY KEY (app, day)
);

CREATE TABLE exceptions (
    id BIGSERIAL PRIMARY KEY,
    app TEXT NOT NULL,
    path TEXT NOT NULL,
    methods TEXT NOT NULL,
    rules TEXT NOT NULL,
    location TEXT,
    owner TEXT NOT NULL,
    reason TEXT NOT NULL,
    event TEXT,
    created BIGINT NOT NULL,
    expires BIGINT NOT NULL,
    revoked BIGINT,
    used BIGINT NOT NULL DEFAULT 0,
    last_used BIGINT
);

CREATE TABLE judgements (
    app TEXT NOT NULL,
    method TEXT NOT NULL,
    place TEXT NOT NULL,
    rule TEXT NOT NULL,
    location TEXT NOT NULL,
    verdict TEXT NOT NULL,
    actor TEXT NOT NULL,
    time BIGINT NOT NULL,
    PRIMARY KEY (app, method, place, rule, location)
);

CREATE TABLE versions (
    id BIGSERIAL PRIMARY KEY,
    time BIGINT NOT NULL,
    actor TEXT NOT NULL,
    note TEXT NOT NULL,
    yaml TEXT NOT NULL,
    exceptions TEXT NOT NULL
);

CREATE TABLE users (
    id BIGSERIAL PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    role TEXT NOT NULL,
    password TEXT,
    secret BYTEA,
    last_code BIGINT NOT NULL DEFAULT 0,
    disabled BIGINT NOT NULL DEFAULT 0,
    created BIGINT NOT NULL,
    last_login BIGINT
);

CREATE TABLE recovery_codes (
    "user" BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    hash BYTEA NOT NULL,
    PRIMARY KEY ("user", hash)
);

CREATE TABLE invitations (
    id BIGSERIAL PRIMARY KEY,
    hash BYTEA NOT NULL UNIQUE,
    "user" BIGINT REFERENCES users (id) ON DELETE CASCADE,
    email TEXT,
    name TEXT,
    role TEXT NOT NULL,
    expires BIGINT NOT NULL,
    password TEXT,
    secret BYTEA
);

CREATE TABLE sessions (
    hash BYTEA PRIMARY KEY,
    "user" BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created BIGINT NOT NULL,
    seen BIGINT NOT NULL
);
CREATE INDEX sessions_user ON sessions ("user");

CREATE TABLE tokens (
    id BIGSERIAL PRIMARY KEY,
    hash BYTEA NOT NULL UNIQUE,
    name TEXT NOT NULL,
    scopes TEXT NOT NULL,
    apps TEXT NOT NULL,
    creator TEXT NOT NULL,
    created BIGINT NOT NULL,
    expires BIGINT NOT NULL,
    revoked BIGINT,
    last_used BIGINT
);

CREATE TABLE audit (
    id BIGSERIAL PRIMARY KEY,
    time BIGINT NOT NULL,
    actor TEXT NOT NULL,
    interface TEXT NOT NULL,
    action TEXT NOT NULL,
    object TEXT NOT NULL,
    address TEXT NOT NULL,
    result TEXT NOT NULL,
    detail TEXT NOT NULL
);
CREATE INDEX audit_time ON audit (time);

-- Entries are never changed, and only deleted when they are old.
CREATE FUNCTION audit_is_final() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'UPDATE' THEN
        RAISE EXCEPTION 'audit entries cannot be changed';
    END IF;
    IF OLD.time > (extract(epoch FROM now())::bigint - 30 * 86400) * 1000 THEN
        RAISE EXCEPTION 'recent audit entries cannot be deleted';
    END IF;
    RETURN OLD;
END
$$;
CREATE TRIGGER audit_is_final BEFORE UPDATE OR DELETE ON audit
FOR EACH ROW EXECUTE FUNCTION audit_is_final();

CREATE TABLE pauses (
    app TEXT PRIMARY KEY,
    mode TEXT NOT NULL,
    until BIGINT NOT NULL
);

CREATE TABLE access_entries (
    id BIGSERIAL PRIMARY KEY,
    app TEXT,
    kind TEXT NOT NULL,
    list TEXT NOT NULL,
    value TEXT NOT NULL,
    owner TEXT NOT NULL,
    reason TEXT NOT NULL,
    created BIGINT NOT NULL,
    expires BIGINT,
    revoked BIGINT,
    used BIGINT NOT NULL DEFAULT 0,
    last_used BIGINT
);

CREATE TABLE statistics (
    step BIGINT NOT NULL,
    time BIGINT NOT NULL,
    app TEXT NOT NULL,
    requests BIGINT NOT NULL,
    blocked BIGINT NOT NULL,
    flagged BIGINT NOT NULL,
    client_errors BIGINT NOT NULL,
    server_errors BIGINT NOT NULL,
    inspection BYTEA NOT NULL,
    total BYTEA NOT NULL,
    PRIMARY KEY (step, time, app)
);
