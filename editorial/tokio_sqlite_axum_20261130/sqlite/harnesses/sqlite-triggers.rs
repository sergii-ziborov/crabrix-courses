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

/// A bound parameter: JSON text (bound as TEXT) or a JSON integer (bound as INTEGER).
#[allow(dead_code)]
#[derive(Clone, Copy)]
enum V<'a> {
    T(&'a str),
    I(i64),
}

fn db(sql: &str, params: &[V], read_only: bool) -> String {
    let values: Vec<String> = params
        .iter()
        .map(|value| match value {
            V::T(text) => quote(text),
            V::I(number) => number.to_string(),
        })
        .collect();
    let request = format!(
        "{{\"sql\":{},\"params\":[{}],\"readOnly\":{}}}",
        quote(sql),
        values.join(","),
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

fn same(sql: &str, params: &[V], oracle: &str) {
    let actual = db(sql, params, true);
    assert!(!failed(&actual), "the query failed: {actual}");
    let expected = db(oracle, &[], true);
    assert!(!failed(&expected), "the oracle failed: {expected}");
    assert_eq!(actual, expected, "query result differs from the independent oracle");
}

const STAMP: &str = "'[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'";
const NOTES: &str = "SELECT id, title, body, pinned, version FROM notes ORDER BY id";
const HISTORY: &str = "SELECT note_id, action, old_title, old_body, version FROM note_history ORDER BY id";

/// Classifies updated_at: 'old' is the fixture value, 'new' a timestamp in the contract's
/// format written at or after the latest mark, 'earlier' a valid one written before it.
fn stamps(oracle: &str) {
    same(
        &format!(
            "SELECT id, CASE WHEN updated_at = '2026-01-01T00:00:00.000Z' THEN 'old' \
             WHEN updated_at NOT GLOB {STAMP} THEN 'bad: ' || updated_at \
             WHEN updated_at >= (SELECT at FROM marks WHERE name = 'before') THEN 'new' ELSE 'earlier' END AS stamp \
             FROM notes ORDER BY id"
        ),
        &[],
        oracle,
    );
}

/// Waits until SQLite's clock is past every stored updated_at, then records the time, so a
/// row stamped by the next statement is 'new' and every other stamped row is 'earlier'.
fn mark() {
    let later = format!(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now') > (SELECT max(updated_at) FROM notes WHERE updated_at GLOB {STAMP}) AS later"
    );
    let mut waited = 0;
    while !db(&later, &[], true).contains("[[\"1\"]]") {
        waited += 1;
        assert!(waited < 10_000, "the clock did not advance");
    }
    ok("INSERT OR REPLACE INTO marks VALUES ('before', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))");
}

fn main() {
    ok("CREATE TABLE notes(id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '', \
          pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)), version INTEGER NOT NULL DEFAULT 1, \
          updated_at TEXT NOT NULL DEFAULT '2026-01-01T00:00:00.000Z'); \
        CREATE TABLE note_history(id INTEGER PRIMARY KEY, note_id INTEGER NOT NULL, \
          action TEXT NOT NULL CHECK (action IN ('update', 'delete')), old_title TEXT NOT NULL, old_body TEXT NOT NULL, \
          version INTEGER NOT NULL); \
        CREATE TABLE marks(name TEXT PRIMARY KEY, at TEXT NOT NULL); \
        INSERT INTO notes(id, title, body) VALUES (1, 'Groceries', 'milk, eggs'), (2, 'Trip plan', ''), (3, 'Ideas 🦀', 'it''s fine');");
    ok(solution::triggers_sql());

    // An insert is not a change: no history row, version 1.
    ok("INSERT INTO notes(id, title) VALUES (4, 'Draft')");
    same(HISTORY, &[], "SELECT 0 AS note_id, 'x' AS action, 'x' AS old_title, 'x' AS old_body, 0 AS version WHERE 0");

    // A real edit bumps version and updated_at and keeps the old text.
    mark();
    ok("UPDATE notes SET title = 'Groceries for Sunday' WHERE id = 1");
    same(
        NOTES,
        &[],
        "SELECT 1 AS id, 'Groceries for Sunday' AS title, 'milk, eggs' AS body, 0 AS pinned, 2 AS version \
         UNION ALL SELECT 2, 'Trip plan', '', 0, 1 UNION ALL SELECT 3, 'Ideas 🦀', 'it''s fine', 0, 1 UNION ALL SELECT 4, 'Draft', '', 0, 1",
    );
    same(HISTORY, &[], "SELECT 1 AS note_id, 'update' AS action, 'Groceries' AS old_title, 'milk, eggs' AS old_body, 1 AS version");
    stamps("SELECT 1 AS id, 'new' AS stamp UNION ALL SELECT 2, 'old' UNION ALL SELECT 3, 'old' UNION ALL SELECT 4, 'old'");

    // Pinning is not an edit, and writing the same text again changes nothing.
    mark();
    ok("UPDATE notes SET pinned = 1 WHERE id = 2");
    ok("UPDATE notes SET title = title, body = body");
    same(
        "SELECT id, pinned, version FROM notes ORDER BY id",
        &[],
        "SELECT 1 AS id, 0 AS pinned, 2 AS version UNION ALL SELECT 2, 1, 1 UNION ALL SELECT 3, 0, 1 UNION ALL SELECT 4, 0, 1",
    );
    same("SELECT count(*) AS n FROM note_history", &[], "SELECT 1 AS n");
    stamps("SELECT 1 AS id, 'earlier' AS stamp UNION ALL SELECT 2, 'old' UNION ALL SELECT 3, 'old' UNION ALL SELECT 4, 'old'");

    // One statement that edits two bodies writes two history rows.
    mark();
    ok("UPDATE notes SET body = 'eggs' WHERE id IN (1, 3)");
    stamps("SELECT 1 AS id, 'new' AS stamp UNION ALL SELECT 2, 'old' UNION ALL SELECT 3, 'new' UNION ALL SELECT 4, 'old'");
    // A change of case is a change; a delete keeps the last text; pinning and a title edit together count once.
    mark();
    ok("UPDATE notes SET title = 'draft' WHERE id = 4");
    ok("DELETE FROM notes WHERE id = 2");
    ok("UPDATE notes SET pinned = 1, title = 'Groceries' WHERE id = 1");
    same(
        NOTES,
        &[],
        "SELECT 1 AS id, 'Groceries' AS title, 'eggs' AS body, 1 AS pinned, 4 AS version \
         UNION ALL SELECT 3, 'Ideas 🦀', 'eggs', 0, 2 UNION ALL SELECT 4, 'draft', '', 0, 2",
    );
    same(
        HISTORY,
        &[],
        "SELECT 1 AS note_id, 'update' AS action, 'Groceries' AS old_title, 'milk, eggs' AS old_body, 1 AS version \
         UNION ALL SELECT 1, 'update', 'Groceries for Sunday', 'milk, eggs', 2 \
         UNION ALL SELECT 3, 'update', 'Ideas 🦀', 'it''s fine', 1 \
         UNION ALL SELECT 4, 'update', 'Draft', '', 1 \
         UNION ALL SELECT 2, 'delete', 'Trip plan', '', 1 \
         UNION ALL SELECT 1, 'update', 'Groceries for Sunday', 'eggs', 3",
    );
    stamps("SELECT 1 AS id, 'new' AS stamp UNION ALL SELECT 3, 'earlier' UNION ALL SELECT 4, 'new'");
    println!("PASS sqlite-triggers");
}
