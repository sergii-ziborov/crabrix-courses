# QA-02: unreachable targets in Atlas challenges, 3 December 2026

The Dijkstra challenge contract says to return `-1` for a node that cannot be reached
from node 0. No private case had such a node, so a solution that printed `i64::MAX`
(9223372036854775807) for unreachable nodes passed. This pass adds the audit's
counterexample as a private case. It adds the same kind of case to the two other
challenges that `audit.py` found with the same defect. Algorithms goes from
`contentVersion` 1.0.8 to 1.0.9.

| Pattern | New private case | Answer | Case number |
| --- | --- | --- | --- |
| `dijkstra` | `edges=0-1:5,1-2:1,0-2:2,3-4:1` | `0,3,2,-1,-1` | 8 of 10 |
| `bellman-ford` | `edges=0->2:4,1->2:-3,2->3:1` | `0,-1,4,5` | 8 of 10 |
| `jump-game-two` | `[3,2,1,0,4]` | `-1` | 6 of 8 |

The Bellman-Ford case puts the unreachable vertex between reachable ones. Vertex 1 has
only an outgoing edge, so a solution that ignores edge direction also fails it. In the
Jump Game II case, index 3 holds 0 and every route stops there.

Each new case is an `adversarial` case placed before the two trailing `normalisation`
cases, as in the 1 November pass. The earlier cases, the checker, the verdict line
`PASS <pattern>`, the starters, lesson IDs, answer positions and lesson text are
unchanged. In `courses/algorithms` the three check files changed. The three challenge
lessons and their two units have new digests only. `course.json` and `provenance.json`
carry 1.0.9.

## Reproduce

Run from the repository root with `rustc` 1.99.0, the `wasm32-wasip1` target and Node 22.

```sh
python3 editorial/qa02_dijkstra_20261203/apply.py    # idempotent; adds the cases
python3 editorial/qa02_dijkstra_20261203/prove.py    # writes results.json
python3 editorial/qa02_dijkstra_20261203/audit.py    # writes audit.json
python3 tools/recompute_digests.py algorithms
python3 tools/coursepack.py validate --courses courses/ --schema schemas/
python3 -m unittest discover -s tests -q
```

`apply.py` makes the change through the existing generator; the JSON is not hand-edited.
Each answer comes from the independent oracle (`academy_20261101/atlas_overlay.solve`)
and must equal the answer stated in `cases.py`. The harness is rebuilt with
`academy_20261101/apply_pass.harness`. Before inserting a case, `apply.py` checks that
the generator reproduces the current harness byte for byte. `academy_20261101/` and
`academy_20261027/` are not edited. Existing tests already cover the new cases:
`test_expected_results_match_independent_references` compares every case with the
oracle.

## Files

| File | Purpose |
| --- | --- |
| `cases.py` | The three cases and their stated answers |
| `apply.py` | Adds the cases through the oracle and the harness generator |
| `solutions.py` | The `solution.rs` sources that `prove.py` runs |
| `run_wasi.mjs` | Runs a wasm32-wasip1 module under Node's `node:wasi` |
| `prove.py` | Runs the app's checker path natively and on wasm32-wasip1, plus the 1 November typed checks |
| `results.json` | Evidence from `prove.py` |
| `audit.py` | Scans all 200 contracts for stated but untested behaviour |
| `audit.json` | Evidence from `audit.py` |

## Proof

`prove.py` assembles each attempt the way the app does. The harness becomes `main.rs`
with `mod solution;` and the solution becomes `solution.rs`
(`CompilerViewModel.compilerProjectSnapshot`). The verdict literal gets a fresh random
token (`LessonHarnessNonce`). `rustc --edition=2024` builds each attempt for
aarch64-apple-darwin, where it runs directly, and for wasm32-wasip1, where it runs under
Node 22.13.1 `node:wasi`. An attempt passes only if all of these hold:

- it exits 0;
- the tokenised verdict ends stdout;
- the revealed verdict is the last line;
- the required source fragments are present and the forbidden ones absent.

Every attempt runs against the check file at `b7d748e` ("old") and in this tree ("new").
The native and wasm results agreed for every attempt.

| Pattern | Solution | Old | New | New harness rejects with | Output on the new case |
| --- | --- | --- | --- | --- | --- |
| dijkstra | reference | pass | pass | | `0,3,2,-1,-1` |
| dijkstra | unreachable-max (the audit's) | pass | **fail** | `PRIVATE CASE 8 FAILED` | `0,3,2,9223372036854775807,9223372036854775807` |
| dijkstra | legacy `dijkstra_one_pass` | fail | fail | `PRIVATE CASE 6 FAILED` | `0,5,2,-1,-1` |
| dijkstra | legacy `dijkstra_directed` | fail | fail | `PRIVATE CASE 7 FAILED` | `0,5,2,-1,-1` |
| dijkstra | starter | fail | fail | panic (`todo!`) | panic |
| bellman-ford | reference | pass | pass | | `0,-1,4,5` |
| bellman-ford | unreachable-max | pass | **fail** | `PRIVATE CASE 8 FAILED` | `0,9223372036854775807,4,5` |
| bellman-ford | legacy `bellman_one_pass` | fail | fail | `PRIVATE CASE 6 FAILED` | `0,-1,4,5` |
| bellman-ford | legacy `bellman_finalized` | fail | fail | `PRIVATE CASE 7 FAILED` | `0,-1,4,5` |
| bellman-ford | starter | fail | fail | panic (`todo!`) | panic |
| jump-game-two | reference | pass | pass | | `-1` |
| jump-game-two | greedy-ignores-stall | pass | **fail** | `PRIVATE CASE 6 FAILED` | `2` |
| jump-game-two | unreachable-max | pass | **fail** | `PRIVATE CASE 6 FAILED` | `9223372036854775807` |
| jump-game-two | starter | fail | fail | panic (`todo!`) | panic |

- **reference** is a text parser in front of the course's own Rust core for the pattern,
  copied verbatim.
- **unreachable-max** for Dijkstra and Bellman-Ford is that reference with only its
  "`i64::MAX` becomes `-1`" step removed.
- **Legacy** solutions are the audit's wrong solutions from
  `academy_20261101/wrong_solutions.rs`, wrapped as in `prove_wrong_rejected.py`.
  `jump-game-two` had none.
- Each QA-02 wrong solution is rejected by the new case itself, and the script checks this.

`prove.py` also reruns the 1 November checks without writing to that folder:

- typed fixtures: all 22 distinct case inputs of the three patterns, Rust reference against the oracle;
- typed harnesses: 6 tests, every packaged harness behind a typed adapter plus
  corrupt-result rejection;
- static checks over all 200 patterns: 0 problems, including "verificationSource does
  not match verificationCases".

## Audit of the other challenges (QA-02 part 2)

`audit.py` reads each of the 200 contracts and looks for phrases that promise a special
answer or a special input:

- answers: `-1`, `-1,-1`, `none`, `null`, the empty string, `0 when …`;
- inputs: an empty list or arrays, `n=0`, an empty edge list.

It pairs each phrase with a predicate over the private cases and reports phrases that no
case exercises. It matched 40 requirements. At `b7d748e`, 9 had no case: the three fixed
above, plus the six below in five patterns. They are findings and were not changed. They
are not the "unreachable → `-1`" defect, and they need their own decisions about input
grammar and lesson wording.

| Pattern | Contract clause | Suggested case | Oracle answer | What passes today |
| --- | --- | --- | --- | --- |
| `list-cycle` | An empty list has no cycle. | `values=[] tail->none` | `false` | A solution that reads node 0 first and panics on an empty list |
| `n-queens` | Count the empty placement once for n=0. | `n=0` | `1` | A solution that returns 0 for n=0 |
| `permutations` | … counting one empty permutation for an empty list. | `[]` | `1` | A solution that returns 0 or an empty string for `[]` |
| `randomized-set` | … or an empty string when nothing remains. | `add4 remove4` | empty string | A solution that prints anything else for an empty set |
| `reservoir-sampling` | Return the selected value, or none for empty arrays. (two requirements: the `none` answer and the empty input) | `values=[]; choices=[]` | `none` | A solution that panics or returns another value on empty arrays |

The suggested cases have only been run through the Python oracle. They have not been run
through the Rust references or the harnesses.

## Limits

- `audit.py` is a phrase heuristic. It finds only requirements worded like its rules. Any
  case that produces the sentinel counts as covering the requirement. Its regular
  expressions were tightened by hand to drop the first draft's false positives
  (`0..n-1`, `end+1`, `next index or none`, `edges=none` as input syntax).
  Requirements worded differently, for example "adding a value already present
  changes nothing", are not checked.
- Node's `node:wasi` stands in for the app's WasmKit host. These are desktop runs with
  rustc 1.99.0. Nothing here ran on an iPhone.
- Finite fixtures are evidence for these inputs. They do not prove an algorithm correct
  for all inputs.
