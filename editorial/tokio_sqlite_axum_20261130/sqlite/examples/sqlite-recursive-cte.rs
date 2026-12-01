use std::collections::{HashMap, HashSet};

// Walk UP from one employee to the top of the org chart, stopping at a loop.
const CHAIN: &str = "\
WITH RECURSIVE chain(id, name, manager_id, steps, seen) AS (
    SELECT id, name, manager_id, 0, '/' || id || '/' FROM staff WHERE id = ?1
    UNION ALL
    SELECT s.id, s.name, s.manager_id, c.steps + 1, c.seen || s.id || '/'
    FROM staff AS s
    JOIN chain AS c ON s.id = c.manager_id
    WHERE instr(c.seen, '/' || s.id || '/') = 0
)
SELECT name, steps FROM chain ORDER BY steps";

fn main() {
    println!("{CHAIN}");
    // id -> (name, manager); 5 and 6 manage each other: bad data a foreign key allows.
    let staff: HashMap<u32, (&str, Option<u32>)> = HashMap::from([
        (1, ("Grace", None)),
        (2, ("Alan", Some(1))),
        (3, ("Ada", Some(2))),
        (5, ("Loop A", Some(6))),
        (6, ("Loop B", Some(5))),
    ]);
    for start in [3, 5] {
        let (mut chain, mut seen, mut next) = (Vec::new(), HashSet::new(), Some(start));
        // The anchor row is `start`; each recursive step adds one row; `seen` ends a loop.
        while let Some(id) = next {
            if !seen.insert(id) {
                break;
            }
            let (name, manager) = staff[&id];
            chain.push(name);
            next = manager;
        }
        println!("from {start}: {}", chain.join(" -> "));
    }
}
