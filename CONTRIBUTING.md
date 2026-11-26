# Contributing

Start with the [development guide](docs/DEVELOPMENT.md), [agent instructions](AGENTS.md), and [roadmap](docs/ROADMAP.md). Keep changes small, use Conventional Commits, and record actual test evidence before proposing promotion. Keep all fixture data disposable.

- Reproduce on a named OS, architecture and session. Record tool versions, permission state, relevant command, outcome, and whether evidence came from native hardware, a VM, a container or CI.
- Exercise unsupported, denied, cancelled and revoked cases. Native runtime probes use disposable fixtures. Leave macOS TCC and Wayland policy decisions to the operating system and user.
- Keep native APIs in the appropriate adapter. Keep portable behavior and tests free of toolkit and platform types. Use strict TypeScript, readable Rust, formatted changes and small reviewable commits.
- Document required privileges, resource overhead, and rollback before adding integrations. Avoid collecting real clipboard data, window titles, screenshots, or paths in evidence.
- Justify dependency feature flags and link upstream license, maintenance and advisory data. Keep lockfiles and applicable notices current. Obtain review before importing code, assets, fixtures, or large models.
- Test accessibility with keyboard and assistive technology on supported native surfaces. Submit security reports through the [private process](SECURITY.md).

The [governance process](GOVERNANCE.md) explains decisions and ownership. All contributions are subject to the [code of conduct](CODE_OF_CONDUCT.md).
