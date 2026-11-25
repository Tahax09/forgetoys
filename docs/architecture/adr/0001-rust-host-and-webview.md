# 0001 · Rust host and bundled webview

**Status** · Proposed

**Context** · Both OS families need the same workflow UI and a separately testable domain core. Native helper APIs need first-class access, stable packaging and low idle cost.

**Decision** · Use a small Rust workspace and Tauri 2 with bundled React, strict TypeScript and Tailwind. Keep the core portable. Load the webview when UI is requested, and gate the final dependency baseline on native startup, accessibility and dependency security. Maintain a native fallback entry to settings when a tray is missing.

**Alternatives considered** · A fully native UI would require distinct UI implementations or a cross-platform toolkit with separate accessibility and desktop integration work. A bundled browser runtime adds distribution size and maintenance overhead. A Tauri shell relies on the host's system webview and therefore requires platform-specific compatibility tests.

**Consequences** · The packaged webview is a trust boundary. Test on WKWebView and WebKitGTK independently. The Linux GTK binding advisory is a production qualification blocker pending mitigation or a supported patched path. Reopen this decision if the security, memory or access gates fail. Presentation per platform is defined in [ADR 0005](0005-platform-adaptive-presentation.md); one UI tree is kept. [Probe evidence](../../testing/PLATFORM_MATRIX.md).
