/// One CREATE INDEX statement for the orders screen query:
/// WHERE customer_id = ?1 AND status = ?2 ORDER BY created_at DESC LIMIT 20
pub fn index_sql() -> &'static str {
    "CREATE INDEX orders_by_customer_status_created ON orders (customer_id, status, created_at); CREATE INDEX orders_by_customer ON orders (customer_id)"
}
