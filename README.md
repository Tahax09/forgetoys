# Local Desktop Utilities

An independent, local-first productivity suite for macOS and Linux, inspired by the workflows in Microsoft PowerToys. The planned targets are macOS and Linux on ARM64 and x86-64. Linux capabilities are assessed per X11, GNOME Wayland, KDE Wayland, and wlroots session. Future Windows support would use a separate native adapter.

This repository contains the Stage 1 foundation and the Stage 0 discovery probes. The dashboard registers six planned utilities. Utility algorithms start in later stages. Linux production qualification is blocked. The suite design uses no accounts, subscriptions, telemetry, cloud services, or runtime administrator access.

- [Upstream architecture and release pin](docs/discovery/UPSTREAM_ANALYSIS.md)
- [Utility feasibility matrix](docs/discovery/UTILITY_FEASIBILITY_MATRIX.md)
- [Alternatives and libraries](docs/discovery/COMPETITIVE_ANALYSIS.md)
- [Architecture](docs/architecture/ARCHITECTURE.md) and [decision register](docs/DECISIONS.md)
- [Threat model](docs/security/THREAT_MODEL.md) and [security reporting](SECURITY.md)
- [Platform evidence](docs/testing/PLATFORM_MATRIX.md), [budgets](docs/PERFORMANCE_BUDGETS.md), and [roadmap and review criteria](docs/ROADMAP.md)
- [Prototype build and execution instructions](prototypes/README.md)

Original project work is MIT-licensed. Third-party software keeps its original license terms. Microsoft PowerToys is a separately maintained project by Microsoft. See [license](LICENSE), [notices](NOTICE.md), and [contributing](CONTRIBUTING.md).


## Local development

Use Rust 1.100 and Node.js 22 or later. The macOS build also needs Xcode.

```sh
(cd apps/desktop && npm ci --ignore-scripts && npm run build)
cargo test -p ldu-core --locked
cargo run -p ldu-desktop --locked
```

Linux desktop build prerequisites and the production block are recorded in the [dependency gate](docs/security/THREAT_MODEL.md#stage-1-dependency-gate). The portable tests run without native desktop dependencies. [Verification instructions and evidence](docs/testing/PLATFORM_MATRIX.md).
