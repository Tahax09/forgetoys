# Text Transformations

## Use the utility

Open **Text Transformations** and type or paste plain text into the input. Choose the transform, inspect the output, then select and copy the result through the OS. Paste disposable examples when testing. Invalid JSON and inputs above the tool limit display errors.

## Implementation and verification

**Strategy.** `forgetoys_core::text`: pure, bounded, deterministic functions on text the user types or pastes into the page. No clipboard access in Stage 2 (explicit clipboard integration is Stage 3). No new dependency: Unicode default case mappings come from the Rust standard library; JSON is validated by `serde_json` (already a dependency) and re-indented token by token.

**Upstream references.** Advanced Paste's non-AI transforms ([HeadlessTransformFormat.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/AdvancedPaste/AdvancedPaste.Core/HeadlessTransformFormat.cs), [JsonConverter.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/AdvancedPaste/AdvancedPaste.Core/JsonConverter.cs)) and PowerRename case rules ([Helpers.cpp](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/powerrename/lib/Helpers.cpp)). Upstream relies on the clipboard, AI services and Windows converters; those parts are out of scope.

**Transformations.** UPPERCASE, lowercase, Title Case (upstream minor words), Sentence case, Capitalize Each Word, camelCase, PascalCase, snake_case, kebab-case, CONSTANT_CASE, trim lines, collapse spaces, remove empty lines, sort A–Z / Z–A / ignoring case, remove duplicate lines, reverse lines, Unix line endings, format JSON, minify JSON.

**Rules.** Locale-independent casing (Turkish dotted/dotless i is not tailored); combining marks stay with their letter. Sorting compares Unicode scalar values and is stable. Line endings: CRLF only when every LF is CRLF, otherwise LF with stray CR kept as content; a trailing terminator is kept. JSON keeps key order, number spelling and string escapes exactly.

**Limits.** Input 1 MiB, output 4 MiB, JSON depth 128.

**Tests.** Casing, identifiers, line handling, JSON order/escape preservation, bounds, hostile input, and property tests (3,000 random inputs × 21 transforms for totality, determinism and idempotence; 2,000 random JSON trees round-tripped). The property test found and fixed two defects: a combining mark split words after lowercasing "İ", and inconsistent CR handling between line splitting and rejoining.
