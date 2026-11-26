#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Measure an optimized forgetoys-desktop built with --features measurement on macOS."""
import argparse
import json
import os
from pathlib import Path
import queue
import statistics
import subprocess
import tempfile
import threading
import time


def processes():
    rows = subprocess.check_output(
        ["ps", "-axo", "pid=,ppid=,rss=,time=,comm="], text=True
    )
    result = {}
    for row in rows.splitlines():
        fields = row.split(None, maxsplit=4)
        if len(fields) != 5:
            continue
        pid, parent, rss, cpu, name = fields
        seconds = 0.0
        for part in cpu.split(":"):
            seconds = seconds * 60.0 + float(part)
        result[int(pid)] = (int(parent), int(rss), seconds, Path(name).name)
    return result


def attributable(pid, before):
    snapshot = processes()
    descendants = {pid}
    while True:
        previous = len(descendants)
        descendants.update(p for p, row in snapshot.items() if row[0] in descendants)
        if len(descendants) == previous:
            break
    # WKWebView helpers can be reparented to launchd. Count every newly
    # observed WebKit helper and document the attribution limit.
    return {
        p: row
        for p, row in snapshot.items()
        if p in descendants
        or (p not in before and row[3].startswith("com.apple.WebKit."))
    }


def launch(binary, directory):
    env = {**os.environ, "FORGETOYS_MEASURE_DIR": str(directory)}
    env.pop("FORGETOYS_MEASURE_QA", None)
    started = time.monotonic()
    process = subprocess.Popen(
        [str(binary)], env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True,
    )
    markers = queue.Queue()

    def read():
        with process.stdout as lines:
            for line in lines:
                markers.put((time.monotonic(), line.strip()))

    threading.Thread(target=read, daemon=True).start()
    return process, markers, started


def wait_for(markers, marker, seconds):
    deadline = time.monotonic() + seconds
    captured = []
    while time.monotonic() < deadline:
        try:
            timestamp, line = markers.get(timeout=max(0, deadline - time.monotonic()))
        except queue.Empty:
            break
        captured.append(line)
        if line == marker:
            return timestamp
    raise RuntimeError(f"Missing {marker!r}. Host output: {captured}")


def end(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def settled(pid, before, interval=1.0, count=8):
    points = []
    for _ in range(count):
        points.append((time.monotonic(), attributable(pid, before)))
        if len(points) < count:
            time.sleep(interval)
    first_time, first = points[0]
    last_time, last = points[-1]
    common = first.keys() & last.keys()
    seconds = sum(max(0.0, last[p][2] - first[p][2]) for p in common)
    rss = [sum(row[1] for row in point.values()) * 1024 / 1_000_000 for _, point in points]
    return {
        "aggregate_peak_rss_mb": round(max(rss), 3),
        "aggregate_median_rss_mb": round(statistics.median(rss), 3),
        "average_one_logical_cpu_pct": round(100 * seconds / (last_time - first_time), 3),
        "sampling_seconds": round(last_time - first_time, 3),
        "process_names": sorted({row[3] for _, point in points for row in point.values()}),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--bundle", type=Path)
    options = parser.parse_args()
    binary = options.binary.resolve(strict=True)
    before = processes().keys()
    cold_ms = []

    with tempfile.TemporaryDirectory(prefix="ldu-measure-") as scratch:
        root = Path(scratch)
        process, markers, started = launch(binary, root / "long")
        try:
            ready = wait_for(markers, "forgetoys ready 0", 15)
            cold_ms.append((ready - started) * 1000)
            time.sleep(5)
            opened = settled(process.pid, before)
            wait_for(markers, "ldu background", 15)
            time.sleep(8)
            background = settled(process.pid, before)
            warm_ms = []
            for phase in range(1, 6):
                opening = wait_for(markers, f"ldu reopen {phase}", 20)
                ready = wait_for(markers, f"forgetoys ready {phase}", 6)
                warm_ms.append((ready - opening) * 1000)
            process.wait(timeout=10)
            if process.returncode:
                raise RuntimeError(f"measurement host exited {process.returncode}")
        finally:
            end(process)

        for index in range(4):
            process, markers, started = launch(binary, root / f"cold-{index}")
            try:
                ready = wait_for(markers, "forgetoys ready 0", 15)
                cold_ms.append((ready - started) * 1000)
            finally:
                end(process)
            time.sleep(1)

    result = {
        "cold_ms": [round(sample, 2) for sample in cold_ms],
        "warm_ms": [round(sample, 2) for sample in warm_ms],
        "dashboard": opened,
        "background": background,
        "instrumented_binary_bytes": binary.stat().st_size,
    }
    if options.bundle:
        result["bundle_logical_bytes"] = sum(
            path.stat().st_size for path in options.bundle.rglob("*") if path.is_file()
        )
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
