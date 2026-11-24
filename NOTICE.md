# Notices and provenance

Stage 0 contains original source and documentation, an original minimal icon, and dependency lockfiles. The upstream clone, binaries, media, package trees, and vendored dependency source are outside the committed deliverables.

## Upstream reference

Microsoft PowerToys is copyright Microsoft Corporation. Its repository license is MIT and some components have separate notices. This project references the independent upstream repository for architectural analysis. References to its utility names identify the source workflows. [Pinned upstream LICENSE](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/LICENSE), [pinned upstream NOTICE.md](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/NOTICE.md).

## Direct prototype dependencies

| Dependency | License identifier | Source |
| --- | --- | --- |
| Tauri and tauri-build | Apache-2.0 OR MIT | [Tauri](https://github.com/tauri-apps/tauri) |
| React, React DOM | MIT | [React](https://github.com/facebook/react) |
| React type declarations | MIT | [DefinitelyTyped](https://github.com/DefinitelyTyped/DefinitelyTyped) |
| TypeScript | Apache-2.0 | [TypeScript](https://github.com/microsoft/TypeScript) |
| Tailwind CSS and Vite integration | MIT | [Tailwind CSS](https://github.com/tailwindlabs/tailwindcss) |
| Vite | MIT | [Vite](https://github.com/vitejs/vite) |
| Xlib and X11 headers | MIT/X11 family with individual notices | [libX11 source notices](https://gitlab.freedesktop.org/xorg/lib/libx11/-/blob/master/COPYING) |
| PyGObject and GLib, dynamically provided by the Linux host | LGPL family, review exact distro package notices | [PyGObject](https://gitlab.gnome.org/GNOME/pygobject), [GLib](https://gitlab.gnome.org/GNOME/glib) |

Apple system frameworks are provided by macOS and Xcode. Their SDK and runtime terms apply separately.

Before distributing any binary, inventory the exact resolved runtime and bundled assets per artifact and arch. Preserve applicable copyright, license and NOTICE text, evaluate any reciprocal or source-offer obligations, and ship third-party notices alongside the artifact. Attach a SPDX SBOM by package/version/scope and retain build dependency provenance separately. If code or fixtures are ever imported, capture their source URL, ref, file paths, applicable SPDX expressions and full notices before merging, including upstream's per-component attributions.
