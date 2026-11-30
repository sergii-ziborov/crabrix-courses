use std::collections::HashMap;

const COUNT_VIEW: &str = "\
INSERT INTO page_views (path, hits, last_seen) VALUES (?1, 1, ?2)
ON CONFLICT (path) DO UPDATE SET
    hits = hits + 1,
    last_seen = excluded.last_seen";

fn main() {
    println!("{COUNT_VIEW}");
    // The same rule in Rust: insert 1 for a new key, otherwise add 1 in place.
    let mut hits: HashMap<&str, (u32, &str)> = HashMap::new();
    for (path, at) in [("/", "10:00"), ("/about", "10:01"), ("/", "10:02")] {
        let entry = hits.entry(path).or_insert((0, at));
        entry.0 += 1;
        entry.1 = at;
    }
    let mut rows: Vec<_> = hits.into_iter().collect();
    rows.sort();
    println!("{rows:?}");
}
