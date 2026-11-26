#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Warm-open distribution, GPU time and lifecycle cleanup for a measurement build on macOS.

Runs an optimized forgetoys-desktop built with --features measurement. Waits for the
one-minute load average to fall below --max-load before each run, then drives
FORGETOYS_MEASURE_CYCLES warm reopens. After every close it records host file
descriptors, threads, footprint-free RSS, surviving WebKit helpers and live
native shell models. GPU time comes from the IOKit AGX user-client AppUsage
counters (no root needed); WindowServer is reported separately because glass
compositing happens there.

Use --web-chrome for the A/B run without the native shell.
"""
import argparse
import json
import os
import re
import statistics
import subprocess
import tempfile
import threading
import queue
import time
from pathlib import Path


def load1():
    return float(subprocess.check_output(["sysctl", "-n", "vm.loadavg"], text=True).split()[1])


def wait_idle(limit, timeout):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        current = load1()
        if current <= limit:
            return current
        time.sleep(10)
    raise SystemExit(f"load average stayed above {limit} for {timeout} s; not measuring")


def ps_rows():
    rows = subprocess.check_output(["ps", "-axo", "pid=,ppid=,rss=,comm="], text=True)
    out = {}
    for row in rows.splitlines():
        fields = row.split(None, 3)
        if len(fields) == 4:
            out[int(fields[0])] = (int(fields[1]), int(fields[2]), Path(fields[3]).name)
    return out


def webkit_helpers(before):
    return sorted(p for p, r in ps_rows().items() if p not in before and r[2].startswith("com.apple.WebKit."))


def fds(pid):
    try:
        out = subprocess.run(["lsof", "-n", "-P", "-p", str(pid)], capture_output=True, text=True).stdout
    except FileNotFoundError:
        return None
    return max(0, len(out.splitlines()) - 1)


def threads(pid):
    out = subprocess.run(["ps", "-M", "-p", str(pid)], capture_output=True, text=True).stdout
    return max(0, len(out.splitlines()) - 1)


GPU_CLIENT = re.compile(r'"IOUserClientCreator" = "pid (\d+), [^"]*"')
GPU_TIME = re.compile(r'"accumulatedGPUTime"=(\d+)')


def gpu_ns():
    """Accumulated GPU nanoseconds per pid from AGX user clients."""
    out = subprocess.run(["ioreg", "-r", "-c", "AGXDeviceUserClient", "-l", "-w0"],
                         capture_output=True, text=True).stdout
    totals, pid = {}, None
    for line in out.splitlines():
        match = GPU_CLIENT.search(line)
        if match:
            pid = int(match.group(1))
            continue
        if pid is not None and "AppUsage" in line:
            totals[pid] = totals.get(pid, 0) + sum(int(v) for v in GPU_TIME.findall(line))
    return totals


def windowserver_pid():
    for pid, row in ps_rows().items():
        if row[2] == "WindowServer":
            return pid
    return None


def run_once(binary, cycles, gap_ms, web_chrome, gpu_window):
    before = set(ps_rows())
    ws = windowserver_pid()
    with tempfile.TemporaryDirectory(prefix="ldu-stability-") as scratch:
        env = {**os.environ, "FORGETOYS_MEASURE_DIR": scratch, "FORGETOYS_MEASURE_CYCLES": str(cycles),
               "FORGETOYS_MEASURE_GAP_MS": str(gap_ms)}
        env.pop("FORGETOYS_MEASURE_QA", None)
        if web_chrome:
            env["FORGETOYS_MEASURE_WEB_CHROME"] = "1"
        else:
            env.pop("FORGETOYS_MEASURE_WEB_CHROME", None)
        started = time.monotonic()
        proc = subprocess.Popen([str(binary)], env=env, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, text=True)
        lines = queue.Queue()

        def pump():
            with proc.stdout as stream:
                for line in stream:
                    lines.put((time.monotonic(), line.strip()))
            lines.put((time.monotonic(), None))

        threading.Thread(target=pump, daemon=True).start()
        result = {"warm_ms": [], "closes": [], "cold_ms": None, "shell": None, "gpu": None}
        reopen_at = {}
        gpu_started = None
        while True:
            try:
                stamp, line = lines.get(timeout=120)
            except queue.Empty:
                proc.kill()
                raise RuntimeError("host stopped reporting")
            if line is None:
                break
            if line.startswith("forgetoys shell installed="):
                result["shell"] = line
            elif line == "forgetoys ready 0":
                result["cold_ms"] = round((stamp - started) * 1000, 1)
                time.sleep(3)
                gpu_started = (gpu_ns(), time.monotonic())
                time.sleep(gpu_window)
                end = (gpu_ns(), time.monotonic())
                helpers = webkit_helpers(before)
                own = [proc.pid, *helpers]
                seconds = end[1] - gpu_started[1]
                app_ns = sum(end[0].get(p, 0) - gpu_started[0].get(p, 0) for p in own)
                ws_ns = end[0].get(ws, 0) - gpu_started[0].get(ws, 0) if ws else None
                result["gpu"] = {
                    "window_s": round(seconds, 2),
                    "app_gpu_ms_per_s": round(app_ns / 1e6 / seconds, 3),
                    "windowserver_gpu_ms_per_s": round(ws_ns / 1e6 / seconds, 3) if ws_ns is not None else None,
                    "gpu_clients": sorted(p for p in own if p in end[0]),
                }
            elif line.startswith("ldu reopen "):
                phase = int(line.split()[2])
                reopen_at[phase] = stamp
                if phase == 1:
                    cycle_gpu = gpu_ns()
            elif line.startswith("forgetoys ready "):
                phase = int(line.split()[2])
                if phase in reopen_at:
                    result["warm_ms"].append(round((stamp - reopen_at[phase]) * 1000, 1))
            elif line.startswith("ldu closed "):
                parts = line.split()
                if int(parts[2]) == cycles and "cycle_gpu" in locals():
                    done = gpu_ns()
                    own = [proc.pid, *webkit_helpers(before)]
                    app_ns = sum(done.get(p, 0) - cycle_gpu.get(p, 0) for p in own)
                    ws_ns = done.get(ws, 0) - cycle_gpu.get(ws, 0) if ws else 0
                    result["gpu"]["per_open_app_ms"] = round(app_ns / 1e6 / cycles, 2)
                    result["gpu"]["per_open_windowserver_ms"] = round(ws_ns / 1e6 / cycles, 2)
                models = next((p.split("=")[1] for p in parts if p.startswith("shell-models=")), None)
                row = ps_rows().get(proc.pid)
                result["closes"].append({
                    "phase": int(parts[2]),
                    "shell_models": int(models) if models is not None else None,
                    "fds": fds(proc.pid),
                    "threads": threads(proc.pid),
                    "rss_mb": round(row[1] / 1024, 1) if row else None,
                    "webkit_helpers": len(webkit_helpers(before)),
                })
        proc.wait(timeout=10)
        if proc.returncode:
            raise RuntimeError(f"host exited {proc.returncode}")
        time.sleep(2)
        result["helpers_after_exit"] = len(webkit_helpers(before))
        return result


def summary(values):
    ordered = sorted(values)
    if not ordered:
        return {}
    def pct(q):
        return ordered[min(len(ordered) - 1, max(0, round(q * (len(ordered) - 1))))]
    return {"n": len(ordered), "min": ordered[0], "median": statistics.median(ordered),
            "p90": pct(0.9), "p95": pct(0.95), "max": ordered[-1],
            "mean": round(statistics.fmean(ordered), 1),
            "stdev": round(statistics.pstdev(ordered), 1)}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--cycles", type=int, default=20)
    parser.add_argument("--gap-ms", type=int, default=1000)
    parser.add_argument("--gpu-window", type=float, default=10.0)
    parser.add_argument("--max-load", type=float, default=4.0)
    parser.add_argument("--idle-timeout", type=float, default=900.0)
    parser.add_argument("--web-chrome", action="store_true")
    options = parser.parse_args()
    binary = options.binary.resolve(strict=True)
    runs = []
    for _ in range(options.runs):
        load = wait_idle(options.max_load, options.idle_timeout)
        run = run_once(binary, options.cycles, options.gap_ms, options.web_chrome, options.gpu_window)
        run["load1_before"] = load
        runs.append(run)
    warm = [v for r in runs for v in r["warm_ms"]]
    mean = statistics.fmean(warm) if warm else 0
    spread = statistics.pstdev(warm) if warm else 0
    report = {
        "chrome": "web" if options.web_chrome else "native",
        "warm_ms": summary(warm),
        "warm_over_300ms": [v for v in warm if v > 300],
        "warm_outliers_gt_mean_plus_3sd": [v for v in warm if v > mean + 3 * spread],
        "first_reopen_ms": [r["warm_ms"][0] for r in runs if r["warm_ms"]],
        "cold_ms": [r["cold_ms"] for r in runs],
        "gpu": [r["gpu"] for r in runs],
        "runs": runs,
    }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
