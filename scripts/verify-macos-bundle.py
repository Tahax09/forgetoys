#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Verify an existing local app bundle and print an inventory suitable for CI evidence."""
import hashlib
import json
from pathlib import Path
import plistlib
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def main():
    bundle = Path(sys.argv[1])
    expected_arch = sys.argv[2]
    config = json.loads((ROOT / "apps/desktop/src-tauri/tauri.conf.json").read_text())
    contents = bundle / "Contents"
    with (contents / "Info.plist").open("rb") as handle:
        info = plistlib.load(handle)
    binary = contents / "MacOS" / config["mainBinaryName"]
    arch = subprocess.check_output(["lipo", "-archs", binary], text=True).strip()
    assert info["CFBundleIdentifier"] == config["identifier"], info["CFBundleIdentifier"]
    assert info["CFBundleName"] == info["CFBundleDisplayName"] == config["productName"]
    assert info["CFBundlePackageType"] == "APPL"
    assert info["CFBundleExecutable"] == binary.name, info["CFBundleExecutable"]
    assert info["LSMinimumSystemVersion"] == config["bundle"]["macOS"]["minimumSystemVersion"]
    assert info["CFBundleShortVersionString"] == config["version"]
    icon_name = info["CFBundleIconFile"]
    icon = contents / "Resources" / icon_name
    if not icon.suffix:
        icon = icon.with_suffix(".icns")
    assert icon.read_bytes() == (ROOT / "branding/icons/macos/ForgeToys.icns").read_bytes()
    assert arch == expected_arch, (arch, expected_arch)
    print("Revision", subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip())
    print("Identifier", info["CFBundleIdentifier"])
    print("Application", info["CFBundleDisplayName"], info["CFBundleShortVersionString"])
    print("Minimum macOS", info["LSMinimumSystemVersion"])
    print("Architecture", arch)
    for item in (contents / "Info.plist", binary, icon):
        print(hashlib.sha256(item.read_bytes()).hexdigest(), item.relative_to(bundle))


if __name__ == "__main__":
    main()
