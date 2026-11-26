#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Command Palette open latency on macOS: first open (WebView construction) and warm shows.

Runs a measurement build with the palette enabled in a disposable settings store. Each show is
timed from the host's show marker to the page's first query (the search field is live and
focused by then). Waits for the one-minute load average to fall below --max-load first.
"""
import argparse, json, os, queue, statistics, subprocess, tempfile, threading, time
from pathlib import Path


def load1():
    return float(subprocess.check_output(["sysctl", "-n", "vm.loadavg"], text=True).split()[1])


def run(binary, cycles):
    with tempfile.TemporaryDirectory(prefix="ldu-palette-") as scratch:
        config = Path(scratch) / "config"
        config.mkdir(mode=0o700)
        utilities = {u: u == "command-palette" for u in ["command-palette", "batch-rename", "image-resizer", "text-transformations", "awake", "color-picker"]}
        settings = {"version": 2, "appearance": "system", "menu_bar": False, "utilities": utilities,
                    "shortcuts": {"command-palette": {"mode": "off"}, "color-picker": {"mode": "default"}},
                    "awake": {"minutes": 60, "keep_display": False}, "color_picker": {"history_enabled": False, "history": []}}
        path = config / "settings.json"
        path.write_text(json.dumps(settings))
        path.chmod(0o600)
        env = {**os.environ, "FORGETOYS_MEASURE_DIR": scratch, "FORGETOYS_MEASURE_PALETTE": str(cycles)}
        proc = subprocess.Popen([str(binary)], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        lines = queue.Queue()
        threading.Thread(target=lambda: [lines.put((time.monotonic(), l.strip())) for l in proc.stdout], daemon=True).start()
        shows, latencies, pending = {}, [], None
        deadline = time.monotonic() + 30 + cycles * 3
        while time.monotonic() < deadline and proc.poll() is None or not lines.empty():
            try:
                stamp, line = lines.get(timeout=1)
            except queue.Empty:
                continue
            if line.startswith("ldu palette show "):
                pending = stamp
            elif line.startswith("ldu palette query") and pending is not None:
                latencies.append(round((stamp - pending) * 1000, 1))
                pending = None
            elif line == "ldu palette failed":
                raise SystemExit("palette did not open")
        proc.wait(timeout=10)
        return latencies


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--cycles", type=int, default=10)
    parser.add_argument("--max-load", type=float, default=4.0)
    options = parser.parse_args()
    first, warm = [], []
    for _ in range(options.runs):
        while load1() > options.max_load:
            time.sleep(10)
        values = run(options.binary.resolve(strict=True), options.cycles)
        first.append(values[0])
        warm.extend(values[1:])
    ordered = sorted(warm)
    pct = lambda q: ordered[min(len(ordered) - 1, round(q * (len(ordered) - 1)))]
    print(json.dumps({"first_open_ms": first, "warm_show_ms": {"n": len(ordered), "min": ordered[0], "median": statistics.median(ordered),
                      "p95": pct(0.95), "max": ordered[-1]}}, indent=2))


if __name__ == "__main__":
    main()
