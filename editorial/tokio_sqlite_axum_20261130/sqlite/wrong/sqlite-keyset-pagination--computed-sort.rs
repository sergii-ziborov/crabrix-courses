/// The newest posts first. ?1 is the page size. Columns: id, created_at, title;
/// ordered by created_at, newest first, and by id, highest first, among equal times.
pub fn first_page_sql() -> &'static str {
    "SELECT id, created_at, title
     FROM posts
     ORDER BY datetime(created_at) DESC, id DESC
     LIMIT ?1"
}

/// The page after a cursor. ?1 and ?2 are created_at and id of the last row the
/// screen shows, ?3 is the page size. Same columns and order as the first page.
pub fn next_page_sql() -> &'static str {
    "SELECT id, created_at, title
     FROM posts
     WHERE (datetime(created_at), id) < (datetime(?1), ?2)
     ORDER BY datetime(created_at) DESC, id DESC
     LIMIT ?3"
}
