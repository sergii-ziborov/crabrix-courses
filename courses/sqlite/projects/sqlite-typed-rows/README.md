# Read Rows into Rust Types

In `solution.rs`, implement `note_from_row` for a row of `SELECT id, title, body, archived FROM notes`. `id` is a required `i64`. `title` is a required `String`, and an empty string is allowed. `body` is `Option<String>`: NULL is `None` and an empty string stays `Some("")`. `archived` is `bool` from exactly `"0"` or `"1"`. Return `Err` for any other number of cells, a NULL `id`, `title` or `archived`, an `id` that is not an `i64`, and any other `archived` text. Keep the `Note` struct and the signature, and do not edit the private verification caller.

Success: The private caller accepts valid rows, including `i64::MIN`, `i64::MAX`, an empty title and the text `NULL`, and rejects overflow, `12abc`, `1.5`, NULL id, NULL title, `archived` values `2`, `true` and NULL, and rows of 0, 3 or 5 cells.

This lab is plain Rust (execution profile std-v1); no database is opened. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
