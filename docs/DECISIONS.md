# Decision register

| Decision | Stage 0 outcome | Evidence and reopen trigger |
| --- | --- | --- |
| Upstream pin | Stable v0.102.3101 at e84973c4f3724eeedd34d836559dac32734c3e22, inspected as a reference | [Upstream analysis](discovery/UPSTREAM_ANALYSIS.md). Future upstream changes require a new pin before updating inventory. |
| Technology | Propose Rust workspace, bundled Tauri 2 / React / TypeScript / Tailwind, target-specific adapters | [ADR 0001](architecture/adr/0001-rust-host-and-webview.md). Reopen if Linux binding security, WebView accessibility or resource gates fail. |
| Desktop capabilities | X11, GNOME Wayland, KDE Wayland, wlroots and macOS checked independently per operation | [ADR 0002](architecture/adr/0002-native-capabilities.md). Reopen when a supported portal, compositor or native API materially changes. |
| Persistence and IPC | Local typed settings with atomic writes and bounded commands, single host owns built-ins | [ADR 0003](architecture/adr/0003-state-and-ipc.md). Add a separate boundary only for a justified isolation requirement. |
| Extensions | Defer external code and preserve narrow capability entry points | [ADR 0004](architecture/adr/0004-extension-isolation.md). Reopen with a concrete third-party use case and confinement design. |
| Utility scope | Five MVP workflows after qualification. No source imports, accounts, telemetry, auto-update, root service, or mandatory network | [Roadmap](ROADMAP.md), [feasibility](discovery/UTILITY_FEASIBILITY_MATRIX.md). |
| Target baselines | Candidate macOS SDK deployment target 14. Named Linux distro minimums and compositor versions pending native testing | [Platform matrix](testing/PLATFORM_MATRIX.md). Verify x86-64 hardware and supported lifecycle before selecting the public baseline. |
| Working title and license | Local Desktop Utilities as a descriptive working title, MIT for original work | [Notices](../NOTICE.md). Release identity and all redistributed dependency obligations must be reviewed before public distribution. |
| Gate | Stage 0 review required before Stage 1 | [Acceptance criteria](ROADMAP.md#stage-1-acceptance-criteria). |
