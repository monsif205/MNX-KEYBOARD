// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
use mnx_keyboard::field::Field;
use mnx_keyboard::board::{Board, Enter, Shift};
use mnx_keyboard::layout::{Kind, Lang, Layer};
use mnx_keyboard::sink::{Action, Recorder};

fn ch(b: &mut Board, r: &mut Recorder, s: &'static str) {
    b.press(Kind::Char(s, s), r);
}

#[test]
fn shift_once_then_off() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    b.press(Kind::Shift, &mut r);
    assert_eq!(b.shift, Shift::Once);
    b.press(Kind::Char("a", "A"), &mut r);
    assert_eq!(r.actions, vec![Action::Commit("A".into())]);
    assert_eq!(b.shift, Shift::Off);
}

#[test]
fn double_tap_shift_locks_caps() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    b.press(Kind::Shift, &mut r);
    b.tick(0.1, false, &mut r);
    b.press(Kind::Shift, &mut r);
    assert_eq!(b.shift, Shift::Caps);
    b.press(Kind::Char("a", "A"), &mut r);
    b.press(Kind::Char("b", "B"), &mut r);
    assert_eq!(r.actions, vec![Action::Commit("A".into()), Action::Commit("B".into())]);
    b.press(Kind::Shift, &mut r);
    assert_eq!(b.shift, Shift::Off);
}

#[test]
fn double_space_makes_period_and_capital() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    b.press(Kind::Space, &mut r);
    b.tick(0.2, false, &mut r);
    b.press(Kind::Space, &mut r);
    assert_eq!(r.actions, vec![Action::Commit(" ".into()), Action::Backspace, Action::Commit(". ".into())]);
    assert_eq!(b.shift, Shift::Once);
}

#[test]
fn start_input_capitalises_sentence_start() {
    let mut b = Board::default();
    b.start_input(Enter::Send, true, Field::default());
    assert_eq!(b.shift, Shift::Once);
    assert_eq!(b.label(Kind::Enter), "send");
    b.start_input(Enter::NewLine, false, Field::from_input_type(2));
    assert_eq!(b.layer, Layer::NumPad);
}

#[test]
fn backspace_repeats_after_delay_and_speeds_up() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    b.down(Kind::Backspace, &mut r);
    assert_eq!(r.actions.len(), 1);
    for _ in 0..20 {
        b.tick(0.016, true, &mut r);
    }
    assert_eq!(r.actions.len(), 1, "no repeat before the delay");
    for _ in 0..60 {
        b.tick(0.016, true, &mut r);
    }
    assert!(r.actions.len() > 8, "repeating, got {}", r.actions.len());
    let n = r.actions.len();
    b.tick(0.016, false, &mut r);
    b.tick(1.0, false, &mut r);
    assert_eq!(r.actions.len(), n, "stops on release");
}

#[test]
fn globe_cycles_languages_and_labels_follow() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    assert_eq!(b.label(Kind::Space), "English");
    b.press(Kind::Globe, &mut r);
    assert_eq!(b.lang, Lang::Ar);
    assert_eq!(b.label(Kind::Space), "العربية");
    assert_eq!(b.label(Kind::Char("ض", "ً")), "ض");
    b.press(Kind::Shift, &mut r);
    assert_eq!(b.label(Kind::Char("ض", "ً")), "\u{0640}ً");
    ch(&mut b, &mut r, "ب");
    b.langs = vec![Lang::En];
    b.press(Kind::Globe, &mut r);
    assert_eq!(r.actions.last(), Some(&Action::SwitchIme));
}

#[test]
fn symbol_layers_toggle() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    b.press(Kind::Symbols, &mut r);
    assert_eq!(b.layer, Layer::Symbols);
    b.press(Kind::MoreSymbols, &mut r);
    assert_eq!(b.layer, Layer::MoreSymbols);
    b.press(Kind::MoreSymbols, &mut r);
    assert_eq!(b.layer, Layer::Symbols);
    b.press(Kind::Symbols, &mut r);
    assert_eq!(b.layer, Layer::Letters);
}

#[test]
fn number_field_has_no_way_out_of_digits() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    b.start_input(Enter::Done, false, Field::from_input_type(3));
    assert_eq!(b.layer, Layer::PhonePad);
    b.press(Kind::Symbols, &mut r);
    b.press(Kind::Globe, &mut r);
    assert_eq!(b.layer, Layer::PhonePad);
}

#[test]
fn password_field_learns_nothing_and_keeps_text_plain() {
    let (mut b, mut r) = (Board::default(), Recorder::default());
    b.start_input(Enter::Done, true, Field::from_input_type(0x81));
    assert_eq!(b.shift, Shift::Off);
    for s in ["h", "u", "n", "t", "e", "r"] {
        ch(&mut b, &mut r, s);
    }
    assert!(b.word.is_empty());
    b.press(Kind::Space, &mut r);
    b.tick(0.1, false, &mut r);
    b.press(Kind::Space, &mut r);
    assert!(b.prev_word.is_empty());
    assert!(!r.actions.contains(&Action::Commit(". ".into())));
}
