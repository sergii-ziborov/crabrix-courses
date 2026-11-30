// Each migration is (version, SQL body). The list only ever grows at the end.
const MIGRATIONS: &[(i64, &str)] = &[
    (1, "CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT);"),
    (2, "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;"),
    (3, "CREATE INDEX notes_by_pinned ON notes (pinned, id);"),
];

// `applied` comes from: SELECT version FROM schema_migrations ORDER BY version
fn pending(applied: &[i64]) -> Result<Vec<(i64, &'static str)>, String> {
    for (position, version) in applied.iter().enumerate() {
        match MIGRATIONS.get(position) {
            Some((known, _)) if known == version => {}
            Some(_) => return Err(format!("unexpected version {version}")),
            None => return Err(format!("database version {version} is newer than this app")),
        }
    }
    Ok(MIGRATIONS[applied.len()..].to_vec())
}

fn script(version: i64, body: &str) -> String {
    format!(
        "BEGIN IMMEDIATE;\nINSERT INTO schema_migrations (version, applied_at) \
         VALUES ({version}, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));\n{body}\nCOMMIT;"
    )
}

fn main() {
    for applied in [&[][..], &[1, 2][..], &[1, 2, 3][..], &[1, 2, 3, 4][..]] {
        match pending(applied) {
            Ok(list) => {
                let versions: Vec<i64> = list.iter().map(|(v, _)| *v).collect();
                println!("applied {applied:?} -> run {versions:?}");
            }
            Err(error) => println!("applied {applied:?} -> refuse: {error}"),
        }
    }
    println!("{}", script(3, MIGRATIONS[2].1));
}
