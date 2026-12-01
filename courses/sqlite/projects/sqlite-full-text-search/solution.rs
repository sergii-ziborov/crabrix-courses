/// One SQL script: an FTS4 index notes_fts over notes (title, body) that stores no
/// copy of the text, the triggers that keep it in step with notes, and a rebuild that
/// indexes the notes that already exist. See the lesson task.
pub fn search_setup_sql() -> &'static str {
    todo!("implement the contract")
}

/// One SELECT: ids and titles of the notes whose index entry matches ?1, ordered by id.
pub fn search_sql() -> &'static str {
    todo!("implement the contract")
}

/// Turns what a user typed into an FTS4 MATCH expression: every word becomes a prefix
/// term and every word must match. None when the text contains no word at all.
pub fn match_expression(input: &str) -> Option<String> {
    todo!("implement the contract")
}
