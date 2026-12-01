/// One SELECT for the project overview screen. ?1 is today as YYYY-MM-DD text.
/// Columns: name, open_tasks, overdue, unassigned; one row per project with
/// archived = 0, ordered by name. See the lesson task for each column.
pub fn project_overview_sql() -> &'static str {
    "SELECT p.name,
            count(t.id) AS open_tasks,
            count(CASE WHEN t.due < ?1 THEN t.id END) AS overdue,
            count(CASE WHEN t.assignee_id IS NULL THEN t.id END) AS unassigned
     FROM projects AS p
     LEFT JOIN tasks AS t ON t.project_id = p.id
     WHERE p.archived = 0 AND t.done = 0
     GROUP BY p.id
     ORDER BY p.name"
}
