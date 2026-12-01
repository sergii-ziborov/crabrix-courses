/// One WITH RECURSIVE query: the category ?1 (a JSON number) and everything below it.
/// Columns: id, depth, path; ordered by path. A category already on the path is not
/// visited again, so bad data with a parent loop still ends. See the lesson task.
pub fn subtree_sql() -> &'static str {
    todo!("implement the contract")
}
