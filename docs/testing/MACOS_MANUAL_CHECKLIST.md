# macOS manual qualification checklist

For the checks that need a person at the Mac. Record date, macOS build, Mac model, architecture, display setup and the result (pass / fail / not applicable) for each row in [PLATFORM_MATRIX.md](PLATFORM_MATRIX.md). Use a release build (`cargo build -p forgetoys-desktop --release --locked`) or the bundled app. Rosetta runs count as translated execution, not Intel qualification.

## Preparation

1. Note current System Settings → Accessibility → Display values (Reduce transparency, Increase contrast, Show toolbar button shapes, Reduce motion) so they can be restored.
2. In the app, turn on Batch Rename, Image Resizer, Color Picker and Command Palette.
3. Create a scratch folder with a few files and one JPEG/PNG.

## Native file selection

| # | Step | Expected |
| --- | --- | --- |
| F1 | Batch Rename → **Choose…** | A file panel sheet opens on the dashboard window; files and folders can be selected. |
| F2 | Select three files → Choose | "3 items selected"; preview lists them; no file changed yet. |
| F3 | Press **Choose…** again → Cancel | Selection unchanged; nothing else happens. |
| F4 | Image Resizer → **Choose…** | Folders cannot be selected; picking an image updates the count. |
| F5 | Drag two files from Finder onto the window on each page | Selection replaced with the dropped files. |

## Interactive color sampling

| # | Step | Expected |
| --- | --- | --- |
| C1 | Color Picker → **Pick from screen** | The system sampler and its magnifier appear; no app-drawn overlay. Note whether macOS asks for any permission. |
| C2 | Click a known color (e.g. a solid sRGB swatch) | The Color field shows that color; all six formats update; nothing is copied automatically. |
| C3 | Start sampling, press Escape | Sampling ends; the previous color stays. |
| C4 | Turn on history, pick twice, turn history off | Two entries appear, then disappear when turned off. |
| C5 | Set a Color Picker shortcut, switch to another app, press it | The dashboard opens on Color Picker and the sampler starts. |
| C6 | Press **Copy** next to HEX, paste in TextEdit | The HEX value is pasted. |

## Multiple monitors and HDR

| # | Step | Expected |
| --- | --- | --- |
| M1 | With two displays (different scale factors if possible), sample on each | The sampler works on both; values match the swatch on each display. |
| M2 | Open the Command Palette with the shortcut while the pointer is on the second display | The palette appears and accepts typing; note which display it opens on. |
| M3 | On an XDR/HDR display, sample a bright HDR highlight | The "Outside sRGB" warning appears and values are gamut-mapped. |
| M4 | Sample a Display P3-only color (e.g. a P3 test image in Preview) | The warning appears; HEX is the mapped sRGB color. |

## VoiceOver

Turn VoiceOver on (⌘F5) only for this section and off afterwards.

| # | Step | Expected |
| --- | --- | --- |
| V1 | Navigate the native sidebar with VO-arrow keys | Each item is announced with its name; selection changes the page. |
| V2 | Native search field | Announced as a search field; typing shows results. |
| V3 | Utility page cards | Headers, descriptions, switches (with On/Off state) and buttons are announced. |
| V4 | Shortcut editor dialog | Announced as a dialog; focus stays inside; Escape returns focus to the edit button. |
| V5 | Command Palette | The search field is announced; ↑/↓ announce the highlighted result; Return runs it. |
| V6 | Batch Rename preview table | Column headers are announced with cell contents. |
| V7 | Live updates (Awake on/off, "Copied …") | Status messages are spoken without moving focus. |

## Display preferences

Set each, check, then restore the values noted in Preparation.

| # | Setting | Expected |
| --- | --- | --- |
| D1 | Reduce transparency | Native sidebar and toolbar become opaque; content unchanged. |
| D2 | Increase contrast | Stronger borders in content; text remains readable. |
| D3 | Show toolbar button shapes | Toolbar buttons show shapes. |
| D4 | Reduce motion | No animated transitions in content. |

## Native Intel (not Rosetta)

On an Intel Mac: run `python3 scripts/verify-macos-webview.py target/release/forgetoys` and the stability script. Record as native Intel evidence; Rosetta results do not substitute.
