# 0005 · Platform-adaptive presentation

**Status** · Accepted for Stage 1 (25 November 2026). Native window materials pending approval.

**Context** · The dashboard should feel native on each desktop: Apple HIG (Liquid Glass on macOS 26+) on macOS and the PowerToys-inspired Fluent 2 settings interface on Linux and a future Windows build. ADR 0001 keeps one Rust host and one bundled React UI. A second UI framework or a SwiftUI app would duplicate screens, state and validation.

**Decision** · Keep one React component tree, one state model and one IPC surface. The host reports the session; the UI sets `data-platform` (`macos` or `fluent`) and loads presentation-only token and component variants (`ui/style.css` for Fluent, `ui/presentation-macos.css` for macOS). Behaviour differs only where platform conventions require it (pane breakpoints, sheet button order, modifier labels). Native integration stays in the host: macOS uses a public overlay title bar (`fullSizeContentView`) with native window controls, native window appearance follows the app theme, and the toolbar is a drag region through two window permissions scoped to the dashboard.

Native materials are availability-gated in `platform::plan_material`: Liquid Glass (`NSGlassEffectView`) on macOS 26+, interactive glass on 27+, `NSVisualEffectView` vibrancy on 14–15, opaque otherwise. Tauri 2.12.7 applies both below the WebView, so they are visible only with a transparent WebView, which Tauri offers solely through its `macos-private-api` feature (Wry sets the private `drawsBackground` key). That feature is not approved, so `TRANSPARENT_WEBVIEW_APPROVED = false` and every macOS version renders opaque HIG surfaces. CSS blur is not used to imitate native glass.

**Alternatives considered** · SwiftUI or AppKit settings app (duplicated frontend, rejected by scope). CSS `backdrop-filter` glass (not native, cannot sample the desktop, misleading). Enabling `macos-private-api` (needs explicit security approval and App Store-style API review risk).

**Consequences** · Two presentation stylesheets and per-presentation visual baselines. Native Liquid Glass and vibrancy remain disabled until the private-API trade-off is approved or Tauri/Wry gains a public transparent-WebView path; flipping the gate requires the window `transparent` flag, the Tauri feature, `windowEffects` configuration, Reduce Transparency handling and new native screenshots. [Design record](../../design/DESIGN.md).
