-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 7: people who may only use some applications. JSON lists, all applications when empty.
-- Also used for PostgreSQL.

ALTER TABLE users ADD COLUMN apps TEXT NOT NULL DEFAULT '[]';
ALTER TABLE invitations ADD COLUMN apps TEXT NOT NULL DEFAULT '[]';
