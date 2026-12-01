#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Idle CPU and footprint of the background app on macOS, with or without Stage 3 utilities.

Starts a measurement build with a disposable settings store, closes the dashboard, waits 30 s
to settle, then samples CPU time of the host and the WebKit helpers it started over the window
(default 300 s, the budget method) and reads physical footprint with footprint(1).
"""
import argparse, json, os, re, subprocess, tempfile, threading, queue, time
from pathlib import Path

UTILITIES = ["command-palette", "batch-rename", "image-resizer", "text-transformations", "awake", "color-picker", "quick-preview", "text-extractor", "file-locksmith", "screen-ruler", "quick-accent"]


def ps():
    out = subprocess.check_output(["ps", "-axo", "pid=,ppid=,time=,comm="], text=True)
    rows = {}
    for line in out.splitlines():
        f = line.split(None, 3)
        if len(f) == 4:
            seconds = 0.0
            for part in f[2].split(":"):
                seconds = seconds * 60 + float(part)
            rows[int(f[0])] = (int(f[1]), seconds, Path(f[3]).name)
    return rows


def owned(pid, before):
    rows = ps()
    return {p: r for p, r in rows.items() if p == pid or r[0] == pid or (p not in before and r[2].startswith("com.apple.WebKit."))}


def footprint(pids):
    out = subprocess.run(["footprint", *map(str, pids)], capture_output=True, text=True).stdout
    match = re.findall(r"phys_footprint:\s+([\d.]+)\s*([KMG]B)", out)
    total = 0.0
    for value, unit in match:
        total += float(value) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[unit]
    return round(total, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--seconds", type=int, default=300)
    parser.add_argument("--host-only", action="store_true", help="keep the dashboard closed throughout the sample")
    utility_mode = parser.add_mutually_exclusive_group()
    utility_mode.add_argument("--stage3", action="store_true", help="enable Command Palette, Awake and Color Picker; open the palette once")
    utility_mode.add_argument("--ocr", action="store_true", help="enable Text Extractor and leave it unused")
    utility_mode.add_argument("--locksmith", action="store_true", help="enable File Locksmith and leave it unused")
    utility_mode.add_argument("--ruler", action="store_true", help="enable Screen Ruler and leave it unused")
    utility_mode.add_argument("--accent", action="store_true", help="enable Quick Accent with a registered shortcut and leave it unused")
    parser.add_argument("--release", type=int, default=600, help="seconds before the hidden palette is released (measurement builds)")
    options = parser.parse_args()
    if options.host_only and options.stage3:
        parser.error("--host-only cannot be combined with the visible palette test")
    with tempfile.TemporaryDirectory(prefix="ldu-idle-") as scratch:
        config = Path(scratch) / "config"
        config.mkdir(mode=0o700)
        enabled = set()
        if options.stage3:
            enabled = {"command-palette", "awake", "color-picker"}
        if options.ocr:
            enabled = {"text-extractor"}
        if options.locksmith:
            enabled = {"file-locksmith"}
        if options.ruler:
            enabled = {"screen-ruler"}
        if options.accent:
            enabled = {"quick-accent"}
        settings = {"version": 7, "quick_accent": "all", "appearance": "system", "menu_bar": False, "utilities": {u: u in enabled for u in UTILITIES},
                    "shortcuts": {"command-palette": {"mode": "default"}, "color-picker": {"mode": "default"}},
                    "awake": {"minutes": 60, "keep_display": False}, "color_picker": {"history_enabled": False, "history": []}}
        if options.accent:
            settings["shortcuts"]["quick-accent"] = {"mode": "custom", "chord": {"modifiers": ["Meta", "Shift"], "key": "F11"}}
        path = config / "settings.json"
        path.write_text(json.dumps(settings))
        path.chmod(0o600)
        env = {**os.environ, "FORGETOYS_MEASURE_DIR": scratch, "FORGETOYS_MEASURE_IDLE": str(options.seconds + 40)}
        if options.host_only:
            env["FORGETOYS_MEASURE_IDLE_HOST_ONLY"] = "1"
        if options.stage3:
            env["FORGETOYS_MEASURE_IDLE_PALETTE"] = "1"
            env["FORGETOYS_MEASURE_PALETTE_RELEASE"] = str(options.release)
        if options.accent:
            env["FORGETOYS_MEASURE_IDLE_ACCENT"] = "1"
        before = set(ps())
        proc = subprocess.Popen([str(options.binary.resolve())], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        lines = queue.Queue()
        log = []
        threading.Thread(target=lambda: [(lines.put(l.strip()), log.append(f"{time.monotonic():.1f} {l.strip()}")) for l in proc.stdout], daemon=True).start()
        palette = None
        accent = None
        while True:
            line = lines.get(timeout=120)
            if line.startswith("ldu idle palette"):
                palette = line.endswith("true")
            if line.startswith("ldu idle accent "):
                accent = line.endswith("true")
            if line == "ldu idle start":
                break
        if options.accent and accent is not True:
            proc.terminate()
            proc.wait(timeout=10)
            raise RuntimeError("Quick Accent shortcut did not register")
        time.sleep(30)
        start_rows, start = owned(proc.pid, before), time.monotonic()
        time.sleep(options.seconds)
        end_rows, end = owned(proc.pid, before), time.monotonic()
        common = start_rows.keys() & end_rows.keys()
        cpu = sum(max(0.0, end_rows[p][1] - start_rows[p][1]) for p in common)
        result = {
            "stage3_enabled": options.stage3,
            "ocr_enabled": options.ocr,
            "locksmith_enabled": options.locksmith,
            "ruler_enabled": options.ruler,
            "host_only": options.host_only,
            "palette_opened_once": palette,
            "accent_shortcut_active": accent,
            "window_s": round(end - start, 1),
            "cpu_pct_one_core": round(100 * cpu / (end - start), 3),
            "cpu_pct_by_process": {end_rows[p][2]: round(100 * max(0.0, end_rows[p][1] - start_rows[p][1]) / (end - start), 3) for p in common},
            "host_footprint_mb": footprint([proc.pid]),
            "footprint_mb": footprint(sorted(end_rows)),
            "processes": sorted({r[2] for r in end_rows.values()}),
            "inet_sockets": len([l for l in subprocess.run(["lsof", "-nP", "-a", "-i", "-p", str(proc.pid)], capture_output=True, text=True).stdout.splitlines()[1:]]),
        }
        proc.wait(timeout=120)
        result["host_events"] = [line for line in log if " ldu shell" not in line]
        print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
