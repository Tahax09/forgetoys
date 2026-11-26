// SPDX-License-Identifier: MIT
//! Command Palette search: deterministic ranking over a bounded in-memory catalog, plus a
//! freedesktop.org Desktop Entry parser for Linux application discovery.
//!
//! The catalog is built when the palette opens and dropped when it closes; nothing indexes
//! files in the background. Ranking is a pure function of (query, catalog), with ties broken by
//! kind, title and id so equal inputs always produce equal output.

use crate::calc;
use serde::Serialize;

pub const QUERY_LIMIT: usize = 256;
pub const CATALOG_LIMIT: usize = 5_000;
pub const RESULT_LIMIT: usize = 20;

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Opens a utility page or runs a built-in action.
    Action,
    Application,
    Calculator,
}

#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
pub struct Entry {
    /// Host-assigned identifier; the page only ever sends this back.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub kind: Kind,
    /// Extra search terms (e.g. generic names, utility synonyms).
    #[serde(skip)]
    pub keywords: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Hit {
    pub entry: Entry,
    pub score: u32,
}

fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

/// Score of one candidate string against a folded query; 0 means no match.
fn score_text(query: &str, candidate: &str) -> u32 {
    if query.is_empty() {
        return 0;
    }
    let text = fold(candidate);
    if text == query {
        return 1_000;
    }
    if text.starts_with(query) {
        return 900 - (text.len().min(100) as u32);
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.iter().any(|w| w.starts_with(query)) {
        return 700 - (text.len().min(100) as u32);
    }
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if initials.starts_with(query) && query.chars().count() > 1 {
        return 600;
    }
    if text.contains(query) {
        return 500 - (text.len().min(100) as u32);
    }
    // Ordered subsequence with a bonus for consecutive characters.
    let mut score = 0u32;
    let mut run = 0u32;
    let mut chars = text.chars();
    for q in query.chars() {
        let mut found = false;
        for c in chars.by_ref() {
            if c == q {
                run += 1;
                score += 5 + run * 3;
                found = true;
                break;
            }
            run = 0;
        }
        if !found {
            return 0;
        }
    }
    (100 + score).min(400)
}

fn score_entry(query: &str, entry: &Entry) -> u32 {
    let title = score_text(query, &entry.title);
    let keyword = entry
        .keywords
        .iter()
        .map(|k| score_text(query, k).saturating_sub(50))
        .max()
        .unwrap_or(0);
    title.max(keyword)
}

/// Ranks the catalog. `cancelled` is polled every 256 entries; a cancelled search returns
/// `None` so a stale query never overwrites newer results.
pub fn search(query: &str, catalog: &[Entry], cancelled: &dyn Fn() -> bool) -> Option<Vec<Hit>> {
    let query: String = query.chars().take(QUERY_LIMIT).collect();
    let trimmed = query.trim();
    let mut hits = Vec::new();
    if calc::looks_like_math(trimmed) {
        if let Ok(value) = calc::evaluate(trimmed) {
            let text = calc::format(value);
            hits.push(Hit {
                entry: Entry {
                    id: "calc".into(),
                    title: text,
                    subtitle: "Calculator · Press Return to copy".into(),
                    kind: Kind::Calculator,
                    keywords: Vec::new(),
                },
                score: 2_000,
            });
        }
    }
    let folded = fold(trimmed);
    if folded.is_empty() {
        // Empty query: list actions alphabetically so the palette is useful immediately.
        let mut actions: Vec<Hit> = catalog
            .iter()
            .filter(|e| e.kind == Kind::Action)
            .map(|e| Hit {
                entry: e.clone(),
                score: 0,
            })
            .collect();
        actions.sort_by(|a, b| {
            a.entry
                .title
                .cmp(&b.entry.title)
                .then_with(|| a.entry.id.cmp(&b.entry.id))
        });
        actions.truncate(RESULT_LIMIT);
        return Some(actions);
    }
    for (index, entry) in catalog.iter().take(CATALOG_LIMIT).enumerate() {
        if index % 256 == 0 && cancelled() {
            return None;
        }
        let score = score_entry(&folded, entry);
        if score > 0 {
            hits.push(Hit {
                entry: entry.clone(),
                score,
            });
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.entry.kind.cmp(&b.entry.kind))
            .then_with(|| a.entry.title.cmp(&b.entry.title))
            .then_with(|| a.entry.id.cmp(&b.entry.id))
    });
    hits.truncate(RESULT_LIMIT);
    Some(hits)
}

// ---------------------------------------------------------------------------------------------
// freedesktop.org Desktop Entry (Linux application discovery)

/// A launchable application from a `.desktop` file. Launching goes through GIO with the file
/// path, never by interpreting `Exec` here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesktopApp {
    pub name: String,
    pub generic_name: Option<String>,
    pub keywords: Vec<String>,
}

const DESKTOP_FILE_LIMIT: usize = 64 * 1024;

/// Parses the `[Desktop Entry]` group. Returns `None` for hidden, non-application or entries
/// not meant for `desktop` (the value of `XDG_CURRENT_DESKTOP`, colon-separated).
pub fn parse_desktop_entry(text: &str, desktop: &str) -> Option<DesktopApp> {
    if text.len() > DESKTOP_FILE_LIMIT {
        return None;
    }
    let mut in_group = false;
    let (mut name, mut generic, mut keywords) = (None, None, Vec::new());
    let (mut kind, mut no_display, mut hidden, mut exec) = (None, false, false, false);
    let (mut only, mut not) = (None::<String>, None::<String>);
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_group = line == "[Desktop Entry]";
            continue;
        }
        if !in_group || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "Type" => kind = Some(value.to_owned()),
            "Name" => name = Some(unescape(value)),
            "GenericName" => generic = Some(unescape(value)),
            "Keywords" => {
                keywords = value
                    .split(';')
                    .filter(|k| !k.is_empty())
                    .map(unescape)
                    .collect()
            }
            "NoDisplay" => no_display = value == "true",
            "Hidden" => hidden = value == "true",
            "Exec" => exec = !value.is_empty(),
            "OnlyShowIn" => only = Some(value.to_owned()),
            "NotShowIn" => not = Some(value.to_owned()),
            _ => {}
        }
    }
    let desktops: Vec<&str> = desktop.split(':').filter(|d| !d.is_empty()).collect();
    let listed = |list: &str| list.split(';').any(|d| desktops.contains(&d));
    if kind.as_deref() != Some("Application") || no_display || hidden || !exec {
        return None;
    }
    if only.as_deref().is_some_and(|l| !listed(l)) || not.as_deref().is_some_and(listed) {
        return None;
    }
    let name = name.filter(|n| !n.is_empty() && n.len() <= 256)?;
    Some(DesktopApp {
        name,
        generic_name: generic,
        keywords: keywords.into_iter().take(16).collect(),
    })
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('s') => out.push(' '),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, title: &str, kind: Kind, keywords: &[&str]) -> Entry {
        Entry {
            id: id.into(),
            title: title.into(),
            subtitle: String::new(),
            kind,
            keywords: keywords.iter().map(|k| (*k).to_owned()).collect(),
        }
    }

    fn catalog() -> Vec<Entry> {
        vec![
            entry("app:safari", "Safari", Kind::Application, &[]),
            entry(
                "app:system-settings",
                "System Settings",
                Kind::Application,
                &["preferences"],
            ),
            entry("app:textedit", "TextEdit", Kind::Application, &[]),
            entry(
                "action:text",
                "Text Transformations",
                Kind::Action,
                &["case", "json"],
            ),
            entry("action:rename", "Batch Rename", Kind::Action, &["files"]),
            entry(
                "action:awake",
                "Keep awake for 1 hour",
                Kind::Action,
                &["caffeine", "sleep"],
            ),
            entry("app:terminal", "Terminal", Kind::Application, &["shell"]),
            entry("app:café", "Café Menu", Kind::Application, &[]),
        ]
    }

    fn titles(query: &str) -> Vec<String> {
        search(query, &catalog(), &|| false)
            .unwrap()
            .into_iter()
            .map(|h| h.entry.title)
            .collect()
    }

    #[test]
    fn ranking_is_deterministic_and_sensible() {
        assert_eq!(titles("safari")[0], "Safari");
        assert_eq!(titles("saf")[0], "Safari");
        // Both are prefix matches; the shorter title ranks first.
        assert_eq!(titles("text")[..2], ["TextEdit", "Text Transformations"]);
        assert_eq!(titles("ss")[0], "System Settings");
        assert_eq!(titles("settings")[0], "System Settings");
        assert_eq!(titles("prefer")[0], "System Settings");
        assert_eq!(titles("caffeine")[0], "Keep awake for 1 hour");
        assert_eq!(titles("cafe")[0], "Café Menu");
        assert_eq!(titles("trml")[0], "Terminal");
        assert!(titles("zzzz").is_empty());
        let mut shuffled = catalog();
        shuffled.reverse();
        let a = search("t", &catalog(), &|| false).unwrap();
        let b = search("t", &shuffled, &|| false).unwrap();
        assert_eq!(a, b, "order of the catalog does not change results");
    }

    #[test]
    fn empty_query_lists_actions_and_calculator_wins() {
        assert_eq!(
            titles(""),
            [
                "Batch Rename",
                "Keep awake for 1 hour",
                "Text Transformations"
            ]
        );
        let hits = search("2+2*3", &catalog(), &|| false).unwrap();
        assert_eq!(
            (hits[0].entry.kind, hits[0].entry.title.as_str()),
            (Kind::Calculator, "8")
        );
        assert!(search("1/0", &catalog(), &|| false)
            .unwrap()
            .iter()
            .all(|h| h.entry.kind != Kind::Calculator));
    }

    #[test]
    fn cancellation_and_bounds() {
        let big: Vec<Entry> = (0..CATALOG_LIMIT + 10)
            .map(|i| {
                entry(
                    &format!("app:{i}"),
                    &format!("App {i}"),
                    Kind::Application,
                    &[],
                )
            })
            .collect();
        assert_eq!(search("app", &big, &|| true), None);
        assert_eq!(search("app", &big, &|| false).unwrap().len(), RESULT_LIMIT);
        let long = "a".repeat(QUERY_LIMIT * 4);
        assert!(search(&long, &catalog(), &|| false).is_some());
    }

    #[test]
    fn query_latency_budget() {
        // 2,000 entries is the warm-search budget size (docs/PERFORMANCE_BUDGETS.md).
        let big: Vec<Entry> = (0..2_000)
            .map(|i| {
                entry(
                    &format!("app:{i}"),
                    &format!("Application Number {i} Studio"),
                    Kind::Application,
                    &["tool", "editor"],
                )
            })
            .collect();
        let started = std::time::Instant::now();
        for query in ["a", "app", "studio", "num 19", "xyz", "apnu"] {
            search(query, &big, &|| false).unwrap();
        }
        let per_query = started.elapsed() / 6;
        eprintln!("BUDGET palette query over 2000 entries: {per_query:?}");
        let limit = if cfg!(debug_assertions) { 250 } else { 50 };
        assert!(per_query.as_millis() < limit, "{per_query:?}");
    }

    #[test]
    fn desktop_entries() {
        let file = "[Desktop Entry]\nType=Application\nName=Text\\sEditor\nGenericName=Editor\nKeywords=text;notes;\nExec=gedit %U\n[Desktop Action new]\nName=Ignored\n";
        let app = parse_desktop_entry(file, "GNOME").unwrap();
        assert_eq!(app.name, "Text Editor");
        assert_eq!(app.keywords, ["text", "notes"]);
        for hidden in [
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nHidden=true\n",
            "[Desktop Entry]\nType=Link\nName=X\nURL=https://example.org\n",
            "[Desktop Entry]\nType=Application\nName=X\n",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nOnlyShowIn=KDE;\n",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNotShowIn=GNOME;\n",
            "[Other]\nType=Application\nName=X\nExec=x\n",
            "",
        ] {
            assert_eq!(
                parse_desktop_entry(hidden, "ubuntu:GNOME"),
                None,
                "{hidden}"
            );
        }
        assert!(parse_desktop_entry(
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nOnlyShowIn=KDE;GNOME;\n",
            "ubuntu:GNOME"
        )
        .is_some());
        assert_eq!(
            parse_desktop_entry(&"x".repeat(DESKTOP_FILE_LIMIT + 1), ""),
            None
        );
    }

    #[test]
    fn property_search_is_total() {
        let mut rng = crate::Rng::new(0xF00D);
        let cat = catalog();
        for _ in 0..5_000 {
            let q = rng.text(30);
            let a = search(&q, &cat, &|| false).unwrap();
            assert!(a.len() <= RESULT_LIMIT);
            assert_eq!(a, search(&q, &cat, &|| false).unwrap());
        }
    }
}
