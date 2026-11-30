mod solution;

use solution::{Note, note_from_row};

fn note(id: i64, title: &str, body: Option<&str>, archived: bool) -> Note {
    Note { id, title: title.to_owned(), body: body.map(str::to_owned), archived }
}

fn rejected(row: &[Option<&str>], case: &str) {
    assert!(note_from_row(row).is_err(), "{case}: this row must be rejected");
}

fn main() {
    assert_eq!(
        note_from_row(&[Some("1"), Some("Groceries"), Some("milk, eggs"), Some("0")]),
        Ok(note(1, "Groceries", Some("milk, eggs"), false)),
        "case 1"
    );
    assert_eq!(
        note_from_row(&[Some("2"), Some("Trip plan"), None, Some("1")]),
        Ok(note(2, "Trip plan", None, true)),
        "NULL body"
    );
    assert_eq!(
        note_from_row(&[Some("3"), Some(""), Some(""), Some("0")]),
        Ok(note(3, "", Some(""), false)),
        "empty text is not NULL"
    );
    assert_eq!(
        note_from_row(&[Some("-9223372036854775808"), Some("Ideas 🦀"), None, Some("0")]),
        Ok(note(i64::MIN, "Ideas 🦀", None, false)),
        "whole i64 range"
    );
    assert_eq!(
        note_from_row(&[Some("9223372036854775807"), Some("it's \"quoted\""), Some("NULL"), Some("1")]),
        Ok(note(i64::MAX, "it's \"quoted\"", Some("NULL"), true)),
        "the text NULL is data"
    );
    rejected(&[Some("9223372036854775808"), Some("t"), None, Some("0")], "id overflow");
    rejected(&[Some("12abc"), Some("t"), None, Some("0")], "id is not a number");
    rejected(&[Some("1.5"), Some("t"), None, Some("0")], "id is not an integer");
    rejected(&[None, Some("t"), None, Some("0")], "NULL id");
    rejected(&[Some("4"), None, None, Some("0")], "NULL title");
    rejected(&[Some("5"), Some("t"), None, Some("2")], "archived out of range");
    rejected(&[Some("5"), Some("t"), None, Some("true")], "archived is not 0 or 1");
    rejected(&[Some("5"), Some("t"), None, None], "NULL archived");
    rejected(&[Some("5"), Some("t"), None], "missing column");
    rejected(&[Some("5"), Some("t"), None, Some("0"), Some("extra")], "extra column");
    rejected(&[], "empty row");
    println!("PASS sqlite-typed-rows");
}
