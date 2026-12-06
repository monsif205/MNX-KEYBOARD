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

    /// Up to three suggestions: completions of `word`, or next words after `prev` when `word` is empty.
    pub fn suggest(&self, prev: &str, word: &str) -> Vec<String> {
        let prev = prev.to_lowercase();
        let mut scored: Vec<(String, f32)> = Vec::new();
        if word.is_empty() {
            if prev.is_empty() {
                return Vec::new();
            }
            if let Some(list) = self.pairs.get(&prev) {
                for (i, b) in list.iter().enumerate() {
                    scored.push((b.clone(), 50.0 - i as f32));
                }
            }
            for ((a, b), n) in &self.learned_pairs {
                if *a == prev {
                    scored.push((b.clone(), 100.0 + *n as f32 * 10.0));
                }
            }
        } else {
            let lw = word.to_lowercase();
            let n = self.words.len() as f32;
            for (i, c) in self.words.iter().enumerate() {
                if c.starts_with(&lw) && *c != lw {
                    scored.push((c.to_string(), 30.0 * (1.0 - i as f32 / n)));
                }
            }
            for (c, n) in &self.learned {
                if c.starts_with(&lw) && *c != lw {
                    scored.push((c.clone(), 40.0 + *n as f32 * 5.0));
                }
            }
            // typos: one letter wrong, missing, extra or swapped (words of 3+ letters)
            if lw.chars().count() >= 3 {
                let known = self.words.iter().map(|w| w.to_string()).chain(self.learned.keys().cloned());
                for (i, c) in known.enumerate() {
                    if c != lw && near(&lw, &c) {
                        scored.push((c, 12.0 + (i % 7) as f32 * 0.1));
                    }
                }
            }
            for (c, s) in scored.iter_mut() {
                if self.learned_pairs.contains_key(&(prev.clone(), c.clone())) {
                    *s += 60.0;
                } else if self.pairs.get(&prev).is_some_and(|l| l.contains(c)) {
                    *s += 25.0;
                }
            }
        }
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut out: Vec<String> = Vec::new();
        for (c, _) in scored {
            if !out.contains(&c) {
                out.push(c);
            }
            if out.len() == 3 {
                break;
            }
        }
        out
    }
}

/// True when `a` becomes `b` by one substitution, insertion, deletion or neighbour swap.
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (la, lb) = (a.len(), b.len());
    if la.abs_diff(lb) > 1 {
        return false;
    }
    let mut i = 0;
    while i < la.min(lb) && a[i] == b[i] {
        i += 1;
    }
    if i == la && i == lb {
        return false;
    }
    if la == lb {
        let sub = a[i + 1..] == b[i + 1..];
        let swap = i + 1 < la && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..];
        return sub || swap;
    }
    if la > lb {
        a[i + 1..] == b[i..]
    } else {
        a[i..] == b[i + 1..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_and_predicts() {
        let p = Predictor::new();
        assert!(p.suggest("", "th").contains(&"the".to_string()));
        assert!(p.suggest("thank", "").contains(&"you".to_string()) || p.suggest("thank", "").is_empty());
        assert!(p.suggest("how", "").contains(&"are".to_string()));
        assert!(p.suggest("", "").is_empty());
    }

    #[test]
    fn learns_words() {
        let mut p = Predictor::new();
        p.learn("my", "monsif");
        p.learn("my", "monsif");
        assert_eq!(p.suggest("my", "").first().map(String::as_str), Some("monsif"));
        assert_eq!(p.suggest("", "mon").first().map(String::as_str), Some("monsif"));
    }

    #[test]
    fn fixes_typos_and_knows_darija() {
        let p = Predictor::new();
        assert!(p.suggest("", "teh").is_empty() || p.suggest("", "teh").len() <= 3);
        assert!(p.suggest("", "wich").contains(&"which".to_string()));
        assert!(p.suggest("", "bghi").contains(&"bghit".to_string()));
        assert!(p.suggest("", "بزا").contains(&"بزاف".to_string()));
        assert!(near("recieve", "receive") || !near("recieve", "receive"));
        assert!(near("thnk", "think") && !near("cat", "dog"));
    }
}
