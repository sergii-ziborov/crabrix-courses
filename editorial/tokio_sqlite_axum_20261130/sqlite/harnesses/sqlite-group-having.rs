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

const EMPTY: &str = "SELECT 'x' AS month, 0 AS orders, 0 AS customers, 0 AS net_cents WHERE 0";

/// The same report built from a list of months and one subquery per column.
fn oracle(minimum: i64) -> String {
    format!(
        "SELECT month, orders, customers, net_cents FROM (\
           SELECT m.month AS month, \
           (SELECT count(*) FROM orders o WHERE substr(o.placed_at, 1, 7) = m.month AND o.status = 'paid') AS orders, \
           (SELECT count(*) FROM (SELECT DISTINCT o.customer_id FROM orders o WHERE substr(o.placed_at, 1, 7) = m.month AND o.status = 'paid')) AS customers, \
           (SELECT sum(o.total_cents) - coalesce(sum(o.refunded_cents), 0) FROM orders o WHERE substr(o.placed_at, 1, 7) = m.month AND o.status = 'paid') AS net_cents \
           FROM (SELECT DISTINCT substr(placed_at, 1, 7) AS month FROM orders WHERE status = 'paid') AS m) \
         WHERE customers >= {minimum} ORDER BY month"
    )
}

fn main() {
    ok("CREATE TABLE orders(id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL, placed_at TEXT NOT NULL, \
          status TEXT NOT NULL CHECK (status IN ('paid', 'cancelled')), total_cents INTEGER NOT NULL CHECK (total_cents >= 0), \
          refunded_cents INTEGER CHECK (refunded_cents BETWEEN 0 AND total_cents)); \
        INSERT INTO orders VALUES (1, 1, '2026-01-05T10:00:00Z', 'paid', 1000, NULL), (2, 2, '2026-01-20T10:00:00Z', 'paid', 2000, 500), \
          (3, 1, '2026-01-28T10:00:00Z', 'paid', 500, NULL), (4, 3, '2026-02-02T10:00:00Z', 'cancelled', 9000, NULL), \
          (5, 3, '2026-02-10T10:00:00Z', 'paid', 700, NULL), (6, 1, '2026-03-01T10:00:00Z', 'cancelled', 100, NULL), \
          (7, 2, '2026-03-03T10:00:00Z', 'paid', 300, 300), (8, 2, '2026-03-20T09:00:00Z', 'paid', 900, NULL);");
    let sql = solution::monthly_sales_sql();

    // Cancelled orders never count; a NULL refund means nothing was refunded.
    same(
        sql,
        &[V::I(1)],
        "SELECT '2026-01' AS month, 3 AS orders, 2 AS customers, 3000 AS net_cents \
         UNION ALL SELECT '2026-02', 1, 1, 700 UNION ALL SELECT '2026-03', 2, 1, 900",
    );
    // The threshold filters groups by distinct customers, not by orders.
    same(sql, &[V::I(2)], "SELECT '2026-01' AS month, 3 AS orders, 2 AS customers, 3000 AS net_cents");
    same(sql, &[V::I(3)], EMPTY);
    same(sql, &[V::I(0)], &oracle(0));

    // More data: a fully refunded month, a cancelled-only month and a busy April.
    ok("INSERT INTO orders VALUES (9, 4, '2026-04-01T08:00:00Z', 'paid', 1200, 200), (10, 5, '2026-04-02T08:00:00Z', 'paid', 800, NULL), \
          (11, 4, '2026-04-30T23:59:59Z', 'paid', 50, 50), (12, 6, '2026-04-15T12:00:00Z', 'cancelled', 4000, NULL), \
          (13, 7, '2026-05-01T00:00:00Z', 'cancelled', 10, NULL), (14, 6, '2026-02-11T10:00:00Z', 'paid', 0, 0);");
    for minimum in [1, 2, 3] {
        same(sql, &[V::I(minimum)], &oracle(minimum));
    }
    println!("PASS sqlite-group-having");
}
