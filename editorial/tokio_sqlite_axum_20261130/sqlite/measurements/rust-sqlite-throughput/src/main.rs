//! Insert throughput with and without an explicit transaction, and a point
//! query with and without an index, on rusqlite 0.43 (bundled SQLite).
//! Usage: rust-sqlite-throughput <directory for the database files>
use rusqlite::{Connection, params};
use std::time::Instant;

const ROWS: i64 = 10_000;
const LOOKUP_ROWS: i64 = 100_000;
const LOOKUPS: i64 = 1_000;

fn fresh(dir: &str, name: &str, wal: bool) -> Connection {
    let path = format!("{dir}/{name}.db");
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(format!("{path}{suffix}"));
    }
    let conn = Connection::open(&path).unwrap();
    if wal {
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        conn.pragma_update(None, "synchronous", "NORMAL").unwrap();
    }
    conn.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, email TEXT NOT NULL, n INTEGER NOT NULL)").unwrap();
    conn
}

fn inserts(conn: &mut Connection, one_transaction: bool) -> f64 {
    let start = Instant::now();
    if one_transaction {
        let tx = conn.transaction().unwrap();
        {
            let mut stmt = tx.prepare("INSERT INTO t (email, n) VALUES (?1, ?2)").unwrap();
            for i in 0..ROWS {
                stmt.execute(params![format!("user{i}@example.com"), i]).unwrap();
            }
        }
        tx.commit().unwrap();
    } else {
        let mut stmt = conn.prepare("INSERT INTO t (email, n) VALUES (?1, ?2)").unwrap();
        for i in 0..ROWS {
            stmt.execute(params![format!("user{i}@example.com"), i]).unwrap();
        }
    }
    let count: i64 = conn.query_row("SELECT count(*) FROM t", [], |r| r.get(0)).unwrap();
    assert_eq!(count, ROWS);
    ROWS as f64 / start.elapsed().as_secs_f64()
}

fn lookups(conn: &mut Connection) -> (f64, f64) {
    let tx = conn.transaction().unwrap();
    {
        let mut stmt = tx.prepare("INSERT INTO t (email, n) VALUES (?1, ?2)").unwrap();
        for i in 0..LOOKUP_ROWS {
            stmt.execute(params![format!("user{i}@example.com"), i]).unwrap();
        }
    }
    tx.commit().unwrap();
    let run = |conn: &Connection| {
        let mut stmt = conn.prepare("SELECT id FROM t WHERE email = ?1").unwrap();
        let start = Instant::now();
        for k in 0..LOOKUPS {
            let i = (k * 7919) % LOOKUP_ROWS;
            let id: i64 = stmt.query_row([format!("user{i}@example.com")], |r| r.get(0)).unwrap();
            assert_eq!(id, i + 1);
        }
        start.elapsed().as_secs_f64() * 1e6 / LOOKUPS as f64
    };
    let scan = run(conn);
    conn.execute_batch("CREATE INDEX t_email ON t (email)").unwrap();
    let plan: String = conn
        .query_row("EXPLAIN QUERY PLAN SELECT id FROM t WHERE email = 'x'", [], |r| r.get(3))
        .unwrap();
    assert!(plan.contains("USING INDEX t_email") || plan.contains("USING COVERING INDEX t_email"), "{plan}");
    let search = run(conn);
    (scan, search)
}

fn main() {
    let dir = std::env::args().nth(1).expect("directory");
    let version: String = Connection::open_in_memory().unwrap()
        .query_row("SELECT sqlite_version()", [], |r| r.get(0)).unwrap();
    let mut c = fresh(&dir, "autocommit", false);
    let autocommit = inserts(&mut c, false);
    let mut c = fresh(&dir, "transaction", false);
    let transaction = inserts(&mut c, true);
    let mut c = fresh(&dir, "wal-autocommit", true);
    let wal_autocommit = inserts(&mut c, false);
    let mut c = fresh(&dir, "lookup", false);
    let (scan_us, search_us) = lookups(&mut c);
    println!(
        "{{\"sqlite\":\"{version}\",\"insertsPerSecondAutocommit\":{autocommit:.0},\"insertsPerSecondOneTransaction\":{transaction:.0},\"insertsPerSecondWalNormalAutocommit\":{wal_autocommit:.0},\"lookupMicrosNoIndex\":{scan_us:.1},\"lookupMicrosIndex\":{search_us:.2}}}"
    );
}
