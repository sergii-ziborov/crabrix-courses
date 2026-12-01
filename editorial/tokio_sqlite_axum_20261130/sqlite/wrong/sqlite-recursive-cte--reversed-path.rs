/// One WITH RECURSIVE query: the category ?1 (a JSON number) and everything below it.
/// Columns: id, depth, path; ordered by path. A category already on the path is not
/// visited again, so bad data with a parent loop still ends. See the lesson task.
pub fn subtree_sql() -> &'static str {
    "WITH RECURSIVE tree(id, depth, path, visited) AS (
         SELECT id, 0, name, '/' || id || '/' FROM categories WHERE id = ?1
         UNION ALL
         SELECT c.id, t.depth + 1, c.name || ' > ' || t.path, t.visited || c.id || '/'
         FROM categories AS c
         JOIN tree AS t ON c.parent_id = t.id
         WHERE instr(t.visited, '/' || c.id || '/') = 0
     )
     SELECT id, depth, path FROM tree ORDER BY path"
}
