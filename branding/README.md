# ForgeToys brand assets

The supplied ForgeToys-brand archive is the visual reference. The master toolbox SVG is unchanged, down to its original bytes. Keep the six path definitions and solid fills intact. Use the full mark at 48 px or larger, the supplied simplified mark in small color exports, and the monochrome templates for tray surfaces. Allow clear space equal to at least 10% of the mark width.

| Asset | Source and intended use |
| --- | --- |
| Master and reduced marks | [Master](logos/master.svg) · [Small](logos/small.svg) |
| Manrope wordmarks | [Horizontal light](logos/horizontal-light-outlined.svg) · [Horizontal dark](logos/horizontal-dark-outlined.svg) · [Vertical light](logos/vertical-light-outlined.svg) · [Vertical dark](logos/vertical-dark-outlined.svg) |
| Repository social artwork | [Outlined SVG](social/github-outlined.svg) · [PNG](social/github.png) |
| macOS | [Layered Icon Composer source](icons/macos/ForgeToys.icon/icon.json) · [ICNS fallback](icons/macos/ForgeToys.icns) |
| Linux | [Scalable icon](icons/linux/forgetoys.svg) plus 16–512 px PNGs alongside it |
| Menu bar | Monochrome PNG templates at 16, 22, 32 and 44 px. The macOS host uses the black 22 px template and lets the system render its color. |
| Windows | [Multi-size ICO](icons/windows/ForgeToys.ico) for a future adapter |

Editable wordmarks retain text at the supplied sizes and weights. The outlined variants have no font dependency. The app keeps system typography and system accents. The vendored Manrope font is for editorial work and outline generation. [Manrope upstream](https://github.com/google/fonts/tree/main/ofl/manrope) · [SIL OFL 1.1](fonts/OFL.txt)

`python3 scripts/check-branding.py --application` validates the master fingerprint, path geometry, local app copies, icon structure, token shapes, and WCAG ratios for brand colors used over their specified surfaces. The lowest normal-text ratio across the two surfaces and themes is 5.01:1. UI and native accessibility evidence is tracked separately. The editable Icon Composer project passes Xcode asset compilation, and the application uses the verified ICNS fallback for its bundle. Installed appearance in Finder, Dock and Menu Bar still needs manual qualification. [Design record](../docs/design/DESIGN.md) · [Platform evidence](../docs/testing/PLATFORM_MATRIX.md)
