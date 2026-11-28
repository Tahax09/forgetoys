# Quick Preview

Stage 4.1 adds a passive preview for one file explicitly chosen in the dashboard. Quick Preview starts disabled. On macOS the dashboard retains its native sidebar, toolbar and window material. Linux uses the existing Fluent 2 presentation.

## Upstream and dependencies

The pinned PowerToys Peek factory selects a dedicated previewer or an unsupported-file fallback. Its image path uses Windows Imaging Component and its text path uses byte limits, cancellation, BOM-aware decoding and WebView2-hosted presentation. Its tests cover oversized files, cancellation, UTF-8 and UTF-16 BOMs, and rejection of non-text bytes. ForgeToys adopts those behavioral cases independently. It reuses no upstream source, assets or fixture files. Explorer selection, COM handlers, Monaco and markup rendering are outside this scope. [Pinned Peek source](https://github.com/microsoft/PowerToys/tree/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/peek) · [Pinned text reader](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/peek/Peek.FilePreviewer/Previewers/WebBrowserPreviewer/Helpers/ReadHelper.cs) · [Pinned reader tests](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/peek/Peek.FilePreviewer.UnitTests/ReadHelperTests.cs)

Quick Preview reuses the workspace's locked `image` 0.25.10 PNG and JPEG decoders and resize filter, existing POSIX descriptor access through `libc`, and Rust's standard Unicode decoders. The renderer uses a read-only text control or Canvas with a raw RGBA IPC response. Image I/O and Quick Look Thumbnailing were considered for macOS, as were desktop thumbnailers on Linux. The existing decoder provides the required portable still raster path with one allowlist and consistent limits. Native services remain the source of file selection on each desktop. The dependency graph and lockfiles are unchanged. [Image limits](https://docs.rs/image/0.25.10/image/struct.Limits.html) · [Apple Image I/O](https://developer.apple.com/documentation/imageio) · [Quick Look Thumbnailing](https://developer.apple.com/documentation/quicklookthumbnailing) · [NOTICE](../../NOTICE.md)

| Deferred input | Evaluation |
| --- | --- |
| PDF | Apple PDFKit and Poppler are plausible raster backends. A separate review must qualify the parser, page and decompression limits, isolation, JavaScript and link handling, licensing and the on-device failure path. |
| Audio and video | AVFoundation and GStreamer can provide native decoding. Local transport, codec and plugin allowlists, playback lifecycle, licensing and worker isolation need separate review. |
| Other image and text | GIF, WebP, HEIF, AVIF, animated playback, SVG, legacy encodings and file-format-specific highlighting need individual review. Original image profiles, EXIF orientation and animation are outside the initial preview contract. |
| Documents and active content | HTML, office documents, archives, external thumbnail handlers and file-manager hooks expand the parser or execution boundary. The current utility refuses these inputs. |

[Apple PDFKit](https://developer.apple.com/documentation/pdfkit) · [Poppler](https://poppler.freedesktop.org/) · [GStreamer](https://gstreamer.freedesktop.org/documentation/)

## Contract and limits

- The portable loader returns bounded Unicode text, a bounded RGBA raster, or a closed error. The host exposes only the display name, result metadata and pixels keyed by a host-issued selection ID.
- A window drop or native panel supplies the path. The handler walks absolute components using directory descriptors, rejects parent traversal and symbolic links, checks the leaf before opening, and verifies the opened descriptor's file type and identity before reading. It never hands paths or original file bytes to the WebView.
- PNG and JPEG require matching extension and signature. Input is capped at 12 MiB, dimensions at 4,096 per edge and 8 million pixels, and output at 640 per edge. The decoder receives a 64 MiB allocation limit where supported. That setting alone does not bound total process memory, so input, dimensions, pixel count and transfer size have independent limits. The maximum raw raster transfer is 1,638,400 bytes.
- TXT, MD, LOG, CSV, TSV and JSON are displayed literally. The file limit is 256 KiB. UTF-8 with or without BOM and UTF-16LE/BE with BOM are supported. Invalid encodings and binary control characters fail closed. Markdown and JSON syntax receive no interpretation.
- A worker starts after selection, with at most one worker and one pending replacement. The UI polls only while loading. Reads check cancellation between chunks and decoding checks it between bounded operations. The OS or decoder can finish a call already in progress. Replacement, clear, navigation away, disable and window close discard pending work and the current result. Opaque IDs prevent stale raster reads. Native panel results from a prior page visit are discarded.
- macOS uses single selection through NSOpenPanel plus drops. Linux uses single selection through the XDG FileChooser portal when advertised and drops otherwise. The normal application content policy is unchanged. File-manager hooks, persistent preview state and network fetching are absent from the implementation.

## Performance and qualification

See the [performance budgets](../PERFORMANCE_BUDGETS.md#quick-preview) and [Stage 4.1 platform evidence](../testing/PLATFORM_MATRIX.md#stage-41-quick-preview). Availability on a Linux fixture or in a compile check gives no Linux desktop runtime or assistive-technology qualification.
