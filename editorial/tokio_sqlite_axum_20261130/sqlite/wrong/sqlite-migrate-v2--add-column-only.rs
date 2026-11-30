const V2: &str = "\
BEGIN IMMEDIATE;
INSERT INTO schema_migrations (version, applied_at)
    VALUES (2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
ALTER TABLE notes ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
UPDATE notes SET body = coalesce(body, ''), title = coalesce(nullif(trim(title), ''), 'Untitled');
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
