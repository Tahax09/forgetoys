# Platform and verification matrix

Evidence recorded 24 November 2026. **Native** means execution on actual target hardware and its OS session. **Cross-built** means a target binary was produced on other hardware. **Container** means a Linux Docker Desktop guest test, with simulated X11 via Xvfb where relevant. **CI** indicates an actual pipeline run. No remote CI or VM desktop tests ran during Stage 0.

## Environment

| Environment examined | Result |
| --- | --- |
| Apple Silicon host | macOS 27.2.1, build 26B131, ARM64; Xcode macOS SDK 27.2, Swift 6.4.2, Rust/Cargo 1.100.0 (Homebrew), Node 22.23.1 and npm 10.9.8. Rust toolchain ships host sysroot only. |
| Intel macOS | Swift x86_64 cross-build supported by Xcode. No Intel Mac session available. |
| Linux | Docker Desktop initially offline, then started locally. ARM64 engine used for Debian 12 guest with Xvfb/Openbox. The first passing run used a Debian-based development image. A second passing run used a local image based on debian:bookworm-slim with network disabled, a read-only source mount and UID/GID 65534. The repeat used Xvfb 21.1.7, Openbox 3.6.1, libX11 1.8.4, GCC 12.2 and PyGObject 3.42.2. No Linux desktop machine or running compositor session available. |
| Headless runtime | No production shell exists. Signed bundles, install/uninstall and performance acceptance runs remain pending. |

## Stage 0 outcomes

| Probe | Evidence | Result and limit |
| --- | --- | --- |
| ARM64 Tauri and frontend | Native, locked Cargo build and Mach-O architecture check; webview-page-loaded arch=aarch64 | React 19.3.1, TypeScript 6.0.3, Tailwind 4.3.5 and Vite 8.3.8 compiled with npm. Native WKWebView emitted a page-load event. A separate loopback Chromium check confirmed React content, Tailwind styling, same-origin resources and no console errors on reload. Native visual/assistive-technology verification and signing remain pending. |
| macOS shortcut | Native ARM64 | Carbon registration and unregister succeeded. No physical key activation, collision coverage or layout-change evidence. |
| macOS clipboard | Native ARM64 | Named system pasteboard round trip of a synthetic text fixture succeeded. General clipboard and app-to-app transfer remain untested. |
| macOS sleep inhibition | Native ARM64 | IOPM idle-system-sleep assertion acquired and released. System sleep behavior over time and process-crash release remain untested. |
| macOS menu bar | Native ARM64 | NSStatusItem creation and removal succeeded. Menu interaction and VoiceOver pending. |
| macOS screen capture and color sample | Native fail-closed path; manual path compiled | Screen Recording false and ScreenCaptureKit path returned unavailable, exit 2, against a matching disposable window process. Capture with consent and interactive NSColorSampler sampling remain untested. |
| macOS window enumeration and positioning | Native fail-closed path; manual path compiled | AX trust false and execution returned unavailable, exit 2. Enumeration, move and restore with consent remain untested. |
| macOS Intel | Cross-built | Swift native-integration probe compiled with warnings as errors as an x86-64 Mach-O. Intel execution and Tauri x86-64 build remain untested. |
| Linux X11 probe | Container ARM64 | ARM64 ELF built with warnings as errors. Xvfb/Openbox passed shortcut register/release, fixture pixel matching, EWMH enumeration and resize, and private selection UTF-8 round trip. Exit 2 verified for missing display and identified Wayland even with DISPLAY set. The initial F19 fixture lacked a keymap entry and passed after switching to F8. Native Xorg activation and app-to-app clipboard remain untested. |
| Linux portals | Container ARM64, isolated D-Bus | No portal service was present. Availability reported each interface unavailable and PickColor returned exit 2. Real GNOME/KDE/wlroots routing, consent, and user-selected output remain untested. |
| Dependency tools | Container OSV scan plus local npm and cargo tree | Three Rust flags, including the Linux GTK binding issue. npm reported zero. See [dependency review](../discovery/COMPETITIVE_ANALYSIS.md). |

## Target qualification plan

| Target | Required environment | Tests before a capability is advertised |
| --- | --- | --- |
| Linux X11 ARM64 and x86-64 | Named Xorg desktop sessions, baseline distro versions recorded. Xvfb remains an automated protocol smoke check. | EWMH hints, enumeration and stale window races, shortcut activation and conflicts, multiple displays and coordinate transforms, explicit capture, clipboard lifetime and INCR, tray detection, provider-specific sleep release. |
| GNOME Wayland ARM64 and x86-64 | Native Wayland apps and XWayland enabled, named GNOME/portal versions | Portal method and user consent where supported, focused paste/copy, absent tray route, default-disabled foreign geometry and no XWayland fallback. |
| KDE Plasma Wayland ARM64 and x86-64 | Native Wayland, named Plasma/KWin/portal versions | Portal routing and parent handle, shortcut restore and conflicts, focused clipboard, StatusNotifierItem or fallback, no geometry until an explicitly installed supported integration is verified. |
| wlroots Wayland ARM64 and x86-64 | A named compositor and actual portal mapping, start with Sway. Repeat for any separately supported compositor. | Granted interfaces and backend versions, no assumes-all-wlroots behavior, focus/seat quirks, capture source limits, optional tray, disabled capabilities with unavailable portal/backend. |
| macOS ARM64 and x86-64 | Target minimum OS and current supported release on actual Apple and Intel hardware | Native locked host builds, signed demo bundle, Screen Recording/Accessibility granted, denied and revoked, shortcut conflict/layout and menu behavior, clipboard cross-app transfer, sleep assertion timeouts, mixed-DPI/HDR and multiple monitors. |

Across target rows test assistive technology and keyboard focus, forced scaling/contrast, policy denial and user cancellation, slow OS services, sleep/wake, login/logout, packaging/upgrade, no-clobber file operations, settings corruption, process exit and resource cleanup. Recording a passing build does not promote desktop integration support.
