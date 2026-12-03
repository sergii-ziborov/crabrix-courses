"""Learner-shaped `solution.rs` files for the three patterns this pass touches.

Every source here is a complete solution.rs with `pub fn solve(input: &str) -> String`
that parses the challenge text itself, the way a learner's file must.

- reference: a text parser in front of the course's own Rust core for the pattern
  (CODE[pattern] from academy_20261101/atlas_overlay.py, copied verbatim).
- unreachable-max: the reference with only its "-1 for unreachable" step removed, so
  an unreachable vertex prints i64::MAX. This is the audit's QA-02 wrong solution.
- greedy-ignores-stall: the common Jump Game II greedy that counts a jump at every
  window end and never checks that the window grew.
- unreachable-max (jump-game-two): a jump-count DP that leaves i64::MAX at an
  unreachable final index.
- legacy:<function>: a wrong solution from academy_20261101/wrong_solutions.rs,
  wrapped exactly as prove_wrong_rejected.py wraps it (solve calls it on input.trim()).
- starter: the shipped projects/algorithm.<pattern>.challenge/solution.rs.
"""
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
PASS_1101 = HERE.parent / 'academy_20261101'
sys.path.insert(0, str(PASS_1101))

from atlas_overlay import CODE, REPO  # noqa: E402

PATTERNS = ('dijkstra', 'bellman-ford', 'jump-game-two')

WEIGHTED_PARSER = '''fn parse(text: &str, arrow: &str) -> Vec<(usize, usize, i64)> {
    let list = text.trim().strip_prefix("edges=").expect("input starts with edges=");
    list.split(',')
        .filter(|edge| !edge.trim().is_empty())
        .map(|edge| {
            let (ends, weight) = edge.split_once(':').expect("edge has a weight");
            let (a, b) = ends.split_once(arrow).expect("edge has two ends");
            (a.trim().parse().unwrap(), b.trim().parse().unwrap(), weight.trim().parse().unwrap())
        })
        .collect()
}

fn vertex_count(edges: &[(usize, usize, i64)]) -> usize {
    edges.iter().map(|&(a, b, _)| a.max(b) + 1).max().unwrap_or(1)
}

fn csv(values: &[i64]) -> String {
    values.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}
'''

ARRAY_PARSER = '''fn parse(text: &str) -> Vec<usize> {
    let inner = text.trim().strip_prefix('[').and_then(|t| t.strip_suffix(']')).expect("input is [...]");
    inner.split(',').filter(|x| !x.trim().is_empty()).map(|x| x.trim().parse().unwrap()).collect()
}
'''

FRONT = {
    'dijkstra': '''pub fn solve(input: &str) -> String {
    let edges = parse(input, "-");
    let mut graph = vec![Vec::new(); vertex_count(&edges)];
    for &(a, b, w) in &edges {
        graph[a].push((b, w));
        graph[b].push((a, w));
    }
    csv(&dijkstra(&graph, 0))
}

''' + WEIGHTED_PARSER,
    'bellman-ford': '''pub fn solve(input: &str) -> String {
    let edges = parse(input, "->");
    csv(&bellman_ford(vertex_count(&edges), &edges, 0))
}

''' + WEIGHTED_PARSER,
    'jump-game-two': '''pub fn solve(input: &str) -> String {
    minimum_jumps(&parse(input)).to_string()
}

''' + ARRAY_PARSER,
}

# The single step each reference core uses to turn "never reached" into -1.
UNREACHABLE_STEP = {
    'dijkstra': ('for d in &mut distance { if *d==i64::MAX { *d=-1; } } distance', 'distance'),
    'bellman-ford': ('distance.into_iter().map(|d|if d==i64::MAX {-1} else {d}).collect()', 'distance'),
}

GREEDY_IGNORES_STALL = '''pub fn solve(input: &str) -> String {
    let values = parse(input);
    let (mut jumps, mut end, mut farthest) = (0i64, 0usize, 0usize);
    for i in 0..values.len().saturating_sub(1) {
        farthest = farthest.max(i + values[i]);
        if i == end {
            jumps += 1;
            end = farthest;
        }
    }
    jumps.to_string()
}

''' + ARRAY_PARSER

JUMP_UNREACHABLE_MAX = '''pub fn solve(input: &str) -> String {
    let values = parse(input);
    let n = values.len();
    let mut jumps = vec![i64::MAX; n];
    jumps[0] = 0;
    for i in 0..n {
        if jumps[i] == i64::MAX {
            continue;
        }
        for j in i + 1..=(i + values[i]).min(n - 1) {
            jumps[j] = jumps[j].min(jumps[i] + 1);
        }
    }
    jumps[n - 1].to_string()
}

''' + ARRAY_PARSER

LEGACY_ENTRY = re.compile(r'^//@ (\S+) \| (.+)\npub fn (\w+)', re.M)


def reference(pattern):
    return FRONT[pattern] + '\n' + CODE[pattern].strip() + '\n'


def legacy(pattern):
    text = (PASS_1101 / 'wrong_solutions.rs').read_text()
    return [(function, description, text + f'\npub fn solve(input: &str) -> String {{ {function}(input.trim()) }}\n')
            for name, description, function in LEGACY_ENTRY.findall(text) if name == pattern]


def variants(pattern):
    """(name, description, passes the old harness, passes the new one, source).

    A QA-02 wrong solution is expected to pass the old harness: that is the gap."""
    rows = [('reference', 'course Rust core behind a text parser', True, True, reference(pattern))]
    if pattern in UNREACHABLE_STEP:
        old, new = UNREACHABLE_STEP[pattern]
        core = CODE[pattern].strip()
        assert core.count(old) == 1, pattern
        rows.append(('unreachable-max', 'reference without its -1 step: unreachable vertices print i64::MAX', True, False,
                     FRONT[pattern] + '\n' + core.replace(old, new) + '\n'))
    if pattern == 'jump-game-two':
        rows.append(('greedy-ignores-stall', 'window greedy that never checks the window grew', True, False, GREEDY_IGNORES_STALL))
        rows.append(('unreachable-max', 'jump-count DP that leaves i64::MAX at an unreachable end', True, False, JUMP_UNREACHABLE_MAX))
    for function, description, source in legacy(pattern):
        rows.append((f'legacy:{function}', f'academy_20261101 wrong solution: {description}', False, False, source))
    starter = (REPO / 'courses/algorithms/projects' / f'algorithm.{pattern}.challenge' / 'solution.rs').read_text()
    rows.append(('starter', 'shipped starter (todo!)', False, False, starter))
    return rows
