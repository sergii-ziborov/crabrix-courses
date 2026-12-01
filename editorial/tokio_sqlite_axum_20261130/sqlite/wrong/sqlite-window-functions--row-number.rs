/// Every entry with the running balance of its account. Columns: id, account, day,
/// cents, balance; ordered by account, day, id. Entries on the same day are added in
/// id order, so each one gets its own balance.
pub fn running_balance_sql() -> &'static str {
    "SELECT id, account, day, cents,
            sum(cents) OVER (PARTITION BY account ORDER BY day, id) AS balance
     FROM entries
     ORDER BY account, day, id"
}

/// The largest expenses (cents < 0) per account, ranked like rank(): equal amounts
/// share a position and the next position is skipped. Keep positions 1 and 2.
/// Columns: account, id, cents, position; ordered by account, position, id.
pub fn top_expenses_sql() -> &'static str {
    "SELECT account, id, cents, position
     FROM (
         SELECT account, id, cents,
                row_number() OVER (PARTITION BY account ORDER BY cents) AS position
         FROM entries
         WHERE cents < 0
     )
     WHERE position <= 2
     ORDER BY account, position, id"
}
