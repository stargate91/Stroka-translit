//! Virtual on-screen Russian keyboard layout matching `src/keyboard.ts`.

/// Single character key on the virtual Russian keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualKey {
    /// Character emitted when Shift is off.
    pub lower: &'static str,
    /// Character emitted when Shift is on.
    pub upper: &'static str,
}

impl VirtualKey {
    /// Resolves the active key glyph based on `shift_on`.
    #[must_use]
    pub const fn glyph(self, shift_on: bool) -> &'static str {
        if shift_on {
            self.upper
        } else {
            self.lower
        }
    }
}

/// Top three character rows of the Russian ЙЦУКЕН / typographic virtual keyboard.
pub const RUSSIAN_KEYBOARD_ROWS: [&[VirtualKey]; 3] = [
    &[
        VirtualKey {
            lower: "ё",
            upper: "Ё",
        },
        VirtualKey {
            lower: "й",
            upper: "Й",
        },
        VirtualKey {
            lower: "ц",
            upper: "Ц",
        },
        VirtualKey {
            lower: "у",
            upper: "У",
        },
        VirtualKey {
            lower: "к",
            upper: "К",
        },
        VirtualKey {
            lower: "е",
            upper: "Е",
        },
        VirtualKey {
            lower: "н",
            upper: "Н",
        },
        VirtualKey {
            lower: "г",
            upper: "Г",
        },
        VirtualKey {
            lower: "ш",
            upper: "Ш",
        },
        VirtualKey {
            lower: "щ",
            upper: "Щ",
        },
        VirtualKey {
            lower: "з",
            upper: "З",
        },
        VirtualKey {
            lower: "х",
            upper: "Х",
        },
        VirtualKey {
            lower: "ъ",
            upper: "Ъ",
        },
    ],
    &[
        VirtualKey {
            lower: "ф",
            upper: "Ф",
        },
        VirtualKey {
            lower: "ы",
            upper: "Ы",
        },
        VirtualKey {
            lower: "в",
            upper: "В",
        },
        VirtualKey {
            lower: "а",
            upper: "А",
        },
        VirtualKey {
            lower: "п",
            upper: "П",
        },
        VirtualKey {
            lower: "р",
            upper: "Р",
        },
        VirtualKey {
            lower: "о",
            upper: "О",
        },
        VirtualKey {
            lower: "л",
            upper: "Л",
        },
        VirtualKey {
            lower: "д",
            upper: "Д",
        },
        VirtualKey {
            lower: "ж",
            upper: "Ж",
        },
        VirtualKey {
            lower: "э",
            upper: "Э",
        },
        VirtualKey {
            lower: "«",
            upper: "„",
        },
        VirtualKey {
            lower: "»",
            upper: "“",
        },
    ],
    &[
        VirtualKey {
            lower: "я",
            upper: "Я",
        },
        VirtualKey {
            lower: "ч",
            upper: "Ч",
        },
        VirtualKey {
            lower: "с",
            upper: "С",
        },
        VirtualKey {
            lower: "м",
            upper: "М",
        },
        VirtualKey {
            lower: "и",
            upper: "И",
        },
        VirtualKey {
            lower: "т",
            upper: "Т",
        },
        VirtualKey {
            lower: "ь",
            upper: "Ь",
        },
        VirtualKey {
            lower: "б",
            upper: "Б",
        },
        VirtualKey {
            lower: "ю",
            upper: "Ю",
        },
        VirtualKey {
            lower: "№",
            upper: "—",
        },
        VirtualKey {
            lower: ",",
            upper: "?",
        },
        VirtualKey {
            lower: ".",
            upper: "!",
        },
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_rows_match_reference_dimensions() {
        assert_eq!(RUSSIAN_KEYBOARD_ROWS[0].len(), 13);
        assert_eq!(RUSSIAN_KEYBOARD_ROWS[1].len(), 13);
        assert_eq!(RUSSIAN_KEYBOARD_ROWS[2].len(), 12);
        assert_eq!(RUSSIAN_KEYBOARD_ROWS[0][0].glyph(false), "ё");
        assert_eq!(RUSSIAN_KEYBOARD_ROWS[0][0].glyph(true), "Ё");
    }
}
