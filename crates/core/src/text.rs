// SPDX-License-Identifier: MIT
//! Text Transformations: bounded, deterministic, locale-independent transformations of text
//! the user typed or pasted into the foreground window. No clipboard access happens here.
//!
//! Casing uses Unicode default case mappings (no locale tailoring, so Turkish dotted/dotless
//! i is not special-cased). Title case follows the pinned upstream PowerRename rule set
//! (`Helpers.cpp`: minor words stay lowercase unless first or last). Sorting compares Unicode
//! scalar values, never the current locale, so results are identical on every machine.

use serde::{Deserialize, Serialize};

/// Largest accepted input in bytes.
pub const INPUT_LIMIT: usize = 1 << 20;
/// Largest produced output in bytes (case mappings can expand text, e.g. ß → SS).
pub const OUTPUT_LIMIT: usize = 4 << 20;
/// Deepest JSON nesting accepted by the JSON transformations.
pub const JSON_DEPTH_LIMIT: usize = 128;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Transform {
    Uppercase,
    Lowercase,
    TitleCase,
    SentenceCase,
    CapitalizeWords,
    CamelCase,
    PascalCase,
    SnakeCase,
    KebabCase,
    ConstantCase,
    TrimLines,
    CollapseWhitespace,
    RemoveEmptyLines,
    SortLines,
    SortLinesDescending,
    SortLinesCaseInsensitive,
    UniqueLines,
    ReverseLines,
    NormalizeLineEndings,
    JsonPretty,
    JsonMinify,
}

pub const TRANSFORMS: [Transform; 21] = [
    Transform::Uppercase,
    Transform::Lowercase,
    Transform::TitleCase,
    Transform::SentenceCase,
    Transform::CapitalizeWords,
    Transform::CamelCase,
    Transform::PascalCase,
    Transform::SnakeCase,
    Transform::KebabCase,
    Transform::ConstantCase,
    Transform::TrimLines,
    Transform::CollapseWhitespace,
    Transform::RemoveEmptyLines,
    Transform::SortLines,
    Transform::SortLinesDescending,
    Transform::SortLinesCaseInsensitive,
    Transform::UniqueLines,
    Transform::ReverseLines,
    Transform::NormalizeLineEndings,
    Transform::JsonPretty,
    Transform::JsonMinify,
];

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum TextError {
    InputTooLarge,
    OutputTooLarge,
    InvalidJson,
    JsonTooDeep,
}

/// Applies one transformation. Pure: the same input always yields the same output.
pub fn apply(transform: Transform, input: &str) -> Result<String, TextError> {
    if input.len() > INPUT_LIMIT {
        return Err(TextError::InputTooLarge);
    }
    use Transform as T;
    let output = match transform {
        T::Uppercase => input.to_uppercase(),
        T::Lowercase => input.to_lowercase(),
        T::TitleCase => map_lines(input, title_case),
        T::SentenceCase => sentence_case(input),
        T::CapitalizeWords => map_lines(input, capitalize_words),
        T::CamelCase => map_lines(input, |l| join_words(l, Joiner::Camel)),
        T::PascalCase => map_lines(input, |l| join_words(l, Joiner::Pascal)),
        T::SnakeCase => map_lines(input, |l| join_words(l, Joiner::Separated('_', false))),
        T::KebabCase => map_lines(input, |l| join_words(l, Joiner::Separated('-', false))),
        T::ConstantCase => map_lines(input, |l| join_words(l, Joiner::Separated('_', true))),
        T::TrimLines => map_lines(input, |l| l.trim().to_owned()),
        T::CollapseWhitespace => map_lines(input, |l| {
            l.split_whitespace().collect::<Vec<_>>().join(" ")
        }),
        T::RemoveEmptyLines => rejoin(
            input,
            lines(input).filter(|l| !l.trim().is_empty()).collect(),
        ),
        T::SortLines => sorted(input, |a, b| a.cmp(b)),
        T::SortLinesDescending => sorted(input, |a, b| b.cmp(a)),
        T::SortLinesCaseInsensitive => sorted(input, |a, b| {
            a.to_lowercase()
                .cmp(&b.to_lowercase())
                .then_with(|| a.cmp(b))
        }),
        T::UniqueLines => {
            let mut seen = std::collections::HashSet::new();
            rejoin(input, lines(input).filter(|l| seen.insert(*l)).collect())
        }
        T::ReverseLines => {
            let mut all: Vec<&str> = lines(input).collect();
            all.reverse();
            rejoin(input, all)
        }
        T::NormalizeLineEndings => input.replace("\r\n", "\n").replace('\r', "\n"),
        T::JsonPretty => json(input, true)?,
        T::JsonMinify => json(input, false)?,
    };
    if output.len() > OUTPUT_LIMIT {
        return Err(TextError::OutputTooLarge);
    }
    Ok(output)
}

/// The input's line ending: CRLF only when every `\n` is preceded by `\r`; otherwise LF, and a
/// stray `\r` is ordinary content. One consistent rule keeps line transforms idempotent.
fn ending(input: &str) -> &'static str {
    let lf = input.matches('\n').count();
    if lf > 0 && input.matches("\r\n").count() == lf {
        "\r\n"
    } else {
        "\n"
    }
}

/// Lines without terminators. A trailing terminator does not produce an extra empty line.
fn lines(input: &str) -> impl Iterator<Item = &str> {
    let ending = ending(input);
    let body = input.strip_suffix(ending).unwrap_or(input);
    let empty = input.is_empty();
    body.split(ending).filter(move |_| !empty)
}

/// Joins with the input's line ending and keeps a trailing terminator if present.
fn rejoin(input: &str, parts: Vec<&str>) -> String {
    let ending = ending(input);
    let mut out = parts.join(ending);
    if input.ends_with(ending) && !parts.is_empty() {
        out.push_str(ending);
    }
    out
}

fn map_lines(input: &str, f: impl Fn(&str) -> String) -> String {
    let mapped: Vec<String> = lines(input).map(f).collect();
    rejoin(input, mapped.iter().map(String::as_str).collect())
}

fn sorted(input: &str, compare: impl Fn(&&str, &&str) -> std::cmp::Ordering) -> String {
    let mut all: Vec<&str> = lines(input).collect();
    // Stable sort: equal keys keep input order, so output is deterministic.
    all.sort_by(|a, b| compare(a, b));
    rejoin(input, all)
}

fn upper_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect(),
        None => String::new(),
    }
}

/// Words are maximal runs of characters that are neither whitespace nor punctuation, matching
/// upstream `iswspace`/`iswpunct` word scanning.
fn is_word_char(c: char) -> bool {
    is_mark(c) || (!c.is_whitespace() && !c.is_ascii_punctuation() && !is_unicode_punctuation(c))
}

/// Combining marks belong to the preceding letter (e.g. the dot of "i̇" from lowercasing "İ").
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}'
        | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

fn is_unicode_punctuation(c: char) -> bool {
    matches!(c, '\u{2010}'..='\u{2027}' | '\u{3001}'..='\u{3003}' | '«' | '»' | '¿' | '¡')
}

fn segments(line: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut current: Option<bool> = None;
    for (i, c) in line.char_indices() {
        let word = is_word_char(c);
        if current.is_some_and(|w| w != word) {
            out.push((current.unwrap_or(false), &line[start..i]));
            start = i;
        }
        current = Some(word);
    }
    if let Some(word) = current {
        out.push((word, &line[start..]));
    }
    out
}

const MINOR_WORDS: [&str; 16] = [
    "a", "an", "to", "the", "at", "by", "for", "in", "of", "on", "up", "and", "as", "but", "or",
    "nor",
];

fn title_case(line: &str) -> String {
    let parts = segments(line);
    let words = parts.iter().filter(|(w, _)| *w).count();
    let mut index = 0;
    parts
        .iter()
        .map(|(is_word, text)| {
            if !is_word {
                return (*text).to_owned();
            }
            index += 1;
            let lower = text.to_lowercase();
            if index == 1 || index == words || !MINOR_WORDS.contains(&lower.as_str()) {
                upper_first(text)
            } else {
                lower
            }
        })
        .collect()
}

fn capitalize_words(line: &str) -> String {
    segments(line)
        .iter()
        .map(|(is_word, text)| {
            if *is_word {
                upper_first(text)
            } else {
                (*text).to_owned()
            }
        })
        .collect()
}

/// Lowercases everything, then uppercases the first letter of the text and of each sentence
/// (after `.`, `!` or `?` followed by whitespace).
fn sentence_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut capitalize = true;
    let mut after_terminator = false;
    for c in input.chars() {
        if capitalize && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            capitalize = false;
        } else {
            out.extend(c.to_lowercase());
        }
        if matches!(c, '.' | '!' | '?') {
            after_terminator = true;
        } else if c.is_whitespace() {
            if after_terminator || c == '\n' {
                capitalize = true;
            }
        } else {
            after_terminator = false;
        }
    }
    out
}

enum Joiner {
    Camel,
    Pascal,
    Separated(char, bool),
}

/// Splits identifiers on non-alphanumerics and on lower→upper and acronym boundaries
/// ("parseHTTPResponse" → parse, HTTP, Response), then joins in the requested style.
fn identifier_words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = line.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if is_mark(c) && !current.is_empty() {
            current.push(c);
            continue;
        }
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        if let Some(&previous) = current.chars().rev().find(|p| !is_mark(*p)).as_ref() {
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            let boundary = (previous.is_lowercase() && c.is_uppercase())
                || (previous.is_uppercase() && c.is_uppercase() && next_lower);
            if boundary {
                words.push(std::mem::take(&mut current));
            }
        }
        current.push(c);
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn join_words(line: &str, joiner: Joiner) -> String {
    let words = identifier_words(line);
    match joiner {
        Joiner::Camel | Joiner::Pascal => words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == 0 && matches!(joiner, Joiner::Camel) {
                    w.to_lowercase()
                } else {
                    upper_first(w)
                }
            })
            .collect(),
        Joiner::Separated(separator, upper) => words
            .iter()
            .map(|w| {
                if upper {
                    w.to_uppercase()
                } else {
                    w.to_lowercase()
                }
            })
            .collect::<Vec<_>>()
            .join(&separator.to_string()),
    }
}

/// Validates JSON with serde_json, then re-indents token by token so key order, number
/// spelling and string escapes are preserved exactly.
fn json(input: &str, pretty: bool) -> Result<String, TextError> {
    // Depth check first: serde_json's own recursion limit is higher than ours.
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for c in input.chars() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' | '[' => {
                depth += 1;
                if depth > JSON_DEPTH_LIMIT {
                    return Err(TextError::JsonTooDeep);
                }
            }
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    serde_json::from_str::<serde::de::IgnoredAny>(input).map_err(|_| TextError::InvalidJson)?;

    let mut out = String::with_capacity(input.len() * if pretty { 2 } else { 1 });
    let mut level = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let chars: Vec<char> = input.chars().collect();
    let newline = |out: &mut String, level: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', level * 2));
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if in_string {
            out.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            c if c.is_whitespace() => {}
            '{' | '[' => {
                out.push(c);
                // Keep empty containers compact: {} and [].
                let next = chars[i..].iter().find(|n| !n.is_whitespace());
                if next == Some(&'}') || next == Some(&']') {
                    continue;
                }
                level += 1;
                if pretty {
                    newline(&mut out, level);
                }
            }
            '}' | ']' => {
                let last = out.chars().last();
                if last != Some('{') && last != Some('[') {
                    level = level.saturating_sub(1);
                    if pretty {
                        newline(&mut out, level);
                    }
                }
                out.push(c);
            }
            ',' => {
                out.push(c);
                if pretty {
                    newline(&mut out, level);
                }
            }
            ':' => {
                out.push(':');
                if pretty {
                    out.push(' ');
                }
            }
            _ => out.push(c),
        }
        if out.len() > OUTPUT_LIMIT {
            return Err(TextError::OutputTooLarge);
        }
    }
    if pretty && input.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Transform as T;

    fn run(t: Transform, s: &str) -> String {
        apply(t, s).unwrap()
    }

    #[test]
    fn casing() {
        assert_eq!(run(T::Uppercase, "straße ǆ"), "STRASSE Ǆ");
        assert_eq!(run(T::Lowercase, "ÀÉÎ İ"), "àéî i\u{307}");
        // Upstream PowerRename title rules: minor words stay lowercase unless first or last.
        assert_eq!(
            run(T::TitleCase, "the lord of the rings"),
            "The Lord of the Rings"
        );
        assert_eq!(
            run(T::TitleCase, "what are you up to"),
            "What Are You up To"
        );
        assert_eq!(
            run(T::TitleCase, "a tale-of two cities"),
            "A Tale-of Two Cities"
        );
        assert_eq!(
            run(T::CapitalizeWords, "hello wORLD, élan"),
            "Hello World, Élan"
        );
        assert_eq!(
            run(T::SentenceCase, "HELLO there. how ARE you?\nfine"),
            "Hello there. How are you?\nFine"
        );
    }

    #[test]
    fn identifiers() {
        let s = "parseHTTPResponse body_v2-final";
        assert_eq!(run(T::CamelCase, s), "parseHttpResponseBodyV2Final");
        assert_eq!(run(T::PascalCase, s), "ParseHttpResponseBodyV2Final");
        assert_eq!(run(T::SnakeCase, s), "parse_http_response_body_v2_final");
        assert_eq!(run(T::KebabCase, s), "parse-http-response-body-v2-final");
        assert_eq!(run(T::ConstantCase, s), "PARSE_HTTP_RESPONSE_BODY_V2_FINAL");
        assert_eq!(run(T::SnakeCase, "Ünïcode Wörds"), "ünïcode_wörds");
        // Combining marks stay with their letter: "İ" lowercases to "i" + U+0307.
        assert_eq!(run(T::SnakeCase, "İİ x"), "i\u{307}i\u{307}_x");
        assert_eq!(
            run(T::SnakeCase, &run(T::SnakeCase, "İİ x")),
            "i\u{307}i\u{307}_x"
        );
    }

    #[test]
    fn lines_keep_endings_and_are_deterministic() {
        assert_eq!(run(T::SortLines, "b\r\na\r\nB\r\n"), "B\r\na\r\nb\r\n");
        assert_eq!(run(T::SortLinesCaseInsensitive, "b\na\nB\nA"), "A\na\nB\nb");
        assert_eq!(run(T::SortLinesDescending, "a\nc\nb"), "c\nb\na");
        assert_eq!(run(T::UniqueLines, "x\ny\nx\n\ny\n"), "x\ny\n\n");
        assert_eq!(run(T::ReverseLines, "1\n2\n3\n"), "3\n2\n1\n");
        assert_eq!(run(T::RemoveEmptyLines, "a\n \n\nb"), "a\nb");
        assert_eq!(run(T::TrimLines, "  a \n\tb\t"), "a\nb");
        assert_eq!(run(T::CollapseWhitespace, "a   b\t\tc"), "a b c");
        assert_eq!(run(T::NormalizeLineEndings, "a\r\nb\rc"), "a\nb\nc");
        assert_eq!(run(T::SortLines, ""), "");
        // Mixed endings: LF rules, stray CR stays content.
        assert_eq!(run(T::SortLines, "b\r\na\n"), "a\nb\r\n");
        assert_eq!(run(T::SortLines, "x\r"), "x\r");
        assert_eq!(run(T::ReverseLines, "\n"), "\n");
    }

    #[test]
    fn json_preserves_order_numbers_and_escapes() {
        let src = r#"{"z":1,"a":[1.50,2e3,{}],"s":"q\"{,}","e":[],"n":null}"#;
        let pretty = run(T::JsonPretty, src);
        assert_eq!(
            pretty,
            "{\n  \"z\": 1,\n  \"a\": [\n    1.50,\n    2e3,\n    {}\n  ],\n  \"s\": \"q\\\"{,}\",\n  \"e\": [],\n  \"n\": null\n}"
        );
        assert_eq!(run(T::JsonMinify, &pretty), src);
        assert_eq!(
            apply(T::JsonPretty, "{\"a\":}"),
            Err(TextError::InvalidJson)
        );
        assert_eq!(apply(T::JsonPretty, "{} {}"), Err(TextError::InvalidJson));
        let deep = "[".repeat(JSON_DEPTH_LIMIT + 1) + &"]".repeat(JSON_DEPTH_LIMIT + 1);
        assert_eq!(apply(T::JsonMinify, &deep), Err(TextError::JsonTooDeep));
    }

    #[test]
    fn bounds() {
        let big = "a".repeat(INPUT_LIMIT + 1);
        assert_eq!(apply(T::Uppercase, &big), Err(TextError::InputTooLarge));
        // ŉ uppercases to two characters; 1 MiB of it stays under the output limit.
        let expanding = "ŉ".repeat(INPUT_LIMIT / 2);
        assert!(apply(T::Uppercase, &expanding).is_ok());
    }

    #[test]
    fn every_transform_is_total_on_hostile_input() {
        let hostile = "\u{0}\u{200b}\u{feff}e\u{301}🧑🏽‍💻\r\r\n\u{2028}\"{[".repeat(50);
        for t in TRANSFORMS {
            let result = apply(t, &hostile);
            match t {
                T::JsonPretty | T::JsonMinify => assert!(result.is_err()),
                _ => assert_eq!(result.clone().map(|_| ()), Ok(()), "{t:?}"),
            }
            assert_eq!(result, apply(t, &hostile), "{t:?} is not deterministic");
        }
    }

    #[test]
    fn property_total_deterministic_and_idempotent() {
        let mut rng = crate::Rng::new(0x7E47);
        for _ in 0..3_000 {
            let input = rng.text(80);
            for t in TRANSFORMS {
                let first = apply(t, &input);
                assert_eq!(first, apply(t, &input), "{t:?} deterministic");
                // Idempotent transformations stay fixed on their own output.
                if let Ok(out) = first {
                    if matches!(
                        t,
                        T::Lowercase
                            | T::SortLines
                            | T::SortLinesDescending
                            | T::UniqueLines
                            | T::RemoveEmptyLines
                            | T::NormalizeLineEndings
                            | T::SnakeCase
                            | T::KebabCase
                            | T::CollapseWhitespace
                            | T::TrimLines
                    ) {
                        assert_eq!(
                            apply(t, &out),
                            Ok(out.clone()),
                            "{t:?} idempotent on {input:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn property_json_round_trip() {
        let mut rng = crate::Rng::new(5);
        for _ in 0..2_000 {
            // Random JSON trees serialized by serde_json keep their value through pretty/minify.
            fn value(rng: &mut crate::Rng, depth: u32) -> serde_json::Value {
                match if depth > 3 {
                    rng.below(4)
                } else {
                    rng.below(6)
                } {
                    0 => serde_json::Value::Null,
                    1 => serde_json::Value::Bool(rng.below(2) == 0),
                    2 => serde_json::json!(rng.below(1_000_000) as i64 - 500_000),
                    3 => serde_json::Value::String(rng.text(12)),
                    4 => serde_json::Value::Array(
                        (0..rng.below(4)).map(|_| value(rng, depth + 1)).collect(),
                    ),
                    _ => serde_json::Value::Object(
                        (0..rng.below(4))
                            .map(|i| (format!("k{i}{}", rng.text(3)), value(rng, depth + 1)))
                            .collect(),
                    ),
                }
            }
            let v = value(&mut rng, 0);
            let compact = serde_json::to_string(&v).unwrap();
            let pretty = apply(T::JsonPretty, &compact).unwrap();
            let parsed: serde_json::Value = serde_json::from_str(&pretty).unwrap();
            assert_eq!(parsed, v);
            assert_eq!(apply(T::JsonMinify, &pretty).unwrap(), compact);
        }
    }
}
