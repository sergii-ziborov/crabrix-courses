// A view for the "this week" screen. Complete it so the screen can read
// `id, title, due` of open tasks due in the next seven days, then save it
// as migrations/003.sql and apply it with `sqlite3 app.db .read`.
const VIEW: &str = "\
CREATE VIEW due_this_week (id, title, due) AS
SELECT id, title, due
FROM tasks
WHERE done = 0;
-- add the date condition with date('now') and date('now', '+7 days')";

fn main() {
    println!("{VIEW}");
    println!("sqlite3 app.db \"SELECT * FROM due_this_week ORDER BY due\"");
    println!("sqlite3 app.db \"EXPLAIN QUERY PLAN SELECT * FROM due_this_week\"");
}
