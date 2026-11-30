mod solution;
const ROUTES: [(&str, &str); 7] = [("GET", "/tasks"), ("POST", "/tasks"), ("GET", "/tasks/{id}"), ("DELETE", "/tasks/{id}"), ("GET", "/tasks/new"), ("GET", "/users/{user}/tasks/{id}"), ("GET", "/files/{*path}")];
fn caps(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
fn main() {
assert_eq!(solution::resolve(&ROUTES, "GET", "/tasks/42"), (200, caps(&[("id", "42")])), "case 1");
assert_eq!(solution::resolve(&ROUTES, "GET", "/tasks?limit=5"), (200, caps(&[])), "case 2");
assert_eq!(solution::resolve(&ROUTES, "GET", "/tasks/new"), (200, caps(&[])), "case 3");
assert_eq!(solution::resolve(&ROUTES, "POST", "/tasks/new"), (405, caps(&[])), "case 4");
assert_eq!(solution::resolve(&ROUTES, "PUT", "/tasks/42"), (405, caps(&[])), "case 5");
assert_eq!(solution::resolve(&ROUTES, "GET", "/tasks/"), (404, caps(&[])), "case 6");
assert_eq!(solution::resolve(&ROUTES, "GET", "/users/ann/tasks/7"), (200, caps(&[("user", "ann"), ("id", "7")])), "case 7");
assert_eq!(solution::resolve(&ROUTES, "GET", "/files/docs/a.txt"), (200, caps(&[("path", "docs/a.txt")])), "case 8");
assert_eq!(solution::resolve(&ROUTES, "GET", "/files/"), (404, caps(&[])), "case 9");
assert_eq!(solution::resolve(&ROUTES, "HEAD", "/tasks/9"), (200, caps(&[("id", "9")])), "case 10");
assert_eq!(solution::resolve(&ROUTES, "GET", "/Tasks"), (404, caps(&[])), "case 11");
assert_eq!(solution::resolve(&[], "GET", "/"), (404, caps(&[])), "case 12");
println!("PASS axum-route-matching");
}
