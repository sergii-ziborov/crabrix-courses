// Paste plan lines from the terminal and teach `reading` the ones
// it cannot explain yet.
fn reading(detail: &str) -> &'static str {
    if detail.starts_with("SCAN") {
        "reads every row"
    } else {
        "not classified yet"
    }
}

fn main() {
    for detail in [
        "SCAN orders",
        "SEARCH orders USING INTEGER PRIMARY KEY (rowid=?)",
        "USE TEMP B-TREE FOR DISTINCT",
    ] {
        println!("{detail} -> {}", reading(detail));
    }
}
