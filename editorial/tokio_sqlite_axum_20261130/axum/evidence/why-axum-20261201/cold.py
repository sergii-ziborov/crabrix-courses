#!/usr/bin/env python3
"""Repeated cold-start measurement. Usage: cold.py <n> <port> <cwd> <cmd...>"""
import http.client, json, os, signal, subprocess, sys, time

n, port, cwd, cmd = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3], sys.argv[4:]
env = dict(os.environ, NEXT_TELEMETRY_DISABLED="1", NODE_ENV="production")


def ok():
    try:
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
        c.request("GET", "/api/hello")
        r = c.getresponse(); r.read(); c.close()
        return r.status == 200
    except Exception:
        return False


times = []
for _ in range(n):
    t0 = time.perf_counter()
    p = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         start_new_session=True)
    ms = None
    while time.perf_counter() - t0 < 60 and p.poll() is None:
        if ok():
            ms = round((time.perf_counter() - t0) * 1000, 1)
            break
        time.sleep(0.002)
    times.append(ms)
    os.killpg(p.pid, signal.SIGTERM)
    try:
        p.wait(5)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL); p.wait()
    time.sleep(1)
valid = sorted(t for t in times if t is not None)
print(json.dumps({"runs_ms": times, "median_ms": valid[len(valid) // 2] if valid else None}))
