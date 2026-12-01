# Full-Text Search with FTS4

In `solution.rs`, implement three functions for `notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '')`. `search_setup_sql` returns one script: an FTS4 table `notes_fts` over `title` and `body` with `content='notes'` and `tokenize=unicode61`, the triggers that keep it in step with inserts, updates and deletes of `notes`, and a `rebuild` that indexes the notes that already exist. `search_sql` returns `id, title` of the notes whose index entry matches `?1`, ordered by `id`. `match_expression(input)` turns what a user typed into the MATCH expression: every run of letters and digits is a word, every word must match as a prefix (`word*`), and text without any word returns `None`. Punctuation, quotes and operator words in the input must never cause a syntax error.

Success: The private caller finds notes that existed before the setup, combines words and prefixes, ignores case and accents, survives quotes, operators and punctuation, gets `None` for text without words, and sees inserts, edits and deletes in the search results and in the index itself.

The private caller runs against a fresh SQLite database created for each graded run (execution profile sqlite-v1); it is never your project's database. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
