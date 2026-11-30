fn rank(segment: &str) -> u8 {
    if segment.starts_with("{*") {
        0
    } else if segment.starts_with('{') {
        1
    } else {
        2
    }
}

fn captures(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    let mut found = Vec::new();
    for (index, segment) in pattern.iter().enumerate() {
        if let Some(name) = segment.strip_prefix("{*").and_then(|s| s.strip_suffix('}')) {
            let rest = path.get(index..)?.join("/");
            if rest.is_empty() {
                return None;
            }
            found.push((name.to_owned(), rest));
            return Some(found);
        }
        let value = *path.get(index)?;
        if let Some(name) = segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if value.is_empty() {
                return None;
            }
            found.push((name.to_owned(), value.to_owned()));
        } else if *segment != value {
            return None;
        }
    }
    (pattern.len() == path.len()).then_some(found)
}

pub fn resolve(routes: &[(&str, &str)], method: &str, path: &str) -> (u16, Vec<(String, String)>) {
    let path = path.split('?').next().unwrap_or("");
    let best = routes
        .iter()
        .filter_map(|(_, pattern)| captures(pattern, path).map(|found| (*pattern, found)))
        .max_by_key(|(pattern, _)| pattern.split('/').map(rank).collect::<Vec<_>>());
    let Some((pattern, found)) = best else {
        return (404, Vec::new());
    };
    let allowed = routes
        .iter()
        .any(|(m, p)| *p == pattern && (*m == method || (method == "HEAD" && *m == "GET")));
    if allowed {
        (200, found)
    } else {
        (405, Vec::new())
    }
}
