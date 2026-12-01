/// One WITH RECURSIVE query: the category ?1 (a JSON number) and everything below it.
/// Columns: id, depth, path; ordered by path. A category already on the path is not
/// visited again, so bad data with a parent loop still ends. See the lesson task.
pub fn subtree_sql() -> &'static str {
    "WITH RECURSIVE tree(id, parent_id, depth, path, visited) AS (
         SELECT id, parent_id, 0, name, '/' || id || '/' FROM categories WHERE id = ?1
         UNION ALL
         SELECT c.id, c.parent_id, t.depth + 1, t.path || ' > ' || c.name, t.visited || c.id || '/'
         FROM categories AS c
         JOIN tree AS t ON c.id = t.parent_id
         WHERE instr(t.visited, '/' || c.id || '/') = 0
     )
     SELECT id, depth, path FROM tree ORDER BY path"
}
