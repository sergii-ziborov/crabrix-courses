use rusqlite::Connection;

fn run(conn: &Connection, label: &str, sql: &str) {
    match conn.execute_batch(sql) {
        Ok(()) => println!("{label}: ok"),
        Err(e) => println!("{label}: error: {e}"),
    }
}

fn main() {
    let c = Connection::open_in_memory().unwrap();
    let v: String = c.query_row("SELECT sqlite_version()", [], |r| r.get(0)).unwrap();
    let rt: i64 = c.query_row("PRAGMA recursive_triggers", [], |r| r.get(0)).unwrap();
    println!("sqlite {v}, recursive_triggers default {rt}");
    run(&c, "setup", "CREATE TABLE notes(id INTEGER PRIMARY KEY, title TEXT, archived INTEGER NOT NULL DEFAULT 0); CREATE VIEW active_notes AS SELECT id, title FROM notes WHERE archived = 0; INSERT INTO notes(title) VALUES ('a');");
    run(&c, "rebuild with view", "BEGIN; CREATE TABLE notes_v2(id INTEGER PRIMARY KEY, title TEXT NOT NULL, archived INTEGER NOT NULL DEFAULT 0); INSERT INTO notes_v2 SELECT * FROM notes; DROP TABLE notes; ALTER TABLE notes_v2 RENAME TO notes; COMMIT;");
    let _ = c.execute_batch("ROLLBACK");
    run(&c, "drop column used by view", "ALTER TABLE notes DROP COLUMN archived");
    run(&c, "create broken view", "CREATE VIEW broken AS SELECT nope FROM notes");
    run(&c, "rename column with broken view", "ALTER TABLE notes RENAME COLUMN title TO name");
    run(&c, "drop broken view", "DROP VIEW broken");
    run(&c, "fts5", "CREATE VIRTUAL TABLE f USING fts5(t); INSERT INTO f VALUES ('rust ownership');");
    run(&c, "trigger", "CREATE TABLE n(id INTEGER PRIMARY KEY, title TEXT, version INTEGER NOT NULL DEFAULT 1); CREATE TRIGGER e AFTER UPDATE OF title ON n WHEN OLD.title IS NOT NEW.title BEGIN UPDATE n SET version = OLD.version + 1 WHERE id = OLD.id; END; INSERT INTO n(title) VALUES ('a');");
    let returned: i64 = c.query_row("UPDATE n SET title = 'b' WHERE id = 1 RETURNING version", [], |r| r.get(0)).unwrap();
    let stored: i64 = c.query_row("SELECT version FROM n WHERE id = 1", [], |r| r.get(0)).unwrap();
    println!("RETURNING version {returned}, stored version {stored}");
}
