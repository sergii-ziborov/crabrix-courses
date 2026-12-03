/// One SELECT for the monthly sales report. ?1 is the minimum number of distinct
/// customers a month needs (a JSON number). Columns: month, orders, customers,
/// net_cents; only paid orders count; ordered by month. See the lesson task.
pub fn monthly_sales_sql() -> &'static str {
    "SELECT substr(placed_at, 1, 7) AS month,
            count(*) AS orders,
            count(DISTINCT customer_id) AS customers,
            sum(total_cents - coalesce(refunded_cents, 0)) AS net_cents
     FROM orders
     WHERE status = 'paid'
     GROUP BY month
     HAVING count(DISTINCT customer_id) >= ?1
     ORDER BY month"
}
