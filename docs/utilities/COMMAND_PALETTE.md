# Command Palette

## Use the utility

Enable and open **Command Palette** from the dashboard or use its configured shortcut. Type an application name, built-in action, or an expression such as `2*(3+4)`. Use the arrow keys to select a result, Return to run it or copy the calculation, and Escape to close. If the shortcut is denied or conflicts, use the dashboard action.

## Implementation and verification

**Strategy.** A keyboard-first launcher window (`palette.html`, its own Tauri window and capability) over portable engines in `forgetoys-core`: `palette` (deterministic ranking, cancellation, Desktop Entry parser) and `calc` (bounded recursive-descent calculator). Application discovery and launch use public OS APIs: `NSWorkspace`/Launch Services on macOS, freedesktop.org desktop entries launched through GIO on Linux. Global activation uses `global-hotkey` (Tauri organization; Carbon hot keys on macOS, an X11 key grab on X11).

**Upstream references.** Command Palette apps and calculator extensions ([AppCache.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/cmdpal/ext/Microsoft.CmdPal.Ext.Apps/AppCache.cs), [CalculateEngine.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/cmdpal/ext/Microsoft.CmdPal.Ext.Calc/Helper/CalculateEngine.cs), [CalculatorCopyCommand.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/cmdpal/ext/Microsoft.CmdPal.Ext.Calc/Commands/CalculatorCopyCommand.cs)) and the PowerToys Run fuzzy matcher ([StringMatcher.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/common/Common.Search/FuzzSearch/StringMatcher.cs)). Behavior was reimplemented; no source was copied.

**Behavior.** Type to search applications, utility pages and built-in actions (open a utility, Awake for 30 minutes / 1 hour / until off / off, pick a color); ↑/↓ move, Return runs, Escape or losing focus closes. An empty query lists actions. A calculation (`2*(3+4)`, `=pi`, `sqrt(2)`) shows its result first; Return copies it (explicit clipboard write). Ranking: exact, prefix, word prefix, initials, substring, then ordered subsequence; ties by kind, title and ID, so equal inputs give equal output.

**Calculator.** Numbers (with `_` separators and exponents), `+ - * × / % ^`, parentheses, unary signs, `pi`, `e`, `sqrt abs round floor ceil ln log log10 log2 sin cos tan min max`. Input 256 characters, 128 tokens, nesting 32. Division by zero, domain errors and overflow are reported; nothing is evaluated as code. Upstream's engine (Mages) accepts far more; the subset is deliberate.

**Lifecycle and bounds.** The palette window is created on first open, hidden (search field blurred) when it closes, released with its WebKit processes after 2 minutes without use, and destroyed when the utility is disabled. Frequent use stays warm; an idle suite returns to its baseline (Stage 3.1 measurement: 0.013 % of one core and 54.5 MB after release versus 0.2–0.36 % and ~100 MB while hidden). The catalog is built when the palette opens, refreshed at most every 30 s while in use, capped at 5,000 entries and kept only in memory: no background indexing, no file watchers. Each query carries a sequence number; a newer query cancels older searches and stale results are discarded in the page. Queries are bounded to 256 characters and results to 20.

**Shortcut.** Default ⇧⌘Space on macOS (avoids ⌘Space Spotlight, ⌥Space non-breaking space and ⌃⌥Space input sources) and Alt+Space on X11 (PowerToys Run's default). Users can set, reset or turn it off. Validation rejects chords without a non-Shift modifier, unsupported keys, reserved system chords and duplicates within the app; a refused registration (another app holds it) is shown as a conflict. macOS cannot report other applications' hot keys in advance.

**Platform support.**

| Capability | macOS | Linux X11 | Linux Wayland |
| --- | --- | --- | --- |
| Application discovery and launch | Implemented, verified (native ARM64; x86-64 under Rosetta) | Implemented, type-checked only | Implemented, type-checked only |
| Global shortcut | Implemented, verified (real Carbon registration and conflict reporting) | Implemented through X11 key grab, type-checked only | Implemented through the XDG **GlobalShortcuts portal** when the desktop advertises it (probed at startup; the desktop confirms or changes each binding, state "pending" until it answers); otherwise unsupported. Never an XWayland key grab. Type-checked only |
| Calculator copy | Verified through NSPasteboard | GTK clipboard, type-checked only | GTK clipboard, type-checked only |

**Exclusions.** No AI, third-party plugins, shell execution, file search or background indexing.

**Dependencies.** `global-hotkey` 0.10 (Apache-2.0 OR MIT) with `x11rb`, `x11rb-protocol`, `xkeysym`, `rustix`, `gethostname`, `errno`, `linux-raw-sys` on Linux (MIT/Apache-2.0 family; cargo-deny licenses ok). On Linux the existing `gio`, `glib`, `gtk`, `gdk` 0.18 crates become direct dependencies (already in the graph; inside the RUSTSEC-2024-0429 gate).

**Tests.** Ranking determinism, catalog-order independence, cancellation, bounds, a 5,000-case property test and a query budget (release: 1.54 ms over 2,000 entries); calculator precedence, functions, explicit errors, depth/length limits and a 50,000-case property test; shortcut validation, defaults and strict serialization; Desktop Entry parsing (hidden, NoDisplay, OnlyShowIn/NotShowIn, escapes, size). Playwright: palette window (combobox/listbox, arrows, Return, Escape, calculator copy, stale-result handling) in both presentations with axe. Real WKWebView: hot key registered and unregistered on disable, reserved chord refused, palette opened, palette commands refused from the dashboard by the ACL.

**Stage 3.1 feasibility (Wayland shortcuts).** Wayland gives clients no global key access by design. The only public route is the XDG Desktop Portal `org.freedesktop.portal.GlobalShortcuts` interface (`CreateSession`, `BindShortcuts`, `Activated`), where the compositor owns the binding and may ask the user or pick another trigger. Availability differs by desktop and portal backend and must be verified per compositor (GNOME, KDE Plasma, wlroots-based); the app reads the interface's `version` property and fails closed when it is absent. Triggers are passed in the shortcut-specification form (`LOGO+SHIFT+space`). Compositor-specific key-binding configuration or input-device access would be workarounds and are excluded.
