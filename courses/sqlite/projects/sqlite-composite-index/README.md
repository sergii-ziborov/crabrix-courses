# Choose a Composite Index

In `solution.rs`, return one `CREATE INDEX` statement on `orders (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL, status TEXT NOT NULL, created_at TEXT NOT NULL, total INTEGER NOT NULL)` such that `EXPLAIN QUERY PLAN` for `SELECT id, created_at, total FROM orders WHERE customer_id = ?1 AND status = ?2 ORDER BY created_at DESC LIMIT 20` shows `SEARCH` with `(customer_id=? AND status=?)` and neither `SCAN` nor `TEMP B-TREE`, and for `SELECT count(*) FROM orders WHERE customer_id = ?1` shows `SEARCH` with `(customer_id=?)`. Exactly one index may exist on `orders` afterwards; any index name works.

Success: The private caller sees `SCAN` and a temporary sort before your index, `SEARCH … (customer_id=? AND status=?)` without a sort after it, a searched per-customer count, exactly one index, and results identical to a `NOT INDEXED` oracle for four customer and status pairs and after a new order.

The private caller runs against a fresh SQLite database created for each graded run (execution profile sqlite-v1); it is never your project's database. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
