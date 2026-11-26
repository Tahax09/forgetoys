# Image Resizer

## Use the utility

Open **Image Resizer** and drop JPEG or PNG files or choose them with the file panel. Select a preset or custom size, fit mode, output format, and filename pattern. Select **Resize** and review per-file results. Cancel stops further work. Completed copies appear beside their originals.

## Implementation and verification

**Strategy.** `forgetoys_core::resize` built on the `image` crate (JPEG via `zune-jpeg`, PNG via `png`; all other codecs disabled), with upstream size rules reimplemented. Native imaging APIs (ImageIO, GdkPixbuf) were not chosen: they differ per platform, and GdkPixbuf adds to the blocked GLib stack.

**Upstream references.** [ResizeSize.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/imageresizer/ui/Models/ResizeSize.cs), [ResizeOperation.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/imageresizer/ui/Models/ResizeOperation.cs), [ResizeFit.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/imageresizer/ui/Models/ResizeFit.cs), [ResizeSizeTests.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/imageresizer/tests/Models/ResizeSizeTests.cs), [ResizeMetadataTests.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/imageresizer/tests/Models/ResizeMetadataTests.cs). Behavior was reimplemented; no source or test images were copied.

**Parity.** Presets Small 854×480, Medium 1366×768, Large 1920×1080, Phone 320×568 and custom sizes; pixels or percent; fit, fill (centre crop) or stretch; an empty dimension keeps the aspect ratio; make smaller but not larger; ignore orientation (swap the box for portrait pictures); output name pattern `%1 (%2)` with `%3`–`%6`; JPEG quality; same format or JPEG/PNG.

**Deviations.**

| Area | Upstream | Here |
| --- | --- | --- |
| Metadata | Kept unless "remove metadata" | Always stripped (EXIF, XMP, IPTC, comments); the ICC profile is kept by default so colors do not shift |
| Orientation | WIC transform | EXIF orientation is applied to pixels before resizing, then the tag is dropped |
| Formats | WIC codecs (BMP, GIF, TIFF, …) | JPEG and PNG only, detected from content, not the extension |
| Originals | Optional replace | Never replaced; output goes to an exclusive temporary file and is moved to a free name with no-clobber rename (`name (1)`…) |
| Transparency to JPEG | Codec default | Composited over white |
| Resampling | WIC Fant | Catmull-Rom cubic |

**Limits.** 1,000 files per job, 256 MiB per file, 32,768 px per side, 120 megapixels decoded per image (input and output), 512 MiB decoder allocation, one image at a time. Cancellation is checked before decoding, after decoding, after resizing and after encoding; a cancelled or failed item leaves no file.

**Dependencies (new).** `image` 0.25.10 (MIT OR Apache-2.0), `zune-jpeg` 0.5.15 and `zune-core` 0.5.3 (MIT OR Apache-2.0 OR Zlib), `moxcms` 0.8.1 and `pxfm` 0.1.30 (BSD-3-Clause OR Apache-2.0; mandatory color-management dependency of `image`), `byteorder-lite` 0.1.0 (Unlicense OR MIT). `png` 0.18.1 was already in the graph. OSV query on 25 November 2026: no advisories for these crates. Pure Rust, ARM64 and x86-64.

**Tests.** Upstream size rules, option validation, naming without replacing, PNG-with-alpha to JPEG, content sniffing, EXIF orientation 6 applied and EXIF absent from output, malformed/truncated/unsupported/oversized-header (decompression bomb) inputs, symlinks and folders refused, no temporary files left, cancellation, name tokens, and a release benchmark of twenty 12-MP JPEGs.
