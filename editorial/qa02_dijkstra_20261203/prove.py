#!/usr/bin/env python3
"""Prove the QA-02 cases through the app's checker path, natively and on wasm32-wasip1.

For each touched pattern and each solution in solutions.py, against the harness before
this pass (BASELINE) and the harness in the working tree:

1. The harness becomes main.rs with `mod solution;`, and the solution becomes
   solution.rs next to it, as CompilerViewModel.compilerProjectSnapshot does.
2. The verdict literal `println!("PASS <pattern>");` gets a fresh random token, as
   LessonHarnessNonce.instrument does.
3. rustc --edition=2024 builds it for the host and for wasm32-wasip1. The host binary
   runs directly; the wasm module runs under Node's node:wasi (run_wasi.mjs).
4. A run passes, as in the app, only if it exits 0, stdout ends with the tokenised
   verdict, the revealed stdout ends with the verdict line (matchesFinalLines), and
   the source has every required and no forbidden fragment.

It then runs the 1 November verification for the touched patterns (typed Rust
reference vs the independent oracle on every case, and every packaged harness behind
a typed adapter), plus that pass's static checks over all 200 patterns. Build output
goes to build/qa02-dijkstra-20261203/. Writes results.json next to this file and exits
non-zero if any outcome differs from what solutions.py expects.
"""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import secrets
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / 'academy_20261101'))

import verify_atlas  # noqa: E402
from atlas_overlay import CODE, REPO, r  # noqa: E402
from cases import CASES  # noqa: E402
from solutions import PATTERNS, variants  # noqa: E402

BASELINE = 'b7d748e'
WORK = REPO / 'build/qa02-dijkstra-20261203'
RUSTC = ['rustc', '--edition=2024', '-A', 'warnings']
NODE = ['node', '--no-warnings', str(HERE / 'run_wasi.mjs')]


def check_at(pattern, revision=None):
    path = f'courses/algorithms/checks/algorithm.{pattern}.challenge.json'
    text = (REPO / path).read_text() if revision is None else subprocess.check_output(['git', 'show', f'{revision}:{path}'], cwd=REPO, text=True)
    return json.loads(text)['challenge']


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def instrument(harness, pattern, nonce):
    literal = f'println!("PASS {pattern}");'
    assert harness.count(literal) == 1, pattern
    return harness.replace(literal, f'println!("PASS {pattern} {nonce}");')


def judge(pattern, check, source, nonce, run):
    verdict = f'PASS {pattern}'
    completed = run.stdout.endswith(f'{verdict} {nonce}\n')
    revealed = run.stdout.replace(f' {nonce}', '').strip('\n')
    shown = revealed == verdict or revealed.endswith('\n' + verdict)
    fragments = all(f in source for f in check['requiredSourceFragments']) and not any(f in source for f in check['forbiddenSourceFragments'])
    failure = next((line.strip() for line in run.stderr.splitlines() if 'PRIVATE CASE' in line or 'panicked' in line or 'trap' in line), '')
    failure = re.sub(r"thread '([^']*)' \(\d+\)", r"thread '\1'", failure)  # drop the OS thread id
    passed = run.returncode == 0 and completed and shown and fragments
    return {'passed': passed, 'exit': run.returncode, 'fragmentsOK': fragments, 'firstFailure': '' if passed else failure or run.stderr.strip()[:200]}


def attempt(job):
    pattern, stage, name, source, check = job
    folder = WORK / pattern / stage / name.replace(':', '-')
    folder.mkdir(parents=True, exist_ok=True)
    nonce = secrets.token_hex(16)
    (folder / 'main.rs').write_text(instrument(check['verificationSource'], pattern, nonce))
    (folder / 'solution.rs').write_text(source)
    result = {}
    for target, output, command in (('native', 'lab', [str(folder / 'lab')]), ('wasm32-wasip1', 'lab.wasm', NODE + [str(folder / 'lab.wasm')])):
        flags = ['--target=wasm32-wasip1'] if target != 'native' else []
        built = subprocess.run(RUSTC + flags + ['main.rs', '-o', output], cwd=folder, capture_output=True, text=True, timeout=300)
        if built.returncode:
            result[target] = {'passed': False, 'compiled': False, 'firstFailure': built.stderr.strip().splitlines()[0][:200]}
            continue
        run = subprocess.run(command, cwd=folder, capture_output=True, text=True, timeout=120)
        result[target] = {'compiled': True, **judge(pattern, check, source, nonce, run)}
    return job, result


def answer_on(pattern, name, source, text):
    """What the solution returns for one input (host build), for the evidence table."""
    folder = WORK / pattern / 'probe' / name.replace(':', '-')
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'main.rs').write_text('mod solution;\nfn main() { print!("{}", solution::solve(' + r(text) + ')); }\n')
    (folder / 'solution.rs').write_text(source)
    built = subprocess.run(RUSTC + ['main.rs', '-o', 'probe'], cwd=folder, capture_output=True, text=True, timeout=300)
    if built.returncode:
        return 'does not compile'
    run = subprocess.run([str(folder / 'probe')], cwd=folder, capture_output=True, text=True, timeout=60)
    return run.stdout if run.returncode == 0 else 'panics'


def typed_verification():
    """The 1 November pass's own checks, with its build directory moved under ours."""
    verify_atlas.WORK = WORK / 'typed'
    verify_atlas.WORK.mkdir(parents=True, exist_ok=True)
    problems = verify_atlas.static_checks()
    verify_atlas.CODE = {p: CODE[p] for p in PATTERNS}
    checks = {p: check_at(p) for p in PATTERNS}
    inputs = {p: list(dict.fromkeys(c['input'].strip() for c in checks[p]['verificationCases'])) for p in PATTERNS}
    source, count = verify_atlas.fixtures_suite(inputs, {})
    fixtures_ok, fixtures = verify_atlas.compile_and_run('fixtures', source)
    source, calls = verify_atlas.harness_suite(checks)
    harness_ok, harnesses = verify_atlas.compile_and_run('harnesses', source)
    verify_atlas.CODE = CODE
    fixtures, harnesses = (re.sub(r'; finished in [\d.]+s$', '', x) for x in (fixtures, harnesses))
    return {'passed': fixtures_ok and harness_ok and not problems,
            'typedFixtures': {'patterns': list(PATTERNS), 'cases': count, 'result': fixtures},
            'typedHarnesses': {'patterns': list(PATTERNS), 'calls': calls, 'result': harnesses},
            'staticChecksAllPatterns': {'patterns': 200, 'problems': problems}}


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    added = {pattern: text for pattern, text, _ in CASES}
    jobs, expected, rows = [], {}, []
    for pattern in PATTERNS:
        old, new = check_at(pattern, BASELINE), check_at(pattern)
        for name, description, old_pass, new_pass, source in variants(pattern):
            expected[(pattern, name)] = {'old': old_pass, 'new': new_pass}
            rows.append({'pattern': pattern, 'solution': name, 'description': description, 'sourceSHA256': sha(source),
                         'answerOnNewCase': answer_on(pattern, name, source, added[pattern])})
            jobs += [(pattern, 'old', name, source, old), (pattern, 'new', name, source, new)]
    with ThreadPoolExecutor(6) as pool:
        outcomes = {(job[0], job[1], job[2]): result for job, result in pool.map(attempt, jobs)}

    mismatches, cases = [], []
    for pattern in PATTERNS:
        new_cases = check_at(pattern)['verificationCases']
        number = 1 + next(i for i, c in enumerate(new_cases) if c['input'] == added[pattern])
        cases.append({'pattern': pattern, 'input': added[pattern], 'expectedAnswer': new_cases[number - 1]['expectedAnswer'],
                      'privateCase': number, 'privateCasesBefore': len(check_at(pattern, BASELINE)['verificationCases']),
                      'privateCasesAfter': len(new_cases)})
    for row in rows:
        key = (row['pattern'], row['solution'])
        row['expected'] = {'passesOldHarness': expected[key]['old'], 'passesNewHarness': expected[key]['new']}
        for stage, label in (('old', 'oldHarness'), ('new', 'newHarness')):
            row[label] = outcomes[(row['pattern'], stage, row['solution'])]
            for target, outcome in row[label].items():
                if outcome['passed'] != expected[key][stage]:
                    mismatches.append(f'{key} {stage} {target}: passed={outcome["passed"]}')
        if expected[key]['old'] and not expected[key]['new']:
            number = next(c['privateCase'] for c in cases if c['pattern'] == row['pattern'])
            for target, outcome in row['newHarness'].items():
                if outcome['firstFailure'] != f'PRIVATE CASE {number} FAILED':
                    mismatches.append(f'{key} new {target}: rejected by {outcome["firstFailure"]!r}, not by the new case')

    typed = typed_verification()
    host = next(line.split(': ')[1] for line in subprocess.check_output(['rustc', '-vV'], text=True).splitlines() if line.startswith('host: '))
    record = {
        'passed': not mismatches and typed['passed'],
        'baseline': BASELINE,
        'compiler': subprocess.check_output(['rustc', '--version'], text=True).strip(),
        'edition': '2024',
        'targets': [f'{host} (run directly)', 'wasm32-wasip1 (run under node:wasi, ' + subprocess.check_output(['node', '--version'], text=True).strip() + ')'],
        'method': ('Harness as main.rs with mod solution; and the solution as solution.rs. The verdict literal carries a fresh random token per run. '
                   'A run passes only with exit 0, the tokenised verdict at the end of stdout, the verdict as the last revealed line and the '
                   'required/forbidden source fragments satisfied. oldHarness is the check file at the baseline commit; newHarness is the working tree.'),
        'cases': cases,
        'mismatches': mismatches,
        'solutions': rows,
        'typedVerification': typed,
        'scope': ('Desktop runs. Node node:wasi stands in for the app\'s WasmKit host; nothing here ran on an iPhone. '
                  'Finite fixtures are evidence for these inputs, not a proof for all inputs.'),
    }
    (HERE / 'results.json').write_text(json.dumps(record, ensure_ascii=False, indent=2) + '\n')
    for row in rows:
        print(f"{row['pattern']:14} {row['solution']:32} old n/w={row['oldHarness']['native']['passed']!s:5}/{row['oldHarness']['wasm32-wasip1']['passed']!s:5} "
              f"new n/w={row['newHarness']['native']['passed']!s:5}/{row['newHarness']['wasm32-wasip1']['passed']!s:5} "
              f"{row['newHarness']['native']['firstFailure']} | {row['answerOnNewCase']}")
    print('typed', typed['typedFixtures']['result'], '|', typed['typedHarnesses']['result'], '| static problems', len(typed['staticChecksAllPatterns']['problems']))
    print('mismatches', mismatches)
    raise SystemExit(0 if record['passed'] else 1)


if __name__ == '__main__':
    main()
