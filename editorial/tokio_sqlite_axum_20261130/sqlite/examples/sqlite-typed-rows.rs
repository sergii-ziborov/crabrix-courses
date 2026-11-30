// One row of: SELECT id, cents, note FROM expenses
#[derive(Debug, PartialEq)]
struct Expense {
    id: i64,
    cents: i64,
    note: Option<String>,
}

// The host sends every non-NULL value as text and NULL as null (None here).
fn expense_from_row(row: &[Option<&str>]) -> Result<Expense, String> {
    let [id, cents, note] = row else {
        return Err(format!("expected 3 columns, got {}", row.len()));
    };
    let id = id.ok_or("id is NULL")?.parse().map_err(|e| format!("id: {e}"))?;
    let cents = cents.ok_or("cents is NULL")?.parse().map_err(|e| format!("cents: {e}"))?;
    Ok(Expense { id, cents, note: note.map(str::to_owned) })
}

fn main() {
    println!("{:?}", expense_from_row(&[Some("1"), Some("450"), Some("coffee")]));
    println!("{:?}", expense_from_row(&[Some("2"), Some("1200"), None]));
    println!("{:?}", expense_from_row(&[Some("3"), Some("12.5"), Some("")]));
    println!("{:?}", expense_from_row(&[Some("4"), None, None]));
}
