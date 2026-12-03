use std::collections::{BTreeMap, HashSet};

const DAILY: &str = "\
SELECT day, count(*) AS visits, count(DISTINCT visitor) AS visitors,
       sum(coalesce(seconds, 0)) AS seconds
FROM visits
WHERE bot = 0
GROUP BY day
HAVING count(DISTINCT visitor) >= ?1
ORDER BY day";

fn main() {
    println!("{DAILY}");
    // (day, visitor, seconds or NULL, bot)
    let visits = [
        ("03-01", "ann", Some(30), false),
        ("03-01", "ann", None, false),
        ("03-01", "ben", Some(5), false),
        ("03-02", "ann", Some(12), false),
        ("03-02", "crawler", Some(1), true),
    ];
    let mut groups: BTreeMap<&str, Vec<(&str, Option<i64>)>> = BTreeMap::new();
    for (day, visitor, seconds, bot) in visits {
        if !bot {
            groups.entry(day).or_default().push((visitor, seconds)); // WHERE runs before grouping
        }
    }
    for (day, rows) in &groups {
        let visitors: HashSet<&str> = rows.iter().map(|r| r.0).collect();
        // sum() skips NULLs; seconds - something with a NULL operand would be NULL instead.
        let seconds: i64 = rows.iter().map(|r| r.1.unwrap_or(0)).sum();
        let keep = visitors.len() >= 2; // HAVING runs on each finished group
        println!("{day}: visits={} visitors={} seconds={seconds} kept with ?1 = 2: {keep}", rows.len(), visitors.len());
    }
}
