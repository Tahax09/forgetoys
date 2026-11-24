# Stage 0 probes

These are standalone feasibility exercises with disposable fixtures and narrow permission checks. The [platform matrix](../docs/testing/PLATFORM_MATRIX.md) records the observed outcomes and remaining tests.

## macOS native integrations

Use a full Xcode installation and a normal logged-in GUI session. The Swift fixture uses macOS 14 SDK availability annotations as a deployment build floor. Run the app with normal user privileges. The build command writes the binary to a newly created temporary directory.

```sh
probe_dir=$(mktemp -d)
xcrun swiftc -parse-as-library -warnings-as-errors -swift-version 5 \
  -target arm64-apple-macosx14.0 -module-cache-path "$probe_dir/cache" \
  -o "$probe_dir/probe" prototypes/macos/Probe.swift
file "$probe_dir/probe"
"$probe_dir/probe" permissions
"$probe_dir/probe" shortcut
"$probe_dir/probe" clipboard
"$probe_dir/probe" inhibit
"$probe_dir/probe" tray
```

Use x86_64-apple-macosx14.0 for a cross-compile or when testing on an Intel Mac. Treat a cross-build as compile evidence. Core Graphics/AX preflight reports the permission state without requesting it. A command exits 2 for unsupported or ungranted capabilities and 1 for other errors.

- For delivery, run the shortcut probe with --wait, focus another app and press Control+Option+Command+9 within 15 seconds. It unregisters at exit.
- For actual selection, run sample-color and choose the colored fixture with the AppKit picker. Escape should report unavailable. This uses the user-facing system picker and prints only the selected color.
- Run fixture in a second Terminal tab. Use its reported PID with capture and windows. The probe checks the executable and fixture identity. Under the normal OS permission workflow, enable only Screen Recording or Accessibility as appropriate, then rerun from the approved execution context. Capture checks the fixture's center pixel and saves no image. Windows enumerates the disposable fixture, moves it and verifies restoration. Test denial and revocation separately and let the fixture expire or interrupt it.
- Clipboard exercises a uniquely named pasteboard with synthetic data. It does not read or replace the system clipboard. Sleep creates and releases an idle-only assertion immediately. Tray creates/removes an AppKit status item. Use tray --wait to allow 15 seconds for visual verification.

## Linux X11 and portal probes

Run on a disposable X11 session or under Xvfb with a simple EWMH window manager such as Openbox. The X11 probe declines sessions identified as Wayland. The Linux source never treats XWayland as a native Wayland implementation. Linux packages used for the probe are a C compiler and libc headers, Xlib headers, Xvfb, xauth and Openbox. The portal probe requires distro Python 3 and PyGObject/Gio.

```sh
probe_dir=$(mktemp -d)
cc -std=gnu11 -Wall -Wextra -Werror prototypes/linux/x11.c -lX11 -o "$probe_dir/x11-probe"
file "$probe_dir/x11-probe"
xvfb-run -a sh -ec '
  openbox >/dev/null 2>&1 &
  sleep 1
  for mode in shortcut pixel window clipboard; do "$1" "$mode"; done
' sh "$probe_dir/x11-probe"
dbus-run-session -- /usr/bin/python3 prototypes/linux/portal.py availability
dbus-run-session -- /usr/bin/python3 prototypes/linux/portal.py pick-color
```

Shortcut grabs and releases Control+Alt+Shift+F8, without synthesizing an event. Pixel samples only a disposable X11 window. Window checks for that fixture in the EWMH window list and resizes it before destroying it. Clipboard exchanges a synthetic UTF8_STRING over a unique X selection. An absent display or unsupported window manager is reported explicitly.

The isolated D-Bus session exercises missing-service reporting. On a real GNOME, KDE or wlroots session, run the Python commands without dbus-run-session, use a disposable color fixture and record the compositor and selected portal implementation. The availability probe reads interface versions. The interactive probe uses the portal's PickColor request, waits up to 20 seconds, and closes an unfinished request. A version can exist while the backend route or action is unavailable. Empty parent IDs are a limitation of this CLI probe. A production UI should export a supported parent handle. Color, global shortcut activation, capture streams, sleep inhibition and tray availability require real compositor tests.

## ARM64 Tauri with the proposed frontend

Use an Apple Silicon Mac, full Xcode, a Rust toolchain with aarch64-apple-darwin, and compatible Node/npm. The probe uses no plugin permissions or custom IPC.

```sh
cd prototypes/tauri-arm64
npm ci --ignore-scripts
npm run build
cargo build --locked --target aarch64-apple-darwin
file target/aarch64-apple-darwin/debug/stage0-tauri-probe
target/aarch64-apple-darwin/debug/stage0-tauri-probe --smoke
```

Allow up to 20 seconds for the smoke run in an external harness. Success prints webview-page-loaded arch=aarch64 and exits. The event proves the page-load path in WKWebView. A normal launch without --smoke permits visual verification, including React rendering and native focus. Target-specific package and security qualification occur before production use.
