// The terminal and `cargo run --database` accept a bare file name only:
// letters, digits, `_` and `-`, optionally ending in .db or .sqlite.
fn valid_database_name(name: &str) -> bool {
    let (stem, extension) = match name.split_once('.') {
        Some((stem, extension)) => (stem, Some(extension)),
        None => (name, None),
    };
    name.len() <= 80
        && !stem.is_empty()
        && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        && matches!(extension, None | Some("db") | Some("sqlite"))
}

fn main() {
    for name in ["app.db", "notes.sqlite", "cache", "data/app.db", "app.db.bak", ".db"] {
        let verdict = if valid_database_name(name) { "ok" } else { "rejected" };
        println!("{name:<12} {verdict}");
    }
    // Three ways into the same app.db file:
    println!("sqlite3 app.db .read migrations/001.sql");
    println!("sqlite3 app.db \"SELECT name FROM sqlite_schema WHERE type = 'table'\"");
    println!("cargo run --database app.db -- list");
}
