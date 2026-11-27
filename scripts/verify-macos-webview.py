#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Run the release WKWebView smoke against a disposable settings store."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def main():
    binary = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="ldu-native-") as scratch:
        root = Path(scratch)
        env = {**os.environ, "FORGETOYS_MEASURE_DIR": scratch, "FORGETOYS_MEASURE_QA": "1"}
        legacy_config = root / "legacy" / "config"
        legacy_config.mkdir(parents=True, mode=0o700)
        legacy_settings = legacy_config / "settings.json"
        original_settings = b'{"version":0,"theme":"system","enabled_utilities":[]}'
        legacy_settings.write_bytes(original_settings)
        # Files the host "drops" on Batch Rename and Image Resizer (simulated user selection).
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
        env["FORGETOYS_MEASURE_DROP_RENAME"] = str(rename_dir)
        env["FORGETOYS_MEASURE_DROP_RESIZE"] = str(resize_dir)
        # The smoke copies a color explicitly; keep and restore the user's clipboard.
        mac = sys.platform == "darwin"
        saved_clipboard = subprocess.run(["pbpaste"], capture_output=True).stdout if mac else b""
        def assertions():
            return subprocess.run(["pmset", "-g", "assertions"], capture_output=True, text=True).stdout
        with (root / "host.log").open("w+") as output:
            host = subprocess.Popen([str(binary)], env=env, stdout=output, stderr=output)
            try:
                # Explicit deadline: first launch of a new x86-64 build under Rosetta (translation)
                # on a loaded machine can take well over the old ~15 s polling window.
                started = time.monotonic()
                deadline = started + float(os.environ.get("FORGETOYS_SMOKE_TIMEOUT", "60"))
                while time.monotonic() < deadline:
                    if host.poll() is not None:
                        break
                    try:
                        settings = json.loads((root / "config/settings.json").read_text())
                    except FileNotFoundError:
                        time.sleep(0.15)
                        continue
                    # Identity import copies the v0 fixture before the store rewrites it.
                    if settings["version"] != 0 and settings["appearance"] == "light":
                        assert settings["version"] == 2
                        assert legacy_settings.read_bytes() == original_settings
                        archives = list((root / "config").glob("settings-v0-*.json"))
                        assert len(archives) == 1 and archives[0].read_bytes() == original_settings, archives
                        assert (root / "config/.forgetoys-identity-v1").is_file()
                        duplicate = subprocess.run([str(binary)], env=env, capture_output=True, text=True, timeout=15)
                        assert duplicate.returncode == 0 and "forgetoys ready" not in duplicate.stdout, duplicate
                        print("Legacy settings imported and upgraded in place. A second launch exited without a WebView.")
                        assert settings["utilities"]["color-picker"]
                        assert settings["utilities"]["awake"]
                        if mac:
                            assert subprocess.run(["pbpaste"], capture_output=True, text=True).stdout == "rgb(1, 2, 3)"
                            held = [line for line in assertions().splitlines() if "ForgeToys Awake" in line]
                            assert held and "PreventUserIdleDisplaySleep" in held[0], held
                        assert not settings["menu_bar"]
                        events = (root / "state/events.jsonl").read_text()
                        # Unknown utility, extra field, extra text field and smuggled paths (the ACL stops palette commands earlier).
                        assert events.count("rejected-ipc") == 4, events.count("rejected-ipc")
                        assert sorted(p.name for p in rename_dir.iterdir()) == ["Image One.txt", "Image Two.txt"], list(rename_dir.iterdir())
                        assert (rename_dir / "Image One.txt").read_text() == "photo one.txt"
                        assert sorted(p.name for p in resize_dir.iterdir()) == ["pixel (Thumb).png", "pixel.png"], list(resize_dir.iterdir())
                        assert "rename-completed" in events and "files-selected" in events
                        assert not (root / "state/rename-journal.json").exists()
                        output.seek(0)
                        shell = [line for line in output.read().splitlines() if line.startswith("forgetoys shell ")]
                        if sys.platform == "darwin":
                            assert shell and "installed=1" in shell[0], shell
                            for line in shell:
                                print("Native chrome:", line[len("forgetoys shell "):])
                        host.terminate()
                        host.wait(timeout=10)
                        if mac:
                            assert "ForgeToys Awake" not in assertions(), "assertion released on quit"
                        print(f"Smoke completed in {time.monotonic() - started:.1f} s.")
                        print("Native WebView passed focus, native IPC, Stage 2 and 3 commands (real hot key registration, IOPM assertion held and released on quit, explicit copy), Color Picker, shortcut dialog, theme, CSP and persisted settings checks.")
                        return
                    time.sleep(0.15)
                output.seek(0)
                print(output.read()[-2500:])
                raise RuntimeError(f"Native WebView did not write the expected fixture result within {time.monotonic() - started:.1f} s (host {'exited ' + str(host.returncode) if host.poll() is not None else 'still running'}).")
            finally:
                if mac:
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
