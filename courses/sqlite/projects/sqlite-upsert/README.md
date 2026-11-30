# Insert or Update with ON CONFLICT

In `solution.rs`, return one SQL statement for `settings (key TEXT PRIMARY KEY, value TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, revision INTEGER NOT NULL DEFAULT 1)`. Parameters: `?1` key, `?2` value, `?3` an ISO-8601 UTC timestamp. A new key is inserted with `created_at` and `updated_at` both `?3` and revision 1. An existing key is updated in place, keeping its rowid and `created_at`: new value, `updated_at = ?3` and revision + 1, but only when `?3` is strictly newer than the stored `updated_at`; otherwise nothing changes and the statement still succeeds. Use the numbered parameters; the host binds them for a single statement only.

Success: The private caller saves `theme` with newer, older and equal timestamps, a value with an apostrophe and emoji and an injection-shaped key, and compares every column with an independent oracle, including the rowid of the updated row.

The private caller runs against a fresh SQLite database created for each graded run (execution profile sqlite-v1); it is never your project's database. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
