// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Word prediction. Every candidate gets one score from: how common it is (its rank in the
//! built-in lists), what this person writes (`Personal`: faded counts, pairs, triples), how
//! well it matches what is typed (prefix or one typo, nearer keys cost less), the words just
//! typed (pairs and triples) and a small bonus for words used in the last few sentences.
//! No autocorrect: it only suggests, the person decides.

use crate::lexicon::{AR, DA, DL, EN, PAIRS};
use crate::personal::Personal;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

/// Only the most common words are checked for typos (a scan of all 40 000 is not needed).
const TYPO_SCAN: usize = 8000;
const RECENT: usize = 24;

#[derive(Default)]
pub struct Predictor {
    pairs: HashMap<String, Vec<String>>,
    me: Personal,
    recent: VecDeque<String>,
}

impl Predictor {
    pub fn new() -> Self {
        let mut p = Self::default();
        for pair in PAIRS.split('|') {
            if let Some((a, b)) = pair.rsplit_once(' ') {
                p.pairs.entry(a.to_string()).or_default().push(b.to_string());
            }
        }
        p
    }

    pub fn load(&mut self, dir: PathBuf) {
        self.me.load(dir);
    }

    pub fn save(&mut self) {
        self.me.save();
    }

    pub fn clear(&mut self) {
        self.me.clear();
        self.recent.clear();
    }

    /// A finished word typed after `ctx` ("p1" or "p2 p1").
    pub fn learn(&mut self, ctx: &str, word: &str) {
        self.note(ctx, word, 1.0);
    }

    /// The person picked `word` from the bar: counts a little more than typing it.
    pub fn accepted(&mut self, ctx: &str, word: &str) {
        self.note(ctx, word, 1.6);
    }

    fn note(&mut self, ctx: &str, word: &str, by: f32) {
        self.me.learn(ctx, word, by);
        let w = word.to_lowercase();
        if w.chars().count() >= 2 {
            self.recent.retain(|r| *r != w);
            self.recent.push_back(w);
            if self.recent.len() > RECENT {
                self.recent.pop_front();
            }
        }
    }

    /// Up to three suggestions for the word being typed (`word`, may be empty) after `ctx`.
    /// Only words in the script being typed are shown.
    pub fn suggest(&self, ctx: &str, word: &str, ar: bool) -> Vec<String> {
        let ctx = ctx.to_lowercase();
        let prev = ctx.rsplit(' ').next().unwrap_or("").to_string();
        let lw = word.to_lowercase();
        let want_ar = if lw.is_empty() { ar } else { is_arabic(&lw) };
        let mut score: HashMap<String, f32> = HashMap::new();
        let mut add = |w: &str, v: f32| {
            if !w.is_empty() && w != lw && is_arabic(w) == want_ar {
                let e = score.entry(w.to_string()).or_insert(f32::MIN);
                *e = e.max(v);
            }
        };
        let uni = |i: usize| 3.0 - ((i + 10) as f32).ln();
        let habit = |w: f32| 0.2 + 1.5 * (1.0 + w).ln();
        if lw.is_empty() {
            if let Some(list) = self.pairs.get(&prev) {
                for (i, b) in list.iter().enumerate() {
                    add(b, 4.0 - 0.3 * i as f32);
                }
            }
            for (b, w, triple) in self.me.followers(&ctx) {
                add(b, 3.0 + 2.0 * (1.0 + w).ln() + if triple { 1.0 } else { 0.0 });
            }
        } else {
            let len = lw.chars().count();
            let lex: &str = if want_ar { AR } else { EN };
            let small: &str = if want_ar { DA } else { DL };
            for (i, c) in small.split_whitespace().enumerate() {
                self.match_word(&mut add, &lw, len, c, uni(i / 2), 0.0);
            }
            for (i, c) in lex.lines().enumerate() {
                if c.starts_with(&lw) {
                    add(c, uni(i) + 3.0 + len as f32 / c.chars().count() as f32);
                } else if len >= 3 && i < TYPO_SCAN && c.len().abs_diff(lw.len()) <= 2 {
                    if let Some(cost) = typo_cost(&lw, c) {
                        add(c, uni(i) + 2.2 - cost);
                    }
                }
            }
            for (c, w) in self.me.words() {
                self.match_word(&mut add, &lw, len, c, habit(w), 3.0);
            }
            if !prev.is_empty() {
                let known: Vec<String> = score.keys().cloned().collect();
                let seen: HashMap<&str, f32> = self.me.followers(&ctx).fold(HashMap::new(), |mut m, (w, n, t)| {
                    let v = 2.5 + (1.0 + n).ln() + if t { 1.0 } else { 0.0 };
                    let e = m.entry(w).or_insert(0.0);
                    *e = e.max(v);
                    m
                });
                for c in known {
                    let mut b = self.pairs.get(&prev).and_then(|l| l.iter().position(|x| *x == c)).map_or(0.0, |pos| 2.0 - 0.1 * pos as f32);
                    if let Some(v) = seen.get(c.as_str()) {
                        b = b.max(*v);
                    }
                    if let Some(v) = score.get_mut(&c) {
                        *v += b;
                    }
                }
            }
            for r in &self.recent {
                if let Some(v) = score.get_mut(r.as_str()) {
                    *v += 0.6;
                }
            }
        }
        let mut ranked: Vec<(String, f32)> = score.into_iter().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut out: Vec<String> = ranked.into_iter().take(3).map(|(w, _)| w).collect();
        if lw.is_empty() {
            // nothing known after this word: what the person writes most, then common starters
            let mut habits: Vec<(&str, f32)> = self.me.words().filter(|(w, _)| is_arabic(w) == want_ar).collect();
            habits.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            let starters: &[&str] = if want_ar { &["السلام", "مرحبا", "واش"] } else { &["I", "The", "Hello"] };
            let base = if want_ar { AR } else { EN };
            let fill = habits.into_iter().map(|(w, _)| w).chain(starters.iter().copied()).chain(base.lines().take(6));
            for w in fill {
                if out.len() >= 3 {
                    break;
                }
                if !out.iter().any(|o| o.eq_ignore_ascii_case(w)) {
                    out.push(w.to_string());
                }
            }
        } else if word.chars().next().is_some_and(|c| c.is_uppercase()) {
            for w in out.iter_mut() {
                let mut ch = w.chars();
                if let Some(f) = ch.next() {
                    *w = f.to_uppercase().chain(ch).collect();
                }
            }
        }
        out
    }

    /// Scores `c` as a completion (bonus `pre` extra) or, for 3+ letters, a one-typo fix of `lw`.
    fn match_word(&self, add: &mut impl FnMut(&str, f32), lw: &str, len: usize, c: &str, base: f32, pre: f32) {
        if c.starts_with(lw) {
            add(c, base + pre + if pre == 0.0 { 3.0 } else { 0.0 });
        } else if len >= 3 {
            if let Some(cost) = typo_cost(lw, c) {
                add(c, base + 2.2 - cost);
            }
        }
    }
}

fn is_arabic(w: &str) -> bool {
    w.chars().next().is_some_and(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

/// Cost (bigger = less likely) when `a` becomes `b` by one slip: a nearby key, a missing or
/// extra letter, or two swapped letters. `None` when the words differ by more.
fn typo_cost(a: &str, b: &str) -> Option<f32> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (la, lb) = (a.len(), b.len());
    if la.abs_diff(lb) > 1 {
        return None;
    }
    let mut i = 0;
    while i < la.min(lb) && a[i] == b[i] {
        i += 1;
    }
    if i == la && i == lb {
        return None;
    }
    if la == lb {
        if a[i + 1..] == b[i + 1..] {
            return Some(if near_keys(a[i], b[i]) { 2.2 } else { 3.2 });
        }
        if i + 1 < la && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..] {
            return Some(2.0);
        }
        return None;
    }
    let ok = if la > lb { a[i + 1..] == b[i..] } else { a[i..] == b[i + 1..] };
    ok.then_some(2.8)
}

/// True when two letters sit next to each other on a QWERTY keyboard.
fn near_keys(a: char, b: char) -> bool {
    const ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
    let find = |c: char| ROWS.iter().enumerate().find_map(|(r, row)| row.find(c).map(|x| (r as i32, x as i32)));
    match (find(a), find(b)) {
        (Some((r1, x1)), Some((r2, x2))) => (r1 - r2).abs() <= 1 && (x1 - x2).abs() <= 1,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sg(p: &Predictor, prev: &str, w: &str) -> Vec<String> {
        p.suggest(prev, w, false)
    }

    #[test]
    fn completes_and_predicts() {
        let p = Predictor::new();
        assert!(sg(&p, "", "th").contains(&"the".to_string()));
        assert!(sg(&p, "thank", "").contains(&"you".to_string()));
        assert!(sg(&p, "how", "").contains(&"are".to_string()));
    }

    #[test]
    fn never_empty_and_matches_script() {
        let p = Predictor::new();
        assert_eq!(sg(&p, "", "").len(), 3);
        let a = p.suggest("", "", true);
        assert_eq!(a.len(), 3);
        assert!(a.iter().all(|w| is_arabic(w)));
        assert!(sg(&p, "", "th").iter().all(|w| !is_arabic(w)));
    }

    #[test]
    fn learns_words() {
        let mut p = Predictor::new();
        p.learn("my", "monsif");
        p.learn("my", "monsif");
        assert_eq!(sg(&p, "my", "").first().map(String::as_str), Some("monsif"));
        assert_eq!(sg(&p, "", "mon").first().map(String::as_str), Some("monsif"));
    }

    #[test]
    fn fixes_typos_and_knows_darija() {
        let p = Predictor::new();
        assert!(sg(&p, "", "wich").contains(&"which".to_string()));
        assert!(sg(&p, "", "bghi").contains(&"bghit".to_string()));
        assert!(p.suggest("", "بزا", true).contains(&"بزاف".to_string()));
        assert!(typo_cost("thnk", "think").is_some() && typo_cost("cat", "dog").is_none());
        assert!(typo_cost("sat", "dat").unwrap() < typo_cost("sat", "bat").unwrap());
    }

    #[test]
    fn keeps_capital() {
        let p = Predictor::new();
        assert!(sg(&p, "", "Th").iter().any(|w| w == "The"));
    }

    #[test]
    fn evolves_with_the_person() {
        let mut p = Predictor::new();
        // a phrase this person repeats beats the built-in guess after two words back
        for _ in 0..4 {
            p.learn("see you", "tomorrow");
        }
        assert_eq!(sg(&p, "see you", "").first().map(String::as_str), Some("tomorrow"));
        // picking from the bar teaches faster than typing
        let mut q = Predictor::new();
        q.accepted("my", "monsif");
        q.accepted("my", "monsif");
        assert_eq!(sg(&q, "my", "mo").first().map(String::as_str), Some("monsif"));
        // a new habit overtakes an old one after a long time of other use
        let mut r = Predictor::new();
        for _ in 0..5 {
            r.learn("", "zorro");
        }
        for i in 0..6000 {
            r.learn("", &format!("pad{}", i % 50));
        }
        for _ in 0..3 {
            r.learn("", "zebra");
        }
        assert_eq!(sg(&r, "", "ze").first().map(String::as_str), Some("zebra"));
    }

    #[test]
    fn stays_fast_on_a_big_list() {
        let p = Predictor::new();
        let t = std::time::Instant::now();
        for _ in 0..20 {
            sg(&p, "i", "wha");
            p.suggest("", "مر", true);
        }
        let per = t.elapsed().as_secs_f32() * 1000.0 / 40.0;
        eprintln!("suggest: {per:.2} ms (debug build)");
        assert!(per < 60.0, "{per}");
    }
}
