// Add a BEFORE INSERT trigger on transfers that enforces a daily limit.
const SCHEMA: &str = "\
CREATE TABLE accounts (
    id INTEGER PRIMARY KEY,
    balance INTEGER NOT NULL CHECK (balance >= 0)
);
CREATE TABLE transfers (
    id INTEGER PRIMARY KEY,
    from_id INTEGER NOT NULL REFERENCES accounts (id),
    to_id INTEGER NOT NULL REFERENCES accounts (id),
    cents INTEGER NOT NULL CHECK (cents > 0),
    day TEXT NOT NULL DEFAULT (date('now'))
);";

fn main() {
    println!("{SCHEMA}");
}
