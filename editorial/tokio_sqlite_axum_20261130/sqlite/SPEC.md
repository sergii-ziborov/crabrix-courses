# SQLite for Your App (course id `sqlite`)

A practical course for Crabrix 1.1.8+ (`workflow-terminal-v1`). Rust runs on the device
as wasm32-wasip1 in WasmKit; SQL goes through the app's host bridge
(`crabrix_sql.crabrix_sql_query`, JSON `{sql, params, readOnly}` in,
`{columns, rows, changes}` or `{error}` out), not through a Rust SQLite crate.
The course builds on the four `route-sql` labs in Cargo & Real Projects (they are linked
from `depth.connections`, not copied). Version 1.0.0 added two graded labs that were
requested explicitly: a v1 to v2 migration that keeps every row, and a composite index
proven with `EXPLAIN QUERY PLAN`.

Version 1.1.0 (1 December 2026) answers the TestFlight review that the course was too
short: it adds ten lessons, eight of them graded SQL labs, so the course has 21 lessons.
"Why SQLite" opens the course; keyset pagination closes the indexes unit; two new units
follow the existing four. Every existing lesson ID is unchanged. Existing lessons changed
only in `order` (the four foundation lessons moved down by one) and in two connections
(`sqlite-app-database` now points back to "Why SQLite", `sqlite-composite-index` forward
to keyset pagination); their prose, checks, labs and lesson maps are byte-identical.

## Structure: 21 lessons, 6 units, 12 graded labs

| Unit | Lesson | Kind | Check |
|---|---|---|---|
| sqlite-foundations | sqlite-why-sqlite (1.1.0) | planned | reasoning |
| | sqlite-app-database | planned | reasoning |
| | sqlite-schema-constraints | planned | reasoning |
| | sqlite-bound-parameters | planned | reasoning |
| | sqlite-atomic-transfer | planned | reasoning |
| sqlite-rows-relations | sqlite-typed-rows | runnable | algorithmChallenge, std-v1 |
| | sqlite-foreign-keys | planned | reasoning |
| | sqlite-upsert | runnable | algorithmChallenge, sqlite-v1 |
| sqlite-migrations | sqlite-migration-runner | planned | reasoning |
| | sqlite-migrate-v2 | runnable | algorithmChallenge, sqlite-v1 |
| sqlite-indexes | sqlite-query-plans | planned | reasoning |
| | sqlite-composite-index | runnable | algorithmChallenge, sqlite-v1 |
| | sqlite-keyset-pagination (1.1.0) | runnable | algorithmChallenge, sqlite-v1 |
| sqlite-queries (1.1.0) | sqlite-left-join | runnable | algorithmChallenge, sqlite-v1 |
| | sqlite-group-having | runnable | algorithmChallenge, sqlite-v1 |
| | sqlite-recursive-cte | runnable | algorithmChallenge, sqlite-v1 |
| | sqlite-window-functions | runnable | algorithmChallenge, sqlite-v1 |
| sqlite-app-features (1.1.0) | sqlite-views | planned | reasoning |
| | sqlite-triggers | runnable | algorithmChallenge, sqlite-v1 |
| | sqlite-json | runnable | algorithmChallenge, sqlite-v1 |
| | sqlite-full-text-search | runnable | algorithmChallenge, sqlite-v1 |

Every lesson has a complete worked Rust program (`examples/`), practice code
(`practice/` or the lab starter), a reading question, exactly two recall cards, three
trace steps, a transfer challenge and a generated lesson map (`media/`). Lessons that use
the device terminal include a "Terminal practice:" paragraph. The SQL inside every new
example was also run through `sql_runner.py` and returned what the Rust model prints.

## Device facts the prose relies on (crabrix-poc sources)

`Crabrix/Features/Compiler/ProjectWorkflowTools.swift` (`ProjectSQLDatabase`):
foreign keys ON; authorizer denies ATTACH, DETACH, every PRAGMA (including
table-valued `pragma_*` functions) and `load_extension`/`readfile`/`writefile`;
<= 64 statements per call, parameters only with exactly one statement, bind count must
equal the highest parameter number; <= 1000 rows, <= 64 KiB of result text; ~2 s /
10000 progress ticks; busy timeout 1000 ms; failed script rolls back; a call ending
inside a transaction is rolled back and reported; every non-NULL value is returned as
text. Database names: `^[A-Za-z0-9_-]+(\.(db|sqlite))?$`, <= 80 bytes, no directories.
The app links the system SQLite (`libsqlite3.tbd` in `project.yml`, deployment target
iOS 18.0); the terminal's `sqlite3` goes through the same `ProjectSQLDatabase`.

`Crabrix/Features/Compiler/ProjectTerminalSession.swift` (`runSQL`): `sqlite3 NAME 'SQL'`
and `sqlite3 NAME .read path.sql` only; other dot commands are refused; output is
tab-separated with a header row and `NULL`; `&&`, `|`, `;` outside quotes are refused.
`cargo run --database NAME -- args` and `cargo serve --database NAME` link the bridge.

`CompilerViewModel.swift`: graded sqlite-v1 runs get a fresh in-memory
`ProjectSQLDatabase()`. `RustLearningPath.swift` (`LessonHarnessNonce`): the single
`println!("PASS <id>");` literal in a caller is tokenised, so a solution that prints
the verdict and exits cannot pass.

The database browser (Data / Schema / SQL tabs, opened from the project's file list)
ships in the same release; the prose describes only those tabs, editing a row and
running SQL.

Observed with Apple's libsqlite3 3.54 through the host rules (sql_runner.py) and used in
the prose: `ALTER TABLE ... ADD COLUMN ... CHECK (...)` fails with `not authorized`
(SQLite validates it via an internal `pragma_quick_check`); `EXPLAIN QUERY PLAN` and
`ANALYZE` are allowed, and `sqlite3_stmt_readonly` is 1 for `EXPLAIN QUERY PLAN SELECT`;
with foreign keys ON, rebuilding a table referenced `ON DELETE CASCADE` silently
deletes the child rows; `INSERT OR REPLACE` cascades to such children too.

### Added in 1.1.0: what the new lessons rely on

Through the host rules (`sql_runner.py`, Apple libsqlite3 3.54.0):

* **FTS5 is unusable, FTS4 works.** `CREATE VIRTUAL TABLE … USING fts5` succeeds, but the
  first INSERT or MATCH fails with `authorization denied`: FTS5 prepares
  `PRAGMA main.data_version` internally and the authorizer denies it. FTS4 prepares
  `PRAGMA main.page_size`, gets `SQLITE_AUTH` and falls back to a default page size, so
  external-content FTS4 tables, the `rebuild` command, `snippet()` and
  `tokenize=unicode61` (case folding beyond ASCII, diacritics removed) all work. The
  iOS 26.5 simulator's `libsqlite3.dylib` (SQLite 3.51.0) contains both PRAGMA strings,
  `unicode61`, and the compile options `ENABLE_FTS4` and `ENABLE_FTS5`, so the device
  behaves the same. Hence the lab teaches FTS4 and the prose explains why.
* **VACUUM and VACUUM INTO are denied** (`authorization denied`): both attach a database
  internally. Backups with `VACUUM INTO` are therefore not taught.
* **WAL cannot be switched on** (PRAGMA is denied; the host sets `journal_mode=DELETE`),
  so WAL is taught as desktop reasoning in "Why SQLite" only.
* Recursive triggers are off (an AFTER UPDATE trigger that updates its own table ran
  once); `RETURNING` does not show values written by AFTER triggers.
* `json_each`, `->`/`->>`, `CHECK (json_valid(doc))` (error
  `CHECK constraint failed: json_valid(doc)`), an index on `doc ->> '$.customer.email'`
  (`SEARCH … (<expr>=?)`, but `SCAN` for the equivalent `json_extract` expression), and
  `ALTER TABLE … ADD COLUMN … GENERATED ALWAYS AS (…) VIRTUAL` all work; adding a STORED
  column fails with `cannot add a STORED column`.
* Row values: with `CREATE INDEX posts_by_created ON posts (created_at)` the next-page
  plan is `SEARCH posts USING INDEX posts_by_created ((created_at,rowid)<(?,?))` and the
  first page `SCAN posts USING INDEX posts_by_created`, without a temp B-tree; the
  `created_at < ?1 OR (created_at = ?1 AND id < ?2)` form also SEARCHes and passes the lab.
* Text bound for `HAVING count(…) >= ?1` never matches (INTEGER sorts before TEXT), so
  the group-having caller sends JSON numbers; the new callers bind typed values (`V::T`,
  `V::I`).
* An unguarded recursive CTE over a parent loop ends with `interrupted` after ~2 s.
* Views: `CREATE VIEW` does not check referenced tables or columns; writing to a view
  fails with `cannot modify … because it is a view`; INSTEAD OF triggers work;
  `RENAME COLUMN` rewrites view SQL, and only a view with a column list keeps its output
  names. Apple's 3.54.0 allowed a table rebuild while a view read the table (and a
  `DROP COLUMN` that left a view broken).

With rusqlite 0.43 `bundled` (SQLite 3.54.1, `measurements/rusqlite-behaviour`):
`recursive_triggers` defaults to 0; the same rebuild fails at the rename with
`error in view active_notes: no such table: main.notes` (hence "drop and recreate views
inside the migration"); `DROP COLUMN` of a column a view uses fails; a broken view makes
`RENAME COLUMN` fail; FTS5 is compiled in; `UPDATE … RETURNING version` returns 1 while
the AFTER trigger stored 2. Python 3's SQLite 3.50.4 with `PRAGMA recursive_triggers=ON`
confirmed that the reference trigger lab works with recursive triggers on and that
`AFTER UPDATE ON notes` without a column list fails with
`too many levels of trigger recursion`.

SQLite features used by the new lessons and the release that introduced them: window
functions 3.25, generated columns 3.31, RETURNING 3.35, STRICT 3.37, built-in JSON with
`->`/`->>` 3.38, RIGHT/FULL JOIN 3.39 (mentioned only). Nothing newer than 3.39 is used;
in particular `string_agg`, `concat`, ordered aggregates (3.44), JSONB (3.45) and
`percentile` (an option enabled on macOS but not in the iOS 26.5 library) are avoided.

## Lab contracts

* **sqlite-typed-rows** (std-v1): `note_from_row(&[Option<&str>]) -> Result<Note, String>`;
  NULL vs empty text, i64 range, `archived` only `"0"`/`"1"`, exact column count.
* **sqlite-upsert** (sqlite-v1): `save_setting_sql()`; one `ON CONFLICT (key) DO UPDATE`
  statement with a strictly-newer `WHERE` guard; rowid and `created_at` survive.
* **sqlite-migrate-v2** (sqlite-v1): `migration_for(current_version) -> Option<&str>`;
  rebuild `notes` v1 to v2 in one transaction that records version 2. The caller first
  blocks the version insert with a trigger (v1 must survive untouched), migrates and
  compares rows/versions/tables with oracles, checks eight invalid writes, restarts
  (no migration), then replays the script as a late second instance (nothing changes).
* **sqlite-composite-index** (sqlite-v1): `index_sql()`; plan before = `SCAN` + temp
  sort; after = `SEARCH ... (customer_id=? AND status=?)`, no `SCAN`/`TEMP B-TREE`;
  the per-customer count must `SEARCH ... (customer_id=?)`; exactly one index; results
  equal a `NOT INDEXED` oracle. Plan checks use substrings so wording differences
  between SQLite releases (the `notused` column, `TABLE` keyword) do not matter.

Added in 1.1.0 (all sqlite-v1; the callers share one prelude with typed parameters, and
`same()` now fails when either side returns `{"error"}`):

* **sqlite-keyset-pagination**: `first_page_sql()` (`?1` size) and `next_page_sql()`
  (`?1` created_at, `?2` id, `?3` size) over 250 posts, five per minute, ids not in time
  order, index on `created_at`. Page size 12 so page boundaries fall inside a minute. The
  caller follows the cursor parsed from each page's last row (a small JSON reader in the
  caller), requires the concatenation to equal a `NOT INDEXED` oracle, repeats after
  inserting newer posts and deleting an older one between pages 3 and 4, expects empty
  pages past the end, and checks both plans: no `TEMP B-TREE`, next page `SEARCH posts`
  without `SCAN`. Wrong: timestamp-only cursor, inclusive cursor, id-only cursor,
  `datetime()` sort that defeats the index.
* **sqlite-left-join**: `project_overview_sql()` (`?1` today) → `name, open_tasks,
  overdue, unassigned` per non-archived project. Literal oracles for two days, then a
  correlated-subquery oracle after mutations and for other days, finally an empty result
  with the same columns. Wrong: inner join, task filter in WHERE, `count(*)`,
  `= NULL`, `sum(t.assignee_id IS NULL)` counting the NULL-extended row.
* **sqlite-group-having**: `monthly_sales_sql()` (`?1` minimum distinct customers, JSON
  number) → `month, orders, customers, net_cents` for paid orders. Literal oracles for
  thresholds 1, 2, 3, then a per-month subquery oracle after more orders. Wrong:
  `count(customer_id)`, NULL refund in arithmetic, status filter in HAVING, threshold on
  `count(*)`.
* **sqlite-recursive-cte**: `subtree_sql()` (`?1` id) → `id, depth, path` ordered by
  path; fixture includes a three-category parent loop. Wrong: no loop guard
  (`interrupted`), depth limit (repeats), walking up, reversed path.
* **sqlite-window-functions**: `running_balance_sql()` (balance per account in
  `(day, id)` order) and `top_expenses_sql()` (`rank()` positions 1–2). Literal oracles,
  then correlated-subquery oracles after a back-dated entry and new ties. Wrong: default
  frame with `ORDER BY day`, no partition, `dense_rank()`, `row_number()`.
* **sqlite-triggers**: `triggers_sql()` for `notes`/`note_history`. Timestamps are
  checked against a mark taken just before each statement; `mark()` first waits until
  SQLite's clock is past every stored `updated_at`, so the check holds even when calls
  take less than a millisecond on the device. Wrong: trigger on every UPDATE, no WHEN
  guard, NEW values in history, title-only trigger, no delete history.
* **sqlite-json**: `sku_totals_sql()`, `orders_with_sku_sql()` (`?1` sku) and
  `email_index_sql()`; exactly one index and a `SEARCH … <expr>=?` plan for
  `doc ->> '$.customer.email' = ?1`. Wrong: `->` keeps quotes, LIKE on the document,
  missing `qty` default, index on `json_extract(…)`.
* **sqlite-full-text-search**: `search_setup_sql()` (FTS4 external content,
  `tokenize=unicode61`, four triggers, `rebuild`), `search_sql()` and the pure-Rust
  `match_expression(&str) -> Option<String>`. The caller also queries `notes_fts`
  without the join, so stale index entries are visible. Wrong: no rebuild, delete
  triggers AFTER the change, simple tokenizer, whitespace split, whole words,
  OR-joined words.

## Measurements quoted in "Why SQLite"

Supplied with the task, recorded 1 December 2026 on this Apple M4 Mac and quoted
unchanged: rusqlite 0.43 `bundled` (SQLite 3.54.1) program that opens a database,
creates a table and inserts a row, release build 2,300,368 bytes (2.19 MiB) against
435,056 bytes (0.41 MiB) for an empty Rust program; max RSS ≈3.2 MiB against 1.8 MiB;
an idle `postgres:17-alpine` container 21.6 MiB across 6 processes (docker stats,
excluding the Docker VM).

Measured for this revision (`measurements/rust-sqlite-throughput`, results and method in
`measurements/results-2026-12-01.json`): rusqlite 0.43.0 bundled (SQLite 3.54.1), rustc
1.99.0, macOS 27.2, files under `/tmp` on the internal SSD. 10,000 inserts through one
prepared statement, seven consecutive runs, medians: one autocommit transaction per row
(rollback journal, synchronous=FULL) 3,921 rows/s; all rows in one transaction
4,729,530 rows/s; autocommit in WAL with synchronous=NORMAL 145,905 rows/s. Point
lookup by email among 100,000 rows: 1,181.5 µs without an index, 3.76 µs with one. The
lesson rounds these (about 3,900, 4.7 million, 146,000 rows per second; 1.2 ms and
3.8 µs). They are desktop numbers; the device host cannot switch journal modes.

## Files

* `content_a.py`, `content_b.py` - lessons of 1.0.0; `content_c.py` - "Why SQLite",
  keyset pagination and the queries unit; `content_d.py` - the app-features unit.
* `examples/`, `practice/` - Rust code.
* `harnesses/` - private verification callers (copied verbatim to `verificationSource`).
* `starters/`, `solutions/`, `wrong/<lab>--<name>.rs` - starter, reference, regressions.
* `sql_runner.py` - ctypes port of the device host over Apple's libsqlite3.
* `measurements/` - the benchmark and behaviour programs (Cargo projects without
  `target/`) and their recorded results.
* `author.py` - writes `courses/sqlite`, renders lesson maps with
  `tools/complete_lesson_illustrations.render_rust`, refreshes digests.
* `verify.py` - writes `verification.json` (see below).

## Reproduce

```sh
python3 editorial/tokio_sqlite_axum_20261130/sqlite/author.py
python3 tools/recompute_digests.py sqlite
python3 editorial/tokio_sqlite_axum_20261130/sqlite/verify.py
python3 tools/coursepack.py validate --courses courses/ --schema schemas/
python3 -m unittest discover -s tests
python3 tools/coursepack.py build --courses courses/ --out /tmp/sqlite-build --deterministic
```

`verify.py` compiles each private caller with rustc (edition 2024) together with the
reference, the unchanged starter, every `wrong/` variant, a forged verdict (prints PASS,
then runs a wrong body) and a forged exit (prints PASS, then `exit(0)`); it instruments
the caller exactly like `LessonHarnessNonce`. Each graded run starts with a fresh
database file. It also builds caller+reference and caller+starter for wasm32-wasip1 and
checks the module imports (SQL labs: exactly `crabrix_sql.crabrix_sql_query
(i32, i32, i32, i32) -> (i32)`; the std lab: none), and compiles every exampleCode and
practiceCode and runs every exampleCode. For 1.1.0 it reports 12 labs, 99 graded
variants (12 references, 12 starters, 51 wrong variants, 24 forged), 24 wasm builds and
21 lesson programs, all as expected.

## Not covered here

Execution inside WasmKit on iOS with the shipped compiler and host (the app's test
suite), the SQLite version that iOS 18 ships (plans, the ADD COLUMN/CHECK behaviour and
the view/rebuild behaviour were observed on Apple's macOS libsqlite3 3.54; the FTS facts
were also checked in the iOS 26.5 simulator library's strings, not executed), and the
database browser UI itself. The hard-coded academy lesson count in `tests/`
(`test_coursepack.py`, `test_editorial_quality.py`, `test_recall_questions.py`) and in
`tools/complete_lesson_illustrations.py` is 833 and now sees 843 lessons; it was
intentionally not edited. With 843 patched into a temporary copy, those three tests pass.
