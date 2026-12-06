// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Word prediction that fits in a few KB: a short built-in word list (most common first), a
//! few built-in word pairs, and counts learned from what the person types (saved to a small
//! file). No network, no model. Suggestions: completions of the word being typed, or the
//! likely next word after a space.

use std::collections::HashMap;
use std::path::PathBuf;

const EN: &str = "the be to of and a in that have i it for not on with he as you do at this but his by from they we say her she or an will my one all would there their what so up out if about who get which go me when make can like time no just him know take people into year your good some could them see other than then now look only come its over think also back after use two how our work first well way even new want because any these give day most us is was are been has had were said did made may such many more very where much through too same tell does set three down hello hi thanks thank please yes okay ok love hey how today tomorrow tonight night morning home phone friend friends call message send need help sorry great nice happy right going doing here still never always again really something everything anything someone nothing maybe later soon again where why who whose while before between under around another every little long great small large next those both few might must should shall off let put old own life world school state family student group country problem hand part place case week company system program question government number night point city water face thing room mother father money story fact month lot study book eye job word business issue side kind head house service friend power hour game line end member law car name team minute idea kid body information back parent face others level office door health person art war history party result change morning reason research girl guy moment air teacher force education";
const AR: &str = "في من على إلى أن هذا هذه ما لا كان عن مع كل هو هي إن بعد قد لم ثم أو التي الذي كيف شكرا مرحبا السلام عليكم أهلا نعم لا من فضلك الله إن شاء ماذا لماذا أين متى اليوم غدا الآن جدا أنا أنت نحن هم أريد أحب يمكن هل بخير صباح مساء الخير النور تحية طيب حسنا ممتاز بسم الرحمن الرحيم الحمد لله والله بارك فيك جزاك خيرا مبروك عيد سعيد رمضان كريم الوقت البيت العمل الصديق المدرسة الجامعة الهاتف رسالة كتاب مدينة بلد ناس شيء يوم ليلة سنة شهر أسبوع ساعة دقيقة";
/// Moroccan Arabic (Darija) in Arabic script.
const DA: &str = "واش كيف داير ديرو بغيت بغا بزاف شوية دابا غادي غدا ديال ديالي ديالك فين علاش شنو شكون كاين ماكاينش مزيان خايب هاد هادي هادشي واخا بصح ولكن حيت راه راك راني نتا نتي احنا هوما ديك داك تاني دغيا ماشي مرحبا لاباس الحمد لله صافي عافاك بسلامة صباح الخير مساء الخير نعاس جوع عطشان خدمة دار سوق طوبيس طاكسي كلام قول قولي عاود فهمت فهمتي نسيت عرفت شفت سمعت جيت مشيت كنت كانت غنكون غادية تبارك الله يعطيك الصحة يحفظك الله يرحم الوالدين بغيتك عندي عندك عندو ما عندي والو ياك";
/// Darija written with Latin letters and digits.
const DL: &str = "wach kifach kif daba ghadi ghda bghit bghiti bzaf chwiya mzyan khayb hada hadi hadchi wakha walakin hit rah rani rak nta nti ahna homa dik dak tani dghya machi salam labas hamdullah safi afak bslama sbah lkhir fin 3lach chno chkoun kayn makayn khdma dar souk 9ol 3awd fhemt nssit 3rft chft smi3t jit mchit kont ghadi nchallah baraka allah ykhalik 3andi 3andek 3ando walo yak sir ji hani lah";
const PAIRS: &str = "i am|i will|i have|i can|i love|i think|i want|i need|i know|thank you|thanks for|how are|how is|how do|what is|what are|what do|do you|are you|can you|will you|have a|good morning|good night|good luck|see you|let me|let us|i do|it is|it was|this is|that is|there is|there are|going to|want to|need to|have to|looking forward|talk to|call me|text me|on my|in the|of the|to the|at the|for the|with the|السلام عليكم|عليكم السلام|صباح الخير|مساء الخير|إن شاء|شاء الله|جزاك الله|الله خيرا|كيف حالك|ما هو|ما هي|من فضلك|بارك الله|الحمد لله|أريد أن|هل يمكن|شكرا لك|واش كاين|شحال هاد|بغيت نعرف|كيف داير|لاباس عليك|الله يعطيك|يعطيك الصحة|wach kayn|kif dayr|labas 3lik|bghit n|ghadi n|safi shukran|bslama a|ana ghadi|how long|how much|i miss|miss you|take care|is it|are we|let me know|what time|where are|who is|i m|i d|you are|you have|you can|we are|we can|they are|to be|to do|to go|to see|a lot|as well|so much|thank you so|good to|nice to|nice day";

#[derive(Default)]
pub struct Predictor {
    words: Vec<&'static str>,
    pairs: HashMap<String, Vec<String>>,
    learned: HashMap<String, u32>,
    learned_pairs: HashMap<(String, String), u32>,
    path: Option<PathBuf>,
    dirty: u32,
}

impl Predictor {
    pub fn new() -> Self {
        let mut p = Self::default();
        p.words = EN.split_whitespace().chain(AR.split_whitespace()).chain(DA.split_whitespace()).chain(DL.split_whitespace()).collect();
        for pair in PAIRS.split('|') {
            if let Some((a, b)) = pair.rsplit_once(' ') {
                p.pairs.entry(a.to_string()).or_default().push(b.to_string());
            }
        }
        p
    }

    /// Reads what was learned earlier (`words.txt` in `dir`) and remembers where to save.
    pub fn load(&mut self, dir: PathBuf) {
        let path = dir.join("learned.txt");
        if let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines() {
                let mut it = line.split('\t');
                match (it.next(), it.next(), it.next()) {
                    (Some(a), Some(n), None) => {
                        self.learned.insert(a.to_string(), n.parse().unwrap_or(1));
                    }
                    (Some(a), Some(b), Some(n)) => {
                        self.learned_pairs.insert((a.to_string(), b.to_string()), n.parse().unwrap_or(1));
                    }
                    _ => {}
                }
            }
        }
        self.path = Some(path);
    }

    /// Counts a finished word (and the pair it formed with the word before).
    pub fn learn(&mut self, prev: &str, word: &str) {
        let w = word.to_lowercase();
        if w.chars().count() < 2 {
            return;
        }
        *self.learned.entry(w.clone()).or_insert(0) += 1;
        if !prev.is_empty() {
            *self.learned_pairs.entry((prev.to_lowercase(), w)).or_insert(0) += 1;
        }
        self.dirty += 1;
        if self.dirty >= 12 {
            self.save();
        }
    }

    pub fn save(&mut self) {
        self.dirty = 0;
        let Some(path) = &self.path else { return };
        // keep the file small: the most used 1500 words and 1500 pairs
        let mut w: Vec<_> = self.learned.iter().collect();
        w.sort_by(|a, b| b.1.cmp(a.1));
        w.truncate(1500);
        let mut p: Vec<_> = self.learned_pairs.iter().collect();
        p.sort_by(|a, b| b.1.cmp(a.1));
        p.truncate(1500);
        let mut out = String::new();
        for (a, n) in w {
            out.push_str(&format!("{a}\t{n}\n"));
        }
        for ((a, b), n) in p {
            out.push_str(&format!("{a}\t{b}\t{n}\n"));
        }
        let _ = std::fs::write(path, out);
    }

    /// Up to three suggestions. Every candidate gets one score from: how common the word is
    /// (rank in the built-in list), what the person typed before (learned counts, recent
    /// habits), how well it matches what is typed (prefix or one typo, nearer keys cost less)
    /// and the word before it (word pairs). Only words in the script being typed are shown.
    pub fn suggest(&self, prev: &str, word: &str, ar: bool) -> Vec<String> {
        let prev = prev.to_lowercase();
        let lw = word.to_lowercase();
        let want_ar = if lw.is_empty() { ar } else { is_arabic(&lw) };
        let mut score: HashMap<String, f32> = HashMap::new();
        let mut add = |w: &str, v: f32| {
            if !w.is_empty() && w != lw && is_arabic(w) == want_ar {
                let e = score.entry(w.to_string()).or_insert(0.0);
                *e = e.max(v);
            }
        };
        let uni = |i: usize| 3.0 - ((i + 10) as f32).ln();
        let habit = |c: u32| 1.0 + 1.5 * (1.0 + c as f32).ln();
        if lw.is_empty() {
            if let Some(list) = self.pairs.get(&prev) {
                for (i, b) in list.iter().enumerate() {
                    add(b, 4.0 - 0.3 * i as f32);
                }
            }
            for ((a, b), c) in &self.learned_pairs {
                if *a == prev {
                    add(b, 3.0 + 2.0 * (1.0 + *c as f32).ln());
                }
            }
        } else {
            let len = lw.chars().count() as f32;
            for (i, c) in self.words.iter().enumerate() {
                if c.starts_with(&lw) {
                    add(c, uni(i) + 3.0 + len / c.chars().count() as f32);
                } else if len >= 3.0 && is_arabic(c) == want_ar {
                    if let Some(cost) = typo_cost(&lw, c) {
                        add(c, uni(i) - cost);
                    }
                }
            }
            for (c, k) in &self.learned {
                if c.starts_with(&lw) {
                    add(c, habit(*k) + 3.0);
                } else if len >= 3.0 {
                    if let Some(cost) = typo_cost(&lw, c) {
                        add(c, habit(*k) - cost);
                    }
                }
            }
            if !prev.is_empty() {
                let keys: Vec<String> = score.keys().cloned().collect();
                for c in keys {
                    let mut b = 0.0;
                    if let Some(pos) = self.pairs.get(&prev).and_then(|l| l.iter().position(|x| *x == c)) {
                        b = 2.0 - 0.1 * pos as f32;
                    }
                    if let Some(k) = self.learned_pairs.get(&(prev.clone(), c.clone())) {
                        b = b.max(2.5 + (1.0 + *k as f32).ln());
                    }
                    if let Some(v) = score.get_mut(&c) {
                        *v += b;
                    }
                }
            }
        }
        let mut ranked: Vec<(String, f32)> = score.into_iter().collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
        let mut out: Vec<String> = ranked.into_iter().take(3).map(|(w, _)| w).collect();
        if lw.is_empty() {
            // nothing known after this word: what the person writes most, then common starters
            let mut habits: Vec<(&String, &u32)> = self.learned.iter().filter(|(w, _)| is_arabic(w) == want_ar).collect();
            habits.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
            let starters: &[&str] = if want_ar { &["السلام", "مرحبا", "واش"] } else { &["I", "The", "Hello"] };
            let fill = habits.into_iter().map(|(w, _)| w.as_str()).chain(starters.iter().copied()).chain(self.words.iter().copied().filter(|w| is_arabic(w) == want_ar).take(6));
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
}
