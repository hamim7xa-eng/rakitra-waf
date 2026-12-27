-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 5. Every request is counted twice: per minute for a few days, and per hour for months.

CREATE TABLE statistics (
    -- Length of the period in milliseconds.
    step INTEGER NOT NULL,
    -- When the period starts.
    time INTEGER NOT NULL,
    app TEXT NOT NULL,
    requests INTEGER NOT NULL,
    blocked INTEGER NOT NULL,
    flagged INTEGER NOT NULL,
    -- Answers with 4xx and 5xx, without requests that were blocked.
    client_errors INTEGER NOT NULL,
    server_errors INTEGER NOT NULL,
    -- How many requests took how long, see `Histogram`.
    inspection BLOB NOT NULL,
    total BLOB NOT NULL,
    PRIMARY KEY (step, time, app)
) WITHOUT ROWID;
