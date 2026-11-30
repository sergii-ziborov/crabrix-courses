// Write the schema of a small app of your own, then save it as
// migrations/001.sql and build app.db from it with `.read`.
const MIGRATION_001: &str = "\
CREATE TABLE lists (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);
-- add a second table, for example items that belong to a list";

fn main() {
    println!("{MIGRATION_001}");
    println!("sqlite3 app.db .read migrations/001.sql");
}
