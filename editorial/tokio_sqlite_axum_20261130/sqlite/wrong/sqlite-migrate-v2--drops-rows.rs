const V2: &str = "\
BEGIN IMMEDIATE;
INSERT INTO schema_migrations (version, applied_at)
    VALUES (2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
CREATE TABLE notes_v2 (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    body TEXT NOT NULL DEFAULT '',
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))
);
INSERT INTO notes_v2 (id, title, body, archived)
    SELECT id, coalesce(nullif(trim(title), ''), 'Untitled'), coalesce(body, ''), 0
    FROM notes WHERE trim(title) <> '';
DROP TABLE notes;
ALTER TABLE notes_v2 RENAME TO notes;
COMMIT;
";

/// The SQL that upgrades a database at `current_version` to version 2, or `None`
/// when this step does not apply. See the lesson task for the v2 schema.
pub fn migration_for(current_version: i64) -> Option<&'static str> {
    match current_version {
        1 => Some(V2),
        _ => None,
    }
}
