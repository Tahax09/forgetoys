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
