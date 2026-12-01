#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Run the release WKWebView smoke against a disposable settings store."""
import json
from contextlib import ExitStack, contextmanager
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def report_host_events(log, started):
    for line in log:
        if line.startswith(("forgetoys ready ", "forgetoys shell ", "ldu qa dropped ", "ldu ruler ")):
            print(f"Smoke +{time.monotonic() - started:.2f}s {line.rstrip()}", flush=True)


def report_process(host, root, mac):
    if host.poll() is not None:
        print(f"Smoke host exited with status {host.returncode}.", flush=True)
        return
    try:
        state = subprocess.run(
            ["ps", "-o", "pid,ppid,stat,etime,time", "-p", str(host.pid)],
            capture_output=True, text=True, timeout=3,
        )
        print("Smoke host process state:\n" + (state.stdout.strip() or "unavailable"), flush=True)
    except (OSError, subprocess.TimeoutExpired):
        print("Smoke host process state unavailable.", flush=True)
    if mac:
        sample_path = root / "host-sample.txt"
        try:
            result = subprocess.run(
                ["/usr/bin/sample", str(host.pid), "1", "10", "-file", str(sample_path)],
                capture_output=True, text=True, timeout=5,
            )
            if result.returncode == 0:
                _, _, graph = sample_path.read_text(errors="replace").partition("Call graph:\n")
                print("Smoke host stack sample:\n" + "\n".join(graph.splitlines()[:80]), flush=True)
            else:
                print(f"Smoke host stack sample unavailable (exit {result.returncode}).", flush=True)
        except (OSError, subprocess.TimeoutExpired):
            print("Smoke host stack sample unavailable.", flush=True)


@contextmanager
def hold_file(path):
    fixture = "import sys; a=open(sys.argv[1], 'rb'); b=open(sys.argv[1], 'rb'); print('ready', flush=True); sys.stdin.read()"
    with subprocess.Popen([sys.executable, "-c", fixture, str(path)], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as holder:
        try:
            assert holder.stdout.readline() == b"ready\n"
            yield holder
        finally:
            holder.stdin.close()
            holder.wait(timeout=5)


def main():
    binary = Path(sys.argv[1]).resolve(strict=True)
    accent_only = sys.argv[2:] == ["--quick-accent-only"]
    if sys.argv[2:] and (not accent_only or sys.platform != "darwin"):
        raise SystemExit("usage: verify-macos-webview.py BINARY [--quick-accent-only on macOS]")
    with tempfile.TemporaryDirectory(prefix="ldu-native-") as scratch, ExitStack() as holders:
        root = Path(scratch)
        env = {**os.environ, "FORGETOYS_MEASURE_DIR": scratch, "FORGETOYS_MEASURE_QA": "1"}
        if accent_only:
            env["FORGETOYS_MEASURE_ACCENT_ONLY"] = "1"
        legacy_config = root / "legacy" / "config"
        legacy_config.mkdir(parents=True, mode=0o700)
        legacy_settings = legacy_config / "settings.json"
        original_settings = b'{"version":0,"theme":"system","enabled_utilities":[]}'
        legacy_settings.write_bytes(original_settings)
        mac = sys.platform == "darwin"
        if not accent_only:
            # Files the host drops on the three file utilities (simulated user selection).
            rename_dir, resize_dir = root / "drop-rename", root / "drop-resize"
            rename_dir.mkdir()
            resize_dir.mkdir()
            for name in ("photo one.txt", "photo two.txt"):
                (rename_dir / name).write_text(name)
            # 16×16 opaque PNG written without third-party modules.
            import struct, zlib
            raw = b"".join(b"\x00" + b"\x80\x40\x20" * 16 for _ in range(16))
            def chunk(kind, data):
                return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
            png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 16, 16, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
            (resize_dir / "pixel.png").write_bytes(png)
            preview_dir = root / "drop-preview"
            preview_dir.mkdir()
            (preview_dir / "pixel.png").write_bytes(png)
            env["FORGETOYS_MEASURE_DROP_PREVIEW"] = str(preview_dir.resolve())
            env["FORGETOYS_MEASURE_DROP_RENAME"] = str(rename_dir)
            env["FORGETOYS_MEASURE_DROP_RESIZE"] = str(resize_dir)
            locksmith_dir = root / "drop-locksmith"
            locksmith_dir.mkdir()
            held = locksmith_dir / "held.txt"
            held.write_text("synthetic lock inspection")
            holders.enter_context(hold_file(held))
            env["FORGETOYS_MEASURE_DROP_LOCKSMITH"] = str(locksmith_dir.resolve())
            # The smoke copies a color explicitly; keep and restore the user's clipboard.
            if mac:
                ocr_dir = root / "drop-ocr"
                ocr_dir.mkdir()
                fixtures = Path(__file__).resolve().parents[1] / "apps/desktop/tests/ocr-fixtures"
                (ocr_dir / "english.png").write_bytes((fixtures / "english.png").read_bytes())
                env["FORGETOYS_MEASURE_DROP_OCR"] = str(ocr_dir.resolve())
        saved_clipboard = subprocess.run(["pbpaste"], capture_output=True).stdout if mac and not accent_only else b""
        def assertions():
            return subprocess.run(["pmset", "-g", "assertions"], capture_output=True, text=True).stdout
        host_log = root / "host.log"
        with host_log.open("w") as output, host_log.open() as events_log:
            host = subprocess.Popen([str(binary)], env=env, stdout=output, stderr=output)
            try:
                # Explicit deadline: first launch of a new x86-64 build under Rosetta (translation)
                # on a loaded machine can take well over the old ~15 s polling window.
                started = time.monotonic()
                deadline = started + float(os.environ.get("FORGETOYS_SMOKE_TIMEOUT", "60"))
                print(f"Smoke +0.00s launched host pid={host.pid}", flush=True)
                last_version = None
                while time.monotonic() < deadline:
                    report_host_events(events_log, started)
                    if host.poll() is not None:
                        break
                    try:
                        settings = json.loads((root / "config/settings.json").read_text())
                    except FileNotFoundError:
                        time.sleep(0.15)
                        continue
                    version = settings["version"]
                    if version in (0, 7) and version != last_version:
                        print(f"Smoke +{time.monotonic() - started:.2f}s observed settings v{version}", flush=True)
                        last_version = version
                    # Identity import copies the v0 fixture before the store rewrites it.
                    if version != 0 and settings["appearance"] == "light":
                        assert version == 7
                        assert legacy_settings.read_bytes() == original_settings
                        archives = list((root / "config").glob("settings-v0-*.json"))
                        assert len(archives) == 1 and archives[0].read_bytes() == original_settings, archives
                        assert (root / "config/.forgetoys-identity-v1").is_file()
                        if accent_only:
                            assert not settings["utilities"]["quick-accent"]
                            assert settings["quick_accent"] == "french"
                            host_output = host_log.read_text()
                            assert "forgetoys shell installed=1" in host_output
                            assert host_output.count("ldu accent open Ok(())") == 2
                            print(f"Native Quick Accent smoke passed in {time.monotonic() - started:.1f} s.")
                            return
                        duplicate = subprocess.run([str(binary)], env=env, capture_output=True, text=True, timeout=15)
                        assert duplicate.returncode == 0 and "forgetoys ready" not in duplicate.stdout, duplicate
                        print("Legacy settings imported and upgraded in place. A second launch exited without a WebView.")
                        assert settings["utilities"]["color-picker"]
                        assert settings["utilities"]["awake"]
                        if mac:
                            assert subprocess.run(["pbpaste"], capture_output=True, text=True).stdout == "Edited OCR — مرحبا"
                            held = [line for line in assertions().splitlines() if "ForgeToys Awake" in line]
                            assert held and "PreventUserIdleDisplaySleep" in held[0], held
                        assert not settings["menu_bar"]
                        events = (root / "state/events.jsonl").read_text()
                        # Unknown utility, extra field, extra text field and smuggled paths (the ACL stops palette commands earlier).
                        assert events.count("rejected-ipc") == (8 if mac else 7), events.count("rejected-ipc")
                        assert sorted(p.name for p in rename_dir.iterdir()) == ["Image One.txt", "Image Two.txt"], list(rename_dir.iterdir())
                        assert (rename_dir / "Image One.txt").read_text() == "photo one.txt"
                        assert sorted(p.name for p in resize_dir.iterdir()) == ["pixel (Thumb).png", "pixel.png"], list(resize_dir.iterdir())
                        assert "rename-completed" in events and "files-selected" in events
                        assert not (root / "state/rename-journal.json").exists()
                        shell = [line for line in host_log.read_text().splitlines() if line.startswith("forgetoys shell ")]
                        if sys.platform == "darwin":
                            assert shell and "installed=1" in shell[0], shell
                            for line in shell:
                                print("Native chrome:", line[len("forgetoys shell "):])
                        host.terminate()
                        host.wait(timeout=10)
                        if mac:
                            assert "ForgeToys Awake" not in assertions(), "assertion released on quit"
                        print(f"Smoke completed in {time.monotonic() - started:.1f} s.")
                        print("Native WebView passed focus, native IPC, Stage 2 and 3 commands (real hot key registration, IOPM assertion held and released on quit, explicit copy), Quick Preview raster and disable cleanup, Text Extractor on macOS, File Locksmith, Screen Ruler and Quick Accent on macOS, shortcut dialog, theme, CSP and persisted settings checks.")
                        return
                    time.sleep(0.15)
                elapsed = time.monotonic() - started
                report_host_events(events_log, started)
                report_process(host, root, mac)
                print(host_log.read_text()[-2500:])
                raise RuntimeError(f"Native WebView did not write the expected fixture result within {elapsed:.1f} s (host {'exited ' + str(host.returncode) if host.poll() is not None else 'still running'}).")
            finally:
                if mac and not accent_only:
                    subprocess.run(["pbcopy"], input=saved_clipboard)
                if host.poll() is None:
                    host.terminate()
                    try:
                        host.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        host.kill()
                        host.wait()


if __name__ == "__main__":
    main()
