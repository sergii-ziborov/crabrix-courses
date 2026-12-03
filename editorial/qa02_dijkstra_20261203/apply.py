#!/usr/bin/env python3
"""Add the QA-02 private cases to the Algorithm Atlas check files.

The cases come from cases.py. Each answer comes from the independent oracle
(academy_20261101/atlas_overlay.solve) and must equal the stated answer. The harness
is rebuilt with the generator that built every Atlas harness
(academy_20261101/apply_pass.harness), after checking that the generator reproduces
the current harness byte for byte. As in the 1 November pass, new cases go before the
two trailing normalisation cases. Earlier cases, the checker, the verdict line, the
starter and every lesson stay as they are.

Running it twice gives the same files: a case already present is left alone.
Run from anywhere: python3 editorial/qa02_dijkstra_20261203/apply.py
"""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'academy_20261101'))

from atlas_overlay import REPO, solve  # noqa: E402
from apply_pass import PARTITION_CHECKER, checker_of, dump, harness  # noqa: E402
from cases import CASES  # noqa: E402

CHECKS = REPO / 'courses/algorithms/checks'


def add(pattern, text, stated):
    path = CHECKS / f'algorithm.{pattern}.challenge.json'
    raw = path.read_text(encoding='utf-8')
    check = json.loads(raw)
    assert dump(check) == raw, f'{path.name} is not in the generator format'
    challenge = check['challenge']
    cases = challenge['verificationCases']
    checker = PARTITION_CHECKER if pattern == 'predicate-partition' else checker_of(challenge['verificationSource'])
    assert harness(pattern, cases, checker) == challenge['verificationSource'], f'{pattern}: generator does not reproduce the harness'
    answer = solve(pattern, text)
    assert answer == stated, (pattern, text, stated, answer)
    if any(c['input'] == text for c in cases):
        return False
    tail = len(cases) - 2
    assert [c['kind'] for c in cases[tail:]] == ['normalisation', 'normalisation'], pattern
    cases.insert(tail, {'kind': 'adversarial', 'input': text, 'expectedAnswer': answer})
    source = harness(pattern, cases, checker)
    verdict = f'println!("PASS {pattern}");'
    assert source.count(verdict) == 1 and challenge['expectedOutput'] == f'PASS {pattern}\n', pattern
    challenge['verificationSource'] = source
    path.write_text(dump(check), encoding='utf-8')
    return True


def main():
    for pattern, text, stated in CASES:
        print(pattern, repr(text), 'added' if add(pattern, text, stated) else 'already present')


if __name__ == '__main__':
    main()
