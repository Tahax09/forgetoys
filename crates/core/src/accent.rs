// SPDX-License-Identifier: MIT
//! Deterministic Unicode choices for the native Quick Accent pickers.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    #[default]
    All,
    Czech,
    French,
    German,
    Italian,
    Nordic,
    Polish,
    Portuguese,
    Romanian,
    Spanish,
    Turkish,
}

type Mapping = &'static [(char, &'static str)];

const MAPPINGS: &[(Group, Mapping)] = &[
    (
        Group::Czech,
        &[
            ('a', "á"),
            ('c', "č"),
            ('d', "ď"),
            ('e', "éě"),
            ('i', "í"),
            ('n', "ň"),
            ('o', "ó"),
            ('r', "ř"),
            ('s', "š"),
            ('t', "ť"),
            ('u', "úů"),
            ('y', "ý"),
            ('z', "ž"),
        ],
    ),
    (
        Group::French,
        &[
            ('a', "àâæ"),
            ('c', "ç"),
            ('e', "éèêë"),
            ('i', "îï"),
            ('o', "ôœ"),
            ('u', "ùûü"),
            ('y', "ÿ"),
        ],
    ),
    (
        Group::German,
        &[('a', "ä"), ('o', "ö"), ('s', "ß"), ('u', "ü")],
    ),
    (
        Group::Italian,
        &[('a', "à"), ('e', "èé"), ('i', "ì"), ('o', "òó"), ('u', "ù")],
    ),
    (
        Group::Nordic,
        &[
            ('a', "åäæá"),
            ('d', "ð"),
            ('e', "é"),
            ('i', "í"),
            ('o', "öøó"),
            ('t', "þ"),
            ('u', "ú"),
            ('y', "ý"),
        ],
    ),
    (
        Group::Polish,
        &[
            ('a', "ą"),
            ('c', "ć"),
            ('e', "ę"),
            ('l', "ł"),
            ('n', "ń"),
            ('o', "ó"),
            ('s', "ś"),
            ('z', "źż"),
        ],
    ),
    (
        Group::Portuguese,
        &[
            ('a', "áàâã"),
            ('c', "ç"),
            ('e', "éê"),
            ('i', "í"),
            ('o', "óôõ"),
            ('u', "ú"),
        ],
    ),
    (
        Group::Romanian,
        &[('a', "ăâ"), ('i', "î"), ('s', "ș"), ('t', "ț")],
    ),
    (
        Group::Spanish,
        &[
            ('a', "á"),
            ('e', "é"),
            ('i', "í"),
            ('n', "ñ"),
            ('o', "ó"),
            ('u', "úü"),
        ],
    ),
    (
        Group::Turkish,
        &[
            ('a', "â"),
            ('c', "ç"),
            ('g', "ğ"),
            ('i', "ı"),
            ('o', "ö"),
            ('s', "ş"),
            ('u', "üû"),
        ],
    ),
];

#[derive(Debug, Serialize)]
pub struct Variants {
    pub base: char,
    pub lower: Vec<char>,
    pub upper: Vec<char>,
}

pub fn catalog(group: Group) -> Vec<Variants> {
    let mut rows = Vec::new();
    for base in 'a'..='z' {
        let mut lower = Vec::new();
        for (_, entries) in MAPPINGS
            .iter()
            .filter(|(language, _)| group == Group::All || *language == group)
        {
            if let Some((_, characters)) = entries.iter().find(|(key, _)| *key == base) {
                for character in characters.chars() {
                    if !lower.contains(&character) {
                        lower.push(character);
                    }
                }
            }
        }
        if lower.is_empty() {
            continue;
        }
        let mut upper = Vec::new();
        for &character in &lower {
            // Preserve one Unicode scalar per choice. Turkish has two distinct forms of I.
            let character = match character {
                'ß' => 'ẞ',
                'ı' => 'İ',
                _ => character
                    .to_uppercase()
                    .next()
                    .expect("Unicode uppercase has a value"),
            };
            if !upper.contains(&character) {
                upper.push(character);
            }
        }
        rows.push(Variants { base, lower, upper });
    }
    rows
}

pub fn choose(rows: &[Variants], base: usize, uppercase: bool, position: usize) -> Option<char> {
    let row = rows.get(base)?;
    let characters = if uppercase { &row.upper } else { &row.lower };
    characters.get(position).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn languages_have_ordered_unique_choices_and_valid_case() {
        for group in MAPPINGS.iter().map(|(group, _)| *group).chain([Group::All]) {
            let rows = catalog(group);
            assert!(!rows.is_empty());
            assert!(rows.windows(2).all(|pair| pair[0].base < pair[1].base));
            for row in rows {
                assert!(!row.lower.is_empty());
                assert!(row.lower.iter().all(|c| c.is_lowercase()));
                assert!(row.upper.iter().all(|c| c.is_uppercase()));
                assert_eq!(
                    row.lower.iter().collect::<BTreeSet<_>>().len(),
                    row.lower.len()
                );
                assert_eq!(
                    row.upper.iter().collect::<BTreeSet<_>>().len(),
                    row.upper.len()
                );
                assert!(row.lower.len() <= 20 && row.upper.len() <= 20);
            }
        }
    }

    #[test]
    fn selection_handles_language_specific_letters_and_closed_indices() {
        let german = catalog(Group::German);
        let sharp_s = german.iter().position(|row| row.base == 's').unwrap();
        assert_eq!(choose(&german, sharp_s, false, 0), Some('ß'));
        assert_eq!(choose(&german, sharp_s, true, 0), Some('ẞ'));
        assert_eq!(choose(&german, sharp_s, false, 1), None);
        assert_eq!(choose(&german, usize::MAX, false, 0), None);

        let turkish = catalog(Group::Turkish);
        let i = turkish.iter().position(|row| row.base == 'i').unwrap();
        assert_eq!(choose(&turkish, i, false, 0), Some('ı'));
        assert_eq!(choose(&turkish, i, true, 0), Some('İ'));

        let french = catalog(Group::French);
        assert_eq!(
            french.iter().find(|row| row.base == 'e').unwrap().lower,
            ['é', 'è', 'ê', 'ë']
        );
        assert_eq!(
            catalog(Group::Romanian)
                .iter()
                .find(|row| row.base == 't')
                .unwrap()
                .upper,
            ['Ț']
        );
    }
}
