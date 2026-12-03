// Measured 1 Dec 2026 on an Apple M4 Mac.
const EMPTY_BINARY_MIB: f64 = 0.41;
const RUSQLITE_BINARY_MIB: f64 = 2.19; // rusqlite 0.43, bundled SQLite 3.54.1, release build

fn main() {
    let added = RUSQLITE_BINARY_MIB - EMPTY_BINARY_MIB;
    println!("SQLite linked into the program adds {added:.2} MiB ({:.1} MB)", added * 1.048_576);

    // Peak memory of a whole run (open, CREATE TABLE, INSERT) next to an idle server.
    let memory = [
        ("empty Rust program, max RSS", 1.8),
        ("Rust + SQLite: open, create, insert, max RSS", 3.2),
        ("postgres:17-alpine, idle, 6 processes", 21.6),
    ];
    for (what, mib) in memory {
        println!("{what:<46} {mib:>5.1} MiB");
    }

    // 10,000 inserts into a file database, median of seven runs.
    let rows_per_second = [
        ("one transaction per row (autocommit)", 3_921.0),
        ("autocommit in WAL mode, synchronous=NORMAL", 145_905.0),
        ("all rows in one transaction", 4_729_530.0),
    ];
    for (how, rate) in rows_per_second {
        println!("{how:<46} {:>9.2} µs per row", 1e6 / rate);
    }
}
