// A rebuild migration for `tasks`, which the view `open_tasks` reads.
const STEPS: &[&str] = &[
    "BEGIN IMMEDIATE",
    "DROP VIEW open_tasks",
    "CREATE TABLE tasks_v2 (id INTEGER PRIMARY KEY, title TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)))",
    "INSERT INTO tasks_v2 (id, title, done) SELECT id, title, coalesce(done, 0) FROM tasks",
    "DROP TABLE tasks",
    "ALTER TABLE tasks_v2 RENAME TO tasks",
    "CREATE VIEW open_tasks (id, title) AS SELECT id, title FROM tasks WHERE done = 0",
    "COMMIT",
];

// The order SQLite's rebuild procedure needs: views that read the table go first and
// come back last, inside the same transaction.
fn check(steps: &[&str]) -> Result<(), String> {
    let at = |prefix: &str| steps.iter().position(|s| s.starts_with(prefix)).ok_or(format!("missing {prefix}"));
    let (drop_view, drop_table) = (at("DROP VIEW")?, at("DROP TABLE")?);
    let (rename, create_view, commit) = (at("ALTER TABLE")?, at("CREATE VIEW")?, at("COMMIT")?);
    if at("BEGIN")? != 0 || drop_view > drop_table || create_view < rename || commit != steps.len() - 1 {
        return Err("views must be dropped before the rebuild and recreated after it".into());
    }
    Ok(())
}

fn main() {
    for step in STEPS {
        println!("{step};");
    }
    println!("order: {:?}", check(STEPS));
    let late = [STEPS[0], STEPS[2], STEPS[3], STEPS[4], STEPS[5], STEPS[1], STEPS[6], STEPS[7]];
    println!("view dropped late: {:?}", check(&late));
}
