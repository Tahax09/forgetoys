# Development and release procedure

## Local setup

Install Rust 1.100 with rustfmt and Clippy, Node.js 22, and the host platform prerequisites. Use Xcode with the macOS 26 SDK or newer for the Swift adapter. The packaged app's minimum remains macOS 14. Linux compilation needs the distro development packages for WebKitGTK 4.1, GTK 3 and librsvg. The verification workflow lists the packages used on its Ubuntu runners. Linux production builds remain blocked by RUSTSEC-2024-0429. [Verification workflow](../.github/workflows/verify.yml) · [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

Hosted macOS jobs select `/Applications/Xcode_26.3.app/Contents/Developer` and check for Xcode 26.3 with SDK 26.2. To select a local installation for a shell without changing the system selection, set `DEVELOPER_DIR` to its `Contents/Developer` path. Confirm the selected tools with `xcodebuild -version` and `xcrun --sdk macosx --show-sdk-version`. The Swift build rejects SDKs older than 26 before invoking the compiler.

```sh
(cd apps/desktop && npm ci --ignore-scripts && npm run lint && npm test && npm run build)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo run -p forgetoys-desktop --locked
```

The first install and compiler setup may fetch dependencies. The built app operates offline. Use the exact committed lockfiles for verification and intentional dependency updates. [Dependency boundaries and IPC](architecture/ARCHITECTURE.md)

## Runtime checks

- Run `npm run test:visual` from `apps/desktop` after installing the Playwright Chromium and WebKit binaries. Check both presentations, keyboard operation, and axe results. The macOS Chromium screenshot stylesheet normalizes the main content gutter to match the existing overlay-scrollbar baselines. Layout and interaction assertions exercise the browser's regular scrollbar layout. Inspect `rendering-environment.json` and the browser traces in `test-results` when classifying baseline differences.
- For real WKWebView evidence, build `cargo build -p forgetoys-desktop --release --locked --features measurement`, then run `python3 scripts/verify-macos-webview.py target/release/forgetoys`. Measurement builds are for verification. Provide a local graphical session and use disposable files.
- Native manual checks include the file chooser, interactive color sampling, VoiceOver and system accessibility preferences. Linux desktop checks cover the local compositor, portals, keyboard and Orca. Preserve failure output and label evidence as native, translated, VM, container/Xvfb, cross-build or hosted CI. [macOS checklist](testing/MACOS_MANUAL_CHECKLIST.md) · [Platform matrix](testing/PLATFORM_MATRIX.md)

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Dashboard cannot open or build cannot embed the frontend | Run the frontend production build before the Rust host. Preserve host output and verify the platform prerequisites. |
| Shortcut conflicts or remains pending | Check its state in Diagnostics. Use the dashboard to open the utility. On Wayland, the desktop controls the binding and may ask for confirmation. |
| File chooser, awake lease or screen sampling is unavailable | Check the utility's capability state and follow the OS controls. Drop files or enter a color manually where offered. |
| Settings are read-only | Quit other running copies. Check the storage state in General and preserve the existing files before recovery. A future settings version requires a compatible build. |
| Batch Rename was interrupted | Leave the selected items where they are. Open Batch Rename and use its pending recovery action before doing further renames. |

## Package and release

1. Run the relevant native and manual checks against the intended source revision. Keep failures and untested platform rows visible. Review the roadmap and platform matrix before promotion.
2. Run `bash scripts/security-checks.sh` with OSV-Scanner, cargo-deny, Gitleaks and Syft. Archive logs and `artifacts/source.spdx.json`, including when a check fails. Verify the artifact-specific inventory and third-party notices separately. Resolve all applicable security gates before packaging for production.
3. For local macOS packaging without the measurement feature, run `npm run tauri -- build --bundles app --ci --no-sign --no-binary-patching -- --locked` from `apps/desktop` after the frontend build. Run `python3 scripts/verify-macos-bundle.py target/release/bundle/macos/ForgeToys.app arm64` on an ARM64 build. Local ad hoc signing with `codesign --force --sign - <app-bundle>` allows strict integrity verification with `codesign --verify --strict <app-bundle>`. Use a canonical absolute Swift module-cache path if overriding it for local tooling. Record a SHA-256 hash of the packaged archive. Treat local development artifacts as verification builds.
4. Before approved distribution, sign and notarize a macOS package using the approved Developer ID and review install, upgrade, rollback, and uninstall on clean target systems. Linux production .deb/.rpm packaging requires the documented dependency resolution and qualification on target machines. Keep the app offline during runtime testing.
5. Use SemVer for release versions and Conventional Commits for history. Update the changelog, record the approval, and retain checksums, SPDX and build provenance. Signing, tags, publication and remote changes require separate authorization.

## Standards applied

| Guidance | Project practice |
| --- | --- |
| ISO/IEC 25010 | Capture quality requirements and evidence in performance budgets, security tests, accessibility checks and the platform matrix. |
| ISO/IEC/IEEE 42010 | Record system context, stakeholders, concerns, views, and decision rationale in the architecture and ADRs. |
| NIST SSDF and OWASP | Review changes against the threat model, restrict IPC and runtime permissions, pin dependencies, audit inputs and record secure release evidence. |
| WCAG 2.2 AA | Check contrast, keyboard focus, names, status announcements and zoom in the web presentation. Exercise native accessibility separately. |
| SPDX, SemVer and Conventional Commits | Use scoped license expressions and inventories, version the package intentionally, and preserve reviewable commit history. |
| XDG, Apple HIG and Fluent 2 | Use XDG storage and portals on Linux, OS chrome and accessibility preferences on macOS, and the existing Fluent presentation on Linux. |

These references guide project decisions. The qualification evidence records the scope actually verified. [ISO/IEC 25010](https://www.iso.org/standard/78176.html) · [ISO/IEC/IEEE 42010](https://www.iso.org/standard/74393.html) · [NIST SSDF](https://csrc.nist.gov/pubs/sp/800/218/final) · [OWASP ASVS](https://owasp.org/www-project-application-security-verification-standard/) · [WCAG 2.2](https://www.w3.org/TR/WCAG22/) · [SPDX](https://spdx.dev/) · [SemVer](https://semver.org/) · [Conventional Commits](https://www.conventionalcommits.org/) · [XDG Base Directory](https://specifications.freedesktop.org/basedir/latest/) · [Apple HIG](https://developer.apple.com/design/human-interface-guidelines/) · [Fluent 2](https://fluent2.microsoft.design/)

## Upgrade from Local Desktop Utilities

Quit the previous build before launching ForgeToys. Its application identifier was `org.localdesktoputilities.suite`. On macOS, both identities store user data under their own directory in `~/Library/Application Support`. On Linux, each has a separate identifier directory under `XDG_CONFIG_HOME` and `XDG_STATE_HOME`, with the usual XDG defaults. The macOS application does not install a login item and the Linux application does not install an autostart entry.

ForgeToys copies settings, settings archives, rename recovery state and event logs, preserving the originals. A completed migration is recorded once. The app can resume an identical partial import. If an existing destination differs or a storage path is unsafe, keep both copies and resolve the conflict before writing or recovering data. The app opens with read-only settings in that case. While ForgeToys runs, it also holds any existing legacy settings lock. A second ForgeToys launch exits before it creates windows or registers shortcuts.

OS grants and a Wayland portal binding belong to the app identity. Review the Shortcut status and OS prompts when first using the updated build. The previous build's local state remains available, so resolve any outstanding Batch Rename journal from one build only. After rollback, the two copies evolve independently.
