# How Captures and Wildcards Match a Path

Implement `resolve(routes, method, path)` in solution.rs. Routes are (method, pattern) pairs. Drop the query string. Literal segments must be equal, `{name}` captures one non-empty segment, and a final `{*name}` captures the non-empty rest, slashes included. Prefer the most specific match: at the first differing segment a literal beats a capture, which beats a wildcard. Return (200, captures in order) when the winning pattern has the method (HEAD counts as GET), (405, empty) when it does not, and (404, empty) when nothing matches.

The private verification caller is supplied by the installed lesson. It runs on the device in the std-v1 profile, without crates; its twelve cases were cross-checked against a real Axum 0.8.9 Router on desktop.
