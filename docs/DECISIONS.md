# Decision register

| Decision | Outcome | Evidence and reopen trigger |
| --- | --- | --- |
| Upstream pin | Stable v0.102.3101 at e84973c4f3724eeedd34d836559dac32734c3e22, inspected as a reference | [Upstream analysis](discovery/UPSTREAM_ANALYSIS.md). Future upstream changes require a new pin before updating inventory. |
| Technology | Propose Rust workspace, bundled Tauri 2 / React / TypeScript / Tailwind, target-specific adapters | [ADR 0001](architecture/adr/0001-rust-host-and-webview.md). Reopen if Linux binding security, WebView accessibility or resource gates fail. |
| Desktop capabilities | X11, GNOME Wayland, KDE Wayland, wlroots and macOS checked independently per operation | [ADR 0002](architecture/adr/0002-native-capabilities.md). Reopen when a supported portal, compositor or native API materially changes. |
| Persistence and IPC | Implemented a single settings writer with atomic replacement, resource lifecycle, bounded typed dashboard commands and local event logging | [ADR 0003](architecture/adr/0003-state-and-ipc.md). Add a separate boundary only for a justified isolation requirement. |
| Extensions | Defer external code and preserve narrow capability entry points | [ADR 0004](architecture/adr/0004-extension-isolation.md). Reopen with a concrete third-party use case and confinement design. |
| Utility scope | Six MVP utilities after qualification. Color Picker is P0, with metadata in Stage 1, portable conversion and contrast in Stage 2, and production integration in Stage 3. No source imports, accounts, telemetry, auto-update, root service, or mandatory network | [Roadmap](ROADMAP.md), [feasibility](discovery/UTILITY_FEASIBILITY_MATRIX.md). |
| Target baselines | Candidate macOS SDK deployment target 14. Named Linux distro minimums and compositor versions pending native testing | [Platform matrix](testing/PLATFORM_MATRIX.md). Verify x86-64 hardware and supported lifecycle before selecting the public baseline. |
| Working title and license | Local Desktop Utilities as a descriptive working title, MIT for original work | [Notices](../NOTICE.md). Release identity and all redistributed dependency obligations must be reviewed before public distribution. |
| Gate | Stage 0 approved with conditions. Stage 2 awaits Stage 1 qualification. | [Acceptance criteria](ROADMAP.md#stage-1-acceptance-criteria). |
| Linux dependency qualification | Blocked. Current released stack resolves glib 0.18.5 on both CPU architectures. No approved patched path or risk acceptance. Default Linux bundling is disabled. | [Dependency gate](security/THREAT_MODEL.md#stage-1-dependency-gate). |
| Native entry points | Foreground dashboard on launch. macOS adds app menu and optional menu bar item, with controls off by default. Linux relies on the desktop launcher. | [Architecture](architecture/ARCHITECTURE.md#stage-1-implementation). |
