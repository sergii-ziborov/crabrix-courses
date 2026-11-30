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

fn plan(sql: &str, params: &[&str]) -> String {
    let result = db(&format!("EXPLAIN QUERY PLAN {sql}"), params, false);
    assert!(!failed(&result), "EXPLAIN QUERY PLAN failed: {result}");
    result
}

const QUERY: &str = "SELECT id, created_at, total FROM orders WHERE customer_id = ?1 AND status = ?2 ORDER BY created_at DESC LIMIT 20";
const HISTORY: &str = "SELECT count(*) AS n FROM orders WHERE customer_id = ?1";

fn unindexed(customer: &str, status: &str) -> String {
    format!(
        "SELECT id, created_at, total FROM orders NOT INDEXED WHERE customer_id = {customer} AND status = '{status}' ORDER BY created_at DESC LIMIT 20"
    )
}

fn main() {
    ok("CREATE TABLE orders(id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL, status TEXT NOT NULL, created_at TEXT NOT NULL, total INTEGER NOT NULL); WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300) INSERT INTO orders SELECT i, i % 7, CASE i % 3 WHEN 0 THEN 'new' WHEN 1 THEN 'paid' ELSE 'shipped' END, printf('2026-01-01T%02d:%02d:00Z', i / 60, i % 60), i * 10 FROM n;");
    let before = plan(QUERY, &["3", "paid"]);
    assert!(
        before.contains("SCAN") && before.contains("USE TEMP B-TREE FOR ORDER BY"),
        "the fixture must start without a useful index: {before}"
    );

    ok(solution::index_sql());
    same(
        "SELECT count(*) AS n FROM sqlite_schema WHERE type = 'index' AND tbl_name = 'orders'",
        &[],
        "SELECT 1 AS n",
    );

    let after = plan(QUERY, &["3", "paid"]);
    assert!(
        after.contains("SEARCH") && after.contains("(customer_id=? AND status=?)"),
        "the screen query must SEARCH the index on customer_id and status: {after}"
    );
    assert!(
        !after.contains("SCAN") && !after.contains("TEMP B-TREE"),
        "the screen query still scans or sorts: {after}"
    );
    let history = plan(HISTORY, &["3"]);
    assert!(
        history.contains("SEARCH") && history.contains("(customer_id=?)") && !history.contains("SCAN"),
        "the leftmost column must also serve the per-customer count: {history}"
    );

    for (customer, status) in [("3", "paid"), ("0", "new"), ("6", "shipped"), ("42", "paid")] {
        same(QUERY, &[customer, status], &unindexed(customer, status));
    }
    ok("INSERT INTO orders(customer_id, status, created_at, total) VALUES (3, 'paid', '2026-02-01T00:00:00Z', 990)");
    same(QUERY, &["3", "paid"], &unindexed("3", "paid"));
    println!("PASS sqlite-composite-index");
}
