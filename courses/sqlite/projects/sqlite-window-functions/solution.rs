/// Every entry with the running balance of its account. Columns: id, account, day,
/// cents, balance; ordered by account, day, id. Entries on the same day are added in
/// id order, so each one gets its own balance.
pub fn running_balance_sql() -> &'static str {
    todo!("implement the contract")
}

/// The largest expenses (cents < 0) per account, ranked like rank(): equal amounts
/// share a position and the next position is skipped. Keep positions 1 and 2.
/// Columns: account, id, cents, position; ordered by account, position, id.
pub fn top_expenses_sql() -> &'static str {
    todo!("implement the contract")
}
