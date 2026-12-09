// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! What kind of field has the keyboard, read from Android's `inputType` int.
//! Pure logic (no JNI) so it is tested on the host.

/// Which key block the field wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pad {
    /// Normal letters keyboard.
    Text,
    /// Digits, decimal point and minus.
    Number,
    /// Digits and `+ * #`.
    Phone,
    /// Digits and `/ :`.
    Date,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub pad: Pad,
    /// Password-like field: nothing typed is learned, remembered or suggested.
    pub private: bool,
    /// Email, web address or "no suggestions" field: typing is not predicted.
    pub quiet: bool,
}

impl Default for Field {
    fn default() -> Self {
        Field { pad: Pad::Text, private: false, quiet: false }
    }
}

impl Field {
    /// No word bar and no learning.
    pub fn no_predict(&self) -> bool {
        self.private || self.quiet
    }

    /// `input_type` is `EditorInfo.inputType`.
    pub fn from_input_type(input_type: i32) -> Field {
        const CLASS: i32 = 0xf;
        const VARIATION: i32 = 0xff0;
        const NO_SUGGESTIONS: i32 = 0x0008_0000;
        let class = input_type & CLASS;
        let var = input_type & VARIATION;
        let no_sugg = input_type & NO_SUGGESTIONS != 0;
        match class {
            // TYPE_CLASS_NUMBER; variation 0x10 is NUMBER_PASSWORD
            2 => Field { pad: Pad::Number, private: var == 0x10, quiet: true },
            3 => Field { pad: Pad::Phone, private: false, quiet: true },
            4 => Field { pad: Pad::Date, private: false, quiet: true },
            // TYPE_CLASS_TEXT: URI 0x10, EMAIL 0x20, PASSWORD 0x80, VISIBLE_PASSWORD 0x90, WEB_EMAIL 0xd0, WEB_PASSWORD 0xe0
            1 => Field {
                pad: Pad::Text,
                private: matches!(var, 0x80 | 0x90 | 0xe0),
                quiet: no_sugg || matches!(var, 0x10 | 0x20 | 0xd0),
            },
            _ => Field::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_kind_of_field() {
        assert_eq!(Field::from_input_type(0x1).pad, Pad::Text);
        assert!(!Field::from_input_type(0x20001).no_predict()); // multi-line text
        assert_eq!(Field::from_input_type(0x2).pad, Pad::Number);
        assert_eq!(Field::from_input_type(0x2002).pad, Pad::Number); // decimal
        assert_eq!(Field::from_input_type(0x3).pad, Pad::Phone);
        assert_eq!(Field::from_input_type(0x14).pad, Pad::Date);
        assert!(Field::from_input_type(0x81).private); // text password
        assert!(Field::from_input_type(0x91).private); // visible password
        assert!(Field::from_input_type(0x12).private); // number password
        assert_eq!(Field::from_input_type(0x12).pad, Pad::Number);
        assert!(Field::from_input_type(0x21).no_predict()); // email
        assert!(!Field::from_input_type(0x21).private);
        assert!(Field::from_input_type(0x80001).no_predict()); // no suggestions flag
    }
}
