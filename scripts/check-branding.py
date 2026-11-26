#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Validate the committed ForgeToys brand and its visual exports."""
import hashlib
import json
from pathlib import Path
import re
import struct
import sys
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
BRAND = ROOT / "branding"
MASTER = "fa930fa155719e9ceeaf2985d5e87b9c6815b16bb4242063930b0f4c22a64794"
HEX = re.compile(r"#[\da-f]{6}", re.IGNORECASE)
SEMANTIC = {"surface", "surfaceAlt", "text", "textMuted", "border", "accent", "success", "error", "warning", "info"}
PNG = b"\x89PNG\r\n\x1a\n"


def luminance(value):
    channels = [int(value[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    linear = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in channels]
    return sum(channel * weight for channel, weight in zip(linear, (0.2126, 0.7152, 0.0722)))


def ratio(a, b):
    low, high = sorted((luminance(a), luminance(b)))
    return (high + 0.05) / (low + 0.05)


def tokens():
    def read(name):
        return json.loads((BRAND / "tokens" / f"{name}.json").read_text(encoding="utf-8"))

    ramps = read("primitives")
    assert set(ramps) == {"blue", "amber", "coral", "emerald", "violet", "cyan", "neutral"}
    for shades in ramps.values():
        assert set(shades) == {"50", "950", *(str(i) for i in range(100, 1000, 100))}
        assert all(HEX.fullmatch(value) for value in shades.values())

    for theme in ("light", "dark"):
        palette = read(f"semantic-{theme}")
        assert set(palette) == SEMANTIC
        assert all(HEX.fullmatch(value) for value in palette.values())
        recorded = read("contrast")[theme]
        text_roles = SEMANTIC - {"surface", "surfaceAlt", "border"}
        assert set(recorded) == text_roles
        for background in ("surface", "surfaceAlt"):
            for role in sorted(text_roles | {"border"}):
                value = ratio(palette[role], palette[background])
                assert value >= (3 if role == "border" else 4.5), (theme, background, role, value)
                print(f"{theme:5} {background:10} {role:10} {value:.2f}:1")
                if background == "surface" and role in recorded:
                    assert round(value, 2) == recorded[role], (theme, role, value)

    typography = read("typography")
    assert typography["brand"] == "Manrope" and typography["application"] == "system-ui"
    for collection in (read("layout"), {key: typography[key] for key in ("weights", "sizes")}):
        for values in collection.values():
            assert values == sorted(set(values)) and all(type(value) is int and value >= 0 for value in values)


def png_dimensions(data):
    assert data.startswith(PNG) and data[12:16] == b"IHDR"
    return struct.unpack_from(">II", data, 16)


def path_signatures(svg):
    return [tuple(sorted(node.attrib.items())) for node in ET.parse(svg).iter("{http://www.w3.org/2000/svg}path")]


def images():
    master = BRAND / "logos/master.svg"
    assert hashlib.sha256(master.read_bytes()).hexdigest() == MASTER
    shapes = path_signatures(master)
    assert len(shapes) == 6
    for directory in ("logos", "social"):
        for svg in (BRAND / directory).glob("*-outlined.svg"):
            assert path_signatures(svg)[:len(shapes)] == shapes, svg
            assert not list(ET.parse(svg).iter("{http://www.w3.org/2000/svg}text")), svg
    assert len(list(BRAND.glob("**/*-outlined.svg"))) == 5
    assert png_dimensions((BRAND / "social/github.png").read_bytes()) == (1280, 640)

    icons = BRAND / "icons"
    for prefix, sizes in {
        "macos/light": (16, 32, 64, 128, 256, 512, 1024),
        "macos/dark": (16, 32, 64, 128, 256, 512, 1024),
        "linux/forgetoys": (16, 24, 32, 48, 64, 128, 256, 512),
        "tray/black": (16, 22, 32, 44),
        "tray/white": (16, 22, 32, 44),
    }.items():
        for size in sizes:
            assert png_dimensions((icons / f"{prefix}-{size}.png").read_bytes()) == (size, size)

    layered = icons / "macos/ForgeToys.icon"
    assert path_signatures(layered / "Assets/Toolbox.svg") == shapes
    config = json.loads((layered / "icon.json").read_text(encoding="utf-8"))
    assert set(config["fill"]) == {"solid"}
    assert config["groups"][0]["layers"][0]["image-name"] == "Toolbox.svg"

    data = (icons / "macos/ForgeToys.icns").read_bytes()
    assert data[:4] == b"icns" and struct.unpack_from(">I", data, 4)[0] == len(data)
    # iconutil may use legacy raw encodings for low-resolution slots.
    tags = set()
    cursor = 8
    while cursor < len(data):
        tag, length = struct.unpack_from(">4sI", data, cursor)
        assert 8 <= length <= len(data) - cursor
        tags.add(tag)
        cursor += length
    assert {b"ic07", b"ic08", b"ic09", b"ic10", b"ic11", b"ic12", b"ic13", b"ic14"} <= tags
    assert tags.intersection({b"icp4", b"ic04"}) or {b"is32", b"s8mk"} <= tags
    assert tags.intersection({b"icp5", b"ic05"}) or {b"il32", b"l8mk"} <= tags
    assert cursor == len(data)

    ico = (icons / "windows/ForgeToys.ico").read_bytes()
    assert (icons / "favicon.ico").read_bytes() == ico
    assert struct.unpack_from("<HHH", ico) == (0, 1, 7)
    expected_offset = 6 + 16 * 7
    for index, size in enumerate((16, 24, 32, 48, 64, 128, 256)):
        width, height, _, _, planes, depth, length, offset = struct.unpack_from("<BBBBHHII", ico, 6 + index * 16)
        assert (width or 256, height or 256, planes, depth) == (size, size, 1, 32)
        assert offset == expected_offset
        assert png_dimensions(ico[offset:offset + length]) == (size, size)
        expected_offset += length
    assert expected_offset == len(ico)


def application_assets():
    app = ROOT / "apps/desktop"
    for source, duplicate in {
        "logos/master.svg": "ui/assets/master.svg",
        "logos/small.svg": "ui/assets/small.svg",
        "icons/linux/forgetoys-512.png": "src-tauri/icons/icon.png",
        "icons/macos/ForgeToys.icns": "src-tauri/icons/icon.icns",
        "icons/tray/black-22.png": "src-tauri/icons/tray-template.png",
    }.items():
        assert (BRAND / source).read_bytes() == (app / duplicate).read_bytes(), duplicate


if __name__ == "__main__":
    tokens()
    images()
    if "--application" in sys.argv:
        application_assets()
    print("ForgeToys brand checks passed.")
