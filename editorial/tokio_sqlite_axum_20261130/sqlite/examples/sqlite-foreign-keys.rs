const SCHEMA: &str = "\
CREATE TABLE projects (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE people (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    assignee_id INTEGER REFERENCES people (id) ON DELETE SET NULL,
    title TEXT NOT NULL
);
CREATE INDEX tasks_by_project ON tasks (project_id);
CREATE INDEX tasks_by_assignee ON tasks (assignee_id);";

#[derive(Clone, Copy, Debug)]
enum OnDelete {
    Restrict,
    Cascade,
    SetNull,
}

// Deleting parent 1 when two children point at it, under each action.
fn delete_parent(action: OnDelete, children: &[(i64, Option<i64>)]) -> Result<Vec<(i64, Option<i64>)>, String> {
    let points_at_parent = |child: &&(i64, Option<i64>)| child.1 == Some(1);
    match action {
        OnDelete::Restrict if children.iter().any(|c| points_at_parent(&c)) => {
            Err("FOREIGN KEY constraint failed".into())
        }
        OnDelete::Restrict => Ok(children.to_vec()),
        OnDelete::Cascade => Ok(children.iter().filter(|c| !points_at_parent(c)).copied().collect()),
        OnDelete::SetNull => Ok(children
            .iter()
            .map(|&(id, parent)| (id, if parent == Some(1) { None } else { parent }))
            .collect()),
    }
}

fn main() {
    println!("{SCHEMA}");
    let children = [(10, Some(1)), (11, Some(1)), (12, Some(2))];
    for action in [OnDelete::Restrict, OnDelete::Cascade, OnDelete::SetNull] {
        println!("{action:?}: {:?}", delete_parent(action, &children));
    }
}
