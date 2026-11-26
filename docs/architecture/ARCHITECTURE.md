# Architecture

**Status** · Stage 3.1 evidence accepted at `976e4f4`. ForgeToys implements six utilities. Production qualification remains open.

**Scope** · A single-user, offline desktop suite. User-owned desktop sessions on Linux ARM64/x86-64 and macOS ARM64/x86-64 are the first targets. Windows is a future adapter.

## Stakeholders and viewpoints

| Stakeholder | Concern | View and evidence |
| --- | --- | --- |
| Desktop user | Quick workflows, understandable permission prompts, predictable effects | Capability states, independent utility lifecycle, and [platform matrix](../testing/PLATFORM_MATRIX.md) |
| Accessibility user | Equivalent keyboard routes, usable focus and native feedback | Interaction and verification criteria below |
| Contributor | Testable portable logic, small native surfaces, observable failures | Module and deployment views, [ADRs](adr/README.md) |
| Release maintainer | Reproducible builds, architecture coverage, update and license policy | Deployment and [roadmap](../ROADMAP.md) |
| Security reviewer | Sensitive data handling, trust, permissions and isolation | [Threat model](../security/THREAT_MODEL.md) and [decision register](../DECISIONS.md) |

Use ISO/IEC/IEEE 42010 concepts to link concerns, views, decisions and rationale. Use ISO/IEC 25010 product-quality attributes to track functional suitability, reliability, interaction, compatibility, performance, security and maintainability through the matrix and release gates. The standards guide the description and tests. See [architecture description](https://www.iso-architecture.org/42010/) and [product quality model](https://www.iso.org/standard/78176.html).

## Logical view

```mermaid
flowchart TD
    UI["Bundled React / TypeScript / Tailwind"]
    Host["Tauri host and typed commands"]
    Core["Portable Rust core and built-in modules"]
    Platform["Capability contracts and adapter selection"]
    Store["Per-user config and state"]
    Mac["macOS public APIs"]
    Linux["Linux X11 or Wayland adapter"]
    Win["Future Windows adapter"]
    UI --> Host
    Host --> Core
    Host --> Platform
    Host --> Store
    Platform --> Mac
    Platform --> Linux
    Platform -.-> Win
```

- Start Stage 1 with a Cargo workspace containing a UI/host package and a pure Rust core. Add separate platform crates only when two real integrations warrant the boundary. Put native code behind concrete modules and target-specific dependencies. Keep Tauri, Objective-C, Swift, X11, Wayland and D-Bus types out of core and of wire schemas.
- The core defines validated utility inputs/results and deterministic jobs. The host owns capability checks, application lifecycle, configuration writes, OS coordination and narrowly typed command dispatch. The UI owns presentation and displays states returned by the host. File selections use native dialogs and map to scoped host-owned job inputs.
- Define the smallest adapter interface for each consumed capability. Model shortcut registration, focused clipboard, selected-source capture, enumerate, move, resize, idle sleep, and tray independently. Use typed Rust resource handles with deterministic cleanup. An optional native Swift/Objective-C shim uses a narrow C ABI, documented ownership, thread affinity and deployment availability. Swift and Objective-C exceptions must stay inside the shim. Prefer Rust bindings first where adequate.
- macOS uses AppKit, LaunchServices, IOKit, ScreenCaptureKit and AX as required, with main-thread callbacks where specified. X11 uses protocol and WM support checks. Wayland has separate portal, compositor-specific, and focused-client paths. A Linux session identity may be unknown or mixed. Keep a foreground-only route and suppress global commands when capability checks fail. Future Windows code can plug into stable capability contracts and use Windows-specific per-user paths and permission semantics.
- Tauri 2 provides the host and system webview. React, TypeScript and Tailwind render bundled local screens. Stage 0 exercised their build path and recorded native runtime evidence separately. GTK/WebKitGTK version support and advisory findings must clear qualification before fixing a public Linux dependency baseline. Avoid additional Tauri plugins until a feature justifies each capability. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), [Tauri capability model](https://v2.tauri.app/security/capabilities/).

## Runtime and configuration view

The built-in registry contains a stable ID, required and optional capabilities, config schema version and a Rust factory. Startup loads metadata and preferences without opening utilities, capture streams, clipboard monitors or WebViews for disabled modules. The event loop can hold handles for user-enabled shortcuts or leases. First invocation validates current capabilities and creates an active instance. On disable, permission loss, timeout, explicit close or shutdown, cancel jobs, unsubscribe and release resources. Serial host ownership of transitions and idempotent close make late callbacks safe. Failed module activation reports a typed error and leaves other modules enabled.

Capability results include available, unsupported, permission required, denied, and temporarily unavailable, with a stable reason and recovery where appropriate. At startup use cheap nonprompting checks. Perform the OS-authorized request only on an explicit user action. Update availability on session changes, portal changes/restarts, permission denial or revocation. Never infer grants from unrelated APIs or use XWayland as a fallback for native Wayland access.

One host writes typed, versioned settings. Linux uses XDG_CONFIG_HOME for settings, XDG_STATE_HOME for recovery/logs, and XDG_RUNTIME_DIR only for ephemeral resources requiring it. macOS uses user Application Support for versioned app config and state, and the user Caches directory for discardable data. App-owned destinations have restrictive permissions. Validate bounds and enum values, migrate through named transitions, preserve unreadable/newer configs and surface recovery instead of overwriting. Write same-directory temp files, sync when durability is needed, atomically replace and report failure. Files and settings remain local. Do not serialize clipboard payloads or captured pixels to logs or settings. Keep data migrations and file mutations separate.

## Interaction and trust view

Default-deny the bundled WebView. Bind exact window labels and origins, CSP and explicit allowlisted commands. Validate typed inputs, file scope and module capability again in Rust. Avoid remote navigation, generic shell/filesystem APIs, arbitrary subprocesses and content rich enough to execute scripts. Use in-process Rust calls for built-ins and platform D-Bus where prescribed. There is no local listener, separate settings daemon, network updater, raw process IPC, or general plugin loader in Stage 1.

Future third-party code requires a separate security review. An eventual option is a worker with OS-enforced confinement or a minimal sandboxed Wasm runtime, capability-negotiated and deny-by-default. The broker retains filesystem, clipboard, capture, input, and network authority. Require versioned bounded messages, narrow user grants, cancellation, memory and CPU limits, and provenance. A same-user process alone is insufficient isolation. Ship no placeholder plugin protocol or dependency before a use case and threat review.

Target WCAG 2.2 AA for UI content and follow Apple HIG for macOS menus and settings. Test text contrast (4.5:1 for normal text and 3:1 for large text), non-text contrast, focus visibility and non-obscuration, minimum target size with the standard exceptions, and keyboard alternatives to dragging. Use screen reader names, native navigation, text equivalents for visual status, accessible permission and denial messages, resizable layouts and reduced motion. Offer an app-menu route when a tray, shortcut or desktop integration is absent. Verify VoiceOver and Orca against the actual webview and native menus, plus keyboard-only operation and scaling. [Apple HIG](https://developer.apple.com/design/human-interface-guidelines/), [WCAG 2.2](https://www.w3.org/TR/WCAG22/).

## Deployment view

Build separately on supported runner architectures. Baseline prototype APIs use macOS 14 on the SDK target, pending OS support policy and real hardware qualification. Prefer a universal Developer ID signed/notarized macOS app after testing both slices, with a signed DMG and stable bundle identity for permissions. Linux starts with distro-native per-arch .deb and .rpm builds after glibc/WebKitGTK qualification, with runtime libraries from the supported distribution. Evaluate Flatpak after probing exported parent handles, user interaction, portals and file access. AppImage needs separate ABI and WebKitGTK risk review. Never install privileged runtime services automatically. Include uninstall expectations, artifact hashes, signing and SPDX notices in the [release strategy](../ROADMAP.md). [Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [XDG base directories](https://specifications.freedesktop.org/basedir-spec/latest/).


## Current implementation

`forgetoys-core` provides the portable registry, settings and utility engines. `forgetoys-desktop` builds the `forgetoys` executable and contains the IPC allowlists, WebView lifecycle, capability detection and native adapters. The macOS Swift bridge owns the AppKit chrome and system sampling, opens explicit file panels and holds Awake assertions. On Linux the host uses GIO/GTK for desktop services and the advertised XDG portals for file selection, sleep inhibition, color sampling and Wayland shortcuts. X11 shortcuts use the X11 key grab. Unknown or unsupported sessions expose the applicable foreground routes.

The active ID is `io.github.tahax09.forgetoys`. The host validates the app-owned storage paths and obtains the current and legacy settings locks before importing. It copies preferences, historical settings archives, the rename recovery journal and rotating event logs using no-clobber replacement and a completion marker. The previous files stay in place for rollback. OS-managed WebView caches and permission grants are recreated by the OS. Neither build registers login autostart. [State and IPC ADR](adr/0003-state-and-ipc.md) · [Development and migration procedure](../DEVELOPMENT.md)

The implementation notes below describe their respective stages. Use the [platform matrix](../testing/PLATFORM_MATRIX.md) for current evidence.

## Stage 1 implementation

The workspace has ldu-core for stable IDs, settings, capability states and serial resource lifecycle, and ldu-desktop for OS paths, event logging, Tauri IPC and window ownership. The registry contains six metadata records and the runtime starts with no shipped utility factories. Preferences are saved before the in-memory state changes. Unit fixtures exercise lazy activation, errors, capability revocation, cancellation ordering and cleanup. Disabling removes a live instance, if present. Stage 1 contains no utility execution command or background utility task.

The only native adapter consumed is the optional macOS status item. It is off by default. Closing the macOS dashboard destroys the WebView and leaves the application menu/Dock entry available to recreate it. Linux starts a foreground dashboard and relies on its desktop launch path. The host reports backend state conservatively. The Color Picker manual-entry capability is portable and the production form remains Stage 3 scope.

The dashboard is one React component tree with platform-adaptive presentation ([ADR 0005](adr/0005-platform-adaptive-presentation.md)): Apple HIG on macOS (floating sidebar, unified toolbar under a native overlay title bar, grouped settings, sheets, system accent) and the PowerToys-inspired Fluent 2 settings shell on Linux (title bar search, NavigationView, SettingsCard pages). Both share pages, state, validation and IPC. Custom components on semantic tokens replace a component library, so there is no runtime style injection and the CSP is unchanged. Native window controls, system fonts and per-platform modifier labels apply. Route and search navigation move focus to the heading or target card. Native window materials are gated in `platform::plan_material` and currently opaque. See the [design record](../design/DESIGN.md).

Only the maintenance-reviewed macOS development artifact is locally bundled in this stage. The [dependency gate](../security/THREAT_MODEL.md#stage-1-dependency-gate) and missing platform evidence keep production qualification open.

## Stage 2 implementation

Portable logic lives in `ldu-core`: `rename` (preview, collisions, two-phase no-clobber execution, intent journal and identity-based recovery), `resize` (bounded JPEG/PNG pipeline), `text` (bounded transformations), `color` (parsing, conversion, gamut mapping, contrast) and `fsutil` (`renamex_np`/`renameat2` no-clobber rename, exclusive `O_NOFOLLOW` creation). Records per utility: [docs/utilities](../utilities/README.md).

The host registers on-demand runtime factories for the three implemented utilities; each command calls `Runtime::activate`, so a disabled utility or a missing required capability refuses work. Disabling a utility cancels its job and forgets its selection. `work.rs` holds selections, the single current rename plan and the resize job. Paths enter the host only through the window drop event or the native `NSOpenPanel` sheet (Swift, public API) and never cross IPC; the page receives names, counts and host-assigned plan/job numbers, and is told to refresh through a payload-free `window.__lduFiles.changed()` call. Rename execution runs on a blocking worker without holding the state lock; resizing runs on one named worker thread that the page polls only while a job is running. Thirteen new commands are listed in `build.rs`, granted in `capabilities/dashboard.json` and parse `deny_unknown_fields` input.

## Stage 3 implementation

`ldu-core` adds `calc`, `palette` (ranking and Desktop Entry parser), `shortcut` (chords, defaults, conflicts) and `awake` (request state machine and lease ownership); settings move to version 2 with an archived migration from version 1. The host adds `native.rs` (platform services: Swift `native/Utilities.swift` on macOS, GIO/GTK on Linux), `hotkeys.rs` (`global-hotkey`, registered only for enabled utilities where the GlobalShortcut capability is available), `palette.rs` (second window, lazy in-memory catalog) and `awake_service.rs` (lease plus a timer thread that exists only for timed requests). All six utilities now have on-demand runtime factories. The palette window has its own capability file listed in `tauri.conf.json`; dashboard commands are not granted to it and vice versa.
