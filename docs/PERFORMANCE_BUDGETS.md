# Performance budgets

These are proposed release thresholds. Prototype measurements and architecture validation do not establish production conformance.

| Workload | Budget | Measurement |
| --- | --- | --- |
| Headless cold start to built-in registry and native menu/launcher ready | p95 ≤ 400 ms | Monotonic process start to readiness, WebView closed. Run 30 launches per target and distinguish first-after-login and subsequent runs. |
| First open of palette with local app catalog cached | p95 ≤ 400 ms including WebView construction | Invoke from headless and time to first keyboard-ready frame. Measure first-run indexing separately. |
| Warm palette show or search update over up to 2,000 local entries | p95 ≤ 100 ms | Measure dispatched native shortcut/UI action to latest input rendered. Exclude permission dialogs, record separately. |
| Quiescent suite, no utilities enabled | ≤ 35 MiB private resident contribution on macOS or 35 MiB PSS on Linux across owned processes, ≤ 0.2% of one logical CPU averaged over five minutes, zero suite periodic polling | Sample after 30 s settle. Linux use smaps_rollup/PSS; macOS use physical footprint from Instruments or vmmap and record method. Include attributable helpers; establish clean system baseline. |
| Palette/settings open at rest | ≤ 140 MiB aggregate with attributable WebView processes, ≤ 0.5% of one logical CPU average | Same settled window and process accounting. Track peak and median alongside p95 timings. |
| Batch rename preview for 1,000 files on local SSD | p95 ≤ 500 ms and at most 32 MiB incremental memory | Synthetic fixture: mixed Unicode, collision/no collision and deterministic folder tree. No network mounts in baseline. Zero writes before confirm. |
| Resize job of twenty 12-MP JPEGs to 1,600 px long edge | p95 ≤ 10 s and at most 256 MiB incremental peak memory | Use an eight-GiB-or-smaller reference system or VM for repeatability and also record native baselines. Bound max input file bytes, decoded pixels and job concurrency. |
| Cleanup after lease cancellation or closure | Release owned handles within one second, with portal call latency tracked separately | Check open file descriptors, D-Bus handles, shortcut and power leases. Return within 10 MiB of settled headless memory after closing the UI and waiting 30 s. |
| Local distribution | macOS universal DMG ≤ 30 MiB, Linux .deb/.rpm ≤ 20 MiB per arch excluding OS dependencies | Record compressed payload and actual installed size separately. Track distro dependency footprint. |
| Offline behavior | Zero unsolicited app outbound requests and zero capture/clipboard polling with features disabled | Capture per-process network activity and event subscriptions in a clean user session for 15 min. |

Measure a release build with default settings, record hardware, OS, compositor, toolchain, CPU power mode and sample count, and retain JSON/CSV summary with evidence. Re-run noisy tests after background jobs settle and flag differences over 10% across three repeat runs. Report user consent latency separately from suite latency. Establish per-architecture baselines before interpreting a budget miss, and record any revised threshold in the decision register with reproducible evidence.


## Stage 1 measurements · 24 November 2026

Release build with the test-only `measurement` feature, Fluent 2 dashboard (commit `4d0af09`), Apple M3 Pro, macOS 27.2.1, native hardware, other user workloads present (load average 5–8). Commands: `scripts/measure-macos.py` (5 cold launches, 5 warm reopens, `ps` RSS) and `scripts/measure-macos-footprint.py` (`footprint(1)`, `lsof -i`). Newly started WebKit helpers are attributed to the host.

| Stage 1 target | Result | Status |
| --- | --- | --- |
| Cold start to dashboard IPC ready < 1.5 s | 558–684 ms (median 604) | Met |
| Warm dashboard open < 300 ms | 175–264 ms (median 186). One earlier run under higher load missed the 2 s harness window once | Met, flake recorded |
| Dashboard process tree < 180 MB | Physical footprint 96 MB (host 38, WebContent 35, GPU 17, Networking 6). RSS sum 219 MB median, 228 MB peak | Met by footprint, the documented macOS method. RSS double-counts shared pages |
| Background process tree < 100 MB | Footprint 58–60 MB after the WebView is destroyed (GPU and Networking helpers stay). RSS 137 MB | Met by footprint |
| Idle CPU < 0.5 % | 0.135 % of one logical CPU in background over 7.4 s | Met (short window; five-minute run pending) |
| Zero idle outbound network | 0 inet sockets in the host tree at dashboard-open and twice in background | Met for sockets; no packet capture |

Deviations: sampling windows are shorter than the five-minute budget method; Linux, Intel Mac and long-run measurements are pending.

Re-run after the platform-adaptive presentation (macOS presentation, opaque, native overlay title bar), 25 November 2026, load average ~10: cold 606–820 ms, warm 158–280 ms, footprint 92 MB dashboard / 55 MB background, background CPU 0.0 %, RSS 215 / 106 MB, 0 inet sockets. No measurable change from the Fluent build; WebKit GPU helper stays ~16 MB.

Native macOS chrome (SwiftUI sidebar/toolbar hosting the WebView), 25 November 2026, other workloads present (load average 7–22):

| Target | Native chrome result | Status |
| --- | --- | --- |
| Cold start < 1.5 s | Run A 567–794 ms; run B 715–1410 ms | Met; run B near the limit under load |
| Warm open < 300 ms | Run A 212–247 ms; run B 218–262 ms with one 589 ms first reopen | Deviation: 1 of 10 reopens over target. Re-measure on an idle system |
| Dashboard < 180 MB | Footprint 96 MB (WebKit GPU helper 14–15 MB); RSS 144–237 MB | Met by footprint |
| Background < 100 MB | Footprint 71 MB (+16 MB vs web chrome: SwiftUI/AppKit stay loaded); RSS 111–117 MB | Met by footprint |
| Idle CPU < 0.5 % | 0.0 % background; dashboard settle window 0.6–3.4 % | Met in background |
| Zero idle network | 0 inet sockets | Met (sockets only) |

GPU: no separate GPU-time sampling was available without Instruments; the WebKit GPU helper footprint is unchanged (14–17 MB). Release binary 10.7 MB (measurement build, +0.2 MB for the Swift shell).

## Stage 1.1 stabilization · 25 November 2026

Release build with `measurement`, Apple M3 Pro, macOS 27.2.1, native hardware, AC power, Low Power Mode off. `scripts/measure-macos-stability.py` waits until the one-minute load average is ≤ 3 before each run, then performs 20 warm reopens (1 s apart) per run. Native and web chrome runs alternate (`--web-chrome` keeps the fallback chrome through the test-only `LDU_MEASURE_WEB_CHROME` switch). Three runs each, n = 60 warm opens per configuration.

| Warm open (ms) | n | min | median | p90 | p95 | max | > 300 ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Native chrome, before fix | 60 | 168 | 206 | 499 | 522 | 547 | 14 |
| Native chrome, after fix | 60 | 133 | 195 | 217 | 227 | 275 | 0 |
| Web chrome (control) | 60 | 98 | 136 | 164 | 168 | 179 | 0 |

The Stage 1 outlier was not noise: native warm opens were bimodal (a 400–550 ms cluster in 23 % of opens, in every run, at idle load). Cause: SwiftUI built the hosting view lazily, so the WKWebView was detached while the page started. The fix (synchronous layout at install, [Shell.swift](../apps/desktop/src-tauri/native/Shell.swift)) removes the cluster; the warm-open budget (< 300 ms) is met with p95 227 ms. Native chrome still costs about 60 ms median per open versus web chrome. Cold start: native 546–663 ms, web 411–422 ms (budget 1.5 s).

GPU (IOKit AGX `AppUsage` per-process counters, no root): app plus WebKit helpers 2.5–3.1 ms GPU per open in both modes; 0–1 ms/s with the dashboard idle. WindowServer per-open GPU time ranged 10–69 ms (native) and 2–143 ms (web): system-wide compositing noise exceeds any glass difference, so no native-chrome GPU cost is measurable with this method. Instruments GPU traces remain a release-gate follow-up.

Lifecycle and cleanup over 20 open/close cycles per run: live native shell models 0 after every close (the model is released with its window), host file descriptors constant (68 native, 56 web), threads 23–28, host RSS flat (no growth across cycles), no WebKit helper left after exit. The 12 extra descriptors and ~16 MB background footprint are AppKit/SwiftUI state loaded once.

## Stage 2 utilities · 25 November 2026

Release build of `ldu-core` tests, Apple M3 Pro, macOS 27.2.1, native hardware, load average ~2.5, `/usr/bin/time -l`.

| Budget | Result | Status |
| --- | --- | --- |
| Batch rename preview, 1,000 files, ≤ 500 ms and ≤ 32 MiB incremental | 3.7 ms; whole test process 5.6 MB RSS | Met |
| Resize twenty 12-MP JPEGs to a 1,600 px long edge, ≤ 10 s and ≤ 256 MiB incremental peak | 2.32 s; whole test process peak footprint 128 MB, including encoding the twenty fixtures | Met |

Not yet measured: reference 8 GiB VM or Linux hosts, x86-64, and per-item cancellation latency (cancellation is checked between decode, resize and encode stages).

## Stage 3 · 26 November 2026

Release measurement build, Apple M3 Pro, macOS 27.2.1, native hardware, load average 6–10 (other workloads present). `scripts/measure-macos-palette.py --runs 3 --cycles 10`.

| Budget | Result | Status |
| --- | --- | --- |
| First palette open, including WebView construction, p95 ≤ 400 ms | 211–222 ms (3 cold opens; includes listing applications) | Met |
| Warm palette show p95 ≤ 100 ms | median 22.8 ms, p95 28.9 ms, max 32.2 ms (n = 27) | Met |
| Built-in query latency < 50 ms (2,000 entries) | 1.54 ms per query (release, core benchmark) | Met |

Palette memory and five-minute idle CPU with the palette enabled, Linux and Intel hardware are not yet measured.

## Stage 3.1 idle · 26 November 2026

`scripts/measure-macos-idle.py` (30 s settle, 300 s window unless noted, host plus WebKit helpers it started, `footprint(1)`), release measurement build, native ARM64.

| Configuration | CPU (one core) | Footprint | Budget |
| --- | --- | --- | --- |
| No utilities enabled | 0.010 % | 54–55 MB | CPU met (≤ 0.2 %); footprint above the 35 MiB quiescent target (known Stage 1 deviation: WebKit Networking helper and AppKit/SwiftUI state) |
| Palette, Awake, Color Picker on; palette hidden and warm | 0.21–0.36 % | 99–108 MB | Within "palette at rest" (≤ 0.5 %, ≤ 140 MiB) |
| Same after the hidden palette is released (2 min) | 0.013–0.020 % | 54.1–54.5 MB | Quiescent CPU met |

## Quick Preview

For a representative local 800 × 400 PNG, target p95 ≤ 150 ms for read, decode and scaling to 640 × 320 in a release build. The warm end-to-end target is p95 ≤ 400 ms from accepted selection to visible preview, including polling and drawing. Measure 30 selections per supported target, with cold loading, parser-limit fixtures and I/O cancellation reported separately. A synthetic decoder sample alone does not qualify the end-to-end budget.

Preview admits one decoder worker and one pending selection. The input, decoder allocation request and raster payload have explicit bounds. Clear, page exit, disable and window close release the visible result without waiting for a read already in a system call. Idle previews require zero workers and no polling. [Utility limits](utilities/QUICK_PREVIEW.md#contract-and-limits)

Native macOS ARM64 release core measurement on Apple M3 Pro, macOS 27.2.1. Across 30 test processes, the representative read, decode and resize took 2.4–2.7 ms, with a 2.7 ms p95. Peak RSS of the entire core test process was 9.8 MiB. The end-to-end, oversized-image peak memory and other-platform budgets remain to be measured.

## Text Extractor

Native Apple M3 Pro, macOS 27.2.1, optimized standalone bridge using the same CPU Vision fast path as the app. One cold pass and 29 warm passes per 1,440 × 360 grayscale fixture. Times include Vision setup, raster bridging and the UTF-8 response. Peak RSS is for the whole verifier process.

| Language | Cold | Warm p95 | Peak verifier RSS |
| --- | ---: | ---: | ---: |
| English | 293.3 ms | 55.4 ms | 55.3 MiB |
| Italian | 168.6 ms | 31.0 ms | 51.5 MiB |

Set the initial reference target to cold ≤ 600 ms, warm p95 ≤ 150 ms and peak verifier RSS ≤ 80 MiB on that fixture. Track larger rasters, actual file-to-editor latency, native Intel, translated and Linux budgets independently. The measured CPU Vision path and the reference sizes do not bound opaque framework memory. The application enforces input byte, pixel and output caps, one worker, a 30-second region-selection deadline and an 8-second recognition deadline.

The verifier's padded 3,200 × 2,500 English fixture reaches the pixel cap. It returned the same text in 115.8 ms on the first pass and 32.0 ms on the second. Peak verifier RSS was 98.1 MiB. Use a provisional 130 MiB peak verifier budget for that exact padded fixture. Varied maximum-size inputs and full-app peak memory remain separate qualification checks.

Closed-dashboard idle, native Apple Silicon. After settling for 30 seconds, the 45-second samples measured 0.022% of one core and 56.0 MB physical footprint with Text Extractor disabled, and 0.044% and 55.9 MB with it enabled and unused. Both samples included the host and its WebKit Networking helper and showed zero host INET sockets. Set the initial incremental idle budget to 0.10 percentage points of one core and 5 MB physical footprint above the disabled run. Repeat over the five-minute reference interval after real OCR before claiming long-run qualification. The existing global footprint gate remains open.

## File Locksmith

The scan accepts up to 32 selected paths. Traversal visits up to 2,048 entries at four descendant levels, with a cap of 1,024 unique identities. The scan samples up to 1,024 PIDs and 4,096 descriptor or mapping records per process, and returns at most 512 grouped rows. One worker runs with a four-second cooperative deadline. A blocked native call can outlast that deadline and retains its slot while draining. [Utility contract](utilities/FILE_LOCKSMITH.md)

Apple M3 Pro, macOS 27.2.1, release-mode core verifier. Over 15 two-target scans with 519–529 same-user processes checked, latency was 1.21–2.02 seconds, with a 2.02-second nearest-rank p95. Peak RSS across verifier runs was 3.33 MiB, including the run with the diagnostic comparison. The timed interval starts after the controlled child is ready and ends before any `lsof` comparison. Initial reference targets are p95 ≤ 3 seconds and verifier RSS ≤ 16 MiB for this fixture with up to 550 same-user processes. Maximum-size trees, high result counts and full-app memory remain separate qualification cases.

Reproduce the controlled child and `lsof` comparison with `cargo test -p forgetoys-core --release --locked locksmith::tests::native_fixture_distinguishes_open_and_mapped_files -- --ignored --nocapture`. Set `FORGETOYS_LOCKSMITH_BENCH=1` for stand-alone timing without the comparison or second scan.

Host-only idle on Apple Silicon, with a 30-second settle and 30.1-second sample per mode. With File Locksmith disabled, the host used 0.000% of one core and 20.0 MB physical footprint. Enabled and unused, it used 0.033% and 20.0 MB. Both samples had zero host INET sockets. The measurement build's `--host-only` mode kept the dashboard closed throughout each sample. Earlier closed-dashboard samples had differing WebKit helper lifetimes or a dashboard reopen, so they are excluded from the idle delta.

Use provisional incremental host-only budgets of 0.10 percentage points of single-core CPU and 5 MB physical footprint above the disabled run. The full-suite footprint and five-minute idle qualification remain open. Reproduce the pair with `scripts/measure-macos-idle.py target/release/forgetoys --seconds 30 --host-only`, then add `--locksmith` for the enabled sample.

## Screen Ruler

One AppKit panel covers a single display with a cap of 6,144 backing pixels per axis and 24 million backing pixels overall. The app allocates no capture buffers. The panel requires keyboard focus, with a 400 ms focus deadline, and stays available for at most 30 seconds in a responsive AppKit loop. A completed or cancelled panel releases its content view, timers and observers. Footprint and RSS refer to the measured process. WindowServer and GPU allocation are separate.

Reproduce the foreground test by compiling `apps/desktop/src-tauri/native/ScreenRuler.swift` and `scripts/verify-macos-ruler.swift` together with `xcrun swiftc -O`, then running the generated executable on a macOS desktop. The verifier owns a small fixture window, delivers synthetic events directly to its native panel and checks activation, exact backing deltas, keyboard focus, cleanup and resource limits. It uses no screen capture or global event injection.

Native Apple M3 Pro on macOS 27.2.1, 2× display. The AppKit verifier measured 8.11 ms for its first key-window activation and 6.05 ms warm p95 across the next 29 activations. Peak verifier RSS was 109.53 MiB across the test, including the fixture window. A separate 10-second interval of active guide drawing at 30 inputs/sec used 2.45% of one core. Set initial reference targets of first activation ≤ 150 ms, warm p95 ≤ 25 ms, active CPU ≤ 8% and peak verifier RSS ≤ 160 MiB for this fixture. The first activation is measured after the fixture app is already in front. Full-app launch, WindowServer/GPU footprint and physical multi-monitor budgets remain open.

Paired host-only idle samples settled for 30 seconds and sampled for 30.1 seconds in each mode. Screen Ruler disabled and enabled but unused both recorded 0.000% of one core, 20.0 MB physical footprint and zero host INET sockets. The provisional incremental budget is 0.10 percentage points of one core and 5 MB physical footprint. The full-suite and five-minute idle gates remain open. Reproduce with `scripts/measure-macos-idle.py target/release/forgetoys --seconds 30 --host-only`, then repeat with `--ruler`.

## Quick Accent

Measure from the native open request to a visible keyed AppKit panel. Measure arrow input from event dispatch to selection update. Use a release verifier with 30 warm opens and 60 arrow events at about 30 events per second. Initial reference targets are p95 ≤ 100 ms for activation and p95 ≤ 16.7 ms for input. Whole-verifier peak RSS includes AppKit and its fixture windows. Full-app active memory and Linux desktop budgets need separate measurement.

The final verifier runs on 1 December 2026 used window-local synthetic events, native layout and a test clipboard on macOS 27.2.1.

| Environment | Activation p95 | Arrow input p95 | Peak verifier RSS |
| --- | ---: | ---: | ---: |
| Apple Silicon native ARM64 | 28.78 ms | 0.35 ms | 109.84 MiB |
| Apple Silicon translated x86-64 (Rosetta) | 74.29 ms | 1.19 ms | 53.40 MiB |

An earlier native run measured 34.09 ms activation p95, 0.47 ms input p95 and 224.56 MiB peak verifier RSS. The verifier RSS captures process-wide allocation and varies across runs. Release qualification still needs an app-level active footprint measurement.

On Apple Silicon, paired headless 30.1-second samples after a 30-second settle measured 20.0 MB host physical footprint and 0.000% of one core both with Quick Accent disabled and with the test shortcut registered. Both samples showed zero host INET sockets. The enabled run used the actual registered Carbon chord and never opened a chooser. Use an incremental idle target of ≤ 0.10 percentage points of one core and ≤ 5 MB. Repeat over the five-minute suite interval for release qualification.
