# Utility guides and implementation records

Applies to Stage 2 and every later utility. Upstream pin: Microsoft PowerToys [v0.102.3101 at `e84973c`](https://github.com/microsoft/PowerToys/tree/e84973c4f3724eeedd34d836559dac32734c3e22) (MIT).

Before implementing a utility:

1. Inspect the pinned upstream source, behavior, algorithms and tests for that utility only. Identify portable code, specifications and fixtures worth reusing.
2. Evaluate mature open-source implementations and maintained libraries for licensing, maintenance, security, ARM64/x86-64 and Linux/macOS support, dependency footprint, performance and accessibility.
3. Prefer public native OS APIs for platform-specific work. Write custom code only where existing options are unsuitable or incomplete.
4. Keep upstream functional parity where practical; document intentional improvements and deviations.

Never introduce Wine, Windows runtime dependencies, unapproved forks, unnecessary external processes or mandatory cloud services. Reuse the existing module lifecycle (`ldu_core::runtime`), capability policy and typed command contracts. Maintain upstream attribution in [NOTICE.md](../../NOTICE.md) and record each approved dependency there and in the SPDX inventory produced by `scripts/security-checks.sh`.

Each utility record states: implementation strategy, upstream references, reused code or fixtures, dependencies and license obligations, limits, deviations and platform limitations.

| Utility | Stage | Record |
| --- | --- | --- |
| Batch Rename | 2 · implemented | [BATCH_RENAME.md](BATCH_RENAME.md) |
| Image Resizer | 2 · implemented | [IMAGE_RESIZER.md](IMAGE_RESIZER.md) |
| Text Transformations | 2 · implemented | [TEXT_TRANSFORMATIONS.md](TEXT_TRANSFORMATIONS.md) |
| Color Picker | 2 · portable math; 3 · UI, sampling, clipboard, history · implemented | [COLOR_PICKER.md](COLOR_PICKER.md) |
| Command Palette | 3 · implemented | [COMMAND_PALETTE.md](COMMAND_PALETTE.md) |
| Awake | 3 · implemented | [AWAKE.md](AWAKE.md) |
| Quick Preview | 4.1 · implemented | [QUICK_PREVIEW.md](QUICK_PREVIEW.md) |
| Text Extractor | 4.2 · macOS image OCR, screen capture pending qualification | [TEXT_EXTRACTOR.md](TEXT_EXTRACTOR.md) |
| File Locksmith | 4.3 · native read-only inspection | [FILE_LOCKSMITH.md](FILE_LOCKSMITH.md) |
| Quick Accent | 4.5 · implemented | [QUICK_ACCENT.md](QUICK_ACCENT.md) |
| Screen Ruler | 4.4 · native macOS manual geometry | [SCREEN_RULER.md](SCREEN_RULER.md) |
