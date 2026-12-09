// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! What the keyboard learns about one person: the words they use, which word follows which
//! (pairs) and which follows two (triples). Every count fades with use: a count is halved
//! each `HALF` typed words, so habits that stop fade out and new ones take over. Nothing
//! leaves the phone; the file is small because each table is capped.

use std::collections::HashMap;
use std::path::PathBuf;

/// Typed words after which an unused habit has half its weight.
const HALF: f32 = 2500.0;
const MAX_WORDS: usize = 4000;
const MAX_KEYS: usize = 3000;
/// Followers kept per context.
const FOLLOWERS: usize = 6;

#[derive(Clone, Copy)]
struct Stat {
    n: f32,
    last: u32,
}

#[derive(Default)]
pub struct Personal {
    words: HashMap<String, Stat>,
    pairs: HashMap<String, Vec<(String, Stat)>>,
    triples: HashMap<String, Vec<(String, Stat)>>,
    /// Words typed so far (the clock the counts fade by).
    tick: u32,
    path: Option<PathBuf>,
    dirty: u32,
}

impl Personal {
    fn weight(&self, s: Stat) -> f32 {
        s.n * (-(self.tick.saturating_sub(s.last) as f32) / HALF * std::f32::consts::LN_2).exp()
    }

    fn bump(tick: u32, weight: f32, s: &mut Stat, by: f32) {
        s.n = weight + by;
        s.last = tick;
    }

    /// Faded count of a word (0 if unknown).
    pub fn word(&self, w: &str) -> f32 {
        self.words.get(w).map_or(0.0, |s| self.weight(*s))
    }

    /// Words with a faded count, strongest first is up to the caller.
    pub fn words(&self) -> impl Iterator<Item = (&str, f32)> {
        self.words.iter().map(|(w, s)| (w.as_str(), self.weight(*s)))
    }

    /// Faded counts of what followed `ctx` ("p1" or "p2 p1"): triples first when ctx has two words.
    pub fn followers<'a>(&'a self, ctx: &str) -> Box<dyn Iterator<Item = (&'a str, f32, bool)> + 'a> {
        let (pair_key, triple_key) = keys(ctx);
        let pairs = pair_key.and_then(|k| self.pairs.get(&k));
        let triples = triple_key.and_then(|k| self.triples.get(&k));
        let t = triples.into_iter().flatten().map(|(w, s)| (w.as_str(), self.weight(*s), true));
        let p = pairs.into_iter().flatten().map(|(w, s)| (w.as_str(), self.weight(*s), false));
        Box::new(t.chain(p))
    }

    /// A finished word typed after `ctx`. `extra` is how strongly to count it (1 = typed,
    /// more when it was picked from the bar).
    pub fn learn(&mut self, ctx: &str, word: &str, extra: f32) {
        let w = word.to_lowercase();
        if w.chars().count() < 2 {
            return;
        }
        self.tick += 1;
        let tick = self.tick;
        let now = self.words.get(&w).map_or(0.0, |s| s.n * decay(tick, s.last));
        let e = self.words.entry(w.clone()).or_insert(Stat { n: 0.0, last: tick });
        Self::bump(tick, now, e, extra);
        let (pair_key, triple_key) = keys(ctx);
        if let Some(k) = pair_key {
            follow(&mut self.pairs, k, &w, tick, extra);
        }
        if let Some(k) = triple_key {
            follow(&mut self.triples, k, &w, tick, extra);
        }
        self.dirty += 1;
        if self.dirty >= 12 {
            self.save();
        }
    }

    pub fn load(&mut self, dir: PathBuf) {
        let path = dir.join("learned.txt");
        if let Ok(text) = std::fs::read_to_string(&path) {
            let mut lines = text.lines();
            let v3 = text.starts_with("v3\t");
            if v3 {
                self.tick = lines.next().and_then(|l| l.split('\t').nth(1)).and_then(|t| t.parse().ok()).unwrap_or(0);
            }
            for line in lines {
                let f: Vec<&str> = line.split('\t').collect();
                let num = |i: usize| f.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(1.0);
                let last = |i: usize| f.get(i).and_then(|x| x.parse::<u32>().ok()).unwrap_or(self.tick);
                match (v3, f.as_slice()) {
                    (true, ["w", w, ..]) => {
                        self.words.insert(w.to_string(), Stat { n: num(2), last: last(3) });
                    }
                    (true, ["b", k, w, ..]) => self.pairs.entry(k.to_string()).or_default().push((w.to_string(), Stat { n: num(3), last: last(4) })),
                    (true, ["t", k, w, ..]) => self.triples.entry(k.to_string()).or_default().push((w.to_string(), Stat { n: num(3), last: last(4) })),
                    // the first format: word<TAB>count and first<TAB>second<TAB>count
                    (false, [w, n]) => {
                        self.words.insert(w.to_string(), Stat { n: n.parse().unwrap_or(1.0), last: 0 });
                    }
                    (false, [a, b, n]) => self.pairs.entry(a.to_string()).or_default().push((b.to_string(), Stat { n: n.parse().unwrap_or(1.0), last: 0 })),
                    _ => {}
                }
            }
        }
        self.path = Some(path);
    }

    /// Writes the strongest entries; weak and faded ones are dropped.
    pub fn save(&mut self) {
        self.dirty = 0;
        let Some(path) = self.path.clone() else { return };
        let mut words: Vec<(&String, Stat, f32)> = self.words.iter().map(|(w, s)| (w, *s, self.weight(*s))).filter(|x| x.2 > 0.05).collect();
        words.sort_by(|a, b| b.2.total_cmp(&a.2));
        words.truncate(MAX_WORDS);
        let mut out = format!("v3\t{}\n", self.tick);
        for (w, s, _) in words {
            out.push_str(&format!("w\t{w}\t{:.2}\t{}\n", s.n, s.last));
        }
        for (tag, table) in [("b", &self.pairs), ("t", &self.triples)] {
            let mut keys: Vec<(&String, f32)> = table.iter().map(|(k, v)| (k, v.iter().map(|(_, s)| self.weight(*s)).fold(0.0, f32::max))).filter(|x| x.1 > 0.05).collect();
            keys.sort_by(|a, b| b.1.total_cmp(&a.1));
            keys.truncate(MAX_KEYS);
            for (k, _) in keys {
                for (w, s) in &table[k] {
                    if self.weight(*s) > 0.05 {
                        out.push_str(&format!("{tag}\t{k}\t{w}\t{:.2}\t{}\n", s.n, s.last));
                    }
                }
            }
        }
        let _ = std::fs::write(path, out);
    }

    /// Forget everything (settings → clear learned words).
    pub fn clear(&mut self) {
        self.words.clear();
        self.pairs.clear();
        self.triples.clear();
        self.dirty = 0;
        if let Some(p) = &self.path {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn decay(tick: u32, last: u32) -> f32 {
    (-(tick.saturating_sub(last) as f32) / HALF * std::f32::consts::LN_2).exp()
}

/// Keys of the pair and triple tables for a context of one or two words.
fn keys(ctx: &str) -> (Option<String>, Option<String>) {
    let ctx = ctx.trim().to_lowercase();
    match ctx.rsplit_once(' ') {
        Some((_, p1)) if !p1.is_empty() => (Some(p1.to_string()), Some(ctx.clone())),
        Some(_) => (None, None),
        None if ctx.is_empty() => (None, None),
        None => (Some(ctx), None),
    }
}

fn follow(table: &mut HashMap<String, Vec<(String, Stat)>>, key: String, word: &str, tick: u32, extra: f32) {
    let list = table.entry(key).or_default();
    if let Some((_, s)) = list.iter_mut().find(|(w, _)| w == word) {
        let now = s.n * decay(tick, s.last);
        Personal::bump(tick, now, s, extra);
    } else {
        if list.len() >= FOLLOWERS {
            // make room: drop the weakest
            if let Some(i) = (0..list.len()).min_by(|&a, &b| (list[a].1.n * decay(tick, list[a].1.last)).total_cmp(&(list[b].1.n * decay(tick, list[b].1.last)))) {
                list.swap_remove(i);
            }
        }
        list.push((word.to_string(), Stat { n: extra, last: tick }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_fade_with_use() {
        let mut p = Personal::default();
        p.learn("", "monsif", 1.0);
        let fresh = p.word("monsif");
        for i in 0..2500 {
            p.learn("", &format!("filler{i}"), 1.0);
        }
        let later = p.word("monsif");
        assert!(later < fresh * 0.6 && later > fresh * 0.4, "{fresh} -> {later}");
    }

    #[test]
    fn triples_know_two_words_back() {
        let mut p = Personal::default();
        for _ in 0..3 {
            p.learn("see you", "tomorrow", 1.0);
        }
        p.learn("you", "later", 1.0);
        let first = p.followers("see you").next().map(|x| x.0.to_string());
        assert_eq!(first.as_deref(), Some("tomorrow"));
    }

    #[test]
    fn saves_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("mnx-pers-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut p = Personal::default();
        p.load(dir.clone());
        p.learn("good", "morning", 1.0);
        p.learn("good", "morning", 1.0);
        p.save();
        let mut q = Personal::default();
        q.load(dir.clone());
        assert!(q.word("morning") > 1.5);
        assert!(q.followers("good").any(|x| x.0 == "morning"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_the_first_file_format() {
        let dir = std::env::temp_dir().join(format!("mnx-old-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("learned.txt"), "monsif\t4\nmy\tmonsif\t3\n").unwrap();
        let mut p = Personal::default();
        p.load(dir.clone());
        assert!(p.word("monsif") > 3.9);
        assert!(p.followers("my").any(|x| x.0 == "monsif"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
