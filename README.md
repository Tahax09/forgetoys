# Local Desktop Utilities

An independent, local-first productivity suite for macOS and Linux, inspired by the workflows in Microsoft PowerToys. The planned targets are macOS and Linux on ARM64 and x86-64. Linux capabilities are assessed per X11, GNOME Wayland, KDE Wayland, and wlroots session. Future Windows support would use a separate native adapter.

This repository contains Stage 0 discovery and disposable prototypes. Stage 1 requires review. The suite design uses no accounts, subscriptions, telemetry, cloud services, or runtime administrator access.

- [Upstream architecture and release pin](docs/discovery/UPSTREAM_ANALYSIS.md)
- [Utility feasibility matrix](docs/discovery/UTILITY_FEASIBILITY_MATRIX.md)
- [Alternatives and libraries](docs/discovery/COMPETITIVE_ANALYSIS.md)
- [Architecture](docs/architecture/ARCHITECTURE.md) and [decision register](docs/DECISIONS.md)
- [Threat model](docs/security/THREAT_MODEL.md) and [security reporting](SECURITY.md)
- [Platform evidence](docs/testing/PLATFORM_MATRIX.md), [budgets](docs/PERFORMANCE_BUDGETS.md), and [roadmap and review criteria](docs/ROADMAP.md)
- [Prototype build and execution instructions](prototypes/README.md)

Original project work is MIT-licensed. Third-party software keeps its original license terms. Microsoft PowerToys is a separately maintained project by Microsoft. See [license](LICENSE), [notices](NOTICE.md), and [contributing](CONTRIBUTING.md).
