# SQLite for Your App (course id `sqlite`)

A practical course for Crabrix 1.1.8+ (`workflow-terminal-v1`). Rust runs on the device
as wasm32-wasip1 in WasmKit; SQL goes through the app's host bridge
(`crabrix_sql.crabrix_sql_query`, JSON `{sql, params, readOnly}` in,
`{columns, rows, changes}` or `{error}` out), not through a Rust SQLite crate.
The course builds on the four `route-sql` labs in Cargo & Real Projects (they are linked
from `depth.connections`, not copied) and adds two graded labs that were requested
explicitly: a v1 to v2 migration that keeps every row, and a composite index proven
with `EXPLAIN QUERY PLAN`.

## Structure: 11 lessons, 4 units, 4 graded labs

| Unit | Lesson | Kind | Check |
|---|---|---|---|
| sqlite-foundations | sqlite-app-database | planned | reasoning |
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

Every lesson has a complete worked Rust program (`examples/`), practice code
(`practice/` or the lab starter), a reading question, exactly two recall cards, three
trace steps, a transfer challenge and a generated lesson map (`media/`). Lessons that use
the device terminal include a "Terminal practice:" paragraph.

## Device facts the prose relies on (crabrix-poc sources)

`Crabrix/Features/Compiler/ProjectWorkflowTools.swift` (`ProjectSQLDatabase`):
foreign keys ON; authorizer denies ATTACH, DETACH, every PRAGMA (including
table-valued `pragma_*` functions) and `load_extension`/`readfile`/`writefile`;
<= 64 statements per call, parameters only with exactly one statement, bind count must
equal the highest parameter number; <= 1000 rows, <= 64 KiB of result text; ~2 s /
10000 progress ticks; busy timeout 1000 ms; failed script rolls back; a call ending
inside a transaction is rolled back and reported; every non-NULL value is returned as
text. Database names: `^[A-Za-z0-9_-]+(\.(db|sqlite))?$`, <= 80 bytes, no directories.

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

## Files

* `content_a.py`, `content_b.py` - lesson prose; `examples/`, `practice/` - Rust code.
* `harnesses/` - private verification callers (copied verbatim to `verificationSource`).
* `starters/`, `solutions/`, `wrong/<lab>--<name>.rs` - starter, reference, regressions.
* `sql_runner.py` - ctypes port of the device host over Apple's libsqlite3.
* `author.py` - writes `courses/sqlite`, renders lesson maps with
  `tools/complete_lesson_illustrations.render_rust`, refreshes digests.
* `verify.py` - writes `verification.json` (see below).

## Reproduce

```sh
python3 editorial/tokio_sqlite_axum_20261130/sqlite/author.py
python3 editorial/tokio_sqlite_axum_20261130/sqlite/verify.py
python3 tools/coursepack.py validate --courses courses/ --schema schemas/
python3 -m unittest discover -s tests
python3 tools/coursepack.py build --courses courses/ --out /tmp/sqlite-dist --deterministic
```

`verify.py` compiles each private caller with rustc (edition 2024) together with the
reference, the unchanged starter, every `wrong/` variant, a forged verdict (prints PASS,
then runs a wrong body) and a forged exit (prints PASS, then `exit(0)`); it instruments
the caller exactly like `LessonHarnessNonce`. Each graded run starts with a fresh
database file. It also builds caller+reference and caller+starter for wasm32-wasip1 and
checks the module imports (SQL labs: exactly `crabrix_sql.crabrix_sql_query
(i32, i32, i32, i32) -> (i32)`; the std lab: none), and compiles every exampleCode and
practiceCode and runs every exampleCode.

## Not covered here

Execution inside WasmKit on iOS with the shipped compiler and host (the app's test
suite), the SQLite version that iOS 18 ships (plans and the ADD COLUMN/CHECK behaviour
were observed on Apple's macOS libsqlite3 3.54), and the database browser UI itself.
The hard-coded 799-lesson assertions in `tests/` and in
`tools/complete_lesson_illustrations.py` now see 810 lessons and were intentionally not
edited.
