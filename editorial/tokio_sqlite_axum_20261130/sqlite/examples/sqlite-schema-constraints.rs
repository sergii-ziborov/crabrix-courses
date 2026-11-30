const SCHEMA: &str = "\
CREATE TABLE habits (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE CHECK (length(trim(name)) BETWEEN 1 AND 60),
    per_week INTEGER NOT NULL DEFAULT 7 CHECK (per_week BETWEEN 1 AND 7),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))
) STRICT;";

// A friendly message before the write; the CHECK above stays the last word.
fn name_problem(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        Some("Give the habit a name.")
    } else if trimmed.chars().count() > 60 {
        Some("Keep the name under 61 characters.")
    } else {
        None
    }
}

fn main() {
    println!("{SCHEMA}");
    for name in ["Read 🦀", "   ", "\t", &"x".repeat(61)] {
        println!("{:?} -> {:?}", name, name_problem(name));
    }
}
