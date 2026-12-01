# GROUP BY, HAVING and Aggregates

In `solution.rs`, return one SELECT for `orders (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL, placed_at TEXT NOT NULL, status TEXT NOT NULL CHECK (status IN ('paid', 'cancelled')), total_cents INTEGER NOT NULL, refunded_cents INTEGER)`. `?1` is the minimum number of distinct customers, sent as a JSON number. Count only orders with `status = 'paid'`, group them by month (`substr(placed_at, 1, 7)`, for example `2026-01`), and return `month`, `orders` (paid orders), `customers` (distinct `customer_id`) and `net_cents` (the sum of `total_cents` minus `refunded_cents`, where a NULL refund means nothing was refunded). Keep only months whose `customers` is at least `?1`, ordered by `month`.

Success: The private caller checks thresholds 1, 2 and 3 against literal results, then adds orders and compares thresholds 1 to 3 with an oracle that computes each column with its own subquery.

The private caller runs against a fresh SQLite database created for each graded run (execution profile sqlite-v1); it is never your project's database. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
