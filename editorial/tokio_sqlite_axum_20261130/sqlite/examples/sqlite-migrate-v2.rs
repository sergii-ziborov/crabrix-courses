// tasks v1: (id, title, done)  ->  v2 adds priority 1..=3 with a CHECK.
// ADD COLUMN cannot attach that CHECK through the Crabrix host, so rebuild.
const TASKS_V2: &str = "\
BEGIN IMMEDIATE;
INSERT INTO schema_migrations (version, applied_at)
    VALUES (2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
CREATE TABLE tasks_new (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    done INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)),
    priority INTEGER NOT NULL DEFAULT 2 CHECK (priority BETWEEN 1 AND 3)
);
INSERT INTO tasks_new (id, title, done, priority)
    SELECT id, title, coalesce(done, 0), 2 FROM tasks;
DROP TABLE tasks;
ALTER TABLE tasks_new RENAME TO tasks;
COMMIT;";

fn migration_for(current_version: i64) -> Option<&'static str> {
    (current_version == 1).then_some(TASKS_V2)
}

fn main() {
    for version in [1, 2, 3] {
        match migration_for(version) {
            Some(sql) => println!("version {version}: run {} statements", sql.matches(';').count()),
            None => println!("version {version}: nothing to do"),
        }
    }
}
