-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 8: answers of the AI Advisor. They go together with the event they are about. Also used
-- for PostgreSQL, where BIGINT is needed; for SQLite it is the same as INTEGER.

CREATE TABLE advice (
    id TEXT PRIMARY KEY,
    event BIGINT NOT NULL REFERENCES events (id) ON DELETE CASCADE,
    time BIGINT NOT NULL,
    person TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    -- Hash of the first facts and of who was asked, to find the same question.
    question TEXT NOT NULL,
    -- What someone must be allowed to see to read it. JSON lists; all applications when empty.
    scopes TEXT NOT NULL,
    apps TEXT NOT NULL,
    -- The masked text that was sent, who is who, and the checked answer, as JSON.
    content TEXT NOT NULL,
    helped BIGINT
);
CREATE INDEX advice_event ON advice (event);
CREATE INDEX advice_time ON advice (time);

-- Questions of each day, also those that failed, because they can cost money too.
CREATE TABLE advice_days (
    day BIGINT PRIMARY KEY,
    asked BIGINT NOT NULL
);
