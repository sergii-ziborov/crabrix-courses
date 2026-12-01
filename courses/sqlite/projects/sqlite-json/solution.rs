/// Quantity and revenue per SKU over the items arrays of every order. Columns: sku,
/// qty, revenue_cents; an item without qty (or with qty null) counts once; ordered by sku.
pub fn sku_totals_sql() -> &'static str {
    todo!("implement the contract")
}

/// The ids of orders with at least one item whose sku equals ?1 exactly, ordered by id.
pub fn orders_with_sku_sql() -> &'static str {
    todo!("implement the contract")
}

/// One CREATE INDEX statement that lets
/// SELECT id FROM orders WHERE doc ->> '$.customer.email' = ?1 search instead of scan.
pub fn email_index_sql() -> &'static str {
    todo!("implement the contract")
}
