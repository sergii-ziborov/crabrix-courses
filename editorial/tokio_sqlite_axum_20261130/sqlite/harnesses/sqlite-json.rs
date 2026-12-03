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

const NO_IDS: &str = "SELECT 0 AS id WHERE 0";
const BY_EMAIL: &str = "SELECT id FROM orders WHERE doc ->> '$.customer.email' = ?1 ORDER BY id";

fn plan(sql: &str, params: &[V]) -> String {
    let result = db(&format!("EXPLAIN QUERY PLAN {sql}"), params, false);
    assert!(!failed(&result), "EXPLAIN QUERY PLAN failed: {result}");
    result
}

fn main() {
    ok(r#"CREATE TABLE orders(id INTEGER PRIMARY KEY, placed_at TEXT NOT NULL, doc TEXT NOT NULL CHECK (json_valid(doc)));
        INSERT INTO orders VALUES
          (1, '2026-03-01', '{"customer": {"email": "ada@example.com"}, "items": [{"sku": "A1", "qty": 2, "price_cents": 450}, {"sku": "B7", "qty": 1, "price_cents": 1200}]}'),
          (2, '2026-03-02', '{"customer": {"email": "bob@example.com"}, "items": [{"sku": "A10", "price_cents": 300}], "note": "like A1, but bigger"}'),
          (3, '2026-03-03', '{"customer": {"email": "ada@example.com"}, "items": []}'),
          (4, '2026-03-04', '{"customer": {"email": "cy@example.com"}, "items": [{"sku": "A1", "qty": 1, "price_cents": 450}, {"sku": "A1", "qty": 3, "price_cents": 400}]}'),
          (5, '2026-03-05', '{"customer": {"email": "dee@example.com"}}'),
          (6, '2026-03-06', '{"customer": {"email": "a1@example.com"}, "items": [{"sku": "C3", "qty": 5, "price_cents": 100}]}');"#);

    // One row per SKU across every order; an item without qty counts once.
    same(
        solution::sku_totals_sql(),
        &[],
        "SELECT 'A1' AS sku, 6 AS qty, 2550 AS revenue_cents UNION ALL SELECT 'A10', 1, 300 \
         UNION ALL SELECT 'B7', 1, 1200 UNION ALL SELECT 'C3', 5, 500",
    );
    // Exact SKU matches only: not A10, not the note that mentions A1, not the email a1@example.com.
    let with_sku = solution::orders_with_sku_sql();
    same(with_sku, &[V::T("A1")], "SELECT 1 AS id UNION ALL SELECT 4");
    same(with_sku, &[V::T("A10")], "SELECT 2 AS id");
    same(with_sku, &[V::T("a1")], NO_IDS);
    same(with_sku, &[V::T("%")], NO_IDS);
    same(with_sku, &[V::T("Z9' OR 1=1 --")], NO_IDS);

    // The email lookup must SEARCH an index on the same expression the query uses.
    ok(solution::email_index_sql());
    same(
        "SELECT count(*) AS n FROM sqlite_schema WHERE type = 'index' AND tbl_name = 'orders'",
        &[],
        "SELECT 1 AS n",
    );
    let lookup = plan(BY_EMAIL, &[V::T("ada@example.com")]);
    assert!(
        lookup.contains("SEARCH orders") && lookup.contains("<expr>=?") && !lookup.contains("SCAN"),
        "the email lookup must search an index on doc ->> '$.customer.email': {lookup}"
    );
    same(BY_EMAIL, &[V::T("ada@example.com")], "SELECT 1 AS id UNION ALL SELECT 3");
    same(BY_EMAIL, &[V::T("nobody@example.com")], NO_IDS);

    // New orders change every answer; the index keeps up.
    ok(r#"INSERT INTO orders VALUES
          (7, '2026-03-07', '{"customer": {"email": "ada@example.com"}, "items": [{"sku": "B7", "qty": 2, "price_cents": 1100}, {"sku": "O''Neil", "qty": 1, "price_cents": 999}]}'),
          (8, '2026-03-08', '{"customer": {"email": "eve@example.com"}, "items": [{"sku": "A1", "qty": null, "price_cents": 500}]}');"#);
    same(
        solution::sku_totals_sql(),
        &[],
        "SELECT 'A1' AS sku, 7 AS qty, 3050 AS revenue_cents UNION ALL SELECT 'A10', 1, 300 \
         UNION ALL SELECT 'B7', 3, 3400 UNION ALL SELECT 'C3', 5, 500 UNION ALL SELECT 'O''Neil', 1, 999",
    );
    same(with_sku, &[V::T("A1")], "SELECT 1 AS id UNION ALL SELECT 4 UNION ALL SELECT 8");
    same(with_sku, &[V::T("O'Neil")], "SELECT 7 AS id");
    same(BY_EMAIL, &[V::T("ada@example.com")], "SELECT 1 AS id UNION ALL SELECT 3 UNION ALL SELECT 7");
    same(
        "SELECT id FROM orders NOT INDEXED WHERE doc ->> '$.customer.email' = 'ada@example.com' ORDER BY id",
        &[],
        "SELECT 1 AS id UNION ALL SELECT 3 UNION ALL SELECT 7",
    );
    println!("PASS sqlite-json");
}
