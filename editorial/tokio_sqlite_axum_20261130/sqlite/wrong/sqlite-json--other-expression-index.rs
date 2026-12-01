/// Quantity and revenue per SKU over the items arrays of every order. Columns: sku,
/// qty, revenue_cents; an item without qty (or with qty null) counts once; ordered by sku.
pub fn sku_totals_sql() -> &'static str {
    "SELECT item.value ->> '$.sku' AS sku,
            sum(coalesce(item.value ->> '$.qty', 1)) AS qty,
            sum(coalesce(item.value ->> '$.qty', 1) * (item.value ->> '$.price_cents')) AS revenue_cents
     FROM orders, json_each(orders.doc, '$.items') AS item
     GROUP BY sku
     ORDER BY sku"
}

/// The ids of orders with at least one item whose sku equals ?1 exactly, ordered by id.
pub fn orders_with_sku_sql() -> &'static str {
    "SELECT id
     FROM orders
     WHERE EXISTS (
         SELECT 1 FROM json_each(orders.doc, '$.items') AS item
         WHERE item.value ->> '$.sku' = ?1
     )
     ORDER BY id"
}

/// One CREATE INDEX statement that lets
/// SELECT id FROM orders WHERE doc ->> '$.customer.email' = ?1 search instead of scan.
pub fn email_index_sql() -> &'static str {
    "CREATE INDEX orders_by_email ON orders (json_extract(doc, '$.customer.email'))"
}
