# Threat model

**Status** · Stage 0 proposed constraints and proof obligations

## Assets and trust boundaries

Users control their own sessions. Secrets can be present in selected files, clipboard text, app identities, alt-tab titles, displays and preferences. Other same-user apps, malicious documents or packages, a compromised frontend dependency, and an untrusted future extension can act independently of the suite. Privileged OS services and compositor brokers determine their own permissions. Assume a compromised OS or hostile X server can already observe its session. The suite still minimizes what it reads and retains.

The renderer communicates with the Rust host across a local command boundary. The host owns files chosen by the user, permission checks, native process launch and OS handles. The OS services or compositor own native permission state. The release pipeline and registries are separate supply-chain boundaries.

| Threat and path | Required control | Verification before public use |
| --- | --- | --- |
| Unauthorized JS calls or external navigation | Bundled local content, strict CSP, exact windows and origin, named typed commands with input and permission validation, disable generic shell/fs and unneeded plugin ACLs | Reject remote origins, unknown commands, overlong requests, invalid paths and cross-window invocations. Exercise allowed calls on native webviews. |
| Disclosure from clipboard, captured frames or app metadata | Explicit foreground action, own lifecycle, small bounded buffers, no clipboard/capture history or content logging, no transfer, no autostart permission request | Run with synthetic sensitive fixtures, check logs/state/temp and network, test deny/revoke and close while in use. Note X11 session-wide trust model. |
| Permission bypass or unsafe OS control | No root helper, evdev/uinput access, global event capture on startup, UI scripting fallback, TCC resets, compositor private API, or XWayland bypass | Test real permission denial and revocation, dBus/service loss, and Wayland sessions with XWayland active. |
| Malicious file or parser input | Size/pixel/time/queue budgets, local predictable parsing, vetted libraries, no active content or remote loads, scoped OS dialogs | Fuzz parsers with synthetic/generic corpora, test huge dimensions, malformed encoding and cancellation. Renderer isolation needed before adding complex formats. |
| Destructive or swapped file operations | Preview plans, compare file identities and parent boundaries, resolve symlink policy, no clobber, journal recoverable steps and reject stale plans | Test collision, concurrent modification, crafted relative names, symlink swaps, disconnects, low disk space and partial failure. |
| Spoofed app entries, malicious names or shell injection | Resolve trusted desktop metadata using platform rules, encode for display, use argument arrays and no shell evaluation. Keep override/edit actions separate. | Desktop fixture set includes malformed Exec fields, delimiters, invalid paths, strange Unicode and duplicated names. |
| Accessibility/input denial of service | Register only requested shortcuts with conflict handling, allow keyboard and app-menu fallbacks, clean up leases and hooks | Test lock/unlock, cancel, layout change, app crashes and accessibility interactions on required platforms. |
| Third-party package, dependency, or installer compromise | Lock and audit dependencies, pin CI actions, minimize scopes, reproducible builds where practical, review diffs, sign artifacts, generate SPDX SBOM and notices, verify signatures on clean hosts | Review licenses/advisories per target and test signing/install/upgrade/uninstall. No updater or third-party plugins in MVP. |
| Future extension confused-deputy or exfiltration | Policy grants only allowlisted operations, data/paths scoped to each invocation, OS-enforced confinement, versioned bounded IPC with peer identity and timeouts, no networking by default | Separate ADR and threat review, test hostile workers, extension crash and revocation. No in-process untrusted library loading. |

Keep private diagnostic logs minimal, per-user and bounded. Fail closed for missing capabilities, ambiguous paths and unrecognized schema versions. Use ephemeral OS leases that release on explicit stop, timeout, process close or broker loss. Report when an OS policy prevents the intended result.

Apply NIST SSDF practices for ownership, protected development, production safeguards and vulnerability response. Adapt OWASP ASVS controls to the desktop WebView boundary, particularly input validation, authorization, logging and supply-chain checks. Native platform policy and testing cover areas beyond ASVS. Security review and remediation of the Linux GLib binding issue are gates for public Linux builds. Record documented advisory classifications in the [dependency review](../discovery/COMPETITIVE_ANALYSIS.md). [NIST SP 800-218](https://csrc.nist.gov/pubs/sp/800/218/final), [OWASP ASVS](https://owasp.org/www-project-application-security-verification-standard/), [SPDX](https://spdx.dev/use/specifications/).

## Stage 1 dependency gate

**Linux production qualification is blocked.** The Linux-specific Tauri config disables bundling. CI prepares compile/test jobs only. This investigation did not find a supported patched release combination or propose accepting the risk.

| Evidence | Result |
| --- | --- |
| Cargo normal/build graphs for both Linux architectures | Tauri 2.12.7 → tauri-runtime-wry 2.12.5 → Wry 0.57.3, with Tao and GTK3/WebKitGTK integration. Wry and the surrounding host stack resolve gtk 0.18.2, webkit2gtk 2.0.2 and glib 0.18.5. GTK transitive build macros resolve proc-macro-error 1.0.4. |
| Cargo normal/build graphs for both macOS architectures | WKWebView path. The affected Linux GLib/GTK packages and proc-macro-error are absent. The portable core uses serde and serde_json and has no Wry/GTK edges. |
| Affected entry point reachability | Checked the app and the active Linux crate sources for uses of VariantStrIter and its constructor entry point, Variant::array_iter_str. Matches were confined to GLib’s implementation, exports, docs and tests. This provides static negative evidence for direct calls. It does not establish absence through all compiled paths, native callbacks or subsequent changes. The dependency is present in the linked Linux graph. |
| Upstream and remediation | The advisory is fixed from glib 0.20.0. The released Wry manifest still requires GTK3 0.18 and the WebKitGTK 4.1 bindings. The supported direction is a coordinated upstream GTK4 and WebKitGTK 6 transition across the stack, or a supported upstream backport compatible with the fixed bindings. Recheck the compatible released Tauri/Wry/Tao/muda family and all target graphs. Adding a second GLib version or updating the distro system library alone does not repair Rust wrapper code. No overrides, unapproved forks or advisory exceptions were added. |
| Distro requirements | Current upstream prerequisites call for the distro libwebkit2gtk-4.1-dev development package, with the GTK3 stack. The Linux verification workflow uses Ubuntu 24.04 packages. Debian’s tracker lists Bookworm and Trixie WebKitGTK security updates separately. Qualify actual distro package security, GTK and WebKit major ABI, portal integration and remediated Rust graph independently. |

[RustSec GLib advisory](https://rustsec.org/advisories/RUSTSEC-2024-0429.html) · [upstream fix](https://github.com/gtk-rs/gtk-rs-core/pull/1343) · [Wry release manifest](https://github.com/tauri-apps/wry/blob/wry-v0.57.3/Cargo.toml) · [Wry GTK4 migration](https://github.com/tauri-apps/wry/issues/1474) · [Tauri tracking issue](https://github.com/tauri-apps/tauri/issues/12048) · [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) · [Debian tracker](https://security-tracker.debian.org/tracker/source-package/webkit2gtk) · [WebKitGTK advisories](https://webkitgtk.org/security.html)

**Recheck · 24 November 2026 (crates.io index).** A supported remediation path is forming upstream but is not yet consumable. `gtk` 0.19.0 (2026-09-08) and `webkit2gtk` 3.0.0 (2026-11-19) require `glib ^0.22`, which contains the fix. `tao` 0.38.0 (published 2026-11-24) moved to `gtk ^0.19`. The latest `wry` 0.57.3 still requires `gtk ^0.18` and `webkit2gtk =2.0.2`, and `tauri-runtime-wry` 2.12.5 requires `tao ^0.37`, `wry ^0.57` and `webkit2gtk =2.0`, so Tauri 2.12.7 cannot use the fixed bindings without patching. Action: adopt the first Tauri/Wry release that depends on `webkit2gtk` 3 and `gtk` 0.19, re-resolve all four target graphs and rerun the audit. Until then Linux production qualification stays blocked; no `[patch]`, fork or advisory exception was added.

cargo-deny now runs with `unsound = "all"` and `unmaintained = "all"` so transitive advisories are reported, not only workspace-level ones. With that scope it reproduces RUSTSEC-2024-0429 (glib) and RUSTSEC-2024-0370 (proc-macro-error), matching OSV. The earlier clean cargo-deny result came from the default workspace-only scope.

OSV reports three RustSec entries. The GLib finding is the active vulnerability on Linux. Chrono 0.4.45 is an optional serde_with lockfile edge and is absent from the four active normal/build graphs examined. Proc-macro-error 1.0.4 is an active Linux build-time dependency and the advisory reports maintenance status. Track both. The first cargo-deny advisory run used the default workspace-only scope and did not report them; the transitive scope above does. The published GLib advisory and verified active graphs control the gate. Audit both lockfiles without suppression, and review the results before promotion. [chrono advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) · [proc-macro-error advisory](https://rustsec.org/advisories/RUSTSEC-2024-0370.html)

## Implemented desktop boundary

The dashboard has four commands scoped to one label and the bundled local document URL, plus Tauri's `core:window:allow-start-dragging` and `core:window:allow-internal-toggle-maximize` for the macOS toolbar drag region (move and zoom of the dashboard window only; close and other window commands stay denied, verified by the native smoke). On macOS a native shell (`native/Shell.swift`, public AppKit/SwiftUI only) hosts the WebView. The page may call `shell_route` with one of ten fixed route names (host-validated, unknown names rejected); the native sidebar and search field reach the page only through `native_shell::script_for`, which accepts the same closed route set and a search string truncated to 200 characters and JSON-escaped before evaluation (unit-tested with injection input). The WebView is opaque: no `macos-private-api`, `transparent` window or background-colour override, so Wry never sets the private `drawsBackground` key. Both the Tauri ACL and Rust verify this boundary. The host validates strict typed JSON with no unknown fields, refuses raw bodies and rejects unsupported actions. Navigation and new windows are blocked outside the allowlist. The CSP permits bundled scripts/styles and Tauri IPC. No utility accepts files, arbitrary paths, pixel data, commands or clipboard payloads through IPC in Stage 1.

Production startup loads preferences and static platform facts without prompting. Wayland indicators override X11 indicators and DISPLAY alone fails closed. Color Picker reports manual entry and independently labels sampling, clipboard, magnification, overlay and shortcuts. It makes no sampling requests. Future color history must be opt-in, bounded, local and separate from diagnostics. Never record captured pixels in event logs.

Settings are per-user, lock-protected and atomic-replace. Migration and recoverable corrupt inputs are archived locally before replacement. Oversized, unreadable and future-version inputs remain read-only. The event log is JSON Lines containing only timestamp and a finite event enum. Rotation keeps the current and one previous log at up to 64 KiB each. A release-only test build feature drives disposable measurement and WebView tests. Ordinary builds omit the driver and its fixture scripts.

## Stage 2 file and text utilities

| Threat | Control | Residual |
| --- | --- | --- |
| Compromised page asks the host to touch arbitrary paths | No command accepts a path; selections come from a user drop or file panel; strict inputs reject extra fields (tested in Rust and in real WKWebView) | A compromised page can still rename or resize what the user already selected |
| Overwriting data | All renames and resize outputs use atomic no-clobber primitives; originals are never replaced; temporary files are exclusive and `O_NOFOLLOW` | Filesystems without `RENAME_NOREPLACE` and hard links report "not supported" instead of falling back |
| Files changed after preview | Device, inode, size and mtime re-checked and targets re-probed before the first write; plans run once | Time-of-check window between each identity check and its rename |
| Crash mid-rename | Intent journal (paths, device/inode) written and fsynced before any write; rollback by identity; corrupt journals are reported, never acted on | The journal holds file names and paths in the private state folder until recovery; it is not a log and is removed after completion |
| Symlink and folder tricks | `lstat` everywhere; links renamed as links; items inside a selected folder blocked; resize refuses links and non-regular files | — |
| Regex denial of service | `regex` crate (linear time) with size, DFA and nesting limits; 1,024-character patterns | — |
| Decompression bombs and malformed images | Content sniffing, JPEG/PNG only, 256 MiB files, 32,768 px sides, 120 MP decoded, 512 MiB decoder allocation, one image at a time; fuzzed with truncated and oversized-header inputs | Decoder bugs in third-party crates (tracked through OSV) |
| Metadata leakage | EXIF/XMP/IPTC/comments always dropped; ICC profile optional | — |
| Clipboard or background monitoring | Text Transformations reads only the text field; no clipboard API is called (tested) | — |
| Logging sensitive data | New events `files-selected`, `rename-completed`, `rename-not-completed` carry no payload | — |

## Stage 3 utilities

| Threat | Control | Residual |
| --- | --- | --- |
| Palette window abused to run arbitrary programs | Separate window and capability granting only `palette_query`, `palette_run`, `palette_hide`; the page sends opaque entry IDs; applications come from the host's own listing; launch through Launch Services or GIO with the desktop file, never a shell | A compromised palette page can launch any listed application or utility action |
| Calculator code execution | Fixed grammar parser; no evaluation of identifiers beyond `pi`, `e` and a closed function list; length, token and depth bounds; property-tested | — |
| Background indexing or monitoring | Catalog built on open, refreshed at most every 30 s while in use, kept in memory, dropped when disabled; no file watchers | — |
| Global shortcut misuse | Registered only for enabled utilities on macOS and confirmed X11; nothing on Wayland (no XWayland fallback); reserved and duplicate chords refused; manager destroyed when nothing is registered | Other applications' hot keys cannot be detected on macOS before registration |
| Keeping the machine awake unintentionally | Every request replaces the previous lease; release on expiry, off, disable and quit (verified with `pmset`); never restored at startup | A crash relies on the OS releasing the process's assertions or portal requests |
| Screen capture | Sampling only through the system sampler or the portal, on a user action; one sample at a time; no continuous capture | Sampling not yet exercised interactively |
| Clipboard | Writes only on explicit actions; Color Picker copies only text that parses as a color; calculator copies only its computed result; nothing reads the clipboard | — |
| Logging | No new payload-carrying events | — |
