-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 11: events of one visitor that belong together (EZ-14). Also used for PostgreSQL.

CREATE TABLE incidents (
    id TEXT PRIMARY KEY,
    -- An address, or the /64 network of an IPv6 address.
    client TEXT NOT NULL,
    country TEXT,
    asn BIGINT,
    first BIGINT NOT NULL,
    last BIGINT NOT NULL
);
CREATE INDEX incidents_client ON incidents (client, last);
CREATE INDEX incidents_last ON incidents (last);

-- Counted per application, so that people only get the numbers of those they may see.
CREATE TABLE incident_stages (
    incident TEXT NOT NULL REFERENCES incidents (id) ON DELETE CASCADE,
    app TEXT NOT NULL,
    -- 0 is other, 1 to 5 are the stages of an attack in their order.
    stage BIGINT NOT NULL,
    first BIGINT NOT NULL,
    last BIGINT NOT NULL,
    events BIGINT NOT NULL,
    -- Those that were not blocked.
    passed BIGINT NOT NULL,
    PRIMARY KEY (incident, app, stage)
);

-- NULL without an address.
ALTER TABLE events ADD COLUMN incident TEXT;
-- NULL until the event was looked at.
ALTER TABLE events ADD COLUMN stage BIGINT;
CREATE INDEX events_incident ON events (incident);
CREATE INDEX events_new ON events (id) WHERE stage IS NULL;
