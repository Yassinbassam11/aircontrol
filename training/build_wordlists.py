"""Build assets/words_en.txt and assets/words_ar.txt from FrequencyWords
(OpenSubtitles 2018, https://github.com/hermitdave/FrequencyWords, content CC-BY-SA-4.0).

usage: python build_wordlists.py en_50k.txt ar_50k.txt ../assets
"""
import collections, re, sys

en_path, ar_path, out = sys.argv[1:]
read = lambda p: [(w, int(n)) for w, n in (l.split() for l in open(p, encoding="utf-8") if len(l.split()) == 2)]

# The corpus splits contractions ("don" + "'t"), so rebuild the common ones from
# the count of their first half and drop the halves.
HALVES = {"don": "don't", "didn": "didn't", "doesn": "doesn't", "isn": "isn't", "wasn": "wasn't", "couldn": "couldn't",
          "wouldn": "wouldn't", "shouldn": "shouldn't", "haven": "haven't", "hasn": "hasn't", "hadn": "hadn't",
          "aren": "aren't", "weren": "weren't", "ain": "ain't"}
raw = dict(read(en_path))
c = collections.Counter()
for w, n in raw.items():
    if w in HALVES: c[HALVES[w]] += n
    elif re.fullmatch(r"[a-z]+(?:'[a-z]+)?", w) and (len(w) > 1 or w in "ai") and w not in {"ll", "ve", "re", "em", "th", "st", "nd", "rd", "mm", "hm", "hmm", "ii", "iii"}:
        c[w] += n
part = lambda s: raw.get("'" + s, 0)
for w, src, share in [("i'm", "m", 1), ("it's", "s", .30), ("that's", "s", .17), ("he's", "s", .11), ("she's", "s", .06), ("what's", "s", .08),
                      ("let's", "s", .06), ("there's", "s", .06), ("who's", "s", .02), ("here's", "s", .02), ("where's", "s", .02), ("how's", "s", .01),
                      ("you're", "re", .55), ("we're", "re", .25), ("they're", "re", .18), ("i'll", "ll", .45), ("you'll", "ll", .2), ("we'll", "ll", .15),
                      ("it'll", "ll", .06), ("he'll", "ll", .06), ("she'll", "ll", .03), ("they'll", "ll", .05), ("i've", "ve", .5), ("you've", "ve", .25),
                      ("we've", "ve", .17), ("they've", "ve", .08), ("i'd", "d", .5), ("you'd", "d", .2), ("he'd", "d", .1), ("we'd", "d", .1),
                      ("can't", "t", .13), ("won't", "t", .05)]:
    c[w] = max(c[w], int(part(src) * share))
with open(f"{out}/words_en.txt", "w", encoding="utf-8") as f:
    for w, n in c.most_common(30000): f.write(f"{w} {n}\n")

a = collections.Counter()
for w, n in read(ar_path):
    w = re.sub("[\u064b-\u0652\u0640]", "", w)
    if re.fullmatch("[\u0621-\u063a\u0641-\u064a]+", w) and (len(w) > 1 or w == "و"): a[w] += n
# Subtitles often write alef without its hamza. Keep a spelling only if it is
# reasonably common next to the main one that is swiped the same way.
top = collections.Counter()
fold = lambda w: re.sub("[أإآٱ]", "ا", w)
for w, n in a.items(): top[fold(w)] = max(top[fold(w)], n)
a = collections.Counter({w: n for w, n in a.items() if n >= 0.3 * top[fold(w)]})
with open(f"{out}/words_ar.txt", "w", encoding="utf-8") as f:
    for w, n in a.most_common(40000): f.write(f"{w} {n}\n")
print(len(c), len(a), c.most_common(12), a.most_common(8))
