# Dashboard design

**Platform-adaptive presentation (25 November 2026, [ADR 0005](../architecture/adr/0005-platform-adaptive-presentation.md)).** One React tree, two presentations selected by `data-platform`: `fluent` (Linux, future Windows) as described below, and `macos` (`ui/presentation-macos.css`): floating sidebar, unified toolbar under a native overlay title bar, grouped settings boxes, sheets with HIG button order, capsule badges, macOS switch and pop-up styling, 13 px type, `AccentColor`, Increase Contrast and Reduce Transparency handling. On macOS the window chrome is **native** (see below); the CSS layer styles the content and serves as fallback chrome.

## macOS native chrome (macOS 27 reference)

| Element | Rendering | Evidence |
| --- | --- | --- |
| Sidebar: edge-to-edge translucent material, SF Symbols in accent color, semibold selection, section headers, collapse button | Native (SwiftUI `NavigationSplitView`, system Liquid Glass) | Own-window capture: desktop tint visible through the dark sidebar; system glass toggle button |
| Traffic lights, title bar, unified toolbar, window title | Native | Captures; inactive-window state rendered by the system |
| Search field | Native (`searchable`, sidebar placement) | Captures; messages bounded and escaped |
| Scroll indicators | Native (WKWebView) | Capture |
| Page content: grouped settings, switches, pop-up buttons, badges, sheets, menus, tooltips | Web (React, opaque HIG tokens) | Playwright `macos-native-*` baselines, native smoke |
| Liquid Glass interactive controls (`effectIsInteractive`, macOS 27) | Applied by the system to native toolbar/sidebar controls only | Not separately verified |

Introspection after layout on macOS 27.2.1 (AppKit 2775): 3 system glass views, 2 visual-effect views, split view present, toolbar present. Captures use `CGWindowListCreateImage` on the app's own window from the test-only `measurement` build; no Screen Recording permission was requested.

Remaining differences against native apps: the toolbar shows a hard edge over web content instead of the soft scroll-edge effect (WebKit's scroll pocket has no public style control; `preferredScrollEdgeEffectStyle` exists only on titlebar and split-view accessory controllers). **Accepted limitation (Stage 1.1, 25 November 2026):** no public API closes it, and private WebKit or AppKit calls are excluded; content controls are web-drawn, not AppKit controls, so they do not get Liquid Glass, concentric corners or `NSViewCornerConfiguration`; side-by-side comparison with Finder, System Settings and Maps needs Screen Recording permission for this terminal (not granted); Reduce Transparency, Increase Contrast and Show Borders remain untested on the host: with user approval a `defaults write com.apple.universalaccess` toggle was attempted in Stage 1.1 and macOS refused it ("Could not write domain", TCC protection), so nothing changed and the original values (all off) were re-read unchanged. These checks need the toggles set by hand in System Settings, or Full Disk Access for the test terminal.

Stage 1.1 fix: the SwiftUI hosting view is laid out synchronously at install (`layoutSubtreeIfNeeded`), so the reparented WKWebView is back in a window before the page runs. Without it, about one warm open in four stalled 250–350 ms (see [performance](../PERFORMANCE_BUDGETS.md#stage-11-stabilization--25-november-2026)). Capture after the fix: [dark dashboard](native/dashboard-dark-stage-1-1.png) (post-layout introspection: 3 glass, 2 visual-effect views, split view, toolbar).

**Fluent status** · Stage 1 UI amendment, 24 November 2026. Fluent 2 settings shell modeled on the upstream PowerToys Settings app at the Stage 0 pin [`e84973c`](https://github.com/microsoft/PowerToys/tree/e84973c4f3724eeedd34d836559dac32734c3e22/src/settings-ui/Settings.UI/SettingsXAML). Independent branding: working title, original four-square mark, no Microsoft logos, product names or module artwork.

## Upstream reference and fidelity

Inspected XAML (read-only, not copied): `Views/ShellPage.xaml`, `Views/DashboardPage.xaml`, `Views/AwakePage.xaml`, `Views/ColorPickerPage.xaml`, `Controls/SettingsPageControl`, `Controls/SettingsGroup`, `Controls/ShortcutControl`, `App.xaml`, `Styles/TextBlock.xaml`. Values not defined there come from the WinUI 3 Fluent theme resources those files reference.

| Element | Upstream | Implementation |
| --- | --- | --- |
| Shell | 48 px title bar with icon, title and centered `AutoSuggestBox`; `NavigationView` Left, expanded ≥1007 px, compact below | Same rows and thresholds (1008/641 px); hidden pane plus overlay below 641 px. Search inside the web view; native window decorations above it |
| Navigation | Dashboard, General, separator, category items (System Tools, File Management …) with nested modules, 36 px items, 3×16 px accent selection pill | Same structure: System Tools (Awake, Color Picker, Command Palette, Text Transformations), File Management (Batch Rename, Image Resizer), footer Diagnostics |
| Page | `SettingsPageControl`: Title style, description, content `MaxWidth` 1000, 24 px row spacing, 20 px side padding, 48 px bottom | Same metrics. Module hero image replaced by an original icon tile |
| Cards | `SettingsCard` min height 68, 16 px padding, 4 px radius, 2 px `SettingsCardSpacing`; `SettingsGroup` header BodyStrong with 32 px top margin; action min width 240 | Same |
| Dashboard | Title, top info area, two columns at ≥840 px: Quick access and Shortcuts overview cards, Utilities card (min 400 px) with sort flyout and module toggles | Same layout. Update/what's-new controls replaced by a foundation status InfoBar |
| Controls | ToggleSwitch (On/Off text, 40×20 track), ComboBox, MenuFlyout radio items, ToolTip, ContentDialog, InfoBar, InfoBadge, KeyVisual/ShortcutControl and shortcut dialog | Lightweight equivalents in [`controls.tsx`](../../apps/desktop/ui/controls.tsx) with WAI-ARIA switch, listbox, combobox, menu, tooltip and modal dialog patterns |
| Type | Segoe UI Variable ramp: Caption 12/16, Body 14/20, BodyStrong, Subtitle 20/28, Title 28/36 | Same ramp with the native system font (SF Pro on macOS, desktop UI font on Linux) |
| Color | WinUI light/dark theme brushes on Mica | Token values taken from the WinUI brushes on the Mica base color. Fixed Fluent accent (#005FB8 / #60CDFF) |

Utility pages share one layout: title, description with stage badges, enable card, "Not implemented yet" InfoBar, Requirements group (each capability with its live state) and planned-setting groups. Planned settings restate the approved [roadmap](../ROADMAP.md) and render their controls disabled with a "Planned · Stage N" badge. Nothing is executable.

## Status vocabulary

| Meaning | Presentation |
| --- | --- |
| Planned (not implemented) | Accent clock badge "Planned · Stage N", InfoBar on the page, "Planned" label in the Dashboard list |
| Available | Success badge with check |
| Unsupported or unreported (fails closed) | Neutral badge with minus |
| Permission required | Caution badge with lock |
| Temporarily unavailable | Caution badge with clock |
| Denied | Critical badge with cross |

State is never conveyed by color alone: every badge has an icon and text.

## Component selection

| Option | Measured or assessed | Result |
| --- | --- | --- |
| Fluent UI React v9 (`@fluentui/react-components` 9.73.2) | Scratch Vite build of Switch, Dropdown, Combobox, Dialog, Tooltip, Input, Card, Badge, MessageBar, Menu plus React: **632 KB min / 176 KB gzip**. Styling uses Griffel runtime CSS-in-JS (`insertRule`), which needs a style-injection exception under the current `style-src 'self'` CSP or build-time extraction. Web Fluent 2 visuals differ from the WinUI desktop controls upstream uses | Rejected |
| Custom components on Fluent 2 tokens | Whole dashboard **269 KB min / 84.3 KB gzip JS, 27.6 KB / 6.2 KB gzip CSS** (Stage 1 baseline before the amendment: 230 / 71.7 KB JS, 11.6 / 3.5 KB CSS). No runtime style injection. Matches WinUI desktop metrics directly | **Selected** |

Bundle impact of the amendment: +12.6 KB gzip JS, +2.7 KB gzip CSS. No new runtime dependency. Dev-only addition: `@playwright/test` for visual regression.

## Tokens and assets

- [`style.css`](../../apps/desktop/ui/style.css) defines semantic color tokens (surface, card, stroke, text, control, accent, status, flyout, focus) per theme, a size scale named like Fluent global tokens (`--size-80` = 8 px), radii and motion durations. Components reference tokens only.
- Theme: `system` follows `prefers-color-scheme`; `light` and `dark` override it. Forced-colors and reduced-motion media queries are handled.
- Icons: 45 glyphs vendored as path data from [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) 1.1.347 (MIT) in [`icon-paths.ts`](../../apps/desktop/ui/icon-paths.ts). Upstream module PNG artwork is not used.

## Platform conventions

- Native window decorations and title on both platforms; no custom caption buttons.
- Keyboard modifiers: macOS shows ⌃ ⌥ ⇧ ⌘ symbols in Apple HIG order; Linux shows Ctrl, Alt, Super, Shift. Find uses ⌘F or Ctrl+F.
- WebKit (WKWebView and Playwright WebKit) follows the macOS *Keyboard navigation* preference: with it off, Tab skips buttons and Option+Tab reaches every control. Tests exercise both conventions.
- WebKit does not focus buttons on click, so dialogs restore focus to an explicitly passed opener.

## Deliberate deviations

| Upstream | Here | Reason |
| --- | --- | --- |
| Custom drawn title bar with caption buttons and Mica | Native decorations; in-content 48 px bar; opaque Mica base color | Native platform conventions; WebView cannot sample desktop wallpaper |
| System accent color | Fixed Fluent accent | Consistent cross-platform contrast. Revisit with a native accent query |
| Compact pane shows category flyouts | Compact pane lists module icons directly with tooltips | Fewer nested popups; same destinations |
| Update, what's new, GPO, admin mode, backup, experimentation, diagnostic data sections | Version (offline), appearance, menu bar, storage, privacy | No updater, telemetry, admin mode or remote content by policy |
| Module hero PNGs and "Learn more" web links | Original icon tile; no links | No Microsoft artwork; offline |
| Entrance transitions on cards | None | No unnecessary animation |
| AutoSuggest "Show all" opens a results page | Same, plus keyboard navigation per WAI-ARIA combobox | — |

## Verification

```sh
cd apps/desktop
npm run test:visual          # Playwright: Chromium + WebKit, 68 tests
npm run test:visual:update   # regenerate baselines after an intended change
```

The suite now runs both presentations (120 tests per run; 54 baselines per engine, prefixed `macos-` and `fluent-`). Baselines live in [`tests/visual/baselines`](../../apps/desktop/tests/visual/baselines) per OS and engine (`darwin-chromium`, `darwin-webkit`): all nine pages in light and dark, compact/minimal/420 px windows, 2× HiDPI, open combo box, search suggestions, shortcut dialog, navigation overlay and read-only state. The suite also runs axe-core (WCAG 2.0/2.1/2.2 A and AA tags) on every page and open popup, keyboard flows, 200% zoom reflow, write failure and read-only handling. Evidence and gaps are tracked in the [platform matrix](../testing/PLATFORM_MATRIX.md).

Limitations: automated contrast checks cover rendered combinations only; no VoiceOver or Orca pass yet; Linux visual baselines and distro WebKitGTK screenshots are not recorded; screenshot comparison against a running upstream Windows build was not possible (no Windows environment), so fidelity was checked against XAML metrics and the WinUI theme resources.

Native captures (macOS 27.2.1, Retina 2×, own-window capture from the measurement build): [light](native/dashboard-light.png), [dark](native/dashboard-dark.png), [scrolled, inactive window](native/color-picker-scrolled-inactive.png). The light Dashboard capture predates the separator change; the scrolled capture shows the remaining hard toolbar edge.

## ForgeToys identity

The ForgeToys About card and Fluent window header use the approved toolbox asset. The app uses system fonts for interface copy and retains system accents and native materials. Manrope is used for the editable and outlined editorial wordmarks. The brand token values describe identity artwork and editorial surfaces. The two application presentations retain their platform semantic tokens. [Brand exports](../../branding/README.md) · [Actual contrast evidence](../testing/PLATFORM_MATRIX.md#forgetoys-integration--26-november-2026)
