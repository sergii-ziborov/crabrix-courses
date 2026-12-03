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

const COLUMNS: &str = "SELECT 'x' AS name, 0 AS open_tasks, 0 AS overdue, 0 AS unassigned WHERE 0";

/// The same report written with correlated subqueries instead of a join.
fn oracle(today: &str) -> String {
    format!(
        "SELECT p.name AS name, \
         (SELECT count(*) FROM tasks t WHERE t.project_id = p.id AND t.done = 0) AS open_tasks, \
         (SELECT count(*) FROM tasks t WHERE t.project_id = p.id AND t.done = 0 AND t.due < '{today}') AS overdue, \
         (SELECT count(*) FROM tasks t WHERE t.project_id = p.id AND t.done = 0 AND t.assignee_id IS NULL) AS unassigned \
         FROM projects p WHERE p.archived = 0 ORDER BY p.name"
    )
}

fn main() {
    ok("CREATE TABLE people(id INTEGER PRIMARY KEY, name TEXT NOT NULL); \
        CREATE TABLE projects(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))); \
        CREATE TABLE tasks(id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects(id), title TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)), due TEXT, assignee_id INTEGER REFERENCES people(id)); \
        INSERT INTO people VALUES (1, 'Ada'), (2, 'Linus'); \
        INSERT INTO projects VALUES (1, 'Garden', 0), (2, 'Move house', 0), (3, 'Novel', 0), (4, 'Old site', 1), (5, 'Taxes', 0); \
        INSERT INTO tasks VALUES (1, 1, 'Plant tomatoes', 0, '2026-03-01', 1), (2, 1, 'Buy soil', 1, '2026-02-01', 1), (3, 1, 'Fix fence', 0, NULL, NULL), \
          (4, 2, 'Book van', 1, '2026-02-20', 2), (5, 2, 'Pack books', 1, NULL, NULL), (6, 4, 'Renew domain', 0, '2026-01-01', NULL), \
          (7, 5, 'Collect receipts', 0, '2026-03-15', NULL), (8, 5, 'File return', 0, '2026-04-30', 2), (9, 5, 'Pay advance', 0, '2026-03-09', 1);");
    let sql = solution::project_overview_sql();

    // Every active project appears once, including one whose tasks are all done and one with no tasks.
    same(
        sql,
        &[V::T("2026-03-10")],
        "SELECT 'Garden' AS name, 2 AS open_tasks, 1 AS overdue, 1 AS unassigned \
         UNION ALL SELECT 'Move house', 0, 0, 0 UNION ALL SELECT 'Novel', 0, 0, 0 UNION ALL SELECT 'Taxes', 3, 1, 1",
    );
    // A different day changes only the overdue column; a NULL due date is never overdue.
    same(
        sql,
        &[V::T("2026-03-15")],
        "SELECT 'Garden' AS name, 2 AS open_tasks, 1 AS overdue, 1 AS unassigned \
         UNION ALL SELECT 'Move house', 0, 0, 0 UNION ALL SELECT 'Novel', 0, 0, 0 UNION ALL SELECT 'Taxes', 3, 1, 1",
    );
    same(sql, &[V::T("2026-03-16")], &oracle("2026-03-16"));
    same(sql, &[V::T("2026-01-01")], &oracle("2026-01-01"));

    // New data: an empty project, a done task for Novel, an assignment and a task due today.
    ok("INSERT INTO projects VALUES (6, 'Attic', 0); \
        INSERT INTO tasks VALUES (10, 3, 'Outline', 1, '2026-01-10', NULL), (11, 2, 'Return keys', 0, '2026-03-10', NULL); \
        UPDATE tasks SET assignee_id = 1 WHERE id = 3; UPDATE projects SET archived = 1 WHERE id = 5;");
    for today in ["2026-03-10", "2026-03-11", "2027-01-01"] {
        same(sql, &[V::T(today)], &oracle(today));
    }
    // With every project archived, the report is empty but keeps its columns.
    ok("UPDATE projects SET archived = 1");
    same(sql, &[V::T("2026-03-10")], COLUMNS);
    println!("PASS sqlite-left-join");
}
