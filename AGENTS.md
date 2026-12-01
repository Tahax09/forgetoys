# Agent instructions

Persistent project instructions for coding agents. `CLAUDE.md` should contain only `@AGENTS.md`. Keep this file short: link to docs, do not duplicate them.

## Project

Independent, local-first desktop utility suite for macOS and Linux (ARM64 and x86-64), inspired by Microsoft PowerToys workflows. Product name **ForgeToys**. The local checkout retains its historical directory name. See [NOTICE.md](NOTICE.md). No Microsoft logos, trademarks or product branding in UI or assets. Windows is a future adapter only.

## Status

- Stage 0: approved with conditions (`4a5dc8d`).
- Stage 1 (foundation): implemented; **not qualified**. Platform-adaptive UI with native macOS chrome done. Open gates: Linux GLib advisory, missing target environments, native assistive-technology coverage. See [ROADMAP](docs/ROADMAP.md#stage-1-acceptance-criteria) and [evidence](docs/testing/PLATFORM_MATRIX.md).
- Stage 1.1 stabilization: done (native warm-open stall fixed, Playwright port reuse fixed, toolbar hard edge accepted). Pending gates: Linux rebuild/smoke (no reachable VM or authorized Docker), macOS accessibility toggles (TCC refused `defaults write`), VoiceOver, Orca, Intel Mac, Linux x86-64, hosted CI. See [Stage 1.1 evidence](docs/testing/PLATFORM_MATRIX.md#stage-11-stabilization--25-november-2026).
- Stage 2: Batch Rename, Image Resizer and Text Transformations implemented; Color Picker portable math implemented (UI, sampling, clipboard, history in Stage 3). Not qualified: same pending gates plus Linux execution of the new file paths. Linux production stays blocked by RUSTSEC-2024-0429. See [utility records](docs/utilities/README.md) and [Stage 2 evidence](docs/testing/PLATFORM_MATRIX.md#stage-2-portable-utilities--25-november-2026).
- Stage 3: Command Palette, Awake and Color Picker implemented; verified on macOS ARM64 and x86-64 under Rosetta; Linux type-checked only. Pending gates: interactive color sampling, native file panel, VoiceOver, Orca, Linux desktops, native Intel, hosted CI. See [Stage 3 evidence](docs/testing/PLATFORM_MATRIX.md#stage-3-native-productivity-utilities--26-november-2026). Stage 3.1 (native runtime qualification): macOS re-verified (ARM64 native, x86-64 under Rosetta), portals for Wayland shortcuts, PickColor on X11 and the Linux file chooser added behind runtime detection (type-checked only), hidden palette released after 2 minutes, CI workflow prepared (no remote). Linux kept pending by user decision. Stage 3.1 evidence accepted at `976e4f4`.
- ForgeToys: approved product identity and toolbox artwork, integrated with legacy data import. B7 verified the ARM64 development bundle and corrected the native sidebar heading contrast. Hosted Linux ARM64 and x86-64 passed under Xvfb. Hosted macOS and advisory checks failed at B7. External naming and platform qualification remain pending. See [B7 evidence](docs/testing/PLATFORM_MATRIX.md#b7-packaging-and-sidebar-contrast--26-november-2026) and [name availability](docs/DECISIONS.md#forgetoys-name-availability).
- B7.1: routine stabilization accepted. The [Intel WKWebView reliability blocker](docs/testing/PLATFORM_MATRIX.md#intel-wkwebview-reliability-blocker), advisory, merge and release gates remain open.
- Stage 4.1: Quick Preview implemented on `feat/stage4-quick-preview` from `a83ff68`. Bounded JPEG, PNG and plain-text previews verified on native macOS ARM64. See the [utility contract](docs/utilities/QUICK_PREVIEW.md) and [platform evidence](docs/testing/PLATFORM_MATRIX.md#stage-41-quick-preview) for the remaining qualification gates. Accepted at `7b59fd1`.
- Stage 4.2: Text Extractor adds opt-in, offline macOS image OCR for English and Italian. Conditionally approved at `2daa205`. See the [utility contract](docs/utilities/TEXT_EXTRACTOR.md) and [platform evidence](docs/testing/PLATFORM_MATRIX.md#stage-42-text-extractor) for limitations and pending gates.
- Stage 4.3: File Locksmith adds read-only inspection of observable same-user references to selected files and bounded directory trees. Conditionally approved at `c7c73dc`. See the [utility contract](docs/utilities/FILE_LOCKSMITH.md) and [platform evidence](docs/testing/PLATFORM_MATRIX.md#stage-43-file-locksmith).
- Stage 4.4: Conditionally approved at `b9e37fc`. Screen Ruler adds capture-free manual measurements on macOS with explicit logical and backing-pixel units. See the [utility contract](docs/utilities/SCREEN_RULER.md) and [platform evidence](docs/testing/PLATFORM_MATRIX.md#stage-44-screen-ruler).
- Stage 4.5: Quick Accent adds native AppKit and GTK character choosers, explicit copy, Unicode language groups and an opt-in macOS chord. Apple Silicon WKWebView and AppKit verification passed, with the standalone chooser also passing under Rosetta. Linux is compile-checked. Runtime and release gates remain open. See the [utility record](docs/utilities/QUICK_ACCENT.md), [platform evidence](docs/testing/PLATFORM_MATRIX.md#stage-45-quick-accent) and [parity backlog](docs/utilities/PARITY_BACKLOG.md).

## Architecture

- `crates/core` (`forgetoys-core`): portable, toolkit-free. Registry (stable IDs, six MVP utilities), runtime lifecycle (lazy start, cancellation, cleanup), versioned settings store, and Stage 2 modules `rename`, `resize`, `text`, `color`, `fsutil` (no-clobber primitives).
- `apps/desktop/src-tauri` (`forgetoys-desktop`, executable `forgetoys`): Tauri 2 host. OS paths, session/capability detection, typed IPC, menu/menu bar, local event log. `measurement` feature is test-only. macOS native chrome in `native/Shell.swift` (built by `build.rs` with Xcode; public APIs only) bridged by `src/native_shell.rs` (closed routes, bounded escaped search).
- `apps/desktop/ui`: bundled React + TypeScript + Tailwind dashboard, one component tree with platform-adaptive presentation ([ADR 0005](docs/architecture/adr/0005-platform-adaptive-presentation.md)): `data-platform="fluent"` (Linux, future Windows; `style.css`, modeled on upstream Settings XAML) or `"macos"` (Apple HIG; `presentation-macos.css`). Custom components in `controls.tsx`/`layout.tsx`; tokens only, no raw colors or sizes in components; icons in `icon-paths.ts` (Fluent System Icons, MIT). No component libraries. Never imitate native Liquid Glass with CSS blur, gradients or highlights; macOS glass comes only from native chrome. See [design record](docs/design/DESIGN.md).
- `prototypes/`: Stage 0 probes, excluded from the workspace. Do not extend.
- [Documentation index](docs/README.md) and [brand exports](branding/README.md). Docs: [ARCHITECTURE](docs/architecture/ARCHITECTURE.md), [ADRs](docs/architecture/adr/), [DECISIONS](docs/DECISIONS.md), [THREAT_MODEL](docs/security/THREAT_MODEL.md), [PERFORMANCE_BUDGETS](docs/PERFORMANCE_BUDGETS.md), [feasibility](docs/discovery/UTILITY_FEASIBILITY_MATRIX.md).

## Utility implementation policy

For every utility: inspect the pinned upstream source and tests first, evaluate maintained libraries and public OS APIs, write custom code only where they fall short, keep upstream parity where practical and document deviations. No Wine, Windows runtime, unapproved forks, needless external processes or cloud services. Record strategy, upstream references, reuse, dependencies, licenses and limits per utility in [docs/utilities](docs/utilities/README.md); keep [NOTICE.md](NOTICE.md) current. Paths for file utilities come only from a drop or the native file panel, never from the page.

Functional and interaction parity with the pinned Microsoft PowerToys reference is required wherever the target OS supports it. Core workflows alone do not establish completeness. Finish planned utilities in roadmap order and address gaps in [Stage 6.1](docs/ROADMAP.md#stage-61--feature-parity-and-completion), without reopening completed utilities now. Compare features, source and tests, settings, overlays, dialogs, shortcuts and workflows. Track implementation and verification by feature and platform, implement feasible gaps and native alternatives, and require owner approval for permanent exclusions. Include floating Color Picker capture and editor windows with color history, and Screen Ruler shape and angle measurement.

PowerToys is the functional benchmark. Evaluate additions, consolidation, redesign and removals for usefulness, usability, platform feasibility, security, performance and maintenance cost. Complete existing utilities first, prefer lightweight local-first native behavior, reuse shared engines and preserve settings and user data in migrations. Record changes, alternatives and exclusions in the parity matrix and decision log. Routine optimization is authorized. Significant architectural, licensing, privacy, security or destructive changes still require owner approval. Preserve ForgeToys branding, native macOS Liquid Glass, Linux Fluent 2, the shared Rust architecture, security requirements, performance budgets and qualification and release gates.

## MVP (P0)

Command Palette, Batch Rename, Image Resizer, Text Transformations, Awake, Color Picker. Color Picker: metadata Stage 1, portable color math Stage 2, native sampling Stage 3. Third-party plugins deferred.

## Stack and platform policy

Rust 1.100 (workspace `rust-version`), Tauri 2, Node 22, React 19, TypeScript strict, Tailwind 4, Vite, Biome. macOS minimum 14. Linux: distro WebKitGTK 4.1; production packaging disabled until the GLib gate closes. Detect capabilities per session (X11, GNOME Wayland, KDE Wayland, wlroots, macOS); never silently fall back to XWayland.

## Security boundaries (non-negotiable)

- Offline. No telemetry, remote content, updater, accounts, external plugins, privileged services, arbitrary shell execution, background clipboard or screen monitoring.
- No permission prompts at startup. Fail closed on unknown capabilities and permission loss. Disabled utilities create no workers, streams or WebViews.
- IPC: named commands only, dashboard window label and bundled origin, strict `deny_unknown_fields` input, host-side validation. Restrictive CSP (no inline script or style). A new command needs ACL, `build.rs` manifest and tests.
- Logs: finite event enum only, never payloads, paths, pixels or clipboard data.
- Dependencies: no advisory suppression, blind overrides or unapproved forks. Justify each new dependency; no overlapping UI libraries.
- Residual security risk needs explicit user approval. `macos-private-api` / transparent WebView is not approved and not needed: native glass comes from native chrome.

## Verification (before every code commit)

```sh
(cd apps/desktop && npm ci --ignore-scripts && npm run lint && npm test && npm run build)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
```

Linux type-check without a Linux host: official Rust toolchain with Linux targets plus a stub `pkg-config` (`PKG_CONFIG_ALLOW_CROSS=1`), `cargo clippy --target <linux-triple>`; type-check evidence only. As relevant: `npm run test:visual` in `apps/desktop` (Playwright Chromium + WebKit visual regression, axe, keyboard; `test:visual:update` after intended UI changes), `scripts/verify-macos-webview.py` (real WKWebView), `scripts/linux-container-smoke.sh` (WebKitGTK under Xvfb, container evidence only), `scripts/measure-macos.py` (budgets), `scripts/security-checks.sh` (OSV, cargo-deny, licenses, Gitleaks, SPDX; nonzero while the GLib gate is open). Never claim an unexecuted check passed. Label evidence as native hardware, VM desktop, container, cross-build or CI.

## Conventions

- Use small Conventional Commits on feature or fix branches. Changes to protected `main` go through pull requests with all six required Verify checks, including security. Obtain explicit authorization before pushing any branch, creating a pull request or changing remote settings. See [protected main workflow](docs/REPOSITORY.md#protected-main-workflow).
- `// SPDX-License-Identifier: MIT` header on source files.
- After each verified milestone, update docs with actual evidence and the Status section above.
- Reports: concise, evidence-first.
