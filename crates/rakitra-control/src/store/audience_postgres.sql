-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 6. Who visits and what they open, per hour. No addresses are stored here.

CREATE TABLE breakdowns (
    -- What `name` is: `country`, `status`, `browser`, `system`, `referrer` or `page`.
    kind TEXT NOT NULL,
    -- When the hour starts.
    time BIGINT NOT NULL,
    app TEXT NOT NULL,
    name TEXT NOT NULL,
    requests BIGINT NOT NULL,
    blocked BIGINT NOT NULL,
    PRIMARY KEY (kind, time, app, name)
);

-- Registers that estimate how many different addresses or visitors there were, see `Sketch`.
CREATE TABLE sketches (
    -- `addresses` or `visitors`.
    kind TEXT NOT NULL,
    time BIGINT NOT NULL,
    app TEXT NOT NULL,
    registers BYTEA NOT NULL,
    PRIMARY KEY (kind, time, app)
);
