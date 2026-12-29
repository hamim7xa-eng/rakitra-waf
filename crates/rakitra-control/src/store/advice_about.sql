-- SPDX-License-Identifier: AGPL-3.0-only
-- Version 10: answers of the AI Advisor about a rule or an application that only records. Also used
-- for PostgreSQL.

-- Such as `ready rule sqli-001`. NULL for an event and for "What should I do first?".
ALTER TABLE advice ADD COLUMN about TEXT;
