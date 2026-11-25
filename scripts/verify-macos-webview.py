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
                        assert events.count("rejected-ipc") == 2
                        output.seek(0)
                        shell = [line for line in output.read().splitlines() if line.startswith("ldu shell ")]
                        if sys.platform == "darwin":
                            assert shell and "installed=1" in shell[0], shell
                            for line in shell:
                                print("Native chrome:", line[len("ldu shell "):])
                        print("Native WebView passed focus, native IPC, Color Picker, shortcut dialog, theme, CSP and persisted settings checks.")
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
