#!/usr/bin/env python3
"""Throwaway evidence (doc-rs-f10-processing): what the raw USFM of fr_f10 looks like. Usage: f10_scan.py <checkout of fr_f10>. Prints only; nothing is kept."""
import collections, glob, os, re, sys
root = sys.argv[1]
files = sorted(glob.glob(os.path.join(root, "**", "*.usfm"), recursive=True))
print("files:", len(files), [os.path.basename(f) for f in files[:3]], "...")
hist = collections.Counter()
forms = collections.Counter()
for f in files:
    t = open(f, encoding="utf-8").read()
    hist.update(re.findall(r"\\\+?([a-z]+\d*-?[se]?)\*?", t))
    for m in re.findall(r"\\w [^\\]*\\w\*", t):
        forms[re.sub(r"[^|=\"\s\w-]", "", re.sub(r"[^\W\d_]+", "a", m))[:60]] += 1
print("markers:", hist.most_common(40))
print("w forms:", forms.most_common(15))
def show(book, lo, hi):
    f = [x for x in files if book in os.path.basename(x).lower()]
    if not f:
        print("no file for", book); return
    t = open(f[0], encoding="utf-8").read()
    print("=====", os.path.basename(f[0]), "len", len(t))
    i = t.find("\\c 1"); print(repr(t[:300]))
    print(repr(t[i:i + 1500]))
show("jud", 1, 3)
show("41-mat", 1, 3) if any("41-mat" in os.path.basename(x).lower() for x in files) else show("mat", 1, 3)
for f in files:
    t = open(f, encoding="utf-8").read()
    for pat in (r"\\k[ -]", r"\\zaln", r"\\\+w ", r"\\w [^\\]*\\w\*[:!?]", r"\\w [^\\]*\\w\*'", r"\\w \|"):
        ms = re.findall(".{0,60}" + pat + ".{0,60}", t)
        if ms:
            print(os.path.basename(f), pat, len(ms), repr(ms[0]))
