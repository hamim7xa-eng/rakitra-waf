-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 1. Times are milliseconds since 1970, in UTC.

CREATE TABLE events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- The id visitors see. Short, so it may occur twice; the newest one counts.
    code TEXT NOT NULL,
    time INTEGER NOT NULL,
    app TEXT NOT NULL,
    blocked INTEGER NOT NULL,
    status INTEGER,
    client TEXT,
    country TEXT,
    asn INTEGER,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    -- The path without the parts that differ between similar requests.
    place TEXT NOT NULL,
    score INTEGER NOT NULL,
    threshold INTEGER NOT NULL,
    error TEXT
);
CREATE INDEX events_code ON events (code);
CREATE INDEX events_time ON events (time);

CREATE TABLE hits (
    event INTEGER NOT NULL REFERENCES events (id) ON DELETE CASCADE,
    rule TEXT NOT NULL,
    location TEXT NOT NULL
);
CREATE INDEX hits_event ON hits (event);

-- Recorded requests, without passwords, tokens and cookies.
CREATE TABLE requests (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    time INTEGER NOT NULL,
    event INTEGER REFERENCES events (id) ON DELETE SET NULL,
    app TEXT NOT NULL,
    client TEXT,
    country TEXT,
    asn INTEGER,
    method TEXT NOT NULL,
    target BLOB NOT NULL,
    headers BLOB NOT NULL,
    -- Absent when it was too long, a file, or could not be masked.
    body BLOB
);
CREATE INDEX requests_event ON requests (event);
CREATE INDEX requests_time ON requests (time);

CREATE TABLE traffic (
    app TEXT NOT NULL,
    day INTEGER NOT NULL,
    requests INTEGER NOT NULL,
    blocked INTEGER NOT NULL,
    flagged INTEGER NOT NULL,
    PRIMARY KEY (app, day)
) WITHOUT ROWID;

CREATE TABLE exceptions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    path TEXT NOT NULL,
    -- JSON lists.
    methods TEXT NOT NULL,
    rules TEXT NOT NULL,
    -- Absent when the rules are off for the whole request.
    location TEXT,
    owner TEXT NOT NULL,
    reason TEXT NOT NULL,
    event TEXT,
    created INTEGER NOT NULL,
    expires INTEGER NOT NULL,
    revoked INTEGER,
    used INTEGER NOT NULL DEFAULT 0,
    last_used INTEGER
);

-- What people decided about groups of similar events: `attack` or `mistake`.
CREATE TABLE judgements (
    app TEXT NOT NULL,
    method TEXT NOT NULL,
    place TEXT NOT NULL,
    rule TEXT NOT NULL,
    location TEXT NOT NULL,
    verdict TEXT NOT NULL,
    actor TEXT NOT NULL,
    time INTEGER NOT NULL,
    PRIMARY KEY (app, method, place, rule, location)
) WITHOUT ROWID;

CREATE TABLE versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    time INTEGER NOT NULL,
    actor TEXT NOT NULL,
    note TEXT NOT NULL,
    yaml TEXT NOT NULL,
    -- JSON list of the exceptions that were active, as [id, expires].
    exceptions TEXT NOT NULL
);
