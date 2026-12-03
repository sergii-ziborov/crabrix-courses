#!/usr/bin/env python3
"""QA-02 part 2: a cheap scan of all 200 Atlas challenges for stated but untested behaviour.

For each challenge it reads the contract (the task comment on the starter's second
line) and looks for phrases that promise a special answer or a special input. Each
phrase is paired with a predicate over the private cases that would exercise it. A
phrase with no matching case is a gap. The scan runs on the check files at BASELINE
(before this pass) and in the working tree.

This is a phrase heuristic, not a proof. It finds only requirements worded as in
RULES, and it treats any case that produces the sentinel as covering it. The patterns
in the regular expressions were tightened by hand to drop the false positives the first
draft found (`0..n-1`, `end+1`, `next index or none`, `edges=none` as input syntax).
Writes audit.json next to this file.
"""
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'academy_20261101'))

from atlas_overlay import REPO, solve  # noqa: E402
from cases import CASES  # noqa: E402

BASELINE = 'b7d748e'
CHECKS = 'courses/algorithms/checks'


def tokens(answer):
    return re.split(r'[,;:\s]', answer)


RULES = [
    # (requirement, phrase in the contract, a case exercises it when ...)
    ('returns -1,-1', r'-1,-1', lambda c: c['expectedAnswer'] == '-1,-1'),
    ('returns -1', r'(?:\bor |\b[Rr]eturn )-1\b(?!,)|(?<![,\d])-1 (?:if|when|for)\b', lambda c: '-1' in tokens(c['expectedAnswer'])),
    ('returns none', r'(?<!index )\bor none\b|\bnone (?:when|for|if)\b', lambda c: c['expectedAnswer'] == 'none'),
    ('returns null', r'\bor null\b', lambda c: 'null' in re.split(r'[,;:]', c['expectedAnswer'])),
    ('returns the empty string', r'empty string', lambda c: c['expectedAnswer'] == ''),
    ('returns 0 when nothing qualifies', r'\b(?:[Rr]eturn|or) 0 (?:when|if)\b', lambda c: c['expectedAnswer'] == '0'),
    ('accepts an empty list', r'\bempty (?:list|arrays?|input)\b', lambda c: re.search(r'\[\s*\]', c['input']) is not None or not c['input'].strip()),
    ('accepts n=0', r'\bn=0\b', lambda c: re.search(r'\bn=0\b', c['input']) is not None),
    ('accepts an empty edge list', r'edges= with nothing|edges=none', lambda c: re.search(r'edges=(?:none|\s|$)', c['input']) is not None),
]

# A fixture that would close each remaining gap, with what can go wrong today.
# The answer is taken from the oracle when the scan runs; none of these is applied.
SUGGESTIONS = {
    'list-cycle': ('values=[] tail->none', 'A solution that reads node 0 before checking for an empty list panics on it and still passes.'),
    'n-queens': ('n=0', 'A solution that returns 0 for n=0 (no queens placed) still passes.'),
    'permutations': ('[]', 'A solution that returns 0, or an empty string, for the empty list still passes.'),
    'randomized-set': ('add4 remove4', 'A solution that prints something other than the empty string once every value is removed still passes.'),
    'reservoir-sampling': ('values=[]; choices=[]', 'A solution that panics or returns a value other than none for empty arrays still passes.'),
}


def task_of(check):
    line = check['source'].split('\n')[1].strip()
    assert line.startswith('// '), check['patternID']
    return line[3:]


def load(revision):
    if revision is None:
        return {p.name: json.loads(p.read_text())['challenge'] for p in sorted((REPO / CHECKS).glob('*.challenge.json'))}
    names = subprocess.check_output(['git', 'ls-tree', '--name-only', f'{revision}:{CHECKS}'], cwd=REPO, text=True).split()
    return {name: json.loads(subprocess.check_output(['git', 'show', f'{revision}:{CHECKS}/{name}'], cwd=REPO, text=True))['challenge']
            for name in names if name.endswith('.challenge.json')}


def scan(checks):
    rows = []
    for check in checks.values():
        task = task_of(check)
        for requirement, phrase, exercised in RULES:
            found = re.search(phrase, task)
            if not found:
                continue
            start = task.rfind('. ', 0, found.start()) + 1
            end = task.find('. ', found.end())
            covering = [c['input'] for c in check['verificationCases'] if exercised(c)]
            rows.append({'pattern': check['patternID'], 'requirement': requirement,
                         'clause': task[start:end + 1 if end >= 0 else None].strip(), 'coveringCases': len(covering)})
    return rows


def main():
    before, after = scan(load(BASELINE)), scan(load(None))
    assert len(load(None)) == 200
    fixed = {pattern for pattern, _, _ in CASES}
    gaps_before = [r for r in before if not r['coveringCases']]
    gaps_after = [r for r in after if not r['coveringCases']]
    findings = []
    for row in gaps_after:
        text, risk = SUGGESTIONS[row['pattern']]
        findings.append({**row, 'suggestedCase': text, 'oracleAnswer': solve(row['pattern'], text), 'risk': risk})
    record = {
        'baseline': BASELINE,
        'challengesScanned': 200,
        'method': __doc__.strip().split('\n\n')[1].replace('\n', ' '),
        'rules': [{'requirement': name, 'contractPhrase': phrase} for name, phrase, _ in RULES],
        'requirementsMatched': len(after),
        'gapsAtBaseline': [{**r, 'resolution': 'fixed by a private case in this pass' if r['pattern'] in fixed else 'finding, not fixed'} for r in gaps_before],
        'gapsNow': len(gaps_after),
        'findings': findings,
        'covered': sorted({(r['pattern'], r['requirement']) for r in after if r['coveringCases']}),
    }
    assert {r['pattern'] for r in gaps_before} - {r['pattern'] for r in gaps_after} == fixed
    (HERE / 'audit.json').write_text(json.dumps(record, ensure_ascii=False, indent=2) + '\n')
    for r in record['gapsAtBaseline']:
        print(f"{r['pattern']:20} {r['requirement']:28} {r['resolution']}")
    print('requirements matched', len(after), '| gaps at baseline', len(gaps_before), '| gaps now', len(gaps_after))


if __name__ == '__main__':
    main()
