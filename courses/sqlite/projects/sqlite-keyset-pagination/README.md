# Page with a Cursor, Not OFFSET

In `solution.rs`, return two SELECT statements for `posts (id INTEGER PRIMARY KEY, created_at TEXT NOT NULL, title TEXT NOT NULL)` with `CREATE INDEX posts_by_created ON posts (created_at)`. Both return `id, created_at, title`, newest first, and among equal `created_at` the higher `id` first. `first_page_sql` takes `?1`, the page size. `next_page_sql` takes `?1` and `?2`, the `created_at` and `id` of the last row on the previous page, and `?3`, the page size, and returns the rows strictly after that row in the same order. Neither plan may contain `TEMP B-TREE`, and the next page must `SEARCH` the index. The private caller fills the table with `WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 250) INSERT INTO posts SELECT i, printf('2026-03-01T10:%02d:00Z', (i * 37) % 50), 'post ' || i FROM n`.

Success: The private caller reads all 250 posts 12 at a time and gets each exactly once in order, keeps paging correctly after new posts arrive and an older one is deleted, gets empty pages after the end, and finds no sort in either plan.

The private caller runs against a fresh SQLite database created for each graded run (execution profile sqlite-v1); it is never your project's database. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
