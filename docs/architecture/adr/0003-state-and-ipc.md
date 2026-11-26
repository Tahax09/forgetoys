# 0003 · Local state and bounded communication

**Status** · Proposed

**Context** · Users need offline operation, safe migrations and minimal idle state. The WebView, external files and some OS services cross trust boundaries.

**Decision** · A single Rust host owns typed versioned settings and built-in jobs. Use platform directory conventions, validated atomic writes and bounded typed WebView requests. IPC beyond the host is reserved for OS-prescribed interfaces or a separately reviewed isolation need.

**Alternatives considered** · A separate daemon and shared database would add startup, concurrent migration, binding/authentication and packaging costs. A raw filesystem API in the webview would give content excessive access.

**Consequences** · One process keeps MVP lifecycle simple. Define audit-safe error codes, bounded queues and fixture-driven tests. Recovery state stays local so failed file mutations can be reconciled.

### ForgeToys identity transition

The project changed its package identity to `io.github.tahax09.forgetoys`. The host keeps the identity import separate from schema decoding and takes the settings locks for both identities before importing known files. It publishes copies atomically without replacing differing files and records a marker only after all copies succeed. Stable utility IDs, IPC labels, and schema migrations apply to data from either identity. [Upgrade procedure](../../DEVELOPMENT.md#upgrade-from-local-desktop-utilities)
