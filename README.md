# ForgeToys

<img src="branding/logos/master.svg" alt="ForgeToys colorful toolbox" width="64">

ForgeToys is an independent, local-first desktop utility suite inspired by Microsoft PowerToys. It runs six everyday workflows locally with no account, telemetry or network requirement.

![ForgeToys dashboard in the native macOS app](docs/design/native/forgetoys-dashboard.png)

| Utility | What it does |
| --- | --- |
| [Command Palette](docs/utilities/COMMAND_PALETTE.md) | Find installed apps and built-in actions, or calculate and copy a result. |
| [Batch Rename](docs/utilities/BATCH_RENAME.md) | Preview many filename changes, detect conflicts, and recover an interrupted batch. |
| [Image Resizer](docs/utilities/IMAGE_RESIZER.md) | Resize JPEG and PNG files while preserving the originals. |
| [Text Transformations](docs/utilities/TEXT_TRANSFORMATIONS.md) | Change case, clean up lines, and format or minify JSON. |
| [Awake](docs/utilities/AWAKE.md) | Keep the system or display awake while a request is active. |
| [Color Picker](docs/utilities/COLOR_PICKER.md) | Enter or sample a color, copy common formats, and calculate contrast. |

## Platform status

This repository contains development builds. The macOS app uses native chrome, including Liquid Glass where available. Linux uses a Fluent 2 presentation and probes the current session for X11 or Wayland capabilities.

| Target | Current evidence |
| --- | --- |
| macOS ARM64 | ARM64 development bundle verified on native Apple Silicon, with separate packaged WKWebView smoke. Manual platform and VoiceOver qualification is pending. |
| macOS x86-64 | Stage 3.1 ran under Rosetta. Native Intel qualification is pending. |
| Linux ARM64 and x86-64 | Hosted Rust and real WebKitGTK checks passed on both targets under Xvfb. Linux desktops and Orca remain pending. Production packaging is blocked by RUSTSEC-2024-0429. |
| Windows | Future adapter. |

[Full platform matrix](docs/testing/PLATFORM_MATRIX.md) · [About screen capture](docs/design/native/forgetoys-about.png) · [Roadmap](docs/ROADMAP.md)

## Local development

Use Rust 1.100, Node.js 22, and the platform prerequisites. macOS requires Xcode. Linux compile prerequisites include WebKitGTK 4.1 and GTK 3 development packages.

```sh
(cd apps/desktop && npm ci --ignore-scripts && npm run build)
cargo test -p forgetoys-core --locked
cargo run -p forgetoys-desktop --locked
```

[Development and packaging](docs/DEVELOPMENT.md) · [Documentation index](docs/README.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## Attribution

ForgeToys is maintained independently. Microsoft PowerToys belongs to Microsoft and provided upstream workflow references. Original project work is MIT-licensed. Third-party code and assets retain their own license terms. [License](LICENSE) · [Notices](NOTICE.md) · [Pinned upstream analysis](docs/discovery/UPSTREAM_ANALYSIS.md)
