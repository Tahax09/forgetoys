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

## Stage 1 qualification evidence · 24 November 2026

| Target and evidence class | Run | Status or remaining qualification |
| --- | --- | --- |
| macOS ARM64 · native Apple Silicon | Rust 1.100 locked workspace tests, all-targets/all-features Clippy, optimized host build, and unsigned local .app. A release build with measurement enabled exercised a real WKWebView. The fixture verified six entries, focus, Color Picker status, preference round trips, malformed/unknown command rejection, and creation/removal of the optional status item. | Foundation smoke checks passed. VoiceOver and external AX inspection were unavailable because the test process lacked Accessibility trust. No trust prompt was issued. Signing, minimum-OS hardware, long-run resource and third-party accessibility qualification remain open. |
| Linux ARM64 · container (Ubuntu 24.04, Docker Desktop on M3 Pro) | `scripts/linux-container-smoke.sh`: locked release host build with distro `libwebkit2gtk-4.1-0` 2.52.6-0ubuntu0.24.04.2, all 11 workspace tests pass, and the real WebKitGTK dashboard passed the native smoke under Xvfb with `XDG_SESSION_TYPE=x11` (IPC rejection, focus, capability states, shortcut dialog, theme, zero CSP violations, persisted settings). WebKit sandbox disabled inside the disposable container only. | Container evidence. No desktop session, compositor, portal or Orca. The GLib gate blocks production qualification. |
| Linux x86-64 · target graph only | Resolved the locked Linux x86-64 graph and added the native runner matrix entry. | No x86-64 build or execution evidence. Same GLib gate. |
| macOS x86-64 · target graph only | Resolved the locked macOS x86-64 graph and added the Intel runner matrix entry. Stage 0 Swift cross-build is recorded above. | No Stage 1 Intel build, WebView or machine evidence. |
| Ubuntu ARM64 and AMD64 · VM desktop | Access was not provided. | Pending. Record exact architecture, distribution and X11, GNOME Wayland, KDE Wayland or wlroots separately when available. Orca and portal consent remain unverified. |
| Frontend · Playwright on native macOS ARM64 (Fluent 2 UI amendment) | Locked npm install, Biome lint, 6 Node unit tests, strict typecheck, production build. Playwright 1.65.1 with Chromium and WebKit 27.2 (Playwright build, not WKWebView): 68 tests per run, two consecutive clean runs. 27 screenshot baselines per engine (54 total) cover nine pages × light/dark, 900/560/420 px windows, 2× HiDPI, open combo box, search suggestions, shortcut dialog, navigation overlay and read-only state. axe-core WCAG 2.0–2.2 A/AA: zero violations on every page and open popup tested. Keyboard: skip link, ⌘F search, combobox, listbox, menu, dialog focus trap/restore, heading focus on navigation, 200% zoom reflow without horizontal scroll. | Partial accessibility evidence. No VoiceOver or Orca pass. Baselines are darwin-only. |
| Frontend · real WKWebView, native macOS ARM64 | Release build with `measurement` feature, `scripts/verify-macos-webview.py`: macOS presentation selected, opaque material reported, six records, unknown/extra-field/ungranted IPC rejected (incl. `plugin:window|close` after adding drag permissions), skip link, heading focus, Color Picker capability states, enable toggle persisted through IPC, shortcut sheet with Save disabled and Escape close, theme menu to Dark, menu bar item created and removed, zero CSP violations. Overlay title bar with native traffic lights. | Passed. Native glass not rendered (ADR 0005). Not a VoiceOver test. |
| macOS native chrome · native macOS 27.2.1 ARM64 (Xcode 27.2, SDK 27.2) | Swift shell built by `build.rs`; native smoke: shell installed, page in content-only mode, Liquid Glass material reported, sidebar navigation and search messages, route sync (`shell_route` traced), unknown route rejected. Post-layout introspection: 3 glass, 2 visual-effect views, split view, toolbar, AppKit 2775. Own-window captures (light, dark, scrolled Color Picker, inactive window) show system traffic lights, glass toggle button, native search field, translucent sidebar with desktop tint, SF Symbols in accent color. | Passed. Not verified: Reduce Transparency / Increase Contrast / Show Borders toggles, VoiceOver, side-by-side with Finder/System Settings/Maps (needs Screen Recording), macOS 14–15 and Intel. |
| CI · workflow prepared | Four native-architecture build/test jobs and a security job. Workflow syntax parsed locally and runner architecture labels checked against GitHub reference. | No hosted execution. Linux workflow output remains verification-only. |
| Supply chain · local tools | OSV scanned both lockfiles, cargo-deny checked Rust licenses/source/bans, npm declarations checked against the approved list, Gitleaks scanned Git history, and Syft generated an SPDX 2.3 source inventory. | Rust license/source checks passed with transitive duplicate-version warnings. npm scan had no findings. OSV remains failing on reviewed RustSec findings and Linux production stays blocked. Source SBOM excludes distro packages and does not substitute for per-artifact release notices. |

### Stage 1.1 stabilization · 25 November 2026

| Item | Evidence class and result | Status |
| --- | --- | --- |
| Playwright first-run failure | Native macOS ARM64. Cold Vite cache ruled out (four runs with `node_modules/.vite` removed: 134/134 each). Reproduced: with `vite preview` holding Vite's default preview port 4173, `reuseExistingServer: true` attached to it and its SPA fallback answered `/tests/browser.html` with 200, so 120+ tests failed against the wrong bundle. Fix: dedicated port 4317 and `reuseExistingServer: false`; a busy port now fails at startup with an explicit message. After the fix 21 full runs: one WebKit failure (`fluent light diagnostics`) immediately after the aborted run under load, then 20 consecutive clean runs (134/134); the test passed 30/30 in isolation. Recorded as a load-related flake, not masked with retries. | Fixed; flake monitored |
| Native chrome warm open, GPU, cleanup | Native hardware, controlled load. See [performance](../PERFORMANCE_BUDGETS.md#stage-11-stabilization--25-november-2026). Bimodal warm-open stall found and fixed. | Met |
| Native chrome after fix | Real WKWebView smoke (`verify-macos-webview.py`) passed; post-layout introspection 3 glass, 2 visual-effect views, split view, toolbar; own-window capture. | Passed |
| macOS accessibility preferences | User approved display-preference toggles (not VoiceOver). `defaults write com.apple.universalaccess` refused by macOS TCC; no setting changed; originals (all off) re-read. | Pending release gate: toggle by hand or grant Full Disk Access |
| VoiceOver | Not run (user declined VoiceOver in this pass). | Pending release gate |
| Linux rebuild and smoke after native-chrome changes | Docker Desktop stopped and not restarted (not authorized). Ubuntu 26.04 ARM64 VMware VM running but unreachable from the host (`No route to host` on SSH; Local Network access or guest credentials needed). Native-chrome code is `cfg(target_os = "macos")`-gated and the Swift build runs only for macOS targets (code review only, no Linux compile). | Pending release gate |
| Linux x86-64, Intel Mac, KDE/wlroots, Orca, hosted CI | No environment. | Pending release gates |
| GLib advisory (RUSTSEC-2024-0429) | Unchanged. Linux production block preserved; no patch, fork, suppression or risk acceptance. | Blocking Linux production |

### Stage 2 portable utilities · 25 November 2026

| Item | Evidence class and result | Status |
| --- | --- | --- |
| Core logic | Native macOS ARM64. `cargo test --workspace --locked`: 49 core tests pass (plus 1 release benchmark ignored by default) and 7 host tests pass; property tests: 20,000 color cases, 5,000 gamut cases, 3,000 × 21 text cases, 2,000 JSON trees, 300 rename option sets. Two text defects found by property tests and fixed. | Passed |
| Real app, end to end | Native WKWebView, measurement build (`verify-macos-webview.py`): runtime gating, strict inputs (paths smuggled in arguments rejected), host-simulated drop, preview, a real rename on disk with content preserved, plan reuse refused, a real PNG resize, journal removed, events recorded without payloads. | Passed |
| UI | Playwright Chromium and WebKit (not WKWebView): 166 tests. Seven runs: six clean, one 164/166 while unrelated user workloads held the load average near 50 (failure names not captured; same load flake as Stage 1.1, no retries added); new Fluent and macOS baselines for the three tools in light and dark; axe WCAG 2.2 A/AA zero violations on every tool page; clipboard access trap; collision and invalid-pattern states. | Passed |
| macOS file panel | `NSOpenPanel` sheet compiled and wired; not driven by an automated test (needs UI interaction). | Pending manual check |
| Linux file paths | `renameat2(RENAME_NOREPLACE)`, hard-link fallback and drop handling written for Linux but not compiled or run on Linux (no reachable VM; Docker not authorized). | Pending release gate |
| Advisories | OSV API query of both lockfiles (542 packages): only the three previously reviewed RustSec entries (glib gate, chrono unused edge, proc-macro-error); none for new crates. cargo-deny and Docker-based Syft/Gitleaks not available in this session. | Partial |
| VoiceOver, Orca, keyboard on real apps | Not run. | Pending release gate |

### Stage 3 stabilization · 26 November 2026

| Item | Evidence class and result | Status |
| --- | --- | --- |
| Unidentified Playwright failures (Stage 1.1 WebKit diagnostics; one Stage 2 run at 164/166) | Native macOS ARM64. 15 consecutive full runs (2,490 test executions) with JSON results and failure traces, load average 7–37: zero failures. Stress: `--repeat-each=5` at 6 and 12 workers (1,660 executions): zero failures. The earlier failures left no error output, so their cause is **unknown**; they are not attributed to load. `trace: "retain-on-failure"` is now on, so any recurrence keeps a trace in `test-results/`. | Not reproduced; monitored |
| Native macOS file chooser (`NSOpenPanel`) | Needs interactive UI control; this session has none and Accessibility/automation permissions were not granted. | Pending manual check |
| cargo-deny, OSV, Gitleaks, SPDX | Restored as local tools (cargo-deny 0.22.1, osv-scanner 2.7.1, gitleaks 8.30.1, syft 1.57.2); `scripts/security-checks.sh` now prefers them and falls back to the pinned images only when Docker runs. On `222d789`: cargo-deny bans, licenses and sources ok; advisories report only RUSTSEC-2024-0429 (glib, Linux gate) and RUSTSEC-2024-0370 (proc-macro-error); OSV the same plus the unused chrono edge; Gitleaks no leaks; SPDX 2.3 source SBOM with 436 packages. Overall exit 1 as expected while the GLib gate is open. | Passed except the known gate |
| Linux, Intel Mac, AMD64, VoiceOver, Orca, hosted CI | No environment or not authorized. | Pending release gates |

### Stage 3 native productivity utilities · 26 November 2026

| Capability | Evidence class and result | Status |
| --- | --- | --- |
| Core engines (palette ranking, calculator, shortcuts, Awake state machine, settings v2 migration, color history) | Native macOS ARM64: 69 core tests (1 release benchmark ignored by default), property tests (calculator 50,000 cases, search 5,000). Release: palette search 1.54 ms over 2,000 entries. | Verified |
| Host | 14 host tests: strict Stage 3 inputs, palette-only origin, factory per utility, every capability file registered in `tauri.conf.json`, hot-key code mapping, Awake release on disable/replace/drop. | Verified |
| Command Palette in the real app | Real WKWebView smoke: shortcut registered through Carbon (`active`), reserved chord refused, custom chord registered, all shortcuts unregistered when disabled, palette window opened, palette commands refused from the dashboard by the ACL. Measurement build: first open (WebView construction and app listing) 211–222 ms; warm show median 22.8 ms, p95 28.9 ms (n = 27; load average 6–10). | Verified (macOS) |
| Awake | Real app: `pmset -g assertions` lists the app's `PreventUserIdleDisplaySleep` assertion while on; it is gone after the app quits. | Verified (macOS) |
| Color Picker | Real app: conversion, contrast, copy restricted to color text (clipboard saved and restored by the driver), history remembers only while on and is deleted when turned off. Interactive `NSColorSampler` and the Wayland PickColor portal need a click on the screen. | Manual entry verified; sampling **implemented, not verified** |
| Hidden bug caught | The smoke found that new utilities had no runtime factory and that the palette capability was not listed in `tauri.conf.json` (silently ignored by Tauri); both fixed and now covered by tests. | Fixed |
| UI | Playwright Chromium and WebKit: 208 tests, two consecutive clean runs; palette window and three new tool pages in both presentations and themes; axe zero violations (axe caught a 4:1 selection contrast in the macOS palette, fixed). | Verified (browser engines, not WKWebView) |
| Intel macOS | Cross-built x86-64 binary (official Rust 1.100.0 toolchain in an isolated scratch directory) passed the full real-WKWebView smoke under **Rosetta 2** on Apple Silicon. | Translated execution; native Intel hardware pending |
| Linux aarch64 and x86-64 | `cargo clippy --all-targets --all-features -D warnings` for both targets with a stub `pkg-config` (type-check only, no linking or execution). Found and fixed two Linux-only compile errors. | Type-checked; runtime pending |
| Wayland global shortcuts | Not implemented (GlobalShortcuts portal); reported unsupported; no XWayland fallback. | Unsupported |
| X11 color sampling | Not implemented; reported unsupported. | Unsupported |
| VoiceOver, Orca, hosted CI, Linux desktops, native Intel, multi-monitor/HDR sampling | No environment or interaction. | Pending release gates |

### Stage 3.1 native runtime qualification · 26 November 2026

Linux access diagnosis (read-only; no network, firewall or VM changes): the only Ubuntu guest on this Mac (VMware Fusion, "Nika 26.04 D", ARM64, NAT) was powered off; when it ran earlier the host got `No route to host` on port 22 although the NAT route existed (consistent with macOS Local Network privacy for the calling app or no listening sshd in the guest). No SSH key or credentials for it exist on the Mac and the SSH agent is empty. No AMD64 Ubuntu environment was found: Tailscale is stopped, previously known hosts 192.168.99.102/104 and 100.72.62.28 do not answer on port 22, and UTM's VM list needs Automation permission. The user chose to keep Linux pending; no connection was retried.

| Platform / session | Batch Rename, Image Resizer, Text | Command Palette (discover, launch) | Global shortcut | Awake | Clipboard | Color sampling | File chooser | File drop |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| macOS 27.2 ARM64 · native | Pass | Pass | Pass (Carbon) | Pass (`pmset`) | Pass | Untested (needs a click; [checklist](MACOS_MANUAL_CHECKLIST.md)) | Untested (needs a click) | Pass for host handling (simulated drop); Finder drag untested |
| macOS x86-64 · **Rosetta 2** on Apple Silicon | Pass | Pass | Pass | Pass | Pass | Untested | Untested | Pass for host handling (simulated) |
| macOS x86-64 · native Intel | Untested | Untested | Untested | Untested | Untested | Untested | Untested | Untested |
| Linux ARM64 / x86-64 · X11 | Untested (type-checked) | Untested (type-checked) | Untested (X11 key grab) | Untested (Inhibit portal, probed) | Untested (GTK) | Untested (PickColor portal if advertised, else unsupported) | Untested (FileChooser portal if advertised) | Untested |
| Linux · GNOME Wayland | Untested | Untested | Untested (GlobalShortcuts portal if advertised, else unsupported) | Untested | Untested | Untested (PickColor portal) | Untested (portal) | Untested |
| Linux · KDE Plasma Wayland | Untested | Untested | Untested (portal) | Untested | Untested | Untested (portal) | Untested (portal) | Untested |
| Linux · wlroots (e.g. Sway) | Untested | Untested | Untested (portal if the backend offers it) | Untested | Untested | Untested (portal) | Untested (portal) | Untested |

Pass = run on that platform in this or the Stage 3 session; Untested = no environment; type-checked = `cargo clippy -D warnings` for aarch64 and x86-64 Linux with a stub `pkg-config` (no linking or execution). Portal-backed rows are decided at startup from the portal's advertised interface versions and fail closed when an interface is missing.

Stage 3.1 runtime results on macOS (native ARM64 unless noted):

| Check | Result |
| --- | --- |
| Real-WebView smoke, ARM64 | Pass (3.1 s) after all Stage 3.1 changes |
| Real-WebView smoke, x86-64 under Rosetta 2 | First launch of a freshly built binary **failed** the harness's fixed ~15 s window at load average ~100; immediate rerun passed in 7.4 s. Suspected cause: first-launch Rosetta translation plus load (not proven). Harness now has an explicit 60 s deadline and reports elapsed time and host state |
| Idle, no utilities, 5 min | 0.010 % of one core, 54–55 MB footprint, 0 inet sockets (Networking helper only) |
| Idle, Command Palette + Awake + Color Picker on, palette hidden but warm, 5 min | 0.21–0.36 % of one core, 99–108 MB (WebContent and GPU helpers alive). Search-field blur on hide did not change this |
| Same, after the hidden palette is released | 0.013–0.020 % of one core, 54.1–54.5 MB (two runs, 150 s and 300 s). The palette now releases its WebView after 2 minutes hidden |
| Measurement error found and discarded | One 300 s run read 1.7 % because a second app instance I started for observation overlapped the window and its new WebKit helpers were attributed to the measured app |
| Playwright | After the Stage 3.1 UI changes (212 tests) at load average 140–183 (unrelated workloads: a process at ~400 % CPU and a running Docker VM): the snapshot-update run took 1.7 h with 173 passed and 39 not passed, and the next run had 6 Chromium "macos light" failures; their messages were not retained because each run clears `test-results/`. A third run's summary was not captured. A targeted rerun of the failing group passed 27/27. Two consecutive full runs at load 10–53 then passed 212/212 with nothing in the new failure log. Cause of the loaded-run failures: **unknown**, not attributed to load without the messages. A new reporter appends every failure with its message, load and trace path to `test-failure-log/failures.jsonl`, which later runs do not clear |
| Warm-open and palette latency re-measurement | Not repeated: the load average stayed above 40 for hours (unrelated workloads), so controlled numbers were not possible. Stage 3 values stand |
| Security | cargo-deny bans/licenses/sources ok; only the reviewed glib and proc-macro-error advisories; no leaks; dependency boundaries hold; SPDX 454 packages |

Stage 3.1 changes, all type-checked for both Linux targets and run on macOS: XDG GlobalShortcuts portal for Wayland shortcuts (state "pending" until the desktop confirms), PickColor portal on X11 when advertised, FileChooser portal for Linux file selection, portal probing at startup for sampling, shortcuts, sleep inhibition and file choosing, a portable real-app smoke that follows reported capabilities (so CI and a future Linux VM can run it), a dependency-boundary check, a macOS manual checklist, and an updated (not pushed, no remote configured) hosted CI workflow with native ARM64/x86-64 macOS and Linux jobs, real-WebView smokes and Playwright trace upload.

### Reproduction

```sh
(cd apps/desktop && npm ci --ignore-scripts && npm run lint && npm test && npm run build)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build -p ldu-desktop --release --locked --features measurement
python3 scripts/verify-macos-webview.py target/release/ldu-desktop
python3 scripts/measure-macos-stability.py target/release/ldu-desktop --runs 3 --cycles 20 [--web-chrome]
bash scripts/security-checks.sh
```

The host smoke driver requires a logged-in macOS GUI session, and the security script requires Docker and cargo-deny. A nonzero overall security result is expected while the [Linux advisory](../security/THREAT_MODEL.md#stage-1-dependency-gate) remains open. Benchmark commands and limitations are in the [performance budgets](../PERFORMANCE_BUDGETS.md).

## ForgeToys integration · 26 November 2026

Stage 3.1 evidence accepted at `976e4f4`. The integration below used native Apple Silicon macOS 27.2.1, build 26B131, and Xcode 27.2. External qualification remains open.

| Check | Result |
| --- | --- |
| Branding and packaging inputs | Master SVG matches the supplied SHA-256. Five wordmarks contain Manrope outlines, token checks pass, and macOS light/dark exports were visually inspected from 16 to 1024 px. The 16 px export retains the toolbox silhouette with limited detail. Xcode compiled the layered icon. Apple `iconutil` verified all ten ICNS slots. PNG and seven-size ICO structure checks passed. Windows installation and native icon appearance checks are pending. |
| Frontend and WebView | Locked npm install, lint, seven frontend unit tests, typecheck and production build passed. Lint retains eight existing CSS specificity warnings. Real WKWebView passed in 5.3 s, exercising native Liquid Glass, offline image loading under CSP, utility and shortcut IPC, menu bar template creation and removal, file fixtures, explicit clipboard and Awake lease cleanup. [About capture](../design/native/forgetoys-about.png) · [Dashboard capture](../design/native/forgetoys-dashboard.png) |
| Accessibility and contrast | Chromium and WebKit passed all 212 tests during snapshot update and again in a fresh comparison (50.8 s), including axe and keyboard checks. Brand text roles over their specified surfaces measured at least 5.01:1. Sampled About capture text was 4.67:1 or higher. The OS-styled native sidebar group heading rendered at approximately 1.9:1 in that capture. Keep native contrast settings, active-state contrast and VoiceOver checks open. |
| Regression failures retained | One comparison began during npm installation and failed before running tests. A later comparison recorded 212 browser-launch failures after the browser cache disappeared. The persistent failure log and command output retain those results. After restoring the matching browsers to the workspace, the fresh comparison passed. |
| Rust and migration | Formatter and locked Clippy passed. Core tests 69 passed with one benchmark ignored. Host tests 18 passed, including four identity migration cases. Real WKWebView imported a disposable version-0 config, upgraded it to version 2, preserved the original and its archive, and confirmed a second process exited before opening a WebView. A later offline Clippy attempt stopped before compilation because the cache lacked the locked `adler2` archive. |
| Local app bundle | Offline Tauri packaging stopped on the missing locked `adler2 2.0.1` archive. Automatic review declined an online dependency restore. Full bundle metadata and integrity verification remain pending. The verification workflow includes an unsigned macOS bundle check for both architectures. |
| Security and SBOM | OSV reported GLib `RUSTSEC-2024-0429`, `proc-macro-error` `RUSTSEC-2024-0370`, and the chrono lockfile entry `RUSTSEC-2026-0543`. Cargo-deny advisory checks failed. Bans, licenses, sources, npm license declarations, dependency boundaries and the Git history secret scan passed. Syft regenerated `artifacts/source.spdx.json` as SPDX 2.3 with 454 package entries. |
| Remaining platform evidence | ForgeToys x86-64 execution was not rerun. Stage 3.1 Rosetta evidence remains translated. Earlier Linux results remain type-check only. Native Intel, Linux desktops, macOS manual checks, VoiceOver, Orca and hosted CI stay pending. Linux production packaging stays blocked. |

## B7 packaging and sidebar contrast · 26 November 2026

Native Apple Silicon macOS 27.2.1, Xcode 27.2. The locked Cargo and npm dependency fetches used crates.io and npm. Both lockfile SHA-256 values matched their pre-fetch values.

| Check | Result |
| --- | --- |
| Standard macOS development bundle | Tauri built `ForgeToys.app` from cached locked inputs in offline mode. Metadata verified `ForgeToys` 0.1.0, `io.github.tahax09.forgetoys`, minimum macOS 14.0, `forgetoys` as the ARM64 executable, and the exact approved ICNS. The bundle passed strict resource verification after local ad hoc signing. Developer ID signing and notarization remain release gates. |
| Standard bundle startup | Using a disposable home and the normal macOS Application Support paths, the bundle migrated a version-0 settings fixture to version 2, preserved the source and its archive, and recorded only one startup across two launches. |
| Packaged native WebView | The separate measurement bundle passed migration, duplicate-instance, native chrome, IPC, file workflow, clipboard, shortcut, Awake and CSP checks in 5.0 s. |
| Sidebar heading contrast | The app's SwiftUI section headers inherited the sidebar's muted default. Setting the app-supplied text to the system primary label style raised the sampled `System Tools` heading from 1.92:1 to 19.26:1 in light mode and from 2.43:1 to 12.67:1 in dark mode. Native glass and toolbar were present in both modes. [Updated About capture](../design/native/forgetoys-about.png). |
| Regression checks | Formatter, locked Clippy, 87 Rust tests with one ignored benchmark, seven frontend tests and both production builds passed. Chromium and WebKit passed all 212 Playwright checks. |
| Preserved failures | Offline npm initially lacked the locked Vite archive. One Swift compile received the same cache path in two spellings and reported a duplicate Clang module, then crashed. A fresh canonical module-cache path passed. An unsealed development bundle failed signature resource verification and was retained in logs before ad hoc signing. |
| Remaining qualification | Native Intel, Linux desktops, VoiceOver, Orca, manual macOS color sampling and file selection, native accessibility preferences and installed icon appearance remain pending. Linux production packaging stays blocked by RUSTSEC-2024-0429. |

### First hosted B7 run

[Verify run 45850419377](https://github.com/Tahax09/forgetoys/actions/runs/45850419377) ran on commit `47b94f0` on 26 November 2026. Diagnosis and the local workflow correction followed on 27 November 2026.

| Job | Hosted result |
| --- | --- |
| Repository | Markdown, repository metadata, and YAML checks passed. |
| Linux ARM64 and x86-64 | Both hosted jobs passed Rust and frontend checks and the real WebKitGTK smoke under Xvfb. Playwright exercised behavior and axe with the existing Linux snapshot policy. Linux compositor desktop and Orca qualification remain pending. |
| macOS ARM64 and x86-64 | Both jobs failed the same 44 Chromium screenshot comparisons and passed the other 168 Playwright tests, including all WebKit tests. Both Swift compiles failed because the default SDK did not declare `WKWebView.obscuredContentInsets`. See [B7.1 diagnosis](#b71-hosted-ci-stabilization--27-november-2026). |
| Security | Failed on the existing GLib, `proc-macro-error`, and chrono advisory findings. License, source, dependency-boundary and secret checks passed. The run retained its security log and a 454-package SPDX 2.3 SBOM. RUSTSEC-2024-0429 continues to block Linux production packaging. |

## B7.1 hosted CI stabilization — 27 November 2026

| Evidence | Result |
| --- | --- |
| Hosted macOS environments | ARM64 ran macOS 15.8.2 (24H232, image 20261118.0550.1). Intel ran macOS 15.7.9 (24G830, image 20260824.0482.1). Both inventories list Xcode 16.4 as default and Xcode 26.3 with SDK 26.2 as installed. Playwright 1.65.1 used Chromium headless shell 159.0.8154.6 (1255) and WebKit 27.2 (2388, macOS 15 builds). The sampled dashboard traces have the same 1280 × 800 viewport, DPR 1, and `en-US` request locale. All 44 image pairs retain matching dimensions, including the narrow viewport and HiDPI cases. Light and dark cases follow fixture appearance. The original artifacts do not record the runner preference domain or resolved system font face. [ARM64 image inventory](https://github.com/actions/runner-images/blob/macos-15-arm64/20261118.0550/images/macos/macos-15-arm64-Readme.md) · [Intel image inventory](https://github.com/actions/runner-images/blob/macos-15/20260824.0482/images/macos/macos-15-Readme.md). |
| Screenshot isolation | On ARM64 macOS 27.2.1 (26B131), the same locked Playwright and browser versions passed the original 212 tests with overlay scrollbars. Disabling Chromium's overlay feature measured a 15 px stable gutter and reproduced the same 44 Chromium failures, with the remaining 62 Chromium tests passing. All 44 locally reproduced actual images matched both hosted actuals at the original 0.002 pixel-ratio comparator. The hosted architectures also matched each other at that tolerance. On the light macOS dashboard, the gutter shifts the rightmost card edge by 11 px because the baseline has 4 px of spare width beyond the page's maximum. The matching repro accounts for the layout and glyph shifts without requiring a change to application CSS, fonts, branding or chrome. |
| Screenshot fix and verification | The macOS Chromium project explicitly enables overlay scrollbars. Playwright pins the default browser locale and light appearance, and records browser version, viewport, DPR, locale, appearance, computed font stack and measured gutter. CI also records macOS and SDK inventory and host preferences. The final local suite passed 214 tests across Chromium and WebKit, including the two new rendering diagnostics. Both existing snapshot directories and the comparison tolerance are unchanged. |
| SDK and runtime | CI validates Xcode 26.3 and SDK 26.2 before exporting `DEVELOPER_DIR`. A local shell test with stubbed Xcode tools accepted the expected pair and rejected missing or mismatched versions. Local Xcode 27.2 (27B52, SDK 27.2) type-checked the native Swift sources for ARM64 and x86-64 with the macOS 14 deployment target. The release-mode measurement build passed the real WKWebView smoke on native ARM64. A separate development bundle passed strict ad hoc signature and bundle inventory verification. The exact hosted SDK selection and macOS 15 runtime behavior await a feature-branch run. |
| Local build and security | Frontend lint passed with eight existing CSS warnings. All seven frontend tests, TypeScript and Vite build, Rust formatting, locked Clippy and 87 Rust tests passed with one pre-existing ignored benchmark. Repository, YAML and brand checks passed. The unchanged security scan failed on the same advisories. Bans, licenses, sources, dependency boundaries and secret checks passed. The SPDX 2.3 inventory contains 454 packages. [Advisory reconciliation](../security/THREAT_MODEL.md#b71-advisory-reconciliation). |
| Preserved artifacts | Original hosted ARM64 screenshots and traces and the hosted security evidence are under the checkout's ignored `artifacts/b7/`. The hosted Intel download, local reproduction images and traces, image comparison table, final diagnostics and verification logs are under `artifacts/b7.1/`. |
| Remaining gates | Hosted B7.1 verification, native Intel hardware, Linux desktops and compositor sessions, VoiceOver, Orca, interactive macOS sampling and file choice, macOS accessibility preferences, installed icon appearance and external trademark clearance remain pending. Linux production packaging remains blocked. Stage 4 remains pending. |

### B7.1 draft PR verification

Draft PR #1 contains `988d108` and `23b7875`. All six checks finished on the pull request and push runs. [Draft PR](https://github.com/Tahax09/forgetoys/pull/1) · [PR Verify](https://github.com/Tahax09/forgetoys/actions/runs/46029729830) · [Push Verify](https://github.com/Tahax09/forgetoys/actions/runs/46029698028)

| Check | Pull request | Branch push |
| --- | --- | --- |
| Repository | Passed. | Passed. |
| macOS ARM64 | Xcode 26.3 (17C529) / SDK 26.2, Rust checks, native WKWebView smoke and development bundle passed. Playwright recorded 169 passes, 44 Chromium screenshot mismatches and one gutter diagnostic failure. | Same result. |
| macOS x86-64 | Xcode 26.3 (17C529) / SDK 26.2, Rust checks and development bundle passed. Playwright recorded 169 passes, 44 Chromium screenshot mismatches and one gutter diagnostic failure. The native smoke hit the settings polling race. | Same visual and build results. The native smoke timed out after 60 seconds. It reached native search and the log contained no failed assertion. |
| Linux ARM64 | Frontend, Playwright behavior and axe, Rust build and tests, and WebKitGTK smoke under Xvfb passed. | Passed. |
| Linux x86-64 | Frontend, Playwright behavior and axe, and Rust build and tests passed. The Xvfb smoke hit the settings polling race. | Passed including the Xvfb smoke. |
| Security | Reported the expected GLib, proc-macro-error and Chrono advisories. | Same advisory failure. |

The hosted Chromium diagnostics measured a 15 px gutter on both macOS architectures despite the overlay feature flag. All 44 PR failure images matched across architectures. The ARM64 images also matched the original hosted ARM64 and local forced-classic images at the existing comparator. The local follow-up normalizes only the main content gutter during macOS Chromium screenshot capture. The other assertions use the regular layout. All 214 local cases passed. All 107 Chromium cases also passed with classic scrollbars forced, and the diagnostic measured 15 px before normalization and 0 px for capture.

The smoke driver now waits when its settings poll sees the version-0 fixture copied by identity import. The real local WKWebView smoke passed with the first poll deliberately made to observe that fixture. The existing final migration and smoke assertions still establish success. The separate Intel branch-push timeout remains unresolved. Failure images, traces, security output and smoke logs are retained under the ignored `artifacts/b7.1/hosted-rerun/` directory. The local follow-up needs an authorized push for hosted verification.

### B7.1 hosted follow-up at ac394f5

All six checks finished on both runs. Both macOS jobs selected Xcode 26.3 (17C529) and SDK 26.2, and both verified their Rust builds and development bundles. [Draft PR #1](https://github.com/Tahax09/forgetoys/pull/1) · [PR Verify](https://github.com/Tahax09/forgetoys/actions/runs/46070482865) · [Push Verify](https://github.com/Tahax09/forgetoys/actions/runs/46070477985)

| Check | Hosted result |
| --- | --- |
| Repository | Passed on both runs. |
| macOS ARM64 | Native WKWebView passed on both runs. Playwright passed 213 of 214 on both runs. |
| macOS x86-64 | Playwright passed 213 of 214 on both runs. The native WKWebView smoke passed in 6.5 seconds on the push run. The PR run timed out after 60.1 seconds with the host still running. |
| Linux ARM64 | Build, tests and Xvfb WebKitGTK smoke passed on both runs, including migration and persisted settings. |
| Linux x86-64 | Build, tests and Xvfb WebKitGTK smoke passed on both runs, including migration and persisted settings. |
| Security | Expected failure on GLib, proc-macro-error and Chrono. Linux production packaging remains blocked. |

Hosted Chromium diagnostics measured a 15 px regular gutter and a 0 px screenshot gutter on both macOS architectures. All 44 earlier screenshot mismatches cleared. The stylesheet is scoped to screenshot assertions in macOS Chromium, and the viewport and overflow assertions still use the regular layout. The remaining mismatch was `macos-shortcut-dialog.png`. At the existing comparator, the local reduced-transparency reproduction matched both hosted actuals and the default transparency reproduction matched the existing baseline. The local follow-up explicitly checks the reduced-transparency styling and captures the baseline using the default preference. The local suite passed 214 of 214. The baseline files and comparison tolerances are unchanged.

The Intel PR timeout is distinct from the previous settings polling exception. The measurement build took 52 seconds, and the smoke deadline expired after another 60.1 seconds. Buffered output showed `dashboard → awake → search → awake` and an installed macOS 15 native shell. The captured output lacks per-route elapsed time, the failing WebView assertion and a live stack sample. The follow-up harness records elapsed times for observed startup, route and settings events and captures process state and a bounded macOS stack sample before terminating a timed-out host. A normal local WKWebView run passed, and a deliberately shortened local timeout retained the requested process diagnostics and exited nonzero. The intermittent Intel smoke remains open. Run logs, phase timing, failure screenshots and traces are retained in the ignored `artifacts/b7.1/hosted-follow-up/` directory.

### B7.1 hosted follow-up at 24c4dc2

Both runs finished all six checks. The macOS jobs selected Xcode 26.3 (17C529) with SDK 26.2 and passed their Rust build, tests and development bundle checks. [Draft PR #1](https://github.com/Tahax09/forgetoys/pull/1) · [PR Verify](https://github.com/Tahax09/forgetoys/actions/runs/46072880795) · [Push Verify](https://github.com/Tahax09/forgetoys/actions/runs/46072871164)

| Check | PR and push results |
| --- | --- |
| Repository | Passed both. |
| macOS ARM64 | 214/214 Playwright checks on each run. WKWebView smoke passed in 3.2 s on the PR and 3.3 s on the push. |
| macOS x86-64 | 214/214 Playwright checks on each run. WKWebView smoke timed out on both runs. |
| Linux ARM64 | Build, tests, settings migration and WebKitGTK smoke under Xvfb passed on both runs. |
| Linux x86-64 | Build, tests, settings migration and WebKitGTK smoke under Xvfb passed on both runs. |
| Security | Expected failures for GLib, proc-macro-error and Chrono. Security remains required and Linux production packaging remains blocked. |

Hosted macOS Chromium reported reduced transparency and a 15 px regular gutter. The tests exercised the reduced-transparency scrim and captured the normal-transparency baseline with a 0 px screenshot gutter. Emulation and gutter styling are scoped to the tests. Production styles, functional layout checks, baseline images and the 0.002 comparator tolerance are unchanged.

### Intel WKWebView reliability blocker

Both Intel hosts ran macOS 15.7.9. They observed settings v2 at +0.51 s (PR) and +0.33 s (push), installed the native shell and reported `dashboard → awake → search → awake`. The last route was observed at +4.79 s and +3.20 s. Both hosts were still alive at the 60.2 s and 60.1 s deadlines, with 2.61 s and 1.40 s of process CPU time. The one-second samples showed the main thread waiting for AppKit events. This places the stall after settings migration and near native navigation. The samples do not identify the failed WebView assertion or establish the timeout's cause. The 6.5 s Intel pass at `ac394f5` establishes that the smoke can pass on that runner class.

A local AppKit and SwiftUI probe on macOS 27.2.1 reproduced a native navigation callback when the unmodified shell reflected the web route `awake` into the sidebar. Commit `a83ff68` uses an explicit sidebar selection binding, so reflected routes update selection and title without sending a navigation callback. The same probe confirmed that reflected routes no longer emit a callback and an explicit sidebar selection still sends one. Swift type-checked for both macOS architectures. The real local ARM64 WKWebView smoke passed in 2.8 s, with navigation continuing from Search to Color Picker and General. Frontend, Rust and repository checks passed. The [hosted follow-up at `a83ff68`](#b71-hosted-follow-up-at-a83ff68) passed both Intel smokes. Intel reliability remains open based on the earlier intermittent failures and limited post-fix sample.

The ignored `artifacts/b7.1/hosted-24c4dc2/` directory retains the two Intel native logs, phase times, process states, bounded stack samples, rendering results and local reproduction. The smoke deadlines and the required Verify jobs were preserved.

### B7.1 hosted follow-up at a83ff68

On 28 November 2026, the authorized stabilization branch push updated draft PR #1 to `a83ff6818aa09170c97394fbaf19bb08573cd4ff` against protected `main` at `47b94f057a3e8ffd7c6b888e9bc2b3707ffe70e5`. Both Verify runs completed five passing checks and the expected required security failure. [Draft PR #1](https://github.com/Tahax09/forgetoys/pull/1) · [PR Verify](https://github.com/Tahax09/forgetoys/actions/runs/46138421729) · [Push Verify](https://github.com/Tahax09/forgetoys/actions/runs/46138417577)

| Check | PR and push results |
| --- | --- |
| Repository | Passed both. |
| macOS ARM64 | Xcode 26.3 (17C529), SDK 26.2, 214/214 Playwright and Rust checks plus development bundle passed on both. Native WKWebView smokes completed in 3.4 s and 3.2 s. |
| macOS x86-64 | Xcode 26.3 (17C529), SDK 26.2, 214/214 Playwright and Rust checks plus development bundle passed on both. Native WKWebView smokes completed in 5.0 s and 6.4 s. |
| Linux ARM64 | Builds and 214/214 Playwright tests passed on both, with snapshots disabled by the existing Linux workflow. WebKitGTK Xvfb smokes completed in 2.6 s and 2.9 s, including settings migration. |
| Linux x86-64 | Builds and 214/214 Playwright tests passed on both, with snapshots disabled by the existing Linux workflow. WebKitGTK Xvfb smokes completed in 2.9 s and 2.8 s, including settings migration. |
| Security | GLib, proc-macro-error and Chrono findings remain visible. The required check blocks merge, and RUSTSEC-2024-0429 blocks Linux production packaging. |

The Intel timeout did not recur. Both Intel smokes observed settings v2 and progressed through `dashboard → awake → search → color-picker → general`. The two passes share a single commit and do not establish reliability across runner sessions. Prior failure diagnostics remain with the [Intel reliability blocker](#intel-wkwebview-reliability-blocker). Full macOS, Linux and security logs, the Intel artifacts and run metadata are retained under `artifacts/b7.1/hosted-a83ff68/`. Routine B7.1 stabilization is accepted as complete. Intel reliability, security, merge and release qualification remain open.

## Stage 4.1 Quick Preview

Local development was authorized from `a83ff68` on `feat/stage4-quick-preview`. The utility ships disabled by default. Its portable contract and operating limits are in [Quick Preview](../utilities/QUICK_PREVIEW.md).

| Evidence | Result on the Stage 4.1 tree |
| --- | --- |
| Native macOS ARM64, Apple M3 Pro, macOS 27.2.1 | Locked Rust workspace checks passed, with 74 core tests and 20 desktop tests passing and one existing optional core benchmark ignored. The native WKWebView smoke exercised a measurement-only simulated drop through the actual host loader and verified the PNG pixel transfer, Canvas output, disable cleanup and settings migration. Interactive file panel and physical drag remain untested. |
| macOS Swift compile checks | The Swift shell and panel adapter type-checked for ARM64 and x86-64. Stage 4.1 Intel hardware, translated Rust and WKWebView execution remain open. |
| Browser fixtures | Seven Node tests and 218 Playwright checks passed on local macOS ARM64, including the existing 214 and four Quick Preview cases across Chromium, WebKit, macOS and Fluent presentations. The new cases cover keyboard operation, axe, literal markup, raster transfer, unsupported input, cancellation and route/disable cleanup. Baseline files and comparator settings are unchanged. |
| Linux | Stage 4.1 Linux compile and native WebKitGTK execution, including Xvfb and real desktop sessions, were untested. The Fluent browser fixture ran on macOS. Hosted Linux B7.1 evidence covers `a83ff68`. |
| Source security | Advisory checks report the existing `glib`, `proc-macro-error` and `chrono` findings. License, bans, source, dependency boundary and Gitleaks checks passed. Regenerated SPDX 2.3 source SBOM in `artifacts/stage4.1/source.spdx.json`. Linux production packaging stays blocked by RUSTSEC-2024-0429. |
| Performance | Representative 800 × 400 PNG file read, decode and resize p95 was 2.7 ms over 30 core release samples. [Budgets and pending end-to-end checks](../PERFORMANCE_BUDGETS.md#quick-preview). |

Core tests cover malformed and mismatched inputs, invalid encodings, oversized files and dimensions, directory and leaf symlinks, traversal, and cancellation. Host tests verify strict IPC and replacement/clear behavior. Native assistive technology, installed packaging, interactive file choice, all previously recorded platform gates and trademark clearance remain open. Local assets and logs are retained under the ignored `artifacts/stage4.1/` directory.

## Stage 4.2 Text Extractor

Local feature branch `feat/stage4-text-extractor` starts from accepted Stage 4.1 commit `7b59fd1`. B7.1 routine stabilization is complete. Security, Intel reliability, protected merge and release qualification remain open.

| Evidence | Result on the Stage 4.2 tree |
| --- | --- |
| Native macOS ARM64 · Apple M3 Pro, macOS 27.2.1 | Formatting, Clippy, 78 core tests and 22 desktop tests passed. The native WKWebView smoke recognized a simulated PNG drop through real Vision, wrote edited Unicode to the pasteboard and verified disable cleanup and strict IPC. Quick Preview still rendered its PNG through the native WebView. Settings v4 migration and recovery tests passed. An existing optional core benchmark stayed ignored. |
| Native OCR fixtures | English had 0/68 errors. Italian had 3/65 raw errors and 1/65 after apostrophe and NFC normalization. Arabic accurate mode did not complete and fast mode lacks Arabic. The app advertises English and Italian from its allowlist and runtime capability query. |
| macOS region selection | The native harness tested denied permission, inward coordinate rounding, reverse drag and invalid sizes. Granted capture, real region interaction, secondary/display changes, native accessibility and the interactive file panel remain untested. |
| Translated x86-64 | The Swift bridge ran English and Italian fixtures under the existing Rosetta installation with the same recognition results. This covers the bridge and cancellation entry points. It leaves the full translated app and native Intel hardware pending. |
| Linux ARM64 and x86-64 | Official Rust 1.100.0 `cargo check --workspace --all-targets --all-features --locked` passed for both targets, including the unchanged Quick Preview runtime path, shared decoder and settings migration tests at compile time. Stub pkg-config supplied desktop library versions. This is compile-only evidence. Linux OCR is unavailable in this build, and Stage 4.2 WebKitGTK, Xvfb and desktop runtime execution were untested. |
| Browser and accessibility | Seven frontend unit tests and 222 Playwright checks cover the original regression suite, Quick Preview and Text Extractor. The OCR fixture tests cover the capability gap on Linux and focus, editable RTL, copying, permission denial and cancellation on both Playwright engines. The existing screenshot files and comparator settings are preserved. |
| Performance | CPU Vision warm p95 was 55.4 ms for English and 31.0 ms for Italian. Peak verifier RSS was 55.3 MiB for the representative English fixture and 98.1 MiB for the padded 8-million-pixel test. In paired 45-second idle samples the enabled, unused utility added 0.022 percentage points of one core and no measured increase in physical footprint. |
| Security and inventory | No lockfile changes or new model downloads. The usual required GLib, proc-macro-error and Chrono findings remain visible. License, bans, source, dependency boundary and secret checks passed. Source SPDX 2.3 inventory regenerated with 454 entries. RUSTSEC-2024-0429 continues to block Linux production. |

See the [utility record](../utilities/TEXT_EXTRACTOR.md) for limitations and the [performance budget](../PERFORMANCE_BUDGETS.md#text-extractor) for timing and memory. Local logs, fixture results and source inventory are retained under `artifacts/stage4.2/`. Intel reliability, Linux production, native VoiceOver and Orca, interactive capture, platform packaging, trademark and release gates remain open.

## Stage 4.3 File Locksmith

Local `feat/stage4-file-locksmith` starts from conditionally approved Stage 4.2 commit `2daa205`. B7.1 routine stabilization remains complete. Intel reliability, security, protected merge and release gates remain open.

| Evidence | Stage 4.3 result |
| --- | --- |
| Native macOS ARM64 | A same-user child exposed two open descriptors to one inode and a distinct mapped file with its descriptor closed. The scan matched the open file via a hard-link alias. The system `lsof` comparison showed both descriptors and the mapped file, and rescanning after child exit returned no rows for that PID. The comparison scan checked 522 same-user processes and reported 8 restricted, 5 changed and 106 incomplete. macOS advisory lock attribution remains unavailable. The final native WKWebView smoke passed in 8.7 seconds, including the controlled file drop, real scan, PID-input rejection, disable cleanup, OCR and Quick Preview. |
| Core and host tests | Formatting and Clippy passed. The workspace test run passed 81 core and 24 desktop tests. The opt-in native child fixture is run separately. Deterministic tests cover depth and unique-target caps, symlink and parent-component rejection, denied access, process exit and PID replacement, aggregation, expiry, cancellation and strict IPC. Settings v5 preserves v4 preferences. |
| Linux ARM64 and x86-64 | Locked all-target/all-feature workspace `cargo check` and Clippy with warnings denied passed with official Rust 1.100.0 and the desktop pkg-config stub. These compile-only checks include the procfs adapter, lock parser tests and existing Quick Preview and OCR code. Linux runtime, live advisory locks, WebKitGTK, Xvfb and compositor behavior remain unverified. |
| Browser and accessibility | Seven frontend unit tests and 226 Playwright checks passed. Both engines exercised the macOS and Fluent fixtures, keyboard access to results, partial coverage, refresh, cancellation and cleanup. The suite retained the existing baselines and tolerances. |
| Performance | The reference scan measured 2.02 seconds p95 over 15 runs and 3.33 MiB peak verifier RSS. In paired 30.1-second host-only idle samples, the enabled, unused utility added 0.033 percentage points of single-core CPU. Both samples measured 20.0 MB of host physical footprint. |
| Security | The GLib, proc-macro-error and Chrono findings remain visible. Licenses, bans, sources, dependency boundaries and secret checks passed. The unchanged lockfiles yielded a regenerated SPDX 2.3 inventory with 454 entries. RUSTSEC-2024-0429 continues to block Linux production. |

Native Intel hardware, translated Stage 4.3 execution, interactive file panels and physical drops, VoiceOver, Orca, packaging, trademark and release qualification remain open. See the [utility limits](../utilities/FILE_LOCKSMITH.md) and [performance evidence](../PERFORMANCE_BUDGETS.md#file-locksmith). Logs and the source inventory are retained in `artifacts/stage4.3/`.

## Stage 4.4 Screen Ruler

Local `feat/stage4-screen-ruler` starts at conditionally approved Stage 4.3 commit `c7c73dc`. B7.1 routine stabilization stays accepted. Intel reliability, security, protected merge and release qualification remain open.

| Evidence | Stage 4.4 coverage |
| --- | --- |
| Portable geometry and host tests | Formatting and Clippy passed. The locked workspace passed 85 core and 26 desktop tests. Tests cover known horizontal, vertical, width × height and Pythagorean fixtures, reverse drag, negative origins, 2× and fractional backing scales, anisotropic calibration, rotated visual axes, off-display endpoints, invalid/oversized frames, typed IPC, clipboard formatting and settings migration. |
| Native macOS ARM64 | The AppKit verifier activated keyed panels with Screen Recording denied. A 120 × 160-point fixture produced 240 backing pixels horizontally, 320 vertically, 240 × 320 as bounds and 400 point-to-point. Window-local keyboard input moved exactly 20 backing pixels. Escape, focus loss, display-change notification, deadline and explicit close released the panel. The integrated WKWebView smoke passed in 7.3 s and 6.7 s, covering strict IPC, two successive ruler activations, cancellation and disable cleanup. An earlier smoke timeout at the ruler route is retained in `artifacts/stage4.4/native-smoke.log`. Its cause was unconfirmed. |
| Translated x86-64 | The AppKit verifier passed functional checks under Rosetta, including pointer and keyboard input, size limits, focus loss and timeout. The translated sustained-activity sample lost focus. It yielded no activity or RSS qualification. The full translated app and native Intel hardware remain open. |
| Linux ARM64 and x86-64 | Locked Clippy with warnings denied, all targets and all features, passed with the official Rust 1.100.0 toolchain and desktop pkg-config stub. X11 and Wayland capabilities remain unavailable. Live WebKitGTK, Xvfb and compositor behavior were untested. |
| Browser and accessibility | Seven frontend unit tests and 232 Playwright checks passed. Historical snapshot files and comparator settings were preserved. The new tests exercise the mode picker from the keyboard, explicit activation, cancellation, numeric units, copy, navigation and unavailable X11/Wayland sessions. |
| Performance | The native AppKit verifier measured 6.05 ms warm p95 activation, 109.53 MiB peak process RSS and 2.45% of one core during the 30-input/sec active sample. Paired 30.1-second host-only idle runs measured 0.000% of one core and 20.0 MB in both modes. |
| Security | Source SPDX 2.3 regenerated with 454 entries and unchanged lockfiles. Existing GLib, proc-macro-error and Chrono advisory findings remain visible. License, bans, source, dependency-boundary and secret checks passed. RUSTSEC-2024-0429 still blocks Linux production. |

Hardware rotation, mixed-display physical interaction, native Intel, VoiceOver, Orca, packaging and trademark qualification remain open. See the [utility record](../utilities/SCREEN_RULER.md) and [performance budgets](../PERFORMANCE_BUDGETS.md#screen-ruler). Local verification logs and the source SBOM are under `artifacts/stage4.4/`.

## Stage 4.5 Quick Accent

Local `feat/stage4-quick-accent` starts at conditionally approved Stage 4.4 commit `b9e37fc` and carries the parity and product-evolution policy commit `0bea795`. The stage implements the native character chooser and keeps existing qualification gates open.

| Evidence | Stage 4.5 result |
| --- | --- |
| Portable core and host | Rust formatting and locked Clippy passed. The locked workspace passed 89 core and 27 desktop tests. Coverage includes ordered and deduplicated groups, Unicode case including ẞ and İ, out-of-range selection, chord and VoiceOver conflicts, v6 migration, disabled-by-default registration and closed IPC. |
| Native macOS WKWebView | The isolated smoke passed in 6.1 s and 4.2 s on Apple Silicon. It verified native chrome, language persistence, real Carbon registration and removal, malformed and disabled IPC, two chooser opens, cancel and disable. It used the fixture settings store and left the system clipboard untouched. |
| AppKit on Apple Silicon and Rosetta | Both native ARM64 and translated x86-64 standalone fixtures passed. A live secure AppKit field rejected shortcut activation. Fixture checks covered marked-text restart, copy refusal, Unicode confirmation, repeat navigation, Escape, focus loss and timeout. Earlier runs lost foreground focus or missed the test deadline. Their logs remain under `artifacts/stage4.5/`. The x86-64 run covers the AppKit chooser, with full translated WKWebView and native Intel hardware still open. |
| Performance | The standalone verifier measured 28.78 ms activation p95 and 0.35 ms arrow input p95 on Apple Silicon, and 74.29 ms and 1.19 ms under Rosetta. Whole-verifier peak RSS was 109.84 MiB and 53.40 MiB respectively. Paired Apple Silicon headless samples measured 0.000% one-core CPU and 20.0 MB host physical footprint in both modes. |
| Linux ARM64 and x86-64 | Locked all-target, all-feature Clippy with warnings denied passed for both targets with the official Rust 1.100.0 compiler and the desktop pkg-config stub. GTK chooser, clipboard and focus behavior on physical X11 and Wayland remain runtime qualification items. |
| Browser and accessibility | Seven frontend unit tests passed. Chromium and WebKit passed all 240 Playwright checks, including keyboard language selection, enablement, navigation and disable cleanup, denied activation, unavailable sessions and WCAG axe rules. Historical snapshots and comparator settings were preserved. |
| Security | Source SPDX 2.3 was regenerated with 454 package entries and unchanged lockfiles. Bans, sources, licenses, dependency boundaries and repository history secret checks passed. The existing GLib, proc-macro-error and Chrono findings remain visible. RUSTSEC-2024-0429 continues to block Linux production. |
| Earlier utility regression | The full native WKWebView smoke again stopped at Screen Ruler before reaching Quick Accent. It logged native event 8 and timed out at 60.1 s. The previous unresolved timeout at Stage 4.4 remains in its original evidence. Stage 4.5 used the dedicated smoke scenario to verify Quick Accent. |

Native Intel hardware, physical use from other apps, native screen readers, broader input-method coverage, Linux desktop runtime, hosted CI and release qualification remain open. Local verification logs and the SBOM are retained under `artifacts/stage4.5/`. See the [utility record](../utilities/QUICK_ACCENT.md), [performance budgets](../PERFORMANCE_BUDGETS.md#quick-accent) and [parity backlog](../utilities/PARITY_BACKLOG.md).
