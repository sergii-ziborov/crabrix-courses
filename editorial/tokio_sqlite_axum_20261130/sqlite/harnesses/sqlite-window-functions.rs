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

/// Running balances written as correlated subqueries: everything up to this entry in (day, id) order.
const BALANCE_ORACLE: &str = "SELECT e.id AS id, e.account AS account, e.day AS day, e.cents AS cents, \
    (SELECT sum(p.cents) FROM entries p WHERE p.account = e.account AND (p.day < e.day OR (p.day = e.day AND p.id <= e.id))) AS balance \
    FROM entries e ORDER BY e.account, e.day, e.id";

/// rank(): one plus the number of strictly larger expenses in the same account.
const TOP_ORACLE: &str = "SELECT account, id, cents, position FROM (\
    SELECT e.account AS account, e.id AS id, e.cents AS cents, \
    1 + (SELECT count(*) FROM entries p WHERE p.account = e.account AND p.cents < 0 AND p.cents < e.cents) AS position \
    FROM entries e WHERE e.cents < 0) WHERE position <= 2 ORDER BY account, position, id";

fn main() {
    ok("CREATE TABLE entries(id INTEGER PRIMARY KEY, account TEXT NOT NULL, day TEXT NOT NULL, cents INTEGER NOT NULL); \
        INSERT INTO entries VALUES (1, 'cash', '2026-03-01', 10000), (2, 'cash', '2026-03-02', -2500), (3, 'card', '2026-03-01', -1200), \
          (4, 'cash', '2026-03-02', -800), (5, 'card', '2026-03-03', -1200), (6, 'cash', '2026-03-03', -2500), (7, 'card', '2026-03-03', -400), \
          (8, 'cash', '2026-03-01', -300), (9, 'savings', '2026-03-01', 50000), (10, 'savings', '2026-03-04', -3000), \
          (11, 'savings', '2026-03-05', -700), (12, 'savings', '2026-03-06', -700), (13, 'savings', '2026-03-07', -100), \
          (14, 'cash', '2026-02-28', 500);");
    let balance = solution::running_balance_sql();
    let top = solution::top_expenses_sql();

    // Entries on the same day get different balances: the id decides their order.
    same(
        balance,
        &[],
        "WITH v(id, account, day, cents, balance) AS (VALUES (3, 'card', '2026-03-01', -1200, -1200), (5, 'card', '2026-03-03', -1200, -2400), \
           (7, 'card', '2026-03-03', -400, -2800), (14, 'cash', '2026-02-28', 500, 500), (1, 'cash', '2026-03-01', 10000, 10500), \
           (8, 'cash', '2026-03-01', -300, 10200), (2, 'cash', '2026-03-02', -2500, 7700), (4, 'cash', '2026-03-02', -800, 6900), \
           (6, 'cash', '2026-03-03', -2500, 4400), (9, 'savings', '2026-03-01', 50000, 50000), (10, 'savings', '2026-03-04', -3000, 47000), \
           (11, 'savings', '2026-03-05', -700, 46300), (12, 'savings', '2026-03-06', -700, 45600), (13, 'savings', '2026-03-07', -100, 45500)) \
         SELECT * FROM v",
    );
    // Ties share a position and the next position is skipped, as rank() does.
    same(
        top,
        &[],
        "WITH v(account, id, cents, position) AS (VALUES ('card', 3, -1200, 1), ('card', 5, -1200, 1), ('cash', 2, -2500, 1), ('cash', 6, -2500, 1), \
           ('savings', 10, -3000, 1), ('savings', 11, -700, 2), ('savings', 12, -700, 2)) SELECT * FROM v",
    );
    same(balance, &[], BALANCE_ORACLE);
    same(top, &[], TOP_ORACLE);

    // A back-dated entry, a new account and more ties: compare with the subquery oracles again.
    ok("INSERT INTO entries VALUES (15, 'card', '2026-02-27', -5000), (16, 'travel', '2026-03-02', -90), (17, 'travel', '2026-03-02', -90), \
          (18, 'travel', '2026-03-02', -90), (19, 'travel', '2026-03-01', 1000), (20, 'cash', '2026-03-01', -2500);");
    same(balance, &[], BALANCE_ORACLE);
    same(top, &[], TOP_ORACLE);
    println!("PASS sqlite-window-functions");
}
