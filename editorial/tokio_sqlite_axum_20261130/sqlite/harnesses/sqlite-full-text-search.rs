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

const NONE: &str = "SELECT 0 AS id, 'x' AS title WHERE 0";

/// Searches through the learner's MATCH expression and search query.
fn search(input: &str, oracle: &str) {
    let expression = solution::match_expression(input)
        .unwrap_or_else(|| panic!("{input:?} has words, so it needs a MATCH expression"));
    same(solution::search_sql(), &[V::T(&expression)], oracle);
}

/// Index entries without the join: stale words of edited or deleted notes show up here.
fn indexed(word: &str, oracle: &str) {
    same(
        &format!("SELECT docid AS id FROM notes_fts WHERE notes_fts MATCH '{word}' ORDER BY docid"),
        &[],
        oracle,
    );
}

fn main() {
    ok("CREATE TABLE notes(id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL DEFAULT ''); \
        INSERT INTO notes VALUES (1, 'SQLite database tips', 'Use an index for lookups'), \
          (2, 'Rust ownership', 'Borrowing rules and lifetimes'), (3, 'CAFÉ list', 'Best coffee in Lisbon'), \
          (4, 'Database backups', 'Copy the file while nothing writes');");
    ok(solution::search_setup_sql());

    // Text without a single word needs no search at all.
    for blank in ["", "   ", "\"--()*", "+ - !"] {
        assert!(solution::match_expression(blank).is_none(), "{blank:?} has no words");
    }

    // Notes that existed before the setup are found; words are prefixes, every word must match.
    search("data", "SELECT 1 AS id, 'SQLite database tips' AS title UNION ALL SELECT 4, 'Database backups'");
    search("database tips", "SELECT 1 AS id, 'SQLite database tips' AS title");
    search("lookup sqlite", "SELECT 1 AS id, 'SQLite database tips' AS title");
    search("cafe", "SELECT 3 AS id, 'CAFÉ list' AS title");
    search("Café LISBON", "SELECT 3 AS id, 'CAFÉ list' AS title");
    search("ownership python", NONE);

    // Quotes, operators and punctuation typed by a user are searched as words, never as syntax.
    search("\"rust", "SELECT 2 AS id, 'Rust ownership' AS title");
    search("rust OR", NONE);
    search("borrowing AND", "SELECT 2 AS id, 'Rust ownership' AS title");
    search("(own*) -lifetimes:", "SELECT 2 AS id, 'Rust ownership' AS title");
    search("NEAR", NONE);
    search("x'); DROP TABLE notes; --", NONE);

    // Inserts, edits and deletes reach the index through the triggers.
    ok("INSERT INTO notes VALUES (5, 'Tokio channels', 'Bounded queues apply backpressure')");
    search("backpressure", "SELECT 5 AS id, 'Tokio channels' AS title");
    ok("UPDATE notes SET title = 'Rust borrowing', body = 'References and slices' WHERE id = 2");
    search("ownership", NONE);
    indexed("ownership", "SELECT 0 AS id WHERE 0");
    search("slices", "SELECT 2 AS id, 'Rust borrowing' AS title");
    ok("DELETE FROM notes WHERE id = 4");
    search("backups", NONE);
    indexed("backups", "SELECT 0 AS id WHERE 0");
    search("data", "SELECT 1 AS id, 'SQLite database tips' AS title");
    ok("UPDATE notes SET body = 'Use an index for every lookup' WHERE id = 1");
    search("every lookup", "SELECT 1 AS id, 'SQLite database tips' AS title");
    search("lookups", NONE);
    println!("PASS sqlite-full-text-search");
}
