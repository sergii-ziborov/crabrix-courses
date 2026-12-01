/// One SELECT for the monthly sales report. ?1 is the minimum number of distinct
/// customers a month needs (a JSON number). Columns: month, orders, customers,
/// net_cents; only paid orders count; ordered by month. See the lesson task.
pub fn monthly_sales_sql() -> &'static str {
    todo!("implement the contract")
}
