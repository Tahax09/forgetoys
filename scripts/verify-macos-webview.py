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
        env = {**os.environ, "LDU_MEASURE_DIR": scratch, "LDU_MEASURE_QA": "1"}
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
        env["LDU_MEASURE_DROP_RENAME"] = str(rename_dir)
        env["LDU_MEASURE_DROP_RESIZE"] = str(resize_dir)
        with (root / "host.log").open("w+") as output:
            host = subprocess.Popen([str(binary)], env=env, stdout=output, stderr=output)
            try:
                for _ in range(100):
                    if host.poll() is not None:
                        break
                    try:
                        settings = json.loads((root / "config/settings.json").read_text())
                    except FileNotFoundError:
                        time.sleep(0.15)
                        continue
                    if settings["utilities"].get("awake"):
                        assert settings["utilities"]["color-picker"]
                        assert settings["appearance"] == "dark"
                        assert not settings["menu_bar"]
                        events = (root / "state/events.jsonl").read_text()
                        # Unknown utility, extra field, extra text field and smuggled paths.
                        assert events.count("rejected-ipc") == 4, events.count("rejected-ipc")
                        assert sorted(p.name for p in rename_dir.iterdir()) == ["Image One.txt", "Image Two.txt"], list(rename_dir.iterdir())
                        assert (rename_dir / "Image One.txt").read_text() == "photo one.txt"
                        assert sorted(p.name for p in resize_dir.iterdir()) == ["pixel (Thumb).png", "pixel.png"], list(resize_dir.iterdir())
                        assert "rename-completed" in events and "files-selected" in events
                        assert not (root / "state/rename-journal.json").exists()
                        output.seek(0)
                        shell = [line for line in output.read().splitlines() if line.startswith("ldu shell ")]
                        if sys.platform == "darwin":
                            assert shell and "installed=1" in shell[0], shell
                            for line in shell:
                                print("Native chrome:", line[len("ldu shell "):])
                        print("Native WebView passed focus, native IPC, Stage 2 commands, Color Picker, shortcut dialog, theme, CSP and persisted settings checks.")
                        return
                    time.sleep(0.15)
                output.seek(0)
                print(output.read()[-2500:])
                raise RuntimeError("Native WebView did not write the expected fixture result.")
            finally:
                if host.poll() is None:
                    host.terminate()
                    try:
                        host.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        host.kill()
                        host.wait()


if __name__ == "__main__":
    main()
