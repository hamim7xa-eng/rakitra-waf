-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 9: answers of the AI Advisor that are not about an event. SQLite cannot change a column,
-- so the table is made again. Also used for PostgreSQL.

CREATE TABLE advice_new (
    id TEXT PRIMARY KEY,
    -- NULL for "What should I do first?".
    event BIGINT REFERENCES events (id) ON DELETE CASCADE,
    time BIGINT NOT NULL,
    person TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    question TEXT NOT NULL,
    scopes TEXT NOT NULL,
    apps TEXT NOT NULL,
    content TEXT NOT NULL,
    helped BIGINT
);
INSERT INTO advice_new (id, event, time, person, provider, model, question, scopes, apps, content,
                        helped)
SELECT id, event, time, person, provider, model, question, scopes, apps, content, helped FROM advice;
DROP TABLE advice;
ALTER TABLE advice_new RENAME TO advice;
CREATE INDEX advice_event ON advice (event);
CREATE INDEX advice_time ON advice (time);
