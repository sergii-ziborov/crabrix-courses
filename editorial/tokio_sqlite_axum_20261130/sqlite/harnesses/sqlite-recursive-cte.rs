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

const EMPTY: &str = "SELECT 0 AS id, 0 AS depth, 'x' AS path WHERE 0";

fn main() {
    // Two trees, plus three categories whose parents form a loop (bad data a foreign key cannot stop).
    ok("CREATE TABLE categories(id INTEGER PRIMARY KEY, parent_id INTEGER REFERENCES categories(id), name TEXT NOT NULL); \
        INSERT INTO categories VALUES (1, NULL, 'Home'), (2, 1, 'Kitchen'), (3, 2, 'Knives'), (4, 2, 'Cookware'), (5, 1, 'Garden'), \
          (6, 5, 'Tools'), (7, 3, 'Chef knives'), (8, NULL, 'Books'), (12, 3, 'Knife blocks'), (13, 8, 'Crime'), \
          (9, NULL, 'Loop A'), (10, 9, 'Loop B'), (11, 10, 'Loop C'); \
        UPDATE categories SET parent_id = 11 WHERE id = 9;");
    let sql = solution::subtree_sql();

    same(
        sql,
        &[V::I(1)],
        "SELECT 1 AS id, 0 AS depth, 'Home' AS path \
         UNION ALL SELECT 5, 1, 'Home > Garden' UNION ALL SELECT 6, 2, 'Home > Garden > Tools' \
         UNION ALL SELECT 2, 1, 'Home > Kitchen' UNION ALL SELECT 4, 2, 'Home > Kitchen > Cookware' \
         UNION ALL SELECT 3, 2, 'Home > Kitchen > Knives' UNION ALL SELECT 7, 3, 'Home > Kitchen > Knives > Chef knives' \
         UNION ALL SELECT 12, 3, 'Home > Kitchen > Knives > Knife blocks'",
    );
    // A subtree starts at depth 0 with its own name, whatever its ancestors are.
    same(
        sql,
        &[V::I(3)],
        "SELECT 3 AS id, 0 AS depth, 'Knives' AS path UNION ALL SELECT 7, 1, 'Knives > Chef knives' \
         UNION ALL SELECT 12, 1, 'Knives > Knife blocks'",
    );
    same(sql, &[V::I(7)], "SELECT 7 AS id, 0 AS depth, 'Chef knives' AS path");
    same(sql, &[V::I(13)], "SELECT 13 AS id, 0 AS depth, 'Crime' AS path");
    same(sql, &[V::I(99)], EMPTY);

    // The loop must end: each category appears once, and the walk stops when it comes back.
    same(
        sql,
        &[V::I(10)],
        "SELECT 10 AS id, 0 AS depth, 'Loop B' AS path UNION ALL SELECT 11, 1, 'Loop B > Loop C' \
         UNION ALL SELECT 9, 2, 'Loop B > Loop C > Loop A'",
    );

    // Moving a branch changes every path below it.
    ok("UPDATE categories SET parent_id = 2 WHERE id = 5; INSERT INTO categories VALUES (14, 6, 'Shears');");
    same(
        sql,
        &[V::I(2)],
        "SELECT 2 AS id, 0 AS depth, 'Kitchen' AS path UNION ALL SELECT 4, 1, 'Kitchen > Cookware' \
         UNION ALL SELECT 5, 1, 'Kitchen > Garden' UNION ALL SELECT 6, 2, 'Kitchen > Garden > Tools' \
         UNION ALL SELECT 14, 3, 'Kitchen > Garden > Tools > Shears' UNION ALL SELECT 3, 1, 'Kitchen > Knives' \
         UNION ALL SELECT 7, 2, 'Kitchen > Knives > Chef knives' UNION ALL SELECT 12, 2, 'Kitchen > Knives > Knife blocks'",
    );
    println!("PASS sqlite-recursive-cte");
}
