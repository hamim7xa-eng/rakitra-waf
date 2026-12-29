-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 6. Who visits and what they open, per hour. No addresses are stored here.

CREATE TABLE breakdowns (
    -- What `name` is: `country`, `status`, `browser`, `system`, `referrer` or `page`.
    kind TEXT NOT NULL,
    -- When the hour starts.
    time INTEGER NOT NULL,
    app TEXT NOT NULL,
    name TEXT NOT NULL,
    requests INTEGER NOT NULL,
    blocked INTEGER NOT NULL,
    PRIMARY KEY (kind, time, app, name)
) WITHOUT ROWID;

-- Registers that estimate how many different addresses or visitors there were, see `Sketch`.
CREATE TABLE sketches (
    -- `addresses` or `visitors`.
    kind TEXT NOT NULL,
    time INTEGER NOT NULL,
    app TEXT NOT NULL,
    registers BLOB NOT NULL,
    PRIMARY KEY (kind, time, app)
) WITHOUT ROWID;
