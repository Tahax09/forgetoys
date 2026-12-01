# Quick Accent

Quick Accent starts disabled. Enable it, choose a language group and select **Choose character**. The native chooser displays variants for a base letter. Use Tab to reach the list and the arrow keys to move through it. Select **Copy Character** or press Return to copy. Escape cancels. Paste explicitly in the intended application. On macOS an optional user-assigned global chord also opens the chooser. A default chord is unassigned.

## Pinned upstream behavior

Quick Accent in PowerToys v0.102.3101 holds a base key and uses Space or arrows to activate a delayed toolbar. Release commits the current choice through Windows input synthesis. Upstream settings cover activation key and timing, multiple languages, toolbar position, excluded apps, game mode, Unicode descriptions, usage ordering and the initial selection position. Tests cover deterministic ordering, deduplication, character coverage, and delayed-open state. ForgeToys used the pinned source and tests to identify workflows and independent test cases. [Core workflow](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/poweraccent/PowerAccent.Core/PowerAccent.cs) · [Settings](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/poweraccent/PowerAccent.Core/Services/SettingsService.cs) · [Character tests](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/poweraccent/PowerAccent.Common.UnitTests/CharacterMappingsTests.cs) · [Selector](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/poweraccent/PowerAccent.UI/PowerAccentXAML/SelectorControl.xaml)

## Platform and input choices

| Platform | Stage 4.5 approach |
| --- | --- |
| macOS | A temporary AppKit floating panel uses native buttons, a popup and a table. The optional chord uses the suite's existing Carbon hot-key registration. The host refuses known system, suite and VoiceOver chord conflicts. Public Carbon secure-event input detection gates activation and panel event delivery, and confirmation rechecks it. The panel copies through the existing NSPasteboard adapter. |
| X11 | A transient GTK dialog uses only its own window events and GTK clipboard. XGrabKey can deliver fixed chords but has no trustworthy signal for whether another X client is editing a secure field. Global key grabs, XTest synthesis and input interception are deferred. |
| Wayland | A transient GTK dialog and the compositor-managed clipboard work inside the application session. The GlobalShortcuts portal provides consented shortcut events when supported. It does not expose the base-letter state, focused field, composition state or a text commit API. The input-method protocol serves compositor-authorized IMEs. Stage 4.5 registers no Quick Accent portal chord and makes no XWayland fallback. |
| Unsupported session | The host refuses to activate, and the dashboard shows the capability as unavailable. |

[Apple secure event input](https://developer.apple.com/library/archive/technotes/tn2150/_index.html) · [Xlib input APIs](https://www.x.org/releases/current/doc/libX11/libX11/libX11.html) · [GTK dialog](https://docs.gtk.org/gtk3/class.Dialog.html) · [GlobalShortcuts portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)

System accent menus and IMEs keep ownership of ordinary typing. An explicitly chosen macOS shortcut moves focus into the chooser. Apps may commit or cancel live composition on focus change. Finish any active composition before opening the chooser. AppKit and GTK provide local navigation. This utility uses no keyboard hooks, global key stream, injected paste, Accessibility or Input Monitoring permission prompts.

## Data and lifecycle

- Rust supplies bounded, deterministic, deduplicated Unicode choices for Czech, French, German, Italian, Nordic languages, Polish, Portuguese, Romanian, Spanish and Turkish, or their union. Uppercase uses Rust Unicode casing with explicit one-scalar alternatives for German sharp S and Turkish dotted capital I. The Romanian variants use comma-below forms. The catalog is independently curated and adds no new library or imported upstream code, assets or test fixtures.
- Settings v7 preserves prior preferences and stores only the chosen group, enablement and optional shortcut. The chooser and selected character are transient. There are no recorded keys, per-character usage data or clipboard reads.
- Only the trusted dashboard can invoke the three commands. Activation takes no arguments. Language is a closed enum. Clipboard content comes from the native selection and the Rust catalog. The renderer cannot supply text, a target app, or a sequence of keys.
- One chooser is permitted. Escape, close, lost focus, navigation, disable and exit release it. An active chooser has a 30-second deadline on a responsive UI thread. The optional registered chord remains while enabled and configured, with no polling. Disabling unregisters it. macOS refuses input when secure entry becomes active and closes the chooser on the next delivered event or the deadline.

See [verification](../testing/PLATFORM_MATRIX.md#stage-45-quick-accent), [budgets](../PERFORMANCE_BUDGETS.md#quick-accent) and [Stage 6.1 backlog](PARITY_BACKLOG.md).
