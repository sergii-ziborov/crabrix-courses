"""Lessons added in 1.1.0: the "Features Inside the Database" unit."""

from content_a import LAB_NOTE, P

NOTES_SCHEMA = ("notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '', "
                "pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)), version INTEGER NOT NULL DEFAULT 1, "
                "updated_at TEXT NOT NULL DEFAULT '2026-01-01T00:00:00.000Z')")
HISTORY_SCHEMA = ("note_history (id INTEGER PRIMARY KEY, note_id INTEGER NOT NULL, "
                  "action TEXT NOT NULL CHECK (action IN ('update', 'delete')), old_title TEXT NOT NULL, "
                  "old_body TEXT NOT NULL, version INTEGER NOT NULL)")
ORDERS_JSON = "orders (id INTEGER PRIMARY KEY, placed_at TEXT NOT NULL, doc TEXT NOT NULL CHECK (json_valid(doc)))"
SEARCH_NOTES = "notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '')"

VIEWS = {
    "id": "sqlite-views",
    "unit": "sqlite-app-features",
    "title": "Name a Query with a View",
    "concept": "A view is a stored SELECT: it holds no rows, uses the table's indexes and must be handled in migrations",
    "minutes": 20,
    "summary": "`CREATE VIEW` stores a SELECT under a name; every query on the view runs that SELECT against the current rows, so several screens and the terminal share one definition.",
    "rule": "Use a view to name a query that several places repeat, list its column names explicitly, index the underlying table rather than the view, and drop and recreate views inside any migration that rebuilds a table they read.",
    "explanation": P(
        '''The open-tasks screen, the widget and the weekly export all repeat `SELECT id, title FROM tasks WHERE done = 0`. A view names that query once: `CREATE VIEW open_tasks (id, title) AS SELECT id, title FROM tasks WHERE done = 0`. After that, `SELECT * FROM open_tasks ORDER BY title` reads like a table, in your program, in the terminal and in the database browser. A view stores no rows. Each query on it runs the stored SELECT against the rows as they are now, so it is never out of date and takes no space.''',
        '''Because SQLite folds the view's SELECT into your query, indexes on the underlying table still apply. With an index on `notes (archived, title)` and a view `active_notes` that filters `archived = 0`, `EXPLAIN QUERY PLAN SELECT title FROM active_notes WHERE title = 'a'` shows `SEARCH notes USING COVERING INDEX notes_by_archived (archived=? AND title=?)`. A view cannot be indexed itself and cannot take parameters; filter it with `WHERE` when you select from it, as here, and the plan tells you whether the filter reached an index.''',
        '''A view is read-only. `INSERT INTO active_notes …` fails with `cannot modify active_notes because it is a view`. An `INSTEAD OF` trigger can redirect such writes, for example turning `DELETE FROM active_notes` into `UPDATE notes SET archived = 1`, which is occasionally useful when old code must keep working after the schema changed. Usually it is clearer to write to the table.''',
        '''Name the view's columns: `CREATE VIEW open_tasks (id, title) AS …`. Without the list, the view's columns take the names of the expressions, and when a later migration runs `ALTER TABLE tasks RENAME COLUMN title TO name`, SQLite rewrites the view's SELECT and the view's own column becomes `name`, which breaks every caller that reads `title`. With the list, the view keeps `title` while its SELECT follows the rename.''',
        '''Migrations need two habits. First, SQLite does not check a view when you create it: `CREATE VIEW broken AS SELECT nope FROM notes` succeeds, and the error appears only when something reads the view. After every migration, select from every view in your test. Second, a table rebuild drops the table that views read. With the SQLite 3.54.1 that rusqlite's `bundled` feature compiles in, the final `ALTER TABLE notes_v2 RENAME TO notes` then fails with `error in view active_notes: no such table: main.notes`; Apple's macOS build of SQLite 3.54.0 let the same rename through. Builds differ, so follow SQLite's documented procedure: drop the views that read the table at the start of the migration's transaction and create them again after the rename. `DROP TABLE` also removes the table's indexes and triggers, while views stay behind, still pointing at the name.''',
        '''Terminal practice: Finish the `due_this_week` view from the practice code, save it as `migrations/003.sql` and run `sqlite3 app.db .read migrations/003.sql`. Select from it, run `EXPLAIN QUERY PLAN SELECT * FROM due_this_week`, then try an `INSERT` into it and read the error. Open the database from the project's file list and find the view in the Schema tab.''',
    ),
    "exampleCaption": "A rebuild migration for `tasks` that drops the view reading it before the rebuild and creates it again after the rename, checked step by step in Rust.",
    "task": "Complete `due_this_week` in `practiceCode` so it returns open tasks due within the next seven days, apply it with `.read`, and check it in the terminal. Then write `migrations/004.sql` that rebuilds `tasks` with `done INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1))` and keeps the view working, using the order from the example.",
    "success": "`SELECT * FROM due_this_week` shows the right tasks before and after migration 004, the migration runs in one transaction, and `SELECT sql FROM sqlite_schema WHERE type = 'view'` still lists the view with its named columns.",
    "question": "What does a view store?",
    "answers": [
        "A copy of the rows its query returned when the view was created",
        "The SELECT statement; each query on the view runs it against the current rows",
        "An index on the columns the view selects",
        "A cached result that SQLite refreshes after every write",
    ],
    "correctAnswer": 1,
    "feedback": "A view is a named SELECT. It holds no rows, so it never goes stale, and queries on it use the indexes of the tables it reads.",
    "recall": [
        {"question": "Why name a view's columns, as in `CREATE VIEW open_tasks (id, title) AS …`?",
         "answer": "Without the list, the columns take the names of the selected expressions. A later `RENAME COLUMN title TO name` on the table rewrites the view's SELECT, and the view's column would become `name`. With the list, the view keeps `title`."},
        {"question": "A migration rebuilds `notes`, and the view `active_notes` reads it. Where do the view statements go?",
         "code": "BEGIN IMMEDIATE;\nCREATE TABLE notes_v2 (…);\nINSERT INTO notes_v2 SELECT … FROM notes;\nDROP TABLE notes;\nALTER TABLE notes_v2 RENAME TO notes;\nCOMMIT;",
         "answer": "`DROP VIEW active_notes` right after `BEGIN IMMEDIATE`, before the table is dropped, and `CREATE VIEW active_notes …` after the rename, before `COMMIT`. Some SQLite builds refuse the rename while a view points at the dropped table."},
    ],
    "misconception": "“A view is a saved table, so it can get out of date and needs refreshing.”",
    "correction": "A view stores only its SELECT. Every query on it reads the current rows of the tables underneath, through their indexes.",
    "traceSteps": [
        {"title": "Define", "detail": "`CREATE VIEW open_tasks (id, title) AS SELECT … WHERE done = 0` stores the query and its column names, and checks nothing yet."},
        {"title": "Query", "detail": "`SELECT * FROM open_tasks WHERE title = ?1` runs the stored SELECT with your filter and can search the table's index."},
        {"title": "Migrate", "detail": "A rebuild drops the view first and creates it again after the rename, inside the same transaction."},
    ],
    "transferChallenge": "Turn the report query from the LEFT JOIN lab into a view `project_overview` without the date parameter, keep `overdue` out of it, and show how a screen adds the date condition when it selects from the view.",
    "connections": [
        {"direction": "previous", "title": "Running Totals and Rankings with Window Functions", "concept": "OVER, PARTITION BY, frames and rank()"},
        {"direction": "previous", "title": "Migrate v1 to v2 Without Losing Rows", "concept": "Table rebuild in one transaction"},
        {"direction": "next", "title": "Triggers for updated_at and an Audit Trail", "concept": "AFTER UPDATE OF, WHEN, OLD and NEW"},
    ],
    "resources": [
        {"title": "CREATE VIEW", "url": "https://www.sqlite.org/lang_createview.html"},
        {"title": "ALTER TABLE and other schema changes", "url": "https://www.sqlite.org/lang_altertable.html"},
    ],
}

TRIGGERS = {
    "id": "sqlite-triggers",
    "unit": "sqlite-app-features",
    "title": "Triggers for updated_at and an Audit Trail",
    "concept": "AFTER UPDATE OF, a WHEN guard, OLD and NEW, and triggers that cannot recurse",
    "minutes": 30,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn triggers_sql"],
        "cases": [
            ("visible", "UPDATE notes SET title = 'Groceries for Sunday' WHERE id = 1", "version 2, a fresh updated_at, history ('update', 'Groceries', 'milk, eggs', 1)"),
            ("boundary", "UPDATE notes SET pinned = 1, then UPDATE notes SET title = title, body = body", "no version, updated_at or history change"),
            ("semantic", "one UPDATE that edits two bodies", "two history rows, two new versions"),
            ("semantic", "a change of case and a delete", "both recorded; the delete keeps the last text"),
            ("adversarial", "an INSERT", "no history row"),
        ],
    },
    "summary": "A trigger runs SQL inside the same statement that changed a row, so `updated_at`, a version number and an audit trail stay correct whoever writes: your program, the terminal or the database browser.",
    "rule": "Fire on the columns that matter with `AFTER UPDATE OF col, …`, add `WHEN OLD.col IS NOT NEW.col` so a write of the same value does nothing, record `OLD` values for history, and never let a trigger's own UPDATE be able to fire it again.",
    "explanation": P(
        '''An app wants three things whenever a note's text changes: a new `updated_at`, a higher `version` for sync, and the previous text in a history table. Doing that in Rust works only for writes that go through that Rust code. The terminal, the database browser and next year's migration would skip it. A trigger is part of the schema, like a constraint, and runs for every writer: `CREATE TRIGGER notes_edit AFTER UPDATE OF title, body ON notes … BEGIN … END`. Its statements run inside the statement that fired it, so if one of them fails, the whole UPDATE fails and nothing is kept.''',
        '''Inside the trigger, `OLD.title` is the value before the change and `NEW.title` the value after; an INSERT trigger has only `NEW`, a DELETE trigger only `OLD`. SQLite runs triggers once for each changed row, so one UPDATE that edits two notes writes two history rows. Every row changed by one statement sees the same `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`, which gives ISO-8601 text with milliseconds that sorts correctly.''',
        '''Fire only for real changes. `UPDATE OF title, body` fires when one of those columns appears in the SET clause, so toggling `pinned` does not fire it, but `UPDATE notes SET title = title` does, even though nothing changed. The guard `WHEN OLD.title IS NOT NEW.title OR OLD.body IS NOT NEW.body` skips such writes. Use `IS NOT` rather than `<>`: with a NULL on either side, `<>` gives NULL and the change would be missed, while `IS NOT` treats NULL as a value. A change of case, `Draft` to `draft`, is a change.''',
        '''The trigger's own `UPDATE notes SET version = …, updated_at = …` is itself an update of `notes`. With recursive triggers off, SQLite's default, a trigger does not fire itself again from its own statements. The Crabrix host never switches them on and denies PRAGMA, but a desktop connection may run `PRAGMA recursive_triggers = ON`, and then a trigger declared `AFTER UPDATE ON notes` without a column list fires itself until SQLite stops with `too many levels of trigger recursion`. `AFTER UPDATE OF title, body` together with the WHEN guard is safe either way, because the inner update sets neither column.''',
        '''Two more details. `RETURNING` on the UPDATE reports the row as the UPDATE itself left it, without the changes an AFTER trigger made, so `UPDATE … RETURNING version` shows the old version; read the row again when you need the stamped values. And `DROP TABLE` drops the table's triggers, so a rebuild migration must create them again, together with the indexes. Use a `BEFORE INSERT` trigger with `SELECT RAISE(ABORT, 'message')` when a rule needs other rows to check, as the daily limit in the transactions lesson did.''',
        '''Terminal practice: Create `notes` and `note_history` from the lab task in `app.db`, apply your triggers with `.read`, and run the updates from the task one at a time with `sqlite3 app.db "UPDATE …"`. After each, run `SELECT id, version, updated_at FROM notes` and `SELECT * FROM note_history`, then edit a note in the database browser's Data tab and check that the history records that edit too.''',
        LAB_NOTE,
    ),
    "exampleCaption": "A price-history trigger for products, and a Rust model of which UPDATE statements fire it: the column must be in the SET list and the value must really change.",
    "task": f"In `solution.rs`, return one SQL script of `CREATE TRIGGER` statements for `{NOTES_SCHEMA}` and `{HISTORY_SCHEMA}`. When an UPDATE changes `title` or `body` of a note (a new value different from the old one), set its `version` to the old version + 1 and its `updated_at` to `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`, and insert `(note_id, 'update', old title, old body, old version)` into `note_history`. When a note is deleted, insert `(note_id, 'delete', old title, old body, old version)`. An UPDATE that changes only `pinned`, or writes the values a note already has, changes nothing else and records nothing; an INSERT records nothing.",
    "success": "The private caller edits titles and bodies, pins a note, rewrites unchanged values, edits two notes in one statement, changes only the case of a title and deletes a note, and compares notes, history and the freshness of every `updated_at` with what each step must leave behind.",
    "question": "A note's `pinned` flag changes with `UPDATE notes SET pinned = 1 WHERE id = 2`. Which trigger definition fires?",
    "answers": [
        "`AFTER UPDATE ON notes` without a WHEN clause",
        "`AFTER UPDATE OF title, body ON notes`",
        "`AFTER UPDATE OF title, body ON notes WHEN OLD.title IS NOT NEW.title OR OLD.body IS NOT NEW.body`",
        "None of them, because pinning a note does not change the row",
    ],
    "correctAnswer": 0,
    "feedback": "`UPDATE OF title, body` fires only when one of those columns is in the SET clause, so pinning does not fire the second and third. A trigger without a column list fires for every UPDATE of the table, including this one.",
    "recall": [
        {"question": "Why write `WHEN OLD.title IS NOT NEW.title` instead of `WHEN OLD.title <> NEW.title`?",
         "answer": "`<>` returns NULL when either side is NULL, and WHEN treats NULL as false, so a change to or from NULL would be missed. `IS NOT` compares NULL as an ordinary value."},
        {"question": "On a desktop connection with `PRAGMA recursive_triggers = ON`, what happens when this trigger fires?",
         "code": "CREATE TRIGGER stamp AFTER UPDATE ON notes\nBEGIN\n    UPDATE notes SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')\n    WHERE id = NEW.id;\nEND;",
         "answer": "Its own UPDATE of `notes` fires it again, and again, until SQLite stops with `too many levels of trigger recursion` and the original statement fails. Fire on `UPDATE OF title, body` with a WHEN guard so the inner update cannot match."},
    ],
    "misconception": "“`AFTER UPDATE OF title` fires only when the title actually changes.”",
    "correction": "It fires whenever `title` appears in the SET clause, even when the new value equals the old one. A WHEN clause comparing `OLD` and `NEW` decides whether anything changed.",
    "traceSteps": [
        {"title": "Fire", "detail": "`UPDATE notes SET title = 'Groceries for Sunday' WHERE id = 1` names `title`, so `notes_edit` is considered for row 1."},
        {"title": "Guard", "detail": "`OLD.title IS NOT NEW.title` is true; for `SET title = title` it would be false and nothing would happen."},
        {"title": "Record", "detail": "The trigger inserts the old text with version 1 into `note_history` and sets version 2 and a fresh `updated_at` on the note."},
    ],
    "transferChallenge": "Add a `restore` script that takes a `note_history` id and writes its old title and body back to the note, and predict exactly which history rows and version numbers the restore itself creates.",
    "connections": [
        {"direction": "previous", "title": "Name a Query with a View", "concept": "Views as stored queries, and how they survive migrations"},
        {"direction": "previous", "title": "All or Nothing: Transactions", "concept": "BEGIN IMMEDIATE … COMMIT and rollback"},
        {"direction": "next", "title": "JSON Columns: ->>, json_each and an Index", "concept": "Read, unnest and index JSON stored in a TEXT column"},
    ],
    "resources": [
        {"title": "CREATE TRIGGER", "url": "https://www.sqlite.org/lang_createtrigger.html"},
        {"title": "RETURNING", "url": "https://www.sqlite.org/lang_returning.html"},
    ],
}

JSON = {
    "id": "sqlite-json",
    "unit": "sqlite-app-features",
    "title": "JSON Columns: ->>, json_each and an Index",
    "concept": "Read values with ->>, unnest arrays with json_each, and index the exact expression you query",
    "minutes": 30,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn sku_totals_sql", "pub fn orders_with_sku_sql", "pub fn email_index_sql"],
        "cases": [
            ("visible", "sku_totals_sql on six orders", "A1 6 2550, A10 1 300, B7 1 1200, C3 5 500"),
            ("boundary", "an item without qty, an order with an empty items array and one without items", "the missing qty counts once; the other orders add nothing"),
            ("adversarial", "orders_with_sku_sql with 'A1', 'a1', '%' and an injection-shaped value", "1 and 4 only; no rows for the others"),
            ("semantic", "EXPLAIN QUERY PLAN of the email lookup after email_index_sql", "SEARCH orders … (<expr>=?), exactly one index"),
            ("semantic", "two more orders, one with qty null and one with the SKU O'Neil", "every answer updated; the index keeps up"),
        ],
    },
    "summary": "SQLite stores JSON as text and reads it with `->>`, `json_extract` and `json_each`; a lookup inside JSON can use an index on the same expression.",
    "rule": "Read scalar values with `->>`, unnest arrays with `json_each`, compare extracted values instead of searching the JSON text, check documents with `json_valid`, and index the exact expression your queries use.",
    "explanation": P(
        '''Some data has a shape that changes from record to record: an order document from a shop API, the settings of a plugin, an event payload. SQLite keeps JSON in an ordinary TEXT column, and `CHECK (json_valid(doc))` rejects anything that is not JSON with `CHECK constraint failed: json_valid(doc)`. The JSON functions are built in from SQLite 3.38, and so are the `->` and `->>` operators used here. Columns you filter, join or constrain on every day still deserve real columns; JSON is for the parts whose shape you do not control.''',
        '''Two operators read a value. `doc ->> '$.customer.email'` returns an SQL value: text, an integer, a real or NULL, ready to compare or add up. `doc -> '$.customer.email'` returns JSON text, so a string keeps its quotes: `"ada@example.com"` with the quote characters, which equals no ordinary text. A missing path gives NULL, not an error, and an array or object comes back as JSON text. `json_extract(doc, '$.a')` behaves like `->>`. A bare label also works, `doc ->> 'customer'`, which is the form PostgreSQL uses, but a dotted label such as `'customer.email'` is one key with a dot in its name; write the `$.` path for nested values.''',
        '''Arrays need rows. `json_each(doc, '$.items')` is a table-valued function: in `FROM orders, json_each(orders.doc, '$.items') AS item`, each order is joined to one row per array element, whose `value` column holds the element. From there it is ordinary SQL: `item.value ->> '$.sku'` reads a field, `GROUP BY` and `sum` aggregate, and `coalesce(item.value ->> '$.qty', 1)` supplies a default for items that leave `qty` out or set it to null. An order whose `items` is empty or missing produces no rows. To ask whether an order contains a SKU, use `EXISTS (SELECT 1 FROM json_each(orders.doc, '$.items') AS item WHERE item.value ->> '$.sku' = ?1)`.''',
        '''Do not search JSON as text. `doc LIKE '%' || ?1 || '%'` finds `A1` inside `A10`, inside a note that mentions A1 and inside the email `a1@example.com`, because LIKE ignores ASCII case, and a user who types `%` matches every order. Extract the value and compare it with `=`.''',
        '''Every row's JSON must be parsed to evaluate `doc ->> '$.customer.email' = ?1`, so the lookup scans the table. An index on the expression fixes that: `CREATE INDEX orders_by_email ON orders (doc ->> '$.customer.email')`, and the plan becomes `SEARCH orders USING INDEX orders_by_email (<expr>=?)`. SQLite uses an expression index only when the query writes the same expression: `json_extract(doc, '$.customer.email') = ?1` returns the same values and still shows `SCAN orders`. A generated column names the expression once: `ALTER TABLE orders ADD COLUMN email TEXT GENERATED ALWAYS AS (doc ->> '$.customer.email') VIRTUAL` works through the Crabrix host, and an index on `email` serves `WHERE email = ?1`. Only VIRTUAL columns can be added later; `STORED` fails with `cannot add a STORED column`.''',
        '''Terminal practice: Create the lab's `orders` table in `shop.db` and insert two orders from the task. Compare `SELECT doc -> '$.customer.email', doc ->> '$.customer.email' FROM orders`, list the items with `json_each`, then run `EXPLAIN QUERY PLAN` for the email lookup before and after creating the expression index, and once more with `json_extract` in the query.''',
        LAB_NOTE,
    ),
    "exampleCaption": "What `->>`, `->`, a bare label and a missing path return for one event document, and why a text search for `A1` finds an order that only contains `A10`.",
    "task": f"In `solution.rs`, implement three functions for `{ORDERS_JSON}`, where `doc` looks like `{{\"customer\": {{\"email\": \"ada@example.com\"}}, \"items\": [{{\"sku\": \"A1\", \"qty\": 2, \"price_cents\": 450}}]}}`. `sku_totals_sql` returns one row per SKU over the items of every order: `sku`, `qty` (the sum of `qty`, where an item without `qty` or with `qty` null counts as 1) and `revenue_cents` (the sum of that quantity times `price_cents`), ordered by `sku`. `orders_with_sku_sql` returns the `id` of every order with at least one item whose `sku` equals `?1` exactly, ordered by `id`. `email_index_sql` returns one `CREATE INDEX` statement after which `SELECT id FROM orders WHERE doc ->> '$.customer.email' = ?1 ORDER BY id` searches an index instead of scanning; it must be the only index on `orders`.",
    "success": "The private caller compares your totals and SKU lookups with literal results before and after adding orders, including an item without `qty`, a `null` qty, SKUs that contain other SKUs, `%` and an apostrophe, and checks that the email lookup searches your index and returns the same ids as an unindexed query.",
    "question": "`doc` is `{\"sku\": \"A1\"}`. What does `doc -> '$.sku' = 'A1'` return?",
    "answers": [
        "1, because `->` and `->>` both return the text A1",
        "NULL, because `->` cannot read strings",
        "0, because `->` returns the JSON text `\"A1\"` with its quotes",
        "An error, because the path needs `json_extract`",
    ],
    "correctAnswer": 2,
    "feedback": "`->` returns JSON, so a string comes back with its quote characters and does not equal the text A1. `->>` returns the SQL value A1.",
    "recall": [
        {"question": "Why does `WHERE doc LIKE '%A1%'` return the wrong orders, and what do you write instead?",
         "answer": "It searches the whole document as text, so it matches `A10`, a note mentioning A1 and, because LIKE ignores ASCII case, an email `a1@…`. Unnest the items with `json_each` and compare `item.value ->> '$.sku' = ?1`."},
        {"question": "With this index, does `WHERE json_extract(doc, '$.customer.email') = ?1` search it?",
         "code": "CREATE INDEX orders_by_email\n    ON orders (doc ->> '$.customer.email');",
         "answer": "No. SQLite uses an expression index only for the same expression, so the plan shows `SCAN orders`. Write `doc ->> '$.customer.email' = ?1`, or add a generated column and index that."},
    ],
    "misconception": "“A JSON column is searchable like any text column, so LIKE is enough.”",
    "correction": "LIKE sees characters, not structure: it matches values inside other values, other fields and other cases. Extract the field with `->>` or `json_each` and compare it exactly.",
    "traceSteps": [
        {"title": "Unnest", "detail": "`json_each(orders.doc, '$.items')` turns order 4 into two rows, both with SKU A1."},
        {"title": "Read and default", "detail": "`item.value ->> '$.sku'` gives the text A1, and `coalesce(item.value ->> '$.qty', 1)` counts the A10 item without qty once."},
        {"title": "Index", "detail": "An index on `doc ->> '$.customer.email'` turns the email lookup into `SEARCH orders USING INDEX … (<expr>=?)`."},
    ],
    "transferChallenge": "Add a generated column `customer_email` to `orders`, index it, and rewrite the email lookup to use it. Check the plan, then decide which of the two approaches survives a change of the JSON shape better.",
    "connections": [
        {"direction": "previous", "title": "Triggers for updated_at and an Audit Trail", "concept": "AFTER UPDATE OF, WHEN, OLD and NEW"},
        {"direction": "previous", "title": "Choose a Composite Index", "concept": "Equality columns first, then the sort column"},
        {"direction": "next", "title": "Full-Text Search with FTS4", "concept": "An external-content index kept in step by triggers"},
    ],
    "resources": [
        {"title": "JSON functions and operators", "url": "https://www.sqlite.org/json1.html"},
        {"title": "Indexes on expressions", "url": "https://www.sqlite.org/expridx.html"},
        {"title": "Generated columns", "url": "https://www.sqlite.org/gencol.html"},
    ],
}

FULL_TEXT = {
    "id": "sqlite-full-text-search",
    "unit": "sqlite-app-features",
    "title": "Full-Text Search with FTS4",
    "concept": "An FTS4 index over your table, kept in step by triggers, and user input turned into a safe MATCH expression",
    "minutes": 35,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn search_setup_sql", "pub fn search_sql", "pub fn match_expression"],
        "cases": [
            ("visible", "search for data after the setup", "notes 1 and 4, which existed before the index"),
            ("semantic", "database tips, lookup sqlite, cafe and Café LISBON", "every word must match as a prefix; case and accents are ignored"),
            ("adversarial", "\"rust, rust OR, borrowing AND, (own*) -lifetimes:, NEAR and an injection-shaped text", "searched as words, never a syntax error"),
            ("boundary", "empty text, spaces and punctuation only", "match_expression returns None"),
            ("semantic", "insert, edit and delete notes", "new words are found, old words are gone from the index itself"),
        ],
    },
    "summary": "An FTS4 virtual table indexes the words of your notes, so `MATCH` finds notes by words and prefixes in milliseconds; triggers keep it in step with the table, and Rust turns what a user typed into a MATCH expression that cannot be malformed.",
    "rule": "Index the table with an external-content FTS4 table and `tokenize=unicode61`, keep it in step with BEFORE and AFTER triggers, run `rebuild` once for existing rows, and build MATCH expressions from words you extracted in Rust, never from raw input.",
    "explanation": P(
        '''`WHERE title LIKE '%' || ?1 || '%'` finds text, but it reads every row, finds `cat` inside `education`, and cannot ask for two words in any order. A full-text index stores, for every word, the rows that contain it. `CREATE VIRTUAL TABLE notes_fts USING fts4(content='notes', title, body, tokenize=unicode61)` creates one for `notes`: `content='notes'` makes it an external-content table that keeps only the index and reads the text from `notes`, `docid` is the id of the note, and `tokenize=unicode61` splits text into words, folds case for every alphabet and removes accents, so `cafe` finds `CAFÉ`. The default `simple` tokenizer folds ASCII letters only, and `CAFÉ` would then not match `café`.''',
        '''Why FTS4 and not FTS5, SQLite's newer engine? Through the Crabrix host, `CREATE VIRTUAL TABLE … USING fts5` succeeds, but every insert and query then fails with `authorization denied`, because FTS5 reads `PRAGMA data_version` internally and the host denies every PRAGMA. FTS4 asks for `PRAGMA page_size`, is told no, and falls back to a default. On a desktop, rusqlite's `bundled` feature compiles FTS5 in, and the concepts of this lesson carry over directly.''',
        '''An external-content index does not follow its table by itself. Four triggers keep it in step: `BEFORE UPDATE` and `BEFORE DELETE` run `DELETE FROM notes_fts WHERE docid = OLD.id`, `AFTER UPDATE` and `AFTER INSERT` run `INSERT INTO notes_fts (docid, title, body) VALUES (NEW.id, NEW.title, NEW.body)`. The delete must happen before the change, because FTS4 reads the old text from `notes` to know which words to remove; after the change it would read the new text, and the old words would stay in the index. Rows that existed before the index need one `INSERT INTO notes_fts (notes_fts) VALUES ('rebuild')`.''',
        '''Search with `WHERE notes_fts MATCH ?1` and join `notes` on `notes.id = notes_fts.docid`. The query language is small: words separated by spaces must all appear, `data*` matches every word that starts with `data`, `"exact phrase"` matches neighbouring words, and `OR`, `NOT`, `NEAR` and parentheses are operators. That language is the problem with user input: `"rust` or `rust OR` fails with `malformed MATCH expression`, and `rust NOT ownership` silently excludes notes. A bound parameter keeps the input out of the SQL, but the MATCH expression is itself a little language, so build it in Rust: take the runs of letters and digits (`char::is_alphanumeric`), lowercase them, append `*` and join them with spaces. Then `C++ & Café!` becomes `c* café*`, and text without any word gives `None`, which the screen shows as "type something to search".''',
        '''FTS4 has no built-in relevance ranking; `matchinfo()` returns raw counts that a ranking function registered by the application would turn into a score, and the host offers no way to register one. Order results by something meaningful such as `updated_at`, and show where a note matched with `snippet(notes_fts, '[', ']', '…', -1, 8)`. A column filter, `title:rust`, restricts a word to one column.''',
        '''Terminal practice: Create `notes` with three rows in `notes.db`, run your setup script with `.read`, then `sqlite3 notes.db "SELECT docid FROM notes_fts WHERE notes_fts MATCH 'data*'"`. Try `MATCH '\"rust'` and read the error. Update a note's title and check that the old word no longer matches the index itself, then compare `tokenize=unicode61` with the default tokenizer on `CAFÉ`.''',
        LAB_NOTE,
    ),
    "exampleCaption": "An FTS4 index for bookmarks and a phrase search with `snippet()`: the user's words become one quoted phrase, after any double quote has been dropped.",
    "task": f"In `solution.rs`, implement three functions for `{SEARCH_NOTES}`. `search_setup_sql` returns one script: an FTS4 table `notes_fts` over `title` and `body` with `content='notes'` and `tokenize=unicode61`, the triggers that keep it in step with inserts, updates and deletes of `notes`, and a `rebuild` that indexes the notes that already exist. `search_sql` returns `id, title` of the notes whose index entry matches `?1`, ordered by `id`. `match_expression(input)` turns what a user typed into the MATCH expression: every run of letters and digits is a word, every word must match as a prefix (`word*`), and text without any word returns `None`. Punctuation, quotes and operator words in the input must never cause a syntax error.",
    "success": "The private caller finds notes that existed before the setup, combines words and prefixes, ignores case and accents, survives quotes, operators and punctuation, gets `None` for text without words, and sees inserts, edits and deletes in the search results and in the index itself.",
    "question": "The external-content index is kept in step by triggers. Why must the trigger that removes a note's words from `notes_fts` run BEFORE the UPDATE rather than after it?",
    "answers": [
        "FTS4 reads the old text from `notes` to find the words to remove; after the update it would read the new text and leave the old words behind",
        "AFTER triggers cannot write to virtual tables",
        "BEFORE triggers run faster than AFTER triggers",
        "The order does not matter for an external-content table",
    ],
    "correctAnswer": 0,
    "feedback": "An external-content FTS4 table stores no text of its own. To delete a row's entries it reads the row from `notes`, so the row must still hold the old text when the delete runs.",
    "recall": [
        {"question": "Why does this setup fail through the Crabrix host, and what works instead?",
         "code": "CREATE VIRTUAL TABLE notes_fts USING fts5(title, body);\nINSERT INTO notes_fts VALUES ('Rust', 'ownership');",
         "answer": "FTS5 reads `PRAGMA data_version` internally, and the host denies every PRAGMA, so the insert fails with `authorization denied`. FTS4 falls back when its PRAGMA is denied: `USING fts4(…)` works on the device."},
        {"question": "What does `match_expression` return for `\"rust OR`, and why not pass the input to MATCH as it is?",
         "answer": "`rust* or*`. Passed as typed, the unbalanced quote and the trailing operator fail with `malformed MATCH expression`; extracting words in Rust leaves nothing the MATCH language could read as syntax."},
    ],
    "misconception": "“The search text is a bound parameter, so whatever the user types is safe in MATCH.”",
    "correction": "Binding keeps the text out of the SQL, but MATCH parses the bound value as its own query language. Quotes and operator words can still make it fail or change its meaning, so build the expression from extracted words.",
    "traceSteps": [
        {"title": "Index", "detail": "The setup creates `notes_fts`, four triggers and a `rebuild`, so notes 1 to 4 are searchable at once."},
        {"title": "Build the expression", "detail": "`Café LISBON` becomes `café* lisbon*`; unicode61 folds both, so note 3, `CAFÉ list` in Lisbon, matches."},
        {"title": "Stay in step", "detail": "Editing note 2 deletes its old words before the update and inserts the new ones after it, so `ownership` no longer matches."},
    ],
    "transferChallenge": "Add a search that matches words only in the title (`title:rust*`) when the user starts the query with `t:`, and show the matching words with `snippet()` in the result.",
    "connections": [
        {"direction": "previous", "title": "JSON Columns: ->>, json_each and an Index", "concept": "Read, unnest and index JSON stored in a TEXT column"},
        {"direction": "previous", "title": "Values Travel as Parameters", "concept": "Placeholders, typed values and allowlists"},
    ],
    "resources": [
        {"title": "FTS3 and FTS4", "url": "https://www.sqlite.org/fts3.html"},
        {"title": "FTS5", "url": "https://www.sqlite.org/fts5.html"},
    ],
}

LESSONS_D = [VIEWS, TRIGGERS, JSON, FULL_TEXT]
