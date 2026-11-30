// Add migration 4: a `color` column for notes, defaulting to 'none'.
const MIGRATIONS: &[(i64, &str)] = &[
    (1, "CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT);"),
    (2, "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;"),
    (3, "CREATE INDEX notes_by_pinned ON notes (pinned, id);"),
];

fn main() {
    let latest = MIGRATIONS.last().map_or(0, |(version, _)| *version);
    println!("this build knows schema version {latest}");
    for (version, body) in MIGRATIONS {
        println!("{version:03}: {body}");
    }
}
