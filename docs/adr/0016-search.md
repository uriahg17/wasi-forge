# ADR 0016: Full-Text Search

- **Status:** Accepted (Milestone D)

## Context
Users need fast mailbox-scoped full-text search over subject, sender, and body text on SQLite/D1 without running a separate search service.

## Decision
1. Use SQLite FTS5 (`messages_fts` virtual table) kept in sync with `messages` via `AFTER INSERT`, `AFTER DELETE`, and `AFTER UPDATE` triggers (migration `0004`).
2. Sanitize user queries into safe FTS5 prefix/phrase terms so malformed FTS5 syntax never causes 500 errors.
3. Always intersect `messages_fts` results with the caller's `MailboxScope` (`mailbox_id IN (...)`) so cross-mailbox IDOR is structurally impossible.
