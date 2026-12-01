# Running Totals and Rankings with Window Functions

In `solution.rs`, return two queries for `entries (id INTEGER PRIMARY KEY, account TEXT NOT NULL, day TEXT NOT NULL, cents INTEGER NOT NULL)`. `running_balance_sql` returns every entry as `id, account, day, cents, balance`, where `balance` is the sum of `cents` of the same account up to and including this entry in `(day, id)` order, ordered by `account, day, id`. `top_expenses_sql` ranks the expenses (`cents < 0`) of each account from the largest amount spent, like `rank()`: equal amounts share a position and the next position is skipped. Return `account, id, cents, position` for positions 1 and 2 only, ordered by `account, position, id`. The fixture has entries in the accounts cash, card and savings, two of them on the same cash day, and one cash entry with a later id but an earlier day.

Success: The private caller compares both queries with literal results and with correlated-subquery oracles, before and after adding a back-dated entry, a new account with a three-way tie and another cash tie.

The private caller runs against a fresh SQLite database created for each graded run (execution profile sqlite-v1); it is never your project's database. Run the lab from the lesson; the verification caller is supplied by the installed course and is not part of this project.
