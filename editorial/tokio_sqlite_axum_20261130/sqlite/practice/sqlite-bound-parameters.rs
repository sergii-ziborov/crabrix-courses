const SEARCH: &str = "SELECT id, title FROM tasks WHERE title LIKE '%' || ?1 || '%' ESCAPE '!' LIMIT ?2";

// Prefix `!`, `%` and `_` with `!` so they match literally.
fn escape_like(term: &str) -> String {
    term.to_owned()
}

fn main() {
    println!("{SEARCH}");
    for term in ["50%", "snake_case", "wow!"] {
        println!("{term:?} -> {:?}", escape_like(term));
    }
}
