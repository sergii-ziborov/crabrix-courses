mod solution;

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn db(sql: &str, params: &[&str], read_only: bool) -> String {
    let request = format!(
        "{{\"sql\":{},\"params\":[{}],\"readOnly\":{}}}",
        quote(sql),
        params.iter().map(|p| quote(p)).collect::<Vec<_>>().join(","),
        read_only
    );
    #[cfg(target_arch = "wasm32")]
    {
        #[link(wasm_import_module = "crabrix_sql")]
        unsafe extern "C" {
            #[link_name = "crabrix_sql_query"]
            fn crabrix_sql_query(p: *const u8, n: usize, out: *mut u8, cap: usize) -> i32;
        }
        let mut out = vec![0u8; 65536];
        let size = unsafe {
            crabrix_sql_query(request.as_ptr(), request.len(), out.as_mut_ptr(), out.len())
        };
        assert!(size >= 0 && (size as usize) <= out.len(), "bounded SQL bridge failed");
        out.truncate(size as usize);
        String::from_utf8(out).unwrap()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let runner = std::env::var("ROUTE_SQL_RUNNER").expect("desktop SQL runner");
        let output = std::process::Command::new("python3")
            .arg(runner)
            .arg(&request)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }
}

fn failed(result: &str) -> bool {
    result.starts_with("{\"error\":")
}

fn ok(sql: &str) {
    let result = db(sql, &[], false);
    assert!(!failed(&result), "SQL operation failed: {result}");
}

fn same(sql: &str, params: &[&str], oracle: &str) {
    assert_eq!(
        db(sql, params, true),
        db(oracle, &[], true),
        "query result differs from the independent oracle"
    );
}

fn rejects(sql: &str) {
    let result = db(sql, &[], false);
    assert!(failed(&result), "SQLite accepted a write that v2 must reject: {sql}");
}

const NOTES: &str = "SELECT id, title, body, archived FROM notes ORDER BY id";
const V1_NOTES: &str = "SELECT id, title, body FROM notes ORDER BY id";
const V1_ORACLE: &str = "SELECT 1 AS id, 'Groceries' AS title, 'milk, eggs' AS body UNION ALL SELECT 2, '  Trip plan  ', NULL UNION ALL SELECT 3, '   ', 'orphan body' UNION ALL SELECT 7, 'Ideas 🦀', 'it''s fine' UNION ALL SELECT 8, 'x', ''";
const V2_ORACLE: &str = "SELECT 1 AS id, 'Groceries' AS title, 'milk, eggs' AS body, 0 AS archived UNION ALL SELECT 2, 'Trip plan', '', 0 UNION ALL SELECT 3, 'Untitled', 'orphan body', 0 UNION ALL SELECT 7, 'Ideas 🦀', 'it''s fine', 0 UNION ALL SELECT 8, 'x', '', 0";
const USED_ORACLE: &str = "SELECT 1 AS id, 'Groceries' AS title, 'milk, eggs' AS body, 0 AS archived UNION ALL SELECT 2, 'Trip plan', '', 0 UNION ALL SELECT 3, 'Untitled', 'orphan body', 0 UNION ALL SELECT 7, 'Ideas 🦀', 'it''s fine', 1 UNION ALL SELECT 8, 'x', '', 0 UNION ALL SELECT 9, 'written by v2', '', 0";
const TABLES: &str = "SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name";
const TABLES_ORACLE: &str = "SELECT 'notes' AS name UNION ALL SELECT 'schema_migrations'";
const VERSIONS: &str = "SELECT version FROM schema_migrations ORDER BY version";
const V1_SQL: &str = "CREATE TABLE notes(id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT)";

fn main() {
    ok("CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL); INSERT INTO schema_migrations VALUES(1, '2026-01-05T09:00:00Z'); CREATE TABLE notes(id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT); INSERT INTO notes VALUES(1, 'Groceries', 'milk, eggs'), (2, '  Trip plan  ', NULL), (3, '   ', 'orphan body'), (7, 'Ideas 🦀', 'it''s fine'), (8, 'x', '');");
    assert!(solution::migration_for(2).is_none(), "a version 2 database needs no migration");
    assert!(solution::migration_for(3).is_none(), "a newer database is left alone");
    let script = solution::migration_for(1).expect("a version 1 database needs the v2 migration");

    // A failure while recording version 2 must leave every v1 row and the v1 table intact.
    ok("CREATE TRIGGER interrupt_v2 BEFORE INSERT ON schema_migrations WHEN NEW.version = 2 BEGIN SELECT RAISE(ABORT, 'interrupted migration'); END;");
    assert!(failed(&db(script, &[], false)), "the migration must record version 2 in schema_migrations");
    same(V1_NOTES, &[], V1_ORACLE);
    same("SELECT sql FROM sqlite_schema WHERE name = 'notes'", &[], &format!("SELECT '{V1_SQL}' AS sql"));
    same(VERSIONS, &[], "SELECT 1 AS version");
    ok("DROP TRIGGER interrupt_v2");
    same(TABLES, &[], TABLES_ORACLE);

    // The real upgrade keeps every row, cleans its values and records the version.
    ok(script);
    same(NOTES, &[], V2_ORACLE);
    same(VERSIONS, &[], "SELECT 1 AS version UNION ALL SELECT 2");
    same(TABLES, &[], TABLES_ORACLE);
    same("SELECT count(*) AS n FROM schema_migrations WHERE applied_at IS NULL OR applied_at = ''", &[], "SELECT 0 AS n");

    // Version 2 constraints protect every later write.
    for invalid in [
        "INSERT INTO notes(title) VALUES('')",
        "INSERT INTO notes(title) VALUES('   ')",
        "INSERT INTO notes(title) VALUES(NULL)",
        "INSERT INTO notes(title, body) VALUES('a', NULL)",
        "INSERT INTO notes(title, archived) VALUES('a', 2)",
        "INSERT INTO notes(title, archived) VALUES('a', NULL)",
        "INSERT INTO notes(id, title) VALUES(1, 'duplicate id')",
        "UPDATE notes SET title = ' ' WHERE id = 1",
    ] {
        rejects(invalid);
    }
    ok("INSERT INTO notes(title) VALUES('written by v2')");
    ok("UPDATE notes SET archived = 1 WHERE id = 7");
    same(NOTES, &[], USED_ORACLE);

    // Restart: the app reads version 2 and has nothing to run.
    same("SELECT max(version) AS v FROM schema_migrations", &[], "SELECT 2 AS v");
    assert!(solution::migration_for(2).is_none(), "the restart must not run the migration again");

    // A second app instance read version 1 before the first one finished: its late run changes nothing.
    let _ = db(script, &[], false);
    same(NOTES, &[], USED_ORACLE);
    same(VERSIONS, &[], "SELECT 1 AS version UNION ALL SELECT 2");
    same(TABLES, &[], TABLES_ORACLE);
    println!("PASS sqlite-migrate-v2");
}
