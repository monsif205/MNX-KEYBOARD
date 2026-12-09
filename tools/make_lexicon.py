# Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
"""Builds apps/mnx-keyboard/data/lex_{en,ar}.txt: one word per line, most common first.
Needs `pip install wordfreq`. Run from the repo root: python3 tools/make_lexicon.py"""
import re, unicodedata
from wordfreq import top_n_list

def clean(words, pat, n):
    out, seen = [], set()
    for w in words:
        w = unicodedata.normalize("NFC", w)
        if re.fullmatch(pat, w) and len(w) >= 2 and w not in seen:
            seen.add(w)
            out.append(w)
    return out[:n]

en = clean(top_n_list("en", 40000), r"[a-z]+", 25000)
ar = clean(top_n_list("ar", 30000), r"[ء-غف-ي]+", 15000)
for name, words in (("en", en), ("ar", ar)):
    with open(f"apps/mnx-keyboard/data/lex_{name}.txt", "w", encoding="utf-8") as f:
        f.write("\n".join(words) + "\n")
