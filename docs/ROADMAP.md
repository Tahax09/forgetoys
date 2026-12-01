# Roadmap and review gates

## Stage 0 · Discovery

Review the pinned upstream inventory, platform feasibility and limitations, native and container evidence, advisory findings, and Stage 1 scope. Stage 0 adds no production utility.

## Stage 1 · Foundation and qualification

- Initialize the small Rust workspace, local Tauri UI and portable core, with a built-in test module exercising typed config, capability states and independent lifecycle. Keep prototypes isolated.
- Land local settings migration and tests for corrupt, old and future version data, failed writes, detached module cancellation and consent denial. Add the app menu entry and a usable foreground route on all target sessions.
- Establish CI for independent ARM64 and x86-64 build jobs on macOS and Linux. Track target test evidence separately from runtime permission coverage. Qualify a Linux WebKitGTK baseline and document a supported patched path or signed-off resolution for the GLib advisory before adoption for release. Reopen the Tauri ADR if the qualification fails.
- Run native-environment tests for production paths on Intel Mac and each named Linux session, with both architectures represented in build and runtime evidence. Retest Mac Accessibility and Screen Recording against disposable windows when testing capture and manipulation for promotion. A missing capability is expected to be visibly disabled. Register Color Picker metadata and independent capabilities alongside the other five MVP utilities.
- Record first production-shell budget baselines. Test keyboard, VoiceOver and Orca on supported surfaces. No Stage 2 promotion with an unmet foundation gate.

Stage 1 implementation and the six planned dashboard entries are present. The dashboard follows the upstream Settings layout in Fluent 2 ([design record](design/DESIGN.md)). Qualification stays open pending the Linux dependency decision, missing target environments, native assistive-technology coverage and any unresolved budget deviations. Stage 1.1 stabilization (25 November 2026) fixed the native-chrome warm-open stall and the Playwright server reuse failure, accepted the toolbar hard edge as a documented limitation, and recorded the inaccessible checks as pending release gates ([Stage 1.1 evidence](testing/PLATFORM_MATRIX.md#stage-11-stabilization--25-november-2026)). Portable Stage 2 development proceeds alongside those gates by explicit authorization; Linux production stays blocked. [Platform evidence](testing/PLATFORM_MATRIX.md#stage-1-qualification-evidence--24-november-2026) · [dependency gate](security/THREAT_MODEL.md#stage-1-dependency-gate) · [performance](PERFORMANCE_BUDGETS.md).

### Stage 1 acceptance criteria

1. Review authorizes Stage 1 and names the approved MVP scopes, target support baselines, and owner of the Linux advisory resolution.
2. A clean locked build and core test suite passes on the four OS/arch combinations. A platform-specific runtime checklist distinguishes native hardware, VMs, containers, CI, untested paths, and consent supplied or withheld.
3. A compiled-in test module proves registration, lazy start, typed validation, permission denial, revocation and clean shutdown. Unknown or unsupported capabilities have an explicit state and a reachable foreground fallback when applicable.
4. Packaged UI accepts only named local commands, loads local assets, rejects remote origin and malformed requests, and performs no network access in normal use. Settings recover predictably from invalid files, version mismatch and interrupted writes.
5. The host satisfies agreed headless CPU, RAM and startup budgets on reference hardware or records a reviewed exception with measurements and a follow-up. Accessibility checks include keyboard navigation, focus, text scaling and effective native assistive-technology coverage.
6. Exact resolved dependencies have scoped license/advisory review and SPDX generation. Linux Tauri adoption meets the security decision in ADR 0001 or the architecture is re-reviewed. No signed or public artifact is required for Stage 1 completion.

## Stage 2 · MVP workflows

The approved MVP contains six utilities. The table records the first five workflow boundaries. Stage 2 implemented Batch Rename, Image Resizer, Text Transformations, and the portable Color Picker math. Stage 3 implemented Command Palette, Awake, and the Color Picker UI.

| Workflow | MVP boundary and acceptance |
| --- | --- |
| Local command palette | One entry covering PowerToys Run and Command Palette workflows. Search installed apps and built-in actions, launch with normal OS semantics, and expose foreground entry when global shortcut is unavailable. No third-party code, filesystem indexing, or arbitrary shell commands. |
| Batch rename | User-selected files, preview and confirm, deterministic collision detection, no-clobber mutations, a journal for partial failure, and explicit recovery. |
| Batch image resize | Common PNG/JPEG, user-selected files and destination, size and format limits, no-overwrite output, metadata strip by default and cancellation. |
| Text transformations | Foreground paste/copy and deterministic plain-text transformations. No monitoring, history, injection, network or AI. |
| Keep awake | Time-bounded idle-sleep lease with visible state and cancel. Release on quit, timeout or provider loss. Disable on sessions without a proven API. |

Status, 25 November 2026: Batch Rename, Image Resizer and Text Transformations are implemented and verified on native macOS ARM64; Color Picker math is implemented. Command Palette and Awake move to Stage 3 with the Color Picker UI. Linux execution, accessibility and target-environment gates from Stage 1.1 remain open, so Stage 2 is implemented but not qualified. [Evidence](testing/PLATFORM_MATRIX.md#stage-2-portable-utilities--25-november-2026) · [utility records](utilities/README.md).

### Stage 2 acceptance criteria

- Stage 1 production qualification gates are closed or resolved by explicit review. Each advertised workflow passes platform, privacy, accessibility, and performance checks for its supported scope.
- Portable Color Picker math independently parses, validates, converts and formats HEX, RGB, HSL, HSV, CMYK and OKLCH. Define and test color space, gamut mapping, achromatic values, alpha policy, and round-trip tolerances. Use WCAG relative luminance and ratio fixtures, including the AA thresholds. Treat CMYK as a documented approximation without an explicit print profile.
- Calculate color and contrast on synthetic or manually supplied values. Production Color Picker UI, native sampling, clipboard and optional local history remain Stage 3 work.

## Stage 3 · Color Picker and capability-limited expansion

Status, 26 November 2026: Command Palette (3A), Awake (3B) and Color Picker (3C) are implemented. Verified on native macOS ARM64 and as an x86-64 build under Rosetta 2; Linux code type-checks for aarch64 and x86-64 but has not run. Interactive color sampling, the native file panel, VoiceOver, Orca, Linux desktops, native Intel hardware and hosted CI remain pending release gates; no gate is waived. Utility records: [Command Palette](utilities/COMMAND_PALETTE.md), [Awake](utilities/AWAKE.md), [Color Picker](utilities/COLOR_PICKER.md). [Evidence](testing/PLATFORM_MATRIX.md#stage-3-native-productivity-utilities--26-november-2026).

The sixth MVP utility supports manual entry, formatted output in all six representations, explicit clipboard copying, WCAG contrast, and opt-in bounded local color history with clear/delete controls. Manual entry remains available when sampling cannot run. Native sampling uses AppKit NSColorSampler, or XDG Desktop Portal PickColor on Linux, including X11 when the portal supports it. Validate the chosen backend per compositor and permissions. Never bypass TCC, Wayland restrictions or portal consent. Sample on a user gesture. Do not continuously capture, monitor in the background, or log captured pixels.

Qualify multi-monitor layout, mixed HiDPI/Retina scales, ICC profiles, and HDR-to-output behavior, including unsupported cases. Treat magnification, overlays and global shortcuts as independently detected optional capabilities and verify them separately. MVP Color Picker acceptance requires manual fallback, no unsolicited permissions or capture, cancellation/denial handling, bounded local history, and a documented verified sampling matrix.

Subsequent expansion includes text extraction, measurement, preview, templates, shortcuts reference and character chooser as bounded modules. Window management, display control and compositor integrations require separate decisions. Future Windows and third-party extensions have separate qualification and security reviews.

## Branding and repository readiness

Stage 3.1 evidence was accepted at `976e4f4`. The owner accepted routine B7.1 stabilization and approved local Stage 4.1 development from `a83ff68`. Intel WKWebView reliability, security, protected-main merge and release qualification stay open, including external naming and trademark clearance. [Platform evidence](testing/PLATFORM_MATRIX.md) · [Repository preparation](REPOSITORY.md)

## Stage 4.1 · Quick Preview

The local feature branch implements passive JPEG, PNG and plain-text previews of one explicitly selected file. Preview is off by default. Linux production stays blocked by RUSTSEC-2024-0429. Qualification requires native file panel and drop coverage, Linux desktop runtime, Intel Mac, native assistive technology and end-to-end performance measurements. PDF, media and other formats require their own review. [Utility record](utilities/QUICK_PREVIEW.md) · [Stage 4.1 evidence](testing/PLATFORM_MATRIX.md#stage-41-quick-preview)

## Stage 4.2 · Text Extractor

Stage 4.1 was accepted at `7b59fd1`. Text Extractor provides local selected-image OCR for English and Italian on macOS. One-shot screen regions use ScreenCaptureKit when permission is present. Granted capture, Linux OCR, Arabic recognition, native Intel runtime and assistive technology remain qualification items. The security, release and trademark gates remain open. [Utility record](utilities/TEXT_EXTRACTOR.md) · [Platform evidence](testing/PLATFORM_MATRIX.md#stage-42-text-extractor)

## Stage 4.3 · File Locksmith

Stage 4.2 was conditionally approved at `2daa205`. File Locksmith adds read-only inspection of selected files and bounded directory trees. macOS reports open handles and mappings through libproc. The Linux procfs adapter can additionally report PID-attributed advisory locks. Native platform, Linux runtime, security, release and trademark gates remain open. [Utility record](utilities/FILE_LOCKSMITH.md) · [Platform evidence](testing/PLATFORM_MATRIX.md#stage-43-file-locksmith)

## Stage 4.4 · Screen Ruler

Stage 4.3 was conditionally approved at `c7c73dc`. Screen Ruler adds four manual measurement modes through a single-display macOS AppKit overlay. Edge detection, Linux desktop adapters, mixed-display hardware and native assistive-technology qualification remain pending. [Utility record](utilities/SCREEN_RULER.md) · [Platform evidence](testing/PLATFORM_MATRIX.md#stage-44-screen-ruler)

## Stage 4.5 · Quick Accent

Stage 4.4 was conditionally approved at `b9e37fc`. Quick Accent adds a native, foreground character chooser with Unicode language groups, explicit copy and an optional macOS activation chord. Linux runtime, native input-method coexistence and accessibility qualification remain open. Stage 6.1 tracks fuller language and symbol coverage, configurable overlays and any qualified native text-entry alternative. [Utility record](utilities/QUICK_ACCENT.md) · [Parity backlog](utilities/PARITY_BACKLOG.md) · [Platform evidence](testing/PLATFORM_MATRIX.md#stage-45-quick-accent)

## Product evolution during implementation

Use the pinned PowerToys reference as the functional benchmark. Evaluate feature additions, consolidation, redesign and removals against usefulness, usability, platform feasibility, security, performance and maintenance cost. Prioritize completing existing utilities before expanding scope. Add capabilities beyond the reference where evidence justifies them, reuse shared engines for overlapping workflows, and document any proposal to remove redundant, unsafe or irrelevant capabilities. Prefer lightweight, local-first implementations using native APIs and existing maintained engines.

Preserve settings and user data during migrations. Record additions, removals, native alternatives and their rationale in the feature parity matrix and [decision log](DECISIONS.md). Explicitly account for any proposed removal of core functionality or reduction in previously promised platform support. The owner authorizes routine optimization. Permanent feature exclusions and significant architectural, licensing, privacy, security or destructive changes require owner approval.

## Stage 6.1 · Feature Parity and Completion

Finish all planned utilities before starting this stage. Continue the active stage in the approved roadmap order and carry earlier utilities' parity gaps into Stage 6.1. Functional and interaction parity with the pinned Microsoft PowerToys reference is required wherever each target OS supports it. A working core workflow is one part of completion.

1. For every utility, inspect the pinned upstream source and tests and compare functionality, settings, overlays, dialogs, shortcuts, workflows and interaction behavior against ForgeToys. Include normal use, cancellation, error handling and accessibility.
2. Create a feature-level parity matrix. Record the pinned upstream reference, ForgeToys behavior, implementation status, verification status and evidence by target OS, architecture and Linux session, any platform restriction, and the disposition or owner decision. Keep implementation and verification distinct. Record ForgeToys additions as well.
3. Implement all feasible gaps and verify them on supported targets. Explicitly cover floating Color Picker capture and editor windows and color history, and Screen Ruler shape and angle measurement. Assess and verify existing behavior before changing it.
4. Document genuine platform restrictions with supporting evidence and deliver native alternatives where feasible. Record any residual gap in the matrix. Obtain explicit owner approval for every permanent feature exclusion, including exclusions proposed through product optimization.
5. Base completion claims on the matrix and its evidence. Preserve ForgeToys branding, native macOS Liquid Glass, Linux Fluent 2, the shared Rust architecture, security requirements and performance budgets. Use public native APIs and maintained libraries where practical. Windows executables, Wine and permission bypasses remain outside scope.

After Stage 6.1, complete cross-platform qualification and the existing security, performance, accessibility, protected-main and distribution gates before release. Existing gates continue to apply during development.

## Packaging and distribution strategy

- macOS uses per-arch build jobs, then a verified universal app if both supported slices and native shims align. Pin the minimum OS and stable ID, Developer ID sign with hardened runtime and minimal entitlements, notarize, staple, and verify on clean Apple Silicon and Intel systems. Use an offline-installable DMG and include per-user data removal instructions.
- Linux starts with per-arch signed .deb and .rpm packages for named distro baselines. Build on the oldest supported compatible library baseline for each family, use distro WebKitGTK dependencies and an XDG desktop entry, and test installation, upgrade and uninstall on clean sessions. Installing a package can use the user's normal distro package tooling. The running app does not need administrator rights. Evaluate Flatpak as a separate portal and permissions qualification, then consider AppImage only with a maintained compatibility plan.
- Check pinned build inputs, lockfiles, dependency advisories, architecture metadata, license notices, artifact hashes, SPDX SBOM and provenance. Release checks cover signature verification, upgrade rollback, offline startup, support policy and monitored security intake. The stage uses local source and evidence only. [Apple signing and notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).
