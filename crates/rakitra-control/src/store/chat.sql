-- SPDX-License-Identifier: AGPL-3.0-only
-- Conversations with the AI chat (EZ-15). Each belongs to one person.

CREATE TABLE chats (
    id TEXT PRIMARY KEY,
    -- The account or the token.
    person TEXT NOT NULL,
    started BIGINT NOT NULL,
    last BIGINT NOT NULL,
    title TEXT NOT NULL,
    -- What someone must be allowed to see to read it. JSON lists; all applications when empty.
    scopes TEXT NOT NULL,
    apps TEXT NOT NULL,
    -- Who is who, as JSON. The texts only have the names that were sent, such as visitor 1.
    names TEXT NOT NULL
);
CREATE INDEX chats_person ON chats (person, last);
CREATE INDEX chats_last ON chats (last);

CREATE TABLE chat_messages (
    chat TEXT NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
    number BIGINT NOT NULL,
    time BIGINT NOT NULL,
    -- thinking, done, failed or stopped.
    state TEXT NOT NULL,
    -- The masked message, the facts, and the checked answer, as JSON.
    content TEXT NOT NULL,
    PRIMARY KEY (chat, number)
);

-- Messages of each day. The person is empty for everyone together.
CREATE TABLE chat_days (
    day BIGINT NOT NULL,
    person TEXT NOT NULL,
    sent BIGINT NOT NULL,
    PRIMARY KEY (day, person)
);
