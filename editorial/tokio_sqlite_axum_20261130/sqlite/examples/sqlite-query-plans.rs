// The `detail` column of EXPLAIN QUERY PLAN, captured from real SQLite.
fn reading(detail: &str) -> &'static str {
    if detail.starts_with("USE TEMP B-TREE") {
        "sorts the result after reading it"
    } else if detail.starts_with("SEARCH") && detail.contains("COVERING INDEX") {
        "jumps into an index and never touches the table"
    } else if detail.starts_with("SEARCH") {
        "jumps into an index, then reads matching table rows"
    } else if detail.starts_with("SCAN") && detail.contains("INDEX") {
        "walks a whole index in order"
    } else if detail.starts_with("SCAN") {
        "reads every row of the table"
    } else {
        "see the SQLite EXPLAIN QUERY PLAN documentation"
    }
}

fn main() {
    let plans = [
        "SCAN orders",
        "USE TEMP B-TREE FOR ORDER BY",
        "SEARCH orders USING INDEX orders_by_customer (customer_id=?)",
        "SEARCH orders USING COVERING INDEX orders_by_customer (customer_id=?)",
        "SCAN orders USING INDEX orders_by_created",
    ];
    for detail in plans {
        println!("{detail}\n  -> {}", reading(detail));
    }
}
