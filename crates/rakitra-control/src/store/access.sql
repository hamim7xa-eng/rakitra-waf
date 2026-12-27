-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 4: addresses, countries and networks that people refused or allowed.

CREATE TABLE access_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- All applications when absent.
    app TEXT,
    -- `ip`, `country` or `asn`.
    kind TEXT NOT NULL,
    -- `deny`, `allow` or `only`.
    list TEXT NOT NULL,
    value TEXT NOT NULL,
    owner TEXT NOT NULL,
    reason TEXT NOT NULL,
    created INTEGER NOT NULL,
    -- Stays until someone removes it when absent.
    expires INTEGER,
    revoked INTEGER,
    used INTEGER NOT NULL DEFAULT 0,
    last_used INTEGER
);
