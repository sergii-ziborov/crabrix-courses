// Predict what SQLite can do with one index for:
//   WHERE <equality columns> ORDER BY <sort column>
fn predict(index: &[&str], equal: &[&str], sort: &str) -> String {
    let used = index.iter().take_while(|column| equal.contains(column)).count();
    if used == 0 {
        return "SCAN: the leftmost column is not constrained".into();
    }
    let all_equal = used == equal.len();
    let sorted = index.get(used) == Some(&sort);
    let searched = index[..used].join("=? AND ");
    match (all_equal, sorted) {
        (true, true) => format!("SEARCH ({searched}=?), rows already in {sort} order"),
        (true, false) => format!("SEARCH ({searched}=?) + TEMP B-TREE sort"),
        (false, _) => format!("SEARCH ({searched}=?), other filters checked row by row"),
    }
}

fn main() {
    let equal = ["conversation_id", "deleted"];
    for index in [
        &["conversation_id", "deleted", "sent_at"][..],
        &["conversation_id", "deleted"][..],
        &["conversation_id", "sent_at", "deleted"][..],
        &["sent_at", "conversation_id"][..],
    ] {
        println!("{index:?}\n  -> {}", predict(index, &equal, "sent_at"));
    }
}
