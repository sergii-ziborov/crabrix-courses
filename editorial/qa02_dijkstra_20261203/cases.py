"""QA-02 private cases: (pattern, input, answer stated by the audit or this pass).

Each contract below says "-1" for a target that cannot be reached, and before this
pass no private case had an unreachable target. apply.py takes every published
answer from the independent oracle in academy_20261101/atlas_overlay.py and checks it
against the stated answer here, so a wrong statement cannot reach a check file.
"""

CASES = [
    # QA-02: the audit's counterexample. Vertices 3 and 4 form a second component.
    ('dijkstra', 'edges=0-1:5,1-2:1,0-2:2,3-4:1', '0,3,2,-1,-1'),
    # Same defect, found by audit.py. Vertex 1 only has an outgoing edge, so it is
    # unreachable from 0 although it sits between reachable vertices.
    ('bellman-ford', 'edges=0->2:4,1->2:-3,2->3:1', '0,-1,4,5'),
    # Same defect, found by audit.py. Index 3 holds 0 and every route stops there.
    ('jump-game-two', '[3,2,1,0,4]', '-1'),
]
