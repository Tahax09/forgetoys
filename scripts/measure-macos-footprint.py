#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Physical footprint (footprint(1)) and open inet sockets for a measurement-build host tree.

Usage: measure-macos-footprint.py target/release/forgetoys. Newly observed WebKit helpers are
attributed to the host, as in measure-macos.py."""
import os, subprocess, sys, tempfile, time, re
binary = sys.argv[1]
before = set(int(p) for p in subprocess.check_output(["pgrep", "-f", "com.apple.WebKit"], text=True).split() or [])
with tempfile.TemporaryDirectory(prefix="ldu-fp-") as d:
    p = subprocess.Popen([binary], env={**os.environ, "FORGETOYS_MEASURE_DIR": d}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    def tree():
        rows = [r.split(None, 2) for r in subprocess.check_output(["ps", "-axo", "pid=,ppid=,comm="], text=True).splitlines()]
        pids = {p.pid}
        for _ in range(5):
            pids |= {int(a) for a, b, _ in rows if int(b) in pids}
        pids |= {int(a) for a, _, c in rows if "com.apple.WebKit" in c and int(a) not in before}
        return sorted(pids)
    def sample(label):
        pids = tree()
        total = 0.0
        for pid in pids:
            name = subprocess.run(["ps", "-o", "comm=", "-p", str(pid)], capture_output=True, text=True).stdout.strip().split("/")[-1]
            out = subprocess.run(["footprint", "-p", str(pid)], capture_output=True, text=True).stdout
            m = re.search(r"Footprint:\s*([\d.]+)\s*(KB|MB|GB)", out)
            if m:
                v = float(m.group(1)) * {"KB": 1/1024, "MB": 1, "GB": 1024}[m.group(2)]
                total += v
                print(f"    {pid} {name} {v:.1f} MB")
            else:
                print(f"    {pid} {name} footprint unavailable: {out.strip()[:80]!r}")
        socks = subprocess.run(["lsof", "-nP", "-a", "-i", "-p", ",".join(map(str, pids))], capture_output=True, text=True).stdout.strip().splitlines()[1:]
        print(f"{label}: processes={len(pids)} footprint_mb={total:.1f} inet_sockets={len(socks)}")
        for s in socks: print("  ", s)
    time.sleep(10); sample("dashboard open")
    time.sleep(22); sample("background (dashboard destroyed)")
    time.sleep(8); sample("background +8s")
    p.terminate(); p.wait(timeout=10)
