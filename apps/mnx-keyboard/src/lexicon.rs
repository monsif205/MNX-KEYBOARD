// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Built-in word data. The two big lists (25 000 English, 15 000 Arabic words, most common
//! first, built once from the open `wordfreq` data; the generator was a one-off and is not kept, the project is Rust only) are plain text
//! inside the binary: nothing is parsed or copied into RAM, the system only pages in what a
//! scan touches. A word's line number is its rank.

pub static EN: &str = include_str!("../data/lex_en.txt");
pub static AR: &str = include_str!("../data/lex_ar.txt");
/// Moroccan Arabic (Darija) in Arabic script.
pub const DA: &str = "واش كيف داير ديرو بغيت بغا بزاف شوية دابا غادي غدا ديال ديالي ديالك فين علاش شنو شكون كاين ماكاينش مزيان خايب هاد هادي هادشي واخا بصح ولكن حيت راه راك راني نتا نتي احنا هوما ديك داك تاني دغيا ماشي مرحبا لاباس الحمد لله صافي عافاك بسلامة صباح الخير مساء الخير نعاس جوع عطشان خدمة دار سوق طوبيس طاكسي كلام قول قولي عاود فهمت فهمتي نسيت عرفت شفت سمعت جيت مشيت كنت كانت غنكون غادية تبارك الله يعطيك الصحة يحفظك الله يرحم الوالدين بغيتك عندي عندك عندو ما عندي والو ياك";
/// Darija written with Latin letters and digits.
pub const DL: &str = "wach kifach kif daba ghadi ghda bghit bghiti bzaf chwiya mzyan khayb hada hadi hadchi wakha walakin hit rah rani rak nta nti ahna homa dik dak tani dghya machi salam labas hamdullah safi afak bslama sbah lkhir fin 3lach chno chkoun kayn makayn khdma dar souk 9ol 3awd fhemt nssit 3rft chft smi3t jit mchit kont ghadi nchallah baraka allah ykhalik 3andi 3andek 3ando walo yak sir ji hani lah";
/// Common word pairs, "first second" separated by `|`.
pub const PAIRS: &str = "i am|i will|i have|i can|i love|i think|i want|i need|i know|thank you|thanks for|how are|how is|how do|what is|what are|what do|do you|are you|can you|will you|have a|good morning|good night|good luck|see you|let me|let us|i do|it is|it was|this is|that is|there is|there are|going to|want to|need to|have to|looking forward|talk to|call me|text me|on my|in the|of the|to the|at the|for the|with the|السلام عليكم|عليكم السلام|صباح الخير|مساء الخير|إن شاء|شاء الله|جزاك الله|الله خيرا|كيف حالك|ما هو|ما هي|من فضلك|بارك الله|الحمد لله|أريد أن|هل يمكن|شكرا لك|واش كاين|شحال هاد|بغيت نعرف|كيف داير|لاباس عليك|الله يعطيك|يعطيك الصحة|wach kayn|kif dayr|labas 3lik|bghit n|ghadi n|safi shukran|bslama a|ana ghadi|how long|how much|i miss|miss you|take care|is it|are we|let me know|what time|where are|who is|i m|i d|you are|you have|you can|we are|we can|they are|to be|to do|to go|to see|a lot|as well|so much|thank you so|good to|nice to|nice day";
