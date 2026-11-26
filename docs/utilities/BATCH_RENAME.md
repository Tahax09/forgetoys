# Batch Rename

## Use the utility

Open **Batch Rename** and drop items onto the dashboard or use **Choose…** when available. Enter search and replacement text, choose the scope and optional case or enumeration settings, then preview. Review blocked items and the proposed names before confirming. If the app reports an interrupted rename, use the recovery action before starting another batch.

## Implementation and verification

**Strategy.** Custom Rust module `forgetoys_core::rename` reproducing upstream PowerRename semantics, with linear-time matching from the `regex` crate and no-clobber renames from public POSIX/macOS system calls. No existing crate covers preview, collision detection, stale-plan validation and crash recovery together, so the orchestration is custom.

**Upstream references.** [PowerRenameInterfaces.h](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/powerrename/lib/PowerRenameInterfaces.h) (flags), [Helpers.cpp](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/powerrename/lib/Helpers.cpp) (case transforms and the title-case minor-word list), [Enumerating.cpp](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/powerrename/lib/Enumerating.cpp) (`${start=,increment=,padding=}`), [PowerRenameRegExTests.cpp](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/powerrename/unittests/PowerRenameRegExTests.cpp). Behavior was reimplemented from reading; no upstream source was copied. The 16 title-case minor words are a factual list taken from `Helpers.cpp`.

**Parity.** Search/replace (literal or regex, `$1` groups), match case, match all, scope (name, name only, extension only), UPPERCASE/lowercase/Title Case/Capitalize, enumeration with start/increment/padding, include files/folders.

**Deviations and improvements.**

| Area | Upstream | Here | Reason |
| --- | --- | --- | --- |
| Order | Explorer selection order | Sorted by folder and name bytes | Deterministic previews and enumeration |
| Subfolders | Optional recursion | Selected items only; items inside a selected folder are blocked | Renaming a folder would move other selected items |
| Collisions | Exact name in folder | Unicode NFC + full case folding across the selection, plus an `lstat` of each target | Safe on case- and normalization-insensitive APFS; conservative on case-sensitive volumes |
| Writes | Shell file operations | Two-phase rename through unique temporary names, `renamex_np(RENAME_EXCL)` on macOS, `renameat2(RENAME_NOREPLACE)` on Linux (hard link + unlink for regular files where unsupported) | Swaps, chains and case-only renames never replace data |
| Recovery | Undo via Explorer | Intent journal (paths + device/inode) in the private state folder; rollback locates items by identity | Crash-safe, never acts on unrelated files |
| Stale plans | Not applicable | Every item's device, inode, size and mtime are re-checked and every target re-probed before the first write | Files changed after preview |
| Symlinks | Followed by the shell | Renamed as links, never followed | No surprise writes outside the selection |
| Date/metadata tokens, randomizer, MRU | Supported | Not implemented | Deferred; not needed for MVP acceptance |

**Limits.** 10,000 items; search and replace 1,024 characters each; regex compiled size 1 MiB, nesting 64; names 255 bytes; names that are not valid UTF-8 are shown lossily and never rewritten.

**Dependencies.** `regex` 1.13 (MIT OR Apache-2.0, already in the graph through `tauri-utils`), `icu_normalizer` 2.4 (Unicode-3.0, already in the graph through `url`/`idna`), `libc` 0.2 (MIT OR Apache-2.0, already in the graph). No new crate.

**File selection.** A drop on the dashboard window (all platforms) or the native `NSOpenPanel` sheet (macOS). Paths stay in the host; the page sees names and counts. Linux: the XDG FileChooser portal (`OpenFile`, multiple selection) when the desktop advertises it, plus drops; type-checked only, not yet run on a Linux desktop.

**Residual risks.** A window remains between the per-item identity check and each rename (no `renameat` with directory handles yet). Case-folding is the upper-then-lower approximation of Unicode full folding; it over-reports rather than under-reports collisions. Linux execution paths are compiled only on macOS hosts so far.

**Tests.** `cargo test -p forgetoys-core rename`: deterministic preview, enumeration, literal vs regex, title case, invalid names and patterns, Unicode/case collisions, swap and case-only execution, stale plans, cancellation rollback, a target created between phases, crash recovery from a hand-built journal, corrupt journal, symlinks and nested items, limits, a 1,000-file preview budget and a 300-case property test. The native WKWebView smoke renames real files through the app.
