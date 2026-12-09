// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Key tables: which keys each layer has, how wide they are, what they type.
//! Pure data. Widths are weights: a row's keys share the row width by weight,
//! rows with a smaller total are centred (the iOS look of the A-row).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ar,
}

impl Lang {
    pub fn next(self) -> Lang {
        match self {
            Lang::En => Lang::Ar,
            Lang::Ar => Lang::En,
        }
    }

    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(c: u8) -> Lang {
        if c == 1 {
            Lang::Ar
        } else {
            Lang::En
        }
    }

    pub fn is_arabic(self) -> bool {
        self == Lang::Ar
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Letters,
    Symbols,
    MoreSymbols,
    /// Number-only blocks, chosen by the field (no way back to letters).
    NumPad,
    PhonePad,
    DatePad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Types text: (normal, shifted).
    Char(&'static str, &'static str),
    Shift,
    Backspace,
    /// "123" on letters, "ABC" on symbol layers.
    Symbols,
    /// "#+=" on the first symbol layer, "123" on the second.
    MoreSymbols,
    Space,
    Enter,
    Globe,
    /// Opens the emoji panel.
    Emoji,
}

#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub kind: Kind,
    pub w: f32,
}

pub type Row = &'static [Def];

const fn c(a: &'static str) -> Def {
    Def { kind: Kind::Char(a, a), w: 1.0 }
}

const fn cs(a: &'static str, b: &'static str) -> Def {
    Def { kind: Kind::Char(a, b), w: 1.0 }
}

const fn cw(a: &'static str, w: f32) -> Def {
    Def { kind: Kind::Char(a, a), w }
}

const fn k(kind: Kind, w: f32) -> Def {
    Def { kind, w }
}

const EN_1: Row = &[cs("q", "Q"), cs("w", "W"), cs("e", "E"), cs("r", "R"), cs("t", "T"), cs("y", "Y"), cs("u", "U"), cs("i", "I"), cs("o", "O"), cs("p", "P")];
const EN_2: Row = &[cs("a", "A"), cs("s", "S"), cs("d", "D"), cs("f", "F"), cs("g", "G"), cs("h", "H"), cs("j", "J"), cs("k", "K"), cs("l", "L")];
const EN_3: Row = &[k(Kind::Shift, 1.5), cs("z", "Z"), cs("x", "X"), cs("c", "C"), cs("v", "V"), cs("b", "B"), cs("n", "N"), cs("m", "M"), k(Kind::Backspace, 1.5)];
const EN_4: Row = &[k(Kind::Symbols, 1.4), k(Kind::Globe, 1.1), k(Kind::Emoji, 0.9), k(Kind::Space, 3.6), cw(".", 0.9), k(Kind::Enter, 2.1)];

const AR_1: Row = &[cs("ض", "ً"), cs("ص", "ٌ"), cs("ث", "ٍ"), cs("ق", "َ"), cs("ف", "ُ"), cs("غ", "ِ"), cs("ع", "ّ"), cs("ه", "ْ"), cs("خ", "ٰ"), cs("ح", "ء"), cs("ج", "أ")];
const AR_2: Row = &[cs("ش", "آ"), cs("س", "؟"), cs("ي", "؛"), cs("ب", "!"), cs("ل", ":"), cs("ا", "٪"), cs("ت", "ـ"), cs("ن", "-"), cs("م", "/"), cs("ك", "("), cs("ط", ")")];
const AR_3: Row = &[c("ء"), cs("د", "إ"), cs("ذ", "\""), c("ر"), c("ز"), c("لا"), c("ى"), c("ة"), c("و"), c("ظ"), k(Kind::Backspace, 1.0)];
const AR_4: Row = &[k(Kind::Symbols, 1.5), k(Kind::Globe, 1.2), k(Kind::Emoji, 0.9), k(Kind::Space, 3.7), cw(".", 0.9), k(Kind::Enter, 2.8)];

const S1_EN_1: Row = &[c("1"), c("2"), c("3"), c("4"), c("5"), c("6"), c("7"), c("8"), c("9"), c("0")];
const S1_EN_2: Row = &[c("-"), c("/"), c(":"), c(";"), c("("), c(")"), c("$"), c("&"), c("@"), c("\"")];
const S1_AR_1: Row = &[c("١"), c("٢"), c("٣"), c("٤"), c("٥"), c("٦"), c("٧"), c("٨"), c("٩"), c("٠")];
const S1_AR_2: Row = &[c("-"), c("/"), c(":"), c("؛"), c("("), c(")"), c("﷼"), c("&"), c("@"), c("\"")];
const S1_3: Row = &[k(Kind::MoreSymbols, 1.5), cw(".", 1.4), cw("،", 1.4), cw("؟", 1.4), cw("!", 1.4), cw("'", 1.4), k(Kind::Backspace, 1.5)];
const S1_3_EN: Row = &[k(Kind::MoreSymbols, 1.5), cw(".", 1.4), cw(",", 1.4), cw("?", 1.4), cw("!", 1.4), cw("'", 1.4), k(Kind::Backspace, 1.5)];
const SYM_4: Row = &[k(Kind::Symbols, 1.4), k(Kind::Globe, 1.1), k(Kind::Space, 5.4), k(Kind::Enter, 2.1)];

const S2_1: Row = &[c("["), c("]"), c("{"), c("}"), c("#"), c("%"), c("^"), c("*"), c("+"), c("=")];
const S2_2: Row = &[c("_"), c("\\"), c("|"), c("~"), c("<"), c(">"), c("€"), c("£"), c("¥"), c("•")];
const S2_3: Row = &[k(Kind::MoreSymbols, 1.5), cw(".", 1.4), cw(",", 1.4), cw("?", 1.4), cw("!", 1.4), cw("'", 1.4), k(Kind::Backspace, 1.5)];

const NP_1: Row = &[c("1"), c("2"), c("3"), k(Kind::Backspace, 1.0)];
const NP_2: Row = &[c("4"), c("5"), c("6"), c(".")];
const NP_3: Row = &[c("7"), c("8"), c("9"), c("-")];
const NP_4: Row = &[cw("0", 2.0), k(Kind::Enter, 2.0)];
const PP_2: Row = &[c("4"), c("5"), c("6"), c("+")];
const PP_3: Row = &[c("7"), c("8"), c("9"), c("#")];
const PP_4: Row = &[c("*"), c("0"), k(Kind::Enter, 2.0)];
const DP_2: Row = &[c("4"), c("5"), c("6"), c("/")];
const DP_3: Row = &[c("7"), c("8"), c("9"), c(":")];

/// Rows of a layer in a language.
pub fn rows(lang: Lang, layer: Layer) -> [Row; 4] {
    match (layer, lang) {
        (Layer::Letters, Lang::En) => [EN_1, EN_2, EN_3, EN_4],
        (Layer::Letters, Lang::Ar) => [AR_1, AR_2, AR_3, AR_4],
        (Layer::Symbols, Lang::En) => [S1_EN_1, S1_EN_2, S1_3_EN, SYM_4],
        (Layer::Symbols, Lang::Ar) => [S1_AR_1, S1_AR_2, S1_3, SYM_4],
        (Layer::MoreSymbols, _) => [S2_1, S2_2, S2_3, SYM_4],
        (Layer::NumPad, _) => [NP_1, NP_2, NP_3, NP_4],
        (Layer::PhonePad, _) => [NP_1, PP_2, PP_3, PP_4],
        (Layer::DatePad, _) => [NP_1, DP_2, DP_3, NP_4],
    }
}

/// Sum of weights of the widest row of the layer: the width of one unit is the board width over this.
pub fn columns(rows: &[Row; 4]) -> f32 {
    rows.iter().map(|r| r.iter().map(|d| d.w).sum::<f32>()).fold(0.0, f32::max)
}

/// Characters offered when a letter key is held, after the key's own character.
pub fn alts(base: &str) -> &'static [&'static str] {
    match base {
        "a" => &["à", "á", "â", "ä", "ã", "å", "æ"],
        "e" => &["è", "é", "ê", "ë", "ē"],
        "i" => &["î", "ï", "í", "ì"],
        "o" => &["ô", "ö", "ò", "ó", "õ", "œ"],
        "u" => &["û", "ü", "ù", "ú"],
        "c" => &["ç", "ć"],
        "n" => &["ñ"],
        "s" => &["ß", "š"],
        "y" => &["ÿ"],
        "ا" => &["أ", "إ", "آ", "ء", "ٱ"],
        "ي" => &["ئ", "ى"],
        "ء" => &["ً", "ٌ", "ٍ", "َ", "ُ", "ِ", "ّ", "ْ", "ٰ"],
        "و" => &["ؤ"],
        "ه" => &["ة"],
        "ك" => &["ک"],
        "." => &[",", "،", "…", "·"],
        "-" => &["–", "—"],
        "$" => &["€", "£", "¥"],
        "'" => &["‘", "’"],
        "\"" => &["“", "”", "«", "»"],
        "?" => &["؟", "¿"],
        "!" => &["¡"],
        "،" => &[","],
        _ => &[],
    }
}
