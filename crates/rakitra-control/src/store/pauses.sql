-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 3: applications whose protection is off for a while.

CREATE TABLE pauses (
    app TEXT PRIMARY KEY,
    -- The mode it gets back.
    mode TEXT NOT NULL,
    until INTEGER NOT NULL
) STRICT;
