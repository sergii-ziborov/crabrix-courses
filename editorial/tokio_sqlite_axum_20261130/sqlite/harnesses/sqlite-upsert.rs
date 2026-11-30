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

const ROWS: &str = "SELECT key, value, created_at, updated_at, revision FROM settings ORDER BY key";
const THEME_LIGHT: &str = "SELECT 'theme' AS key, 'light' AS value, '2026-03-01T10:00:00Z' AS created_at, '2026-03-01T11:00:00Z' AS updated_at, 2 AS revision";

fn save(key: &str, value: &str, at: &str) {
    let result = db(solution::save_setting_sql(), &[key, value, at], false);
    assert!(!failed(&result), "saving a setting failed: {result}");
}

fn main() {
    ok("CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1));");
    save("theme", "dark", "2026-03-01T10:00:00Z");
    same(ROWS, &[], "SELECT 'theme' AS key, 'dark' AS value, '2026-03-01T10:00:00Z' AS created_at, '2026-03-01T10:00:00Z' AS updated_at, 1 AS revision");

    save("theme", "light", "2026-03-01T11:00:00Z");
    same(ROWS, &[], THEME_LIGHT);
    // DO UPDATE changes the row in place; REPLACE would delete it and insert rowid 2.
    same("SELECT rowid AS r FROM settings WHERE key = 'theme'", &[], "SELECT 1 AS r");

    save("theme", "blue", "2026-03-01T09:30:00Z");
    same(ROWS, &[], THEME_LIGHT);
    save("theme", "sepia", "2026-03-01T11:00:00Z");
    same(ROWS, &[], THEME_LIGHT);

    save("font", "Ada's Mono 🦀", "2026-03-02T08:00:00Z");
    save("x'); DROP TABLE settings; --", "kept as data", "2026-03-02T09:00:00Z");
    same(ROWS, &[], "SELECT 'font' AS key, 'Ada''s Mono 🦀' AS value, '2026-03-02T08:00:00Z' AS created_at, '2026-03-02T08:00:00Z' AS updated_at, 1 AS revision UNION ALL SELECT 'theme', 'light', '2026-03-01T10:00:00Z', '2026-03-01T11:00:00Z', 2 UNION ALL SELECT 'x''); DROP TABLE settings; --', 'kept as data', '2026-03-02T09:00:00Z', '2026-03-02T09:00:00Z', 1");

    save("font", "Fira Code", "2026-03-03T08:00:00Z");
    save("font", "Iosevka", "2026-03-04T08:00:00Z");
    same("SELECT value, created_at, revision FROM settings WHERE key = 'font'", &[], "SELECT 'Iosevka' AS value, '2026-03-02T08:00:00Z' AS created_at, 3 AS revision");
    println!("PASS sqlite-upsert");
}
