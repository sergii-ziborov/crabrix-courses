#!/usr/bin/env python3
"""Resource benchmark harness. Usage: bench.py <name> <port> <cwd> <cmd...>"""
import http.client, json, os, re, signal, subprocess, sys, threading, time

AB = "/usr/sbin/ab"
name, port, cwd, cmd = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4:]


def ps_table():
    out = subprocess.run(["ps", "-A", "-o", "pid=,ppid=,rss=,time="], capture_output=True, text=True).stdout
    rows = {}
    for line in out.splitlines():
        p = line.split()
        if len(p) >= 4:
            rows[int(p[0])] = (int(p[1]), int(p[2]), p[3])
    return rows


def parse_time(t):  # [[dd-]hh:]mm:ss.ss
    secs = 0.0
    for part in t.split(":"):
        secs = secs * 60 + float(part.replace("-", ""))
    return secs


def tree(root):
    rows = ps_table()
    pids, frontier = {root}, [root]
    while frontier:
        cur = frontier.pop()
        for pid, (ppid, _, _) in rows.items():
            if ppid == cur and pid not in pids:
                pids.add(pid)
                frontier.append(pid)
    pids = [p for p in pids if p in rows]
    rss_kb = sum(rows[p][1] for p in pids)
    cpu = sum(parse_time(rows[p][2]) for p in pids)
    return rss_kb / 1024.0, cpu, pids


def ok():
    try:
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
        c.request("GET", "/api/hello")
        r = c.getresponse()
        body = r.read()
        c.close()
        return r.status == 200 and json.loads(body) == {"message": "hello"}
    except Exception:
        return False


def run_ab():
    out = subprocess.run([AB, "-n", "20000", "-c", "50", f"http://127.0.0.1:{port}/api/hello"],
                         capture_output=True, text=True)
    txt = out.stdout + out.stderr
    g = lambda pat: (m.group(1) if (m := re.search(pat, txt)) else None)
    return {
        "rps": g(r"Requests per second:\s+([\d.]+)"),
        "mean_ms": g(r"Time per request:\s+([\d.]+) \[ms\] \(mean\)"),
        "p50_ms": g(r"\n\s+50%\s+(\d+)"),
        "p99_ms": g(r"\n\s+99%\s+(\d+)"),
        "complete": g(r"Complete requests:\s+(\d+)"),
        "failed": g(r"Failed requests:\s+(\d+)"),
        "non2xx": g(r"Non-2xx responses:\s+(\d+)") or "0",
        "rc": out.returncode,
        "raw_tail": txt[-400:] if out.returncode else "",
    }


env = dict(os.environ, NEXT_TELEMETRY_DISABLED="1", NODE_ENV="production")
t0 = time.perf_counter()
proc = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                        start_new_session=True)
cold_ms = None
while time.perf_counter() - t0 < 60:
    if ok():
        cold_ms = (time.perf_counter() - t0) * 1000
        break
    if proc.poll() is not None:
        break
    time.sleep(0.002)
res = {"name": name, "cold_start_ms": cold_ms}
try:
    if cold_ms is None:
        res["error"] = f"server did not respond (exit={proc.poll()})"
    else:
        time.sleep(2)
        res["idle_rss_mb"], _, pids = tree(proc.pid)
        res["procs"] = len(pids)
        runs = []
        for i in range(2):
            if i:
                time.sleep(35)  # let TIME_WAIT sockets drain between runs
            peak = [0.0]
            stop = threading.Event()

            def sampler():
                while not stop.is_set():
                    peak[0] = max(peak[0], tree(proc.pid)[0])
                    stop.wait(0.2)

            _, cpu0, _ = tree(proc.pid)
            th = threading.Thread(target=sampler); th.start()
            ab = run_ab()
            stop.set(); th.join()
            rss_after, cpu1, _ = tree(proc.pid)
            ab.update(peak_rss_mb=round(peak[0], 1), rss_after_mb=round(rss_after, 1),
                      cpu_s=round(cpu1 - cpu0, 2))
            runs.append(ab)
        res["run1"], res["run2"] = runs
        res["idle_rss_mb"] = round(res["idle_rss_mb"], 1)
        res["cold_start_ms"] = round(cold_ms, 1)
finally:
    os.killpg(proc.pid, signal.SIGTERM)
    try:
        proc.wait(5)
    except subprocess.TimeoutExpired:
        os.killpg(proc.pid, signal.SIGKILL)
print(json.dumps(res, indent=1))
