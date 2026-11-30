// Comments belong to a task and go with it; add the reference,
// its ON DELETE action and the index the foreign key needs.
const COMMENTS: &str = "\
CREATE TABLE comments (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL,
    body TEXT NOT NULL
);";

fn main() {
    println!("{COMMENTS}");
}
