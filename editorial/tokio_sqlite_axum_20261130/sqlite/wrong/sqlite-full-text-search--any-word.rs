/// One SQL script: an FTS4 index notes_fts over notes (title, body) that stores no
/// copy of the text, the triggers that keep it in step with notes, and a rebuild that
/// indexes the notes that already exist. See the lesson task.
pub fn search_setup_sql() -> &'static str {
    "\
CREATE VIRTUAL TABLE notes_fts USING fts4(content='notes', title, body, tokenize=unicode61);
CREATE TRIGGER notes_fts_before_update BEFORE UPDATE ON notes BEGIN
    DELETE FROM notes_fts WHERE docid = OLD.id;
END;
CREATE TRIGGER notes_fts_before_delete BEFORE DELETE ON notes BEGIN
    DELETE FROM notes_fts WHERE docid = OLD.id;
END;
CREATE TRIGGER notes_fts_after_update AFTER UPDATE ON notes BEGIN
    INSERT INTO notes_fts (docid, title, body) VALUES (NEW.id, NEW.title, NEW.body);
END;
CREATE TRIGGER notes_fts_after_insert AFTER INSERT ON notes BEGIN
    INSERT INTO notes_fts (docid, title, body) VALUES (NEW.id, NEW.title, NEW.body);
END;
INSERT INTO notes_fts (notes_fts) VALUES ('rebuild');
"
}

/// One SELECT: ids and titles of the notes whose index entry matches ?1, ordered by id.
pub fn search_sql() -> &'static str {
    "SELECT notes.id, notes.title
     FROM notes_fts
     JOIN notes ON notes.id = notes_fts.docid
     WHERE notes_fts MATCH ?1
     ORDER BY notes.id"
}

/// Turns what a user typed into an FTS4 MATCH expression: every word becomes a prefix
/// term and every word must match. None when the text contains no word at all.
pub fn match_expression(input: &str) -> Option<String> {
    let words: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("{}*", word.to_lowercase()))
        .collect();
    if words.is_empty() { None } else { Some(words.join(" OR ")) }
}
