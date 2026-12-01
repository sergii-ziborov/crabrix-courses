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

type Row = Vec<Option<String>>;

/// Reads the "rows" array of a bridge answer: every cell is a JSON string or null.
fn rows(result: &str) -> Vec<Row> {
    assert!(!failed(result), "the query failed: {result}");
    let start = result.find("\"rows\":[").expect("rows in the answer") + "\"rows\":[".len();
    let bytes: Vec<char> = result[start..].chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    loop {
        match bytes[i] {
            ']' => return out,
            ',' => i += 1,
            '[' => {
                i += 1;
                let mut row = Vec::new();
                loop {
                    match bytes[i] {
                        ']' => {
                            i += 1;
                            break;
                        }
                        ',' => i += 1,
                        'n' => {
                            row.push(None);
                            i += 4;
                        }
                        '"' => {
                            i += 1;
                            let mut text = String::new();
                            while bytes[i] != '"' {
                                if bytes[i] == '\\' {
                                    i += 1;
                                    match bytes[i] {
                                        'n' => text.push('\n'),
                                        't' => text.push('\t'),
                                        'r' => text.push('\r'),
                                        'u' => {
                                            let hex: String = bytes[i + 1..i + 5].iter().collect();
                                            text.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
                                            i += 4;
                                        }
                                        other => text.push(other),
                                    }
                                } else {
                                    text.push(bytes[i]);
                                }
                                i += 1;
                            }
                            i += 1;
                            row.push(Some(text));
                        }
                        other => panic!("unexpected {other} in a row: {result}"),
                    }
                }
                out.push(row);
            }
            other => panic!("unexpected {other} in rows: {result}"),
        }
    }
}

fn plan(sql: &str, params: &[V]) -> String {
    let result = db(&format!("EXPLAIN QUERY PLAN {sql}"), params, false);
    assert!(!failed(&result), "EXPLAIN QUERY PLAN failed: {result}");
    result
}

const ALL: &str = "SELECT id, created_at, title FROM posts NOT INDEXED ORDER BY created_at DESC, id DESC";
const SIZE: i64 = 12;

/// Follows the cursor from the last row of each page until a short page.
fn read_pages(mut pages: Vec<Row>, mut last: Row) -> Vec<Row> {
    for _ in 0..40 {
        let created_at = last[1].clone().expect("created_at");
        let id: i64 = last[0].clone().expect("id").parse().expect("id is an integer");
        let page = rows(&db(solution::next_page_sql(), &[V::T(&created_at), V::I(id), V::I(SIZE)], true));
        assert!(page.len() as i64 <= SIZE, "a page holds at most ?3 rows");
        pages.extend(page.iter().cloned());
        if (page.len() as i64) < SIZE {
            return pages;
        }
        last = page.last().unwrap().clone();
    }
    panic!("paging did not end");
}

fn main() {
    // 250 posts, five per minute, read 12 at a time; ids are not in time order, so only (created_at, id) is a stable key.
    ok("CREATE TABLE posts(id INTEGER PRIMARY KEY, created_at TEXT NOT NULL, title TEXT NOT NULL); \
        CREATE INDEX posts_by_created ON posts(created_at); \
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 250) \
        INSERT INTO posts SELECT i, printf('2026-03-01T10:%02d:00Z', (i * 37) % 50), 'post ' || i FROM n;");

    let first_plan = plan(solution::first_page_sql(), &[V::I(SIZE)]);
    assert!(!first_plan.contains("TEMP B-TREE"), "the first page must come from the index order, not a sort: {first_plan}");
    let next_plan = plan(solution::next_page_sql(), &[V::T("2026-03-01T10:20:00Z"), V::I(102), V::I(SIZE)]);
    assert!(
        next_plan.contains("SEARCH posts") && !next_plan.contains("SCAN") && !next_plan.contains("TEMP B-TREE"),
        "a later page must SEARCH the index from the cursor, without a scan or a sort: {next_plan}"
    );

    // Paging through everything returns each post exactly once, in the screen's order.
    let all = rows(&db(ALL, &[], true));
    assert_eq!(all.len(), 250);
    let first = rows(&db(solution::first_page_sql(), &[V::I(SIZE)], true));
    assert_eq!(first, all[..12].to_vec(), "the first page is the 12 newest posts");
    let pages = read_pages(first.clone(), first.last().unwrap().clone());
    assert_eq!(pages, all, "the pages together must equal the full list, without gaps or repeats");

    // Between page 3 and page 4 three new posts arrive and one older post is deleted.
    let mut seen = rows(&db(solution::first_page_sql(), &[V::I(SIZE)], true));
    for _ in 0..2 {
        let last = seen.last().unwrap().clone();
        let id: i64 = last[0].clone().unwrap().parse().unwrap();
        seen.extend(rows(&db(
            solution::next_page_sql(),
            &[V::T(last[1].as_deref().unwrap()), V::I(id), V::I(SIZE)],
            true,
        )));
    }
    assert_eq!(seen, all[..36].to_vec());
    let deleted = all[100][0].clone().unwrap();
    ok(&format!(
        "INSERT INTO posts(created_at, title) VALUES ('2026-03-01T11:00:00Z', 'new 1'), ('2026-03-01T11:00:00Z', 'new 2'), ('2026-03-01T11:01:00Z', 'new 3'); \
         DELETE FROM posts WHERE id = {deleted};"
    ));
    let rest = read_pages(seen.clone(), seen.last().unwrap().clone());
    let expected: Vec<Row> = all.iter().filter(|row| row[0].as_deref() != Some(deleted.as_str())).cloned().collect();
    assert_eq!(rest, expected, "keyset pages neither repeat nor skip rows when posts are added or deleted");

    // An empty table and a cursor past the end give empty pages.
    assert!(rows(&db(solution::next_page_sql(), &[V::T("2000-01-01T00:00:00Z"), V::I(1), V::I(SIZE)], true)).is_empty());
    ok("DELETE FROM posts");
    same(solution::first_page_sql(), &[V::I(SIZE)], "SELECT 0 AS id, 'x' AS created_at, 'x' AS title WHERE 0");
    println!("PASS sqlite-keyset-pagination");
}
