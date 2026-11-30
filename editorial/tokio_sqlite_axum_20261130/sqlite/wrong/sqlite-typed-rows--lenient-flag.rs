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
    let [id, title, body, archived] = row else {
        return Err(format!("expected 4 columns, got {}", row.len()));
    };
    let id = id
        .ok_or("id is NULL")?
        .parse::<i64>()
        .map_err(|error| format!("id: {error}"))?;
    let title = title.ok_or("title is NULL")?.to_owned();
    let body = body.map(str::to_owned);
    let archived = archived.ok_or("archived is NULL")? != "0";
    Ok(Note { id, title, body, archived })
}
