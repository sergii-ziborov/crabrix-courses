/// Matches one pattern such as "/tasks/{id}" against a path.
/// Literal segments must be equal; a {name} segment captures one
/// non-empty segment. Returns the captures in order.
fn capture(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    if pattern.len() != path.len() {
        return None;
    }
    let mut found = Vec::new();
    for (want, got) in pattern.iter().zip(&path) {
        match want.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
            Some(name) if !got.is_empty() => found.push((name.to_owned(), got.to_string())),
            Some(_) => return None,
            None if want == got => {}
            None => return None,
        }
    }
    Some(found)
}

fn main() {
    let id = vec![("id".to_owned(), "42".to_owned())];
    assert_eq!(capture("/tasks/{id}", "/tasks/42"), Some(id));
    assert_eq!(capture("/tasks/{id}", "/tasks/"), None);
    assert_eq!(capture("/tasks/{id}", "/tasks/42/notes"), None);
    assert_eq!(capture("/tasks", "/tasks"), Some(Vec::new()));
    println!("single-pattern capture works");
}
