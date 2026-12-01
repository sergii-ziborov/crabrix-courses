# Walk a Tree with WITH RECURSIVE

In `solution.rs`, return one query for `categories (id INTEGER PRIMARY KEY, parent_id INTEGER REFERENCES categories (id), name TEXT NOT NULL)`. `?1` is a category id sent as a JSON number. Return that category and every category below it with the columns `id`, `depth` (0 for `?1`, one more per level) and `path` (the names from `?1` down to the row, joined with ` > `, so the start's path is its own name), ordered by `path`. The data may contain a loop of parent links; a category that is already on the current path is not visited again. An id that does not exist returns no rows. The fixture: 1 Home; 2 Kitchen and 5 Garden under Home; 3 Knives and 4 Cookware under Kitchen; 7 Chef knives and 12 Knife blocks under Knives; 6 Tools under Garden; 8 Books with 13 Crime; and the loop 9 Loop A, 10 Loop B, 11 Loop C, each the parent of the next and 11 the parent of 9.

Success: The private caller compares the subtrees of Home, Knives, a leaf, Crime and a missing id, gets three rows for the loop, and sees every path below Garden change after it moves under Kitchen.

The private caller runs against a fresh SQLite database created for each graded run (execution profile sqlite-v1); it is never your project's database. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
