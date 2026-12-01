// SPDX-License-Identifier: MIT
pub mod accent;
pub mod awake;
pub mod calc;
pub mod color;
pub mod fsutil;
pub mod locksmith;
pub mod ocr;
pub mod palette;
pub mod preview;
pub mod registry;
pub mod rename;
pub mod resize;
pub mod ruler;
pub mod runtime;
pub mod settings;
pub mod shortcut;
pub mod text;

/// Seeded xorshift generator for dependency-free property tests.
#[cfg(test)]
pub(crate) struct Rng(u64);

#[cfg(test)]
impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub(crate) fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    /// A string mixing ASCII, punctuation, combining marks, astral and control characters.
    pub(crate) fn text(&mut self, max: usize) -> String {
        const POOL: &[char] = &[
            'a',
            'Z',
            '0',
            ' ',
            '.',
            '-',
            '_',
            '/',
            '\\',
            '%',
            '$',
            '{',
            '}',
            '(',
            ')',
            ',',
            '#',
            '\u{301}',
            '\u{1F600}',
            'ß',
            'İ',
            'ǆ',
            'é',
            '\u{200B}',
            '\n',
            '\r',
            '\t',
            '\0',
            'Ω',
            '世',
        ];
        let len = self.below(max as u64 + 1) as usize;
        (0..len)
            .map(|_| POOL[self.below(POOL.len() as u64) as usize])
            .collect()
    }
}
