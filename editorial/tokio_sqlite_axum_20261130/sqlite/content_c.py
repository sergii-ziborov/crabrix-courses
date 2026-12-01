"""Lessons added in 1.1.0: "Why SQLite", keyset pagination and the queries unit.

Code lives in examples/, practice/ and the lab folders. The measured numbers in
"Why SQLite" are recorded with their method in measurements/ and in SPEC.md.
"""

from content_a import LAB_NOTE, P

PROJECTS = ("projects (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, archived INTEGER NOT NULL DEFAULT 0)")
TASKS = ("tasks (id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects (id), title TEXT NOT NULL, "
         "done INTEGER NOT NULL DEFAULT 0, due TEXT, assignee_id INTEGER REFERENCES people (id))")
ORDERS = ("orders (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL, placed_at TEXT NOT NULL, "
          "status TEXT NOT NULL CHECK (status IN ('paid', 'cancelled')), total_cents INTEGER NOT NULL, "
          "refunded_cents INTEGER)")
CATEGORIES = "categories (id INTEGER PRIMARY KEY, parent_id INTEGER REFERENCES categories (id), name TEXT NOT NULL)"
ENTRIES = "entries (id INTEGER PRIMARY KEY, account TEXT NOT NULL, day TEXT NOT NULL, cents INTEGER NOT NULL)"
POSTS = "posts (id INTEGER PRIMARY KEY, created_at TEXT NOT NULL, title TEXT NOT NULL)"

WHY_SQLITE = {
    "id": "sqlite-why-sqlite",
    "unit": "sqlite-foundations",
    "title": "Why SQLite",
    "concept": "A library inside your program, one writer with many readers, and when a server database fits better",
    "minutes": 20,
    "summary": "SQLite runs inside your program and keeps a whole database in one file: small, fast for one app, easy to copy, and limited to one writer at a time.",
    "rule": "Choose SQLite when one app on one machine owns its data; choose a server database such as PostgreSQL when several machines write at once or other programs must reach the data over a network. The SQL you learn here carries over to both.",
    "explanation": P(
        '''PostgreSQL and MySQL are servers. They run as their own processes, own the database files, and your program sends SQL to them over a socket, as one client among many. SQLite is a library. The database engine is compiled into your program, a query is an ordinary function call in your own process, and the database is one file on disk, accompanied while it works by a `-journal` file or, in WAL mode, by `-wal` and `-shm` files. There is nothing to install, start, configure or keep running, and copying the closed file copies the whole database. That is why SQLite ships inside phones, browsers and desktop apps.''',
        '''Measured on an Apple M4 Mac on 1 December 2026: a release build of a Rust program that opens a database with rusqlite 0.43 (which compiles SQLite 3.54.1 into the binary), creates a table and inserts a row is 2.19 MiB, while an empty Rust program is 0.41 MiB. The whole database engine adds about 1.8 MiB (1.9 MB). That run peaks at about 3.2 MiB of memory against 1.8 MiB for the empty program. An idle `postgres:17-alpine` container, before any client connects, uses 21.6 MiB across 6 processes, as reported by `docker stats` without Docker's own virtual machine.''',
        '''The price of living in one file is concurrency. Any number of connections can read, but only one can write at a time. In the default rollback-journal mode a writer also keeps readers out while it commits. In WAL (write-ahead log) mode, readers keep reading the last committed state while one writer appends to the `-wal` file, which suits an app with one writer and a few readers. A second writer still waits; when its busy timeout runs out it gets `database is locked`. WAL needs every process on the same machine, because they share memory through the `-shm` file, so a database on a network drive is a bad idea. The Crabrix host keeps the rollback journal, waits up to one second for a lock and does not let you send PRAGMA, so on the device your program, the terminal and the database browser simply take turns.''',
        '''Each commit waits until the data is safely on disk, and that wait dominates small writes. In the same setup, 10,000 inserts that each committed on their own ran at about 3,900 rows per second (255 µs per row, median of seven runs). The same inserts inside one transaction ran at about 4.7 million rows per second, and WAL with `synchronous=NORMAL` lifted the one-commit-per-row case to about 146,000 rows per second. An index matters just as much: finding one row among 100,000 by an unindexed email took about 1.2 ms, and about 3.8 µs with an index. The lessons on transactions and indexes turn these numbers into habits.''',
        '''Move to a server database when the shape of the system demands it, not because SQLite feels small. The clear signals: several machines, such as two API servers behind a load balancer, write the same data; programs other than yours must reach the data over a network; many users write at the same moment for long stretches; or you need what a server adds, such as roles and permissions per user, replication and failover. A phone app, a desktop tool, a command-line program and a website served by one machine with modest write traffic are all good SQLite territory.''',
        '''The SQL carries over. `SELECT`, joins, `GROUP BY`, CTEs, window functions, `INSERT … ON CONFLICT DO UPDATE` and `RETURNING` read the same in PostgreSQL. The differences sit at the edges: PostgreSQL writes parameters as `$1` instead of `?1`, enforces column types strictly where SQLite converts values unless a table is `STRICT`, has real `boolean` and `timestamptz` types where SQLite stores 0/1 and ISO-8601 text, and reads JSON with `doc ->> 'sku'` where SQLite also accepts the path `'$.sku'`.''',
        '''In Rust on a desktop, rusqlite is the thin, synchronous wrapper used for the measurements above. sqlx is asynchronous, keeps a pool of connections and can check queries against a real schema at compile time with its `query!` macros, for SQLite, PostgreSQL and MySQL. ORMs such as Diesel and SeaORM build SQL from Rust code. This course writes SQL directly, for two reasons. On the device your Rust program runs as WebAssembly inside the app and reaches the app's own SQLite through the Crabrix host bridge instead of linking a copy, so no crate stands between you and the database. And the SQL you write here is what rusqlite and sqlx send unchanged and what an ORM generates for you; constraints, transactions and query plans matter whichever of them writes it.''',
        '''Terminal practice: Run `sqlite3 app.db "SELECT sqlite_version()"` to see which SQLite your device runs, then `sqlite3 app.db "CREATE TABLE IF NOT EXISTS t (x)"` and open `app.db` from the project's file list: the whole database is that one file. Finish `choose` in the practice code for three apps you know and write down which signal decided each answer.''',
    ),
    "exampleCaption": "Measured: what SQLite adds to a Rust program, an idle PostgreSQL server for comparison, and the cost of one commit per row.",
    "task": "Finish `choose` in `practiceCode`: return SQLite or PostgreSQL for each app and name the deciding signal (several writing machines, network access by other programs, sustained concurrent writes). Add two apps of your own, then run `sqlite3 app.db \"SELECT sqlite_version()\"` in the terminal and note the version.",
    "success": "Every app gets a database and a reason taken from the lesson: the habit tracker and the team wiki stay on SQLite, the shop API on three servers moves to PostgreSQL, and your own apps follow the same rules.",
    "question": "Two API servers behind a load balancer both write orders to the same database. Which choice fits?",
    "answers": [
        "SQLite on a network drive both servers mount",
        "One SQLite file per server, merged every night",
        "A server database such as PostgreSQL that both servers connect to",
        "SQLite in WAL mode, because WAL allows several writers",
    ],
    "correctAnswer": 2,
    "feedback": "Several machines write the same data, which is the clearest signal for a server database. WAL still allows one writer at a time and needs every process on one machine, so a shared network drive does not fix it.",
    "recall": [
        {"question": "What does WAL mode change for readers and writers, and what does it not change?",
         "answer": "Readers keep reading the last committed state while one writer works, instead of waiting for its commit. It does not allow two writers at once, and every process must run on the same machine, because they share memory through the `-shm` file."},
        {"question": "Why did 10,000 inserts run about a thousand times faster inside one transaction than with one commit per row?",
         "answer": "Every commit waits until the data is safely on disk. With autocommit that wait happens 10,000 times; inside one transaction it happens once, and each insert is only work in memory until the commit."},
    ],
    "misconception": "“SQLite is a toy for prototypes; a real app needs a database server.”",
    "correction": "SQLite is a full SQL database built for one app on one machine, and it ships inside phones, browsers and desktop apps. A server database is the right tool when several machines or programs write to the data, not when an app becomes serious.",
    "traceSteps": [
        {"title": "Open", "detail": "rusqlite opens `app.db` with a function call inside the process; no server is started, and the engine adds about 1.8 MiB to the binary."},
        {"title": "Write", "detail": "One writer holds the lock and commits; in WAL mode readers keep reading the last committed state meanwhile."},
        {"title": "Decide", "detail": "One app on one machine stays on SQLite; several writing machines or network clients move to PostgreSQL with the same SQL."},
    ],
    "transferChallenge": "Take an app you have built or used and list every program that writes its data and where each one runs. Decide SQLite or PostgreSQL, and write down the one change to the system that would flip your answer.",
    "connections": [
        {"direction": "next", "title": "Your App's Database in Crabrix", "concept": "One SQLite file, reached from the terminal, your program and the database browser"},
    ],
    "resources": [
        {"title": "Appropriate uses for SQLite", "url": "https://www.sqlite.org/whentouse.html"},
        {"title": "Write-ahead logging", "url": "https://www.sqlite.org/wal.html"},
        {"title": "SQLite is serverless", "url": "https://www.sqlite.org/serverless.html"},
    ],
}

KEYSET = {
    "id": "sqlite-keyset-pagination",
    "unit": "sqlite-indexes",
    "title": "Page with a Cursor, Not OFFSET",
    "concept": "Keyset pagination with a row-value comparison, a unique tiebreaker and an index that delivers the order",
    "minutes": 30,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn first_page_sql", "pub fn next_page_sql"],
        "cases": [
            ("visible", "first_page_sql with ?1 = 12 on 250 posts, five per minute", "the 12 newest posts, newest first, ties by id descending"),
            ("semantic", "follow next_page_sql from the last row of each page", "all 250 posts exactly once, in the screen's order"),
            ("boundary", "a page boundary inside a minute that has five posts", "no post of that minute is skipped or repeated"),
            ("adversarial", "three new posts arrive and one older post is deleted between page 3 and page 4", "the remaining pages continue without repeats or gaps"),
            ("semantic", "EXPLAIN QUERY PLAN of both queries", "no TEMP B-TREE; the next page SEARCHes posts_by_created"),
        ],
    },
    "summary": "Ask for the next page with the sort key of the last row you showed, `WHERE (created_at, id) < (?1, ?2)`, instead of skipping rows with `OFFSET`; every page then costs the same and stays stable while rows are added.",
    "rule": "Order by the screen's sort column plus a unique tiebreaker, remember both values of the last row as the cursor, ask for rows strictly after it with a row-value comparison in the same order, and let an index deliver that order.",
    "explanation": P(
        '''A feed shows the newest posts first, 20 at a time. The obvious query, `ORDER BY created_at DESC LIMIT 20 OFFSET 40`, has two problems. `OFFSET 40` does not jump anywhere: SQLite produces the first 40 rows and throws them away, so page 50 reads 1,000 rows to show 20. Worse, the page is defined by position. When a new post arrives while someone is reading, every row moves one place down, and the next page starts with the post they have just seen. A deleted post makes one row slip past unseen.''',
        '''Keyset pagination, also called cursor pagination, defines a page by where the last one ended. The screen keeps the sort key of the last row it showed and asks for rows strictly after it: `WHERE (created_at, id) < (?1, ?2) ORDER BY created_at DESC, id DESC LIMIT ?3`. New posts sort before the cursor and never push old ones forward, and a deleted row simply does not come back. The first page has no cursor, so it is the same query without the `WHERE`.''',
        '''The tiebreaker is not optional. Five posts can share one `created_at`. With `WHERE created_at < ?1` alone, a page that ends in the middle of those five skips the rest of them, and `<=` repeats the ones already shown. Adding the unique `id` to the ORDER BY makes the order total, and the cursor must compare the same two columns in the same direction. `(created_at, id) < (?1, ?2)` is a row value: it compares `created_at` first and `id` only when the times are equal, exactly like a tuple comparison in Rust. The longer form `created_at < ?1 OR (created_at = ?1 AND id < ?2)` means the same thing.''',
        '''Make the index do the ordering. An index on `(created_at)` also stores each row's rowid, and `id INTEGER PRIMARY KEY` is the rowid, so its entries are already sorted by `(created_at, id)`. `EXPLAIN QUERY PLAN` then shows `SEARCH posts USING INDEX posts_by_created ((created_at,rowid)<(?,?))` for a later page and `SCAN posts USING INDEX posts_by_created` for the first one: SQLite walks the index backwards from the cursor and stops after `LIMIT` rows, without a `USE TEMP B-TREE FOR ORDER BY`. Sorting by an expression such as `datetime(created_at)` gives the same rows but defeats the index, and the plan shows a full scan and a sort again.''',
        '''Send each value with its real type. The cursor's `created_at` is text and its `id` and the page size are JSON numbers. A cursor is also something you can hand to a client, for example as an opaque `next` token in an API response, and the server decodes it back into the two values. Keyset pagination cannot jump to page 37, which is rarely what a feed or a search result needs anyway.''',
        '''Terminal practice: Build the lab's `posts` table in `feed.db` with the `WITH RECURSIVE` insert from the task, add the index and run the first page with literal values. Take `created_at` and `id` of its last row, run the next page with them, and compare with `LIMIT 12 OFFSET 12`. Then insert a post with a newer time and run both second-page queries again.''',
        LAB_NOTE,
    ),
    "exampleCaption": "A new post arrives between two page loads: the OFFSET page repeats the last post of page one, while the cursor page continues where it stopped.",
    "task": f"In `solution.rs`, return two SELECT statements for `{POSTS}` with `CREATE INDEX posts_by_created ON posts (created_at)`. Both return `id, created_at, title`, newest first, and among equal `created_at` the higher `id` first. `first_page_sql` takes `?1`, the page size. `next_page_sql` takes `?1` and `?2`, the `created_at` and `id` of the last row on the previous page, and `?3`, the page size, and returns the rows strictly after that row in the same order. Neither plan may contain `TEMP B-TREE`, and the next page must `SEARCH` the index. The private caller fills the table with `WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 250) INSERT INTO posts SELECT i, printf('2026-03-01T10:%02d:00Z', (i * 37) % 50), 'post ' || i FROM n`.",
    "success": "The private caller reads all 250 posts 12 at a time and gets each exactly once in order, keeps paging correctly after new posts arrive and an older one is deleted, gets empty pages after the end, and finds no sort in either plan.",
    "question": "The screen shows posts ordered by `created_at DESC, id DESC`, and the last row on the page has `created_at = '2026-03-01T10:20:00Z'` and `id = 102`. Which condition selects the next page?",
    "answers": [
        "`WHERE created_at < '2026-03-01T10:20:00Z'`",
        "`WHERE (created_at, id) < ('2026-03-01T10:20:00Z', 102)`",
        "`WHERE id < 102`",
        "`WHERE (created_at, id) <= ('2026-03-01T10:20:00Z', 102)`",
    ],
    "correctAnswer": 1,
    "feedback": "The cursor compares the same columns as the ORDER BY, in the same direction, and strictly. The time alone skips other posts of the same minute, the id alone ignores the time order, and `<=` repeats the last row.",
    "recall": [
        {"question": "Why does `LIMIT 20 OFFSET 1000` get slower as the user scrolls, while the cursor query does not?",
         "answer": "OFFSET is not a jump: SQLite produces the 1,000 skipped rows and throws them away. The cursor query searches the index for the cursor position and reads only the 20 rows it returns."},
        {"question": "What goes wrong with this next-page query when five posts share a `created_at`?",
         "code": "SELECT id, created_at, title FROM posts\nWHERE created_at < ?1\nORDER BY created_at DESC, id DESC LIMIT ?3",
         "answer": "A page that ends in the middle of those five posts skips the rest of them, because they are not strictly older than the cursor time. Compare `(created_at, id) < (?1, ?2)` so the unique id breaks the tie."},
    ],
    "misconception": "“A page is the next `LIMIT` rows after `OFFSET` n; that is what pagination means.”",
    "correction": "OFFSET defines a page by position, which costs reading every skipped row and shifts when rows are added or deleted. A cursor defines it by the last row shown, which an index can find directly.",
    "traceSteps": [
        {"title": "First page", "detail": "`ORDER BY created_at DESC, id DESC LIMIT 12` walks `posts_by_created` backwards and stops after 12 entries."},
        {"title": "Remember the cursor", "detail": "The last row's `created_at` and `id` become `?1` and `?2` of the next request."},
        {"title": "Continue", "detail": "`(created_at, id) < (?1, ?2)` searches the index at the cursor, so new posts and deletions elsewhere do not move the page."},
    ],
    "transferChallenge": "Your feed gains a filter `WHERE author_id = ?4`. Choose the index that keeps both pages free of a sort, write the next-page query, and check the plan in the terminal.",
    "connections": [
        {"direction": "previous", "title": "Choose a Composite Index", "concept": "Equality columns first, then the sort column"},
        {"direction": "previous", "title": "Query the Right Rows in a Stable Order", "concept": "Filter, join and order by the intended relationship"},
        {"direction": "next", "title": "LEFT JOIN, NULL and Counting Nothing", "concept": "Keep rows without matches and count only what exists"},
    ],
    "resources": [
        {"title": "Row values", "url": "https://www.sqlite.org/rowvalue.html"},
        {"title": "SELECT: LIMIT and OFFSET", "url": "https://www.sqlite.org/lang_select.html"},
    ],
}

LEFT_JOIN = {
    "id": "sqlite-left-join",
    "unit": "sqlite-queries",
    "title": "LEFT JOIN, NULL and Counting Nothing",
    "concept": "Keep rows without matches, filter in ON or WHERE on purpose, and count only what exists",
    "minutes": 30,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn project_overview_sql"],
        "cases": [
            ("visible", "project_overview_sql with ?1 = '2026-03-10'", "Garden 2 1 1, Move house 0 0 0, Novel 0 0 0, Taxes 3 1 1"),
            ("semantic", "a project whose tasks are all done and one with no tasks", "both listed with 0 in every count"),
            ("boundary", "a task due on ?1 and a task without a due date", "neither is overdue"),
            ("semantic", "an archived project with open tasks", "not listed"),
            ("adversarial", "new projects and tasks, other days, then every project archived", "equal to a correlated-subquery oracle; finally no rows"),
        ],
    },
    "summary": "A `LEFT JOIN` keeps every row of the left table and fills the right side with NULL when nothing matches; where you put a condition and what you count decide whether those rows survive and show 0.",
    "rule": "Put conditions on the optional table in the `ON` clause, keep `WHERE` for the preserved table, count a column of the optional table instead of `count(*)`, and test for missing values with `IS NULL`, never `= NULL`.",
    "explanation": P(
        '''An overview screen lists every project with its number of open tasks. `JOIN tasks` (an inner join) returns only pairs that match, so a new project without tasks disappears from the screen. `LEFT JOIN tasks AS t ON t.project_id = p.id` keeps every project: a project with three tasks gives three rows, and a project with none gives one row in which every column of `t` is NULL. `RIGHT JOIN` and `FULL JOIN` exist too (SQLite 3.39 and newer), but writing the table you want to keep on the left reads best.''',
        '''Where a condition goes matters. In `ON t.project_id = p.id AND t.done = 0` the condition decides which tasks join; a project whose tasks are all done still keeps its NULL-filled row. The same condition in `WHERE t.done = 0` runs after the join and removes rows, and the NULL-filled rows fail it, because `NULL = 0` is not true: the LEFT JOIN silently turns into an inner join and both the finished project and the empty project vanish. Conditions on the preserved table, such as `p.archived = 0`, belong in `WHERE`.''',
        '''Counting needs the same care. `count(*)` counts rows, and the NULL-filled row is a row, so an empty project reports 1. `count(t.id)` counts non-NULL values and reports 0. The trap returns in derived counts: in `sum(t.assignee_id IS NULL)` the missing task's `assignee_id` is NULL too, so the empty project reports one unassigned task. `count(CASE WHEN t.assignee_id IS NULL THEN t.id END)` counts only real tasks. `sum()` over nothing is NULL rather than 0, while `count()` always returns a number, which makes `count(CASE …)` the safer building block.''',
        '''NULL means unknown, and comparing with it gives NULL, which `WHERE` and `CASE` treat as not true. `assignee_id = NULL` is never true, not even for a NULL `assignee_id`; write `IS NULL`, or `IS` and `IS NOT` to compare two values that may be NULL. A task without a due date is not overdue: `due < ?1` is NULL for it, so the CASE skips it, which is the behaviour you want here. `NOT IN` has the classic trap: `x NOT IN (SELECT y …)` is never true once the subquery returns a NULL, so prefer `NOT EXISTS`.''',
        '''Group by the key of the preserved table, `GROUP BY p.id`, so two projects that share a name would still be two rows, and order the result explicitly. A report like this is also easy to check in a second way: the lab's caller compares your join with the same numbers computed by correlated subqueries, one per column.''',
        '''Terminal practice: Create the lab's three tables in `app.db`, insert the projects and tasks from the task, and run your query with `'2026-03-10'` in place of `?1`. Move `t.done = 0` from ON to WHERE and watch two projects disappear, then replace `count(t.id)` with `count(*)` and read the counts of the empty project.''',
        LAB_NOTE,
    ),
    "exampleCaption": "Authors joined to their published books: the author without books keeps one NULL row, which `count(*)` counts and `count(b.id)` does not.",
    "task": f"In `solution.rs`, return one SELECT for `people (id INTEGER PRIMARY KEY, name TEXT NOT NULL)`, `{PROJECTS}` and `{TASKS}`. `?1` is today as `YYYY-MM-DD` text. Return one row per project with `archived = 0`, including projects without tasks, ordered by `name`, with the columns `name`; `open_tasks`, the number of its tasks with `done = 0`; `overdue`, the open tasks whose `due` is before `?1` (a NULL `due` is never overdue); and `unassigned`, the open tasks whose `assignee_id` is NULL. Every count is 0, not NULL, when nothing qualifies. The fixture has the projects Garden, Move house (all tasks done), Novel (no tasks), Old site (archived) and Taxes.",
    "success": "The private caller compares your rows with literal results for two days and with a correlated-subquery oracle after adding projects and tasks, for days before, on and after due dates, and expects an empty result with the right columns when every project is archived.",
    "question": "`SELECT p.name, count(t.id) FROM projects p LEFT JOIN tasks t ON t.project_id = p.id WHERE t.done = 0 GROUP BY p.id` runs on a project whose tasks are all done and a project without tasks. What happens to those two projects?",
    "answers": [
        "Both appear with a count of 0",
        "Both appear with a count of 1",
        "Only the project without tasks appears",
        "Neither appears, because `WHERE t.done = 0` removes their rows after the join",
    ],
    "correctAnswer": 3,
    "feedback": "WHERE runs after the join. The finished project's rows have `done = 1` and the empty project's row has `done` NULL, so both fail the test. Move the condition into ON to keep them with a count of 0.",
    "recall": [
        {"question": "Why does `count(*)` report 1 for a project without tasks after `LEFT JOIN tasks`, and what do you count instead?",
         "answer": "The LEFT JOIN keeps the project as one row whose task columns are all NULL, and `count(*)` counts rows. `count(t.id)` counts only non-NULL task ids, so it reports 0."},
        {"question": "What does this return for tasks whose `assignee_id` is NULL?",
         "code": "SELECT count(*) FROM tasks WHERE assignee_id = NULL;",
         "answer": "0. Comparing anything with NULL gives NULL, which WHERE treats as not true, so no row matches, NULL or not. Write `assignee_id IS NULL`."},
    ],
    "misconception": "“A LEFT JOIN always keeps every row of the left table, whatever else the query says.”",
    "correction": "It keeps them through the join. A WHERE condition on the right table's columns runs afterwards, rejects the NULL-filled rows and turns the query into an inner join.",
    "traceSteps": [
        {"title": "Join", "detail": "Novel has no open task, so it gets one row whose `t.id`, `t.due` and `t.assignee_id` are NULL."},
        {"title": "Filter", "detail": "`p.archived = 0` in WHERE removes Old site; `t.done = 0` in ON only decides which tasks join."},
        {"title": "Count", "detail": "`count(t.id)` gives Novel 0, and `count(CASE WHEN t.assignee_id IS NULL THEN t.id END)` ignores its NULL row."},
    ],
    "transferChallenge": "Add a `last_activity` column: the latest `due` among a project's open tasks, or the text `none` when it has no open task with a due date. Check it for Garden, Novel and Taxes.",
    "connections": [
        {"direction": "previous", "title": "Page with a Cursor, Not OFFSET", "concept": "Keyset pagination with a unique tiebreaker"},
        {"direction": "previous", "title": "Foreign Keys and ON DELETE", "concept": "REFERENCES, CASCADE, SET NULL and RESTRICT"},
        {"direction": "next", "title": "GROUP BY, HAVING and Aggregates", "concept": "Filter rows with WHERE and groups with HAVING"},
    ],
    "resources": [
        {"title": "SELECT and joins", "url": "https://www.sqlite.org/lang_select.html"},
        {"title": "NULL handling in SQLite", "url": "https://www.sqlite.org/nulls.html"},
    ],
}

GROUP_HAVING = {
    "id": "sqlite-group-having",
    "unit": "sqlite-queries",
    "title": "GROUP BY, HAVING and Aggregates",
    "concept": "WHERE filters rows, HAVING filters groups, and aggregates skip NULL",
    "minutes": 25,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn monthly_sales_sql"],
        "cases": [
            ("visible", "monthly_sales_sql with ?1 = 1", "2026-01 3 2 3000, 2026-02 1 1 700, 2026-03 2 1 900"),
            ("semantic", "?1 = 2", "only 2026-01, because March has two orders from one customer"),
            ("boundary", "?1 = 3", "no rows, with the four columns"),
            ("semantic", "a refund of NULL next to a refund of 500", "NULL counts as nothing refunded"),
            ("adversarial", "more months, cancelled-only months and full refunds", "equal to a per-month subquery oracle for ?1 = 1, 2 and 3"),
        ],
    },
    "summary": "`GROUP BY` turns rows into groups and aggregates such as `count`, `sum` and `count(DISTINCT …)` summarise each group; `WHERE` decides which rows enter, `HAVING` which groups come out.",
    "rule": "Filter rows in `WHERE` before grouping and groups in `HAVING` after it, select only grouped columns and aggregates, count distinct things with `count(DISTINCT …)`, and replace NULL with `coalesce` before arithmetic inside an aggregate.",
    "explanation": P(
        '''A monthly sales report turns many orders into one row per month. `GROUP BY substr(placed_at, 1, 7)` puts all orders of `2026-01` into one group, and each aggregate reduces a group to one value: `count(*)` counts its rows, `count(DISTINCT customer_id)` its different customers and `sum(…)` adds a column. SQLite runs the clauses in a fixed order: `FROM` and `WHERE` choose rows, `GROUP BY` forms groups, `HAVING` keeps or drops whole groups, then `SELECT` computes the output and `ORDER BY` sorts it. Never rely on the order of groups; say `ORDER BY month`.''',
        '''That order explains the two filters. Cancelled orders must not count at all, so `status = 'paid'` belongs in `WHERE`, before any group exists. "Months with at least two customers" is a fact about a finished group, so it belongs in `HAVING count(DISTINCT customer_id) >= ?1`. An aggregate in `WHERE` is an error (`misuse of aggregate: count()`), and a plain column in `HAVING`, such as `HAVING status = 'paid'`, is worse: SQLite accepts it and tests the value from one arbitrary row of the group, so the report silently includes cancelled orders.''',
        '''That leniency is SQLite-specific. PostgreSQL rejects a selected column that is neither grouped, aggregated nor determined by a grouped primary key; SQLite returns a value from some row of the group. The one documented exception is a query with a single `min()` or `max()`, where the bare columns come from the row that holds the minimum or maximum. Keep every selected column either in `GROUP BY` or inside an aggregate, and the query means the same in both databases.''',
        '''Aggregates skip NULL. `count(refunded_cents)` counts only orders with a refund, and `sum()` of a group with no non-NULL value is NULL, not 0 (`total()` returns 0.0 instead). Arithmetic is different: `total_cents - refunded_cents` is NULL when the refund is NULL, and `sum` then skips the whole order, so a 1000-cent order without a refund adds nothing. Write `sum(total_cents - coalesce(refunded_cents, 0))`. And count the right thing: `count(customer_id)` counts orders that have a customer, `count(DISTINCT customer_id)` counts customers.''',
        '''The threshold arrives as a parameter, and its type matters. `count(DISTINCT customer_id) >= ?1` compares an integer with the bound value. Bound as the JSON number 2 it works; bound as the text `"2"` the comparison is between an integer and text, which SQLite orders as always smaller, so no month qualifies. The lab's caller sends a JSON number, as the parameters lesson recommends.''',
        '''Terminal practice: Create the lab's `orders` table in `shop.db` with the eight orders from the task and run your query with `1` in place of `?1`. Move `status = 'paid'` into `HAVING` and compare the February row, then replace `coalesce(refunded_cents, 0)` with `refunded_cents` and compare January. Finally run `SELECT count(*) >= '2', count(*) >= 2 FROM orders` and explain the two results.''',
        LAB_NOTE,
    ),
    "exampleCaption": "Visits per day: WHERE drops the crawler first, `count(DISTINCT visitor)` counts people, and HAVING keeps days with two.",
    "task": f"In `solution.rs`, return one SELECT for `{ORDERS}`. `?1` is the minimum number of distinct customers, sent as a JSON number. Count only orders with `status = 'paid'`, group them by month (`substr(placed_at, 1, 7)`, for example `2026-01`), and return `month`, `orders` (paid orders), `customers` (distinct `customer_id`) and `net_cents` (the sum of `total_cents` minus `refunded_cents`, where a NULL refund means nothing was refunded). Keep only months whose `customers` is at least `?1`, ordered by `month`.",
    "success": "The private caller checks thresholds 1, 2 and 3 against literal results, then adds orders and compares thresholds 1 to 3 with an oracle that computes each column with its own subquery.",
    "question": "Which clause keeps only the months in which at least two different customers paid?",
    "answers": [
        "`WHERE count(DISTINCT customer_id) >= 2`",
        "`HAVING count(DISTINCT customer_id) >= 2`",
        "`HAVING count(customer_id) >= 2`",
        "`WHERE customer_id >= 2`",
    ],
    "correctAnswer": 1,
    "feedback": "The condition is about a finished group, so it goes in HAVING, and it counts different customers, so it needs DISTINCT. An aggregate in WHERE is an error, and `count(customer_id)` counts orders.",
    "recall": [
        {"question": "An order has `total_cents = 1000` and `refunded_cents` NULL. What does it add to `sum(total_cents - refunded_cents)`, and how do you fix the expression?",
         "answer": "Nothing: `1000 - NULL` is NULL, and `sum` skips NULL values. Write `sum(total_cents - coalesce(refunded_cents, 0))` so a missing refund counts as 0."},
        {"question": "Why does SQLite accept this query, and why is the result wrong?",
         "code": "SELECT substr(placed_at, 1, 7) AS month, count(*)\nFROM orders\nGROUP BY month\nHAVING status = 'paid';",
         "answer": "SQLite allows a bare column in HAVING and takes `status` from one arbitrary row of each group. Cancelled orders are still counted, and a month may vanish or stay depending on that row. Filter rows with `WHERE status = 'paid'`."},
    ],
    "misconception": "“WHERE and HAVING are two spellings of the same filter.”",
    "correction": "WHERE removes rows before groups exist; HAVING removes whole groups after the aggregates are computed. A row condition in HAVING tests one arbitrary row of the group.",
    "traceSteps": [
        {"title": "Filter rows", "detail": "`WHERE status = 'paid'` drops orders 4 and 6 before any month is formed."},
        {"title": "Aggregate", "detail": "January gets 3 orders, 2 distinct customers and 1000 + 1500 + 500 = 3000 net cents."},
        {"title": "Filter groups", "detail": "With `?1 = 2`, `HAVING count(DISTINCT customer_id) >= ?1` keeps January and drops March, whose two orders come from one customer."},
    ],
    "transferChallenge": "Add a column `refund_share`: the refunded cents as a percentage of the paid total for the month, rounded to one decimal, and decide what it should show for a month whose paid total is 0.",
    "connections": [
        {"direction": "previous", "title": "LEFT JOIN, NULL and Counting Nothing", "concept": "Keep rows without matches and count only what exists"},
        {"direction": "next", "title": "Walk a Tree with WITH RECURSIVE", "concept": "A recursive CTE with depth, path and a loop guard"},
    ],
    "resources": [
        {"title": "SELECT: GROUP BY and HAVING", "url": "https://www.sqlite.org/lang_select.html"},
        {"title": "Aggregate functions", "url": "https://www.sqlite.org/lang_aggfunc.html"},
    ],
}

RECURSIVE_CTE = {
    "id": "sqlite-recursive-cte",
    "unit": "sqlite-queries",
    "title": "Walk a Tree with WITH RECURSIVE",
    "concept": "A recursive CTE with a starting row, a step that joins children, a depth, a path and a loop guard",
    "minutes": 30,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn subtree_sql"],
        "cases": [
            ("visible", "subtree_sql with ?1 = 1 (Home)", "Home at depth 0 and its seven descendants with paths such as Home > Kitchen > Knives, ordered by path"),
            ("semantic", "?1 = 3 (Knives)", "the subtree starts at depth 0 with the path Knives"),
            ("boundary", "a leaf and an id that does not exist", "one row; no rows"),
            ("adversarial", "?1 = 10 inside the loop Loop A > Loop B > Loop C > Loop A", "three rows, then the walk stops"),
            ("semantic", "Garden moved under Kitchen and a new category below Tools", "every path below Garden changes"),
        ],
    },
    "summary": "`WITH RECURSIVE` builds a result from a starting row and a step that SQLite repeats on the rows it just produced, which walks parent and child links of any depth in one query.",
    "rule": "Write the starting row, `UNION ALL`, and a step that joins the table to the CTE; carry the depth and path you need as columns, and stop at a row already on the path so bad data with a loop cannot run forever.",
    "explanation": P(
        f'''Categories form a tree: `{CATEGORIES}`. Kitchen belongs to Home, Knives to Kitchen. A shop page needs a category and everything below it, at any depth. A fixed number of self-joins handles a fixed depth only; a recursive common table expression (CTE) handles all of them.''',
        '''A recursive CTE has two parts joined by `UNION ALL`. The anchor, `SELECT id, 0, name FROM categories WHERE id = ?1`, produces the starting row. The recursive step, `SELECT c.id, t.depth + 1, t.path || ' > ' || c.name FROM categories AS c JOIN tree AS t ON c.parent_id = t.id`, refers to the CTE itself. SQLite runs the anchor, puts its rows in a queue and runs the step for each queued row, adding what it produces to the result and to the queue, until the queue is empty. The direction lives in the join: `c.parent_id = t.id` walks down to children, `c.id = t.parent_id` walks up to ancestors.''',
        '''Columns carry what each row needs to know about the way there. `depth` grows by one per step. `path` concatenates the names, and because every step appends to its parent's path, `ORDER BY path` lists a parent directly before its children, which is exactly the indented order of a tree view. Order the final SELECT explicitly; the order in which the queue happens to run is not a promise.''',
        '''A foreign key guarantees that a parent exists, not that the links form a tree. One wrong update, a category moved below its own grandchild, creates a loop, and the step then produces rows forever. On the device the host interrupts the call after about two seconds with `interrupted`; on a desktop the query keeps running until it fails or you stop it. Guard it: carry a `visited` column such as `'/3/7/'` and continue only to children for which `instr(t.visited, '/' || c.id || '/') = 0`. `UNION` instead of `UNION ALL` drops duplicate rows, which ends a loop only when every column repeats; a growing depth or path never repeats, so it does not help here. A depth limit such as `WHERE t.depth < 10` ends the query but lists the loop's rows again and again.''',
        '''Recursive CTEs do more than trees. `WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300)` generates numbers, which the indexes unit already used to fill test tables, and the same pattern produces every day of a month for a calendar report. Each query runs under the host's limits of 1000 rows and about two seconds per call.''',
        '''Terminal practice: Create `categories` in `shop.db` with the rows from the task, then run your query with literal ids: 1, 3, a leaf and 99. Make the loop with `UPDATE categories SET parent_id = 11 WHERE id = 9`, run the query without the `visited` guard and read the error, then put the guard back.''',
        LAB_NOTE,
    ),
    "exampleCaption": "The same walk in SQL and in Rust: up an org chart from one employee, with a `seen` set that stops at a management loop.",
    "task": f"In `solution.rs`, return one query for `{CATEGORIES}`. `?1` is a category id sent as a JSON number. Return that category and every category below it with the columns `id`, `depth` (0 for `?1`, one more per level) and `path` (the names from `?1` down to the row, joined with ` > `, so the start's path is its own name), ordered by `path`. The data may contain a loop of parent links; a category that is already on the current path is not visited again. An id that does not exist returns no rows. The fixture: 1 Home; 2 Kitchen and 5 Garden under Home; 3 Knives and 4 Cookware under Kitchen; 7 Chef knives and 12 Knife blocks under Knives; 6 Tools under Garden; 8 Books with 13 Crime; and the loop 9 Loop A, 10 Loop B, 11 Loop C, each the parent of the next and 11 the parent of 9.",
    "success": "The private caller compares the subtrees of Home, Knives, a leaf, Crime and a missing id, gets three rows for the loop, and sees every path below Garden change after it moves under Kitchen.",
    "question": "In `WITH RECURSIVE tree(id) AS (SELECT ?1 UNION ALL SELECT c.id FROM categories c JOIN tree t ON …)`, what does the recursive step see as `tree`?",
    "answers": [
        "The whole categories table",
        "Only the anchor row, on every step",
        "The finished result of the CTE",
        "The rows produced by the previous step, one queued row at a time",
    ],
    "correctAnswer": 3,
    "feedback": "SQLite queues the anchor's rows and runs the step for each queued row; whatever the step returns is added to the result and queued in turn. The CTE ends when the queue is empty.",
    "recall": [
        {"question": "Why does `ORDER BY path` list a category directly before its own children?",
         "answer": "Each child's path is its parent's path plus ` > ` and its name, so it starts with the parent's path and sorts right after it, before the parent's next sibling."},
        {"question": "Which part of this step decides whether the query walks down to children or up to ancestors?",
         "code": "SELECT c.id, t.depth + 1\nFROM categories AS c\nJOIN tree AS t ON c.parent_id = t.id",
         "answer": "The join condition. `c.parent_id = t.id` finds rows whose parent is the current row, so it walks down. `c.id = t.parent_id` would find the current row's parent and walk up."},
    ],
    "misconception": "“A foreign key on `parent_id` makes the categories a proper tree, so the recursion always ends.”",
    "correction": "The foreign key only guarantees that each parent exists. Parents can still form a loop, and only a guard on the path ends the recursion there.",
    "traceSteps": [
        {"title": "Anchor", "detail": "`?1 = 1` produces `(1, 0, 'Home', '/1/')` and queues it."},
        {"title": "Step", "detail": "The children of Home add Kitchen and Garden at depth 1, then their children at depth 2, each with a longer path."},
        {"title": "Guard", "detail": "Starting at Loop B, the walk reaches Loop C and Loop A; Loop A's child Loop B is already in `visited`, so it stops."},
    ],
    "transferChallenge": "Write the opposite query: the breadcrumb for one category, from the root down to it, as one text such as `Home > Kitchen > Knives`. Walk up from `?1` and assemble the text in the right order.",
    "connections": [
        {"direction": "previous", "title": "GROUP BY, HAVING and Aggregates", "concept": "Filter rows with WHERE and groups with HAVING"},
        {"direction": "next", "title": "Running Totals and Rankings with Window Functions", "concept": "OVER, PARTITION BY, frames and rank()"},
    ],
    "resources": [
        {"title": "The WITH clause and recursive CTEs", "url": "https://www.sqlite.org/lang_with.html"},
    ],
}

WINDOWS = {
    "id": "sqlite-window-functions",
    "unit": "sqlite-queries",
    "title": "Running Totals and Rankings with Window Functions",
    "concept": "OVER, PARTITION BY, the default frame and ties, and rank() against row_number()",
    "minutes": 30,
    "lab": {
        "profile": "sqlite-v1",
        "required": ["pub fn running_balance_sql", "pub fn top_expenses_sql"],
        "cases": [
            ("visible", "running_balance_sql on 14 entries in three accounts", "each entry with its own balance; same-day entries added in id order"),
            ("boundary", "two cash entries on 2026-03-01 (ids 1 and 8)", "balances 10500 and 10200, not 10200 twice"),
            ("semantic", "top_expenses_sql: card -1200, -1200, -400", "both -1200 at position 1; -400 is position 3 and dropped"),
            ("semantic", "savings -3000, -700, -700, -100", "-3000 at 1 and both -700 at 2"),
            ("adversarial", "a back-dated entry, a new account with a three-way tie and another tie in cash", "equal to correlated-subquery oracles"),
        ],
    },
    "summary": "A window function computes a value for every row from other rows of its partition, such as a running balance or a position in a ranking, without collapsing the rows the way GROUP BY does.",
    "rule": "Partition by the thing each total belongs to, order the window by a unique key so ties cannot share a running total, filter on a window result only in an outer query, and pick `rank()`, `dense_rank()` or `row_number()` by how ties should count.",
    "explanation": P(
        '''A bank statement shows every entry together with the balance after it. GROUP BY would reduce an account to one row; a window function keeps every row and adds a value computed from its neighbours: `sum(cents) OVER (PARTITION BY account ORDER BY day, id) AS balance`. `PARTITION BY account` gives each account its own window, so cash and card never mix, and `ORDER BY` inside `OVER` decides which rows count as "so far". The query's own `ORDER BY` still decides the order of the output.''',
        '''The default frame has a trap. With an `ORDER BY` in the window, the frame runs from the first row of the partition to the current row and all of its peers, the rows with the same ORDER BY value. Order by `day` alone, and the two cash entries of 1 March are peers: both get the balance after both, 10200, and the statement never shows 10500. Make the order unique with `ORDER BY day, id`, and every entry gets its own balance. Writing `ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW` also stops at the current row, but among peers the order is then not defined, so the unique key is still the real fix.''',
        '''Ranking functions differ only in how they treat ties. Ordered by amount, the expenses -1200, -1200 and -400 get `row_number()` 1, 2, 3, which breaks the tie arbitrarily; `rank()` 1, 1, 3, which shares the place and skips the next one, like a sports table; and `dense_rank()` 1, 1, 2, which shares without skipping. "The top two positions" therefore keeps two rows with `rank()`, three with `dense_rank()` and two with `row_number()`, and for -3000, -700, -700 `row_number()` drops one of the tied amounts while `rank()` keeps both.''',
        '''A window result cannot be filtered in the same SELECT: window functions run after `WHERE`, `GROUP BY` and `HAVING`, and `WHERE position <= 2` fails with `misuse of aliased window function`. Compute the window in a subquery or CTE and filter in the outer query. SQLite has no `QUALIFY` clause. A `WINDOW w AS (…)` clause names a window that several functions share, which keeps long queries readable.''',
        '''Window functions arrived in SQLite 3.25 and are standard SQL, so the same queries run in PostgreSQL. `lag()` and `lead()` read the previous or next row, which turns "the change since yesterday" into a single expression, and `ntile(4)` splits rows into quartiles.''',
        '''Terminal practice: Create `entries` in `bank.db` with the rows from the task and run `sum(cents) OVER (PARTITION BY account ORDER BY day)` next to `… ORDER BY day, id)`; compare the two cash rows of 1 March. Then list the card and savings expenses with `row_number()`, `rank()` and `dense_rank()` side by side.''',
        LAB_NOTE,
    ),
    "exampleCaption": "Four scores with a tie: `row_number`, `rank` and `dense_rank` number it differently, and a total ordered by points alone repeats.",
    "task": f"In `solution.rs`, return two queries for `{ENTRIES}`. `running_balance_sql` returns every entry as `id, account, day, cents, balance`, where `balance` is the sum of `cents` of the same account up to and including this entry in `(day, id)` order, ordered by `account, day, id`. `top_expenses_sql` ranks the expenses (`cents < 0`) of each account from the largest amount spent, like `rank()`: equal amounts share a position and the next position is skipped. Return `account, id, cents, position` for positions 1 and 2 only, ordered by `account, position, id`. The fixture has entries in the accounts cash, card and savings, two of them on the same cash day, and one cash entry with a later id but an earlier day.",
    "success": "The private caller compares both queries with literal results and with correlated-subquery oracles, before and after adding a back-dated entry, a new account with a three-way tie and another cash tie.",
    "question": "Cash has two entries on 2026-03-01: 10000 (id 1) and -300 (id 8), after 500 on 2026-02-28. What does `sum(cents) OVER (PARTITION BY account ORDER BY day)` show for those two entries?",
    "answers": [
        "10500 and 10200",
        "10200 for both, because entries with the same day are peers in the default frame",
        "10000 and -300",
        "An error, because the order is not unique",
    ],
    "correctAnswer": 1,
    "feedback": "The default frame ends at the last peer of the current row, so both entries of 1 March include each other. Order the window by `day, id` to give each its own balance.",
    "recall": [
        {"question": "Expenses -3000, -700, -700 and -100: which ones does `position <= 2` keep with `rank()`, `dense_rank()` and `row_number()`?",
         "answer": "`rank()` gives 1, 2, 2, 4 and keeps three rows; `dense_rank()` gives 1, 2, 2, 3 and also keeps three; `row_number()` gives 1, 2, 3, 4 and keeps only one of the two -700 amounts, chosen arbitrarily."},
        {"question": "Why does this fail, and how do you write it?",
         "code": "SELECT id, rank() OVER (ORDER BY cents) AS position\nFROM entries\nWHERE position <= 2;",
         "answer": "WHERE runs before window functions are computed, so `position` does not exist yet and SQLite reports a misuse of the window function. Compute the rank in a subquery and filter in the outer SELECT."},
    ],
    "misconception": "“`ORDER BY day` in the window means the running total adds one row at a time.”",
    "correction": "The default frame includes every peer of the current row. Rows with the same day share one total until the window order is unique, for example `ORDER BY day, id`.",
    "traceSteps": [
        {"title": "Partition", "detail": "Cash, card and savings each get their own window, so card spending never lowers the cash balance."},
        {"title": "Order uniquely", "detail": "`ORDER BY day, id` puts entry 1 before entry 8 on 1 March, giving 10500 and then 10200."},
        {"title": "Rank and filter", "detail": "`rank()` in a subquery gives card -1200, -1200, -400 the positions 1, 1, 3; the outer `WHERE position <= 2` keeps the two ties."},
    ],
    "transferChallenge": "Add a column `change` to the statement with `lag()`: the difference between this entry's balance and the previous entry's balance in the same account, NULL for an account's first entry, and check that it always equals `cents`.",
    "connections": [
        {"direction": "previous", "title": "Walk a Tree with WITH RECURSIVE", "concept": "A recursive CTE with depth, path and a loop guard"},
        {"direction": "next", "title": "Name a Query with a View", "concept": "Views as stored queries, and how they survive migrations"},
    ],
    "resources": [
        {"title": "Window functions", "url": "https://www.sqlite.org/windowfunctions.html"},
    ],
}

LESSONS_C = [WHY_SQLITE, KEYSET, LEFT_JOIN, GROUP_HAVING, RECURSIVE_CTE, WINDOWS]
