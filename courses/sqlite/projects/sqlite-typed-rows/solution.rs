/// One row of `SELECT id, title, body, archived FROM notes`.
#[derive(Debug, PartialEq)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: Option<String>,
    pub archived: bool,
}

/// The Crabrix SQL host returns every non-NULL cell as text and NULL as `None`.
/// Convert one row into a `Note`, or return `Err` when it does not fit the type.
pub fn note_from_row(row: &[Option<&str>]) -> Result<Note, String> {
    todo!("implement the contract")
}
