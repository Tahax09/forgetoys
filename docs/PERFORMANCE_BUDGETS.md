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
