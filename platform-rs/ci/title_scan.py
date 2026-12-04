#!/usr/bin/env python3
"""Throwaway evidence job (doc-rs-l10n-draft-round, part 3): does a resource repository's CONTENT carry a local title for the resource type?

Same sample as the manifest scan (36 sample languages plus nl; every non-Bible repository of the live Primary catalog for them, one repository per language and Bible
type). For each repository: a blobless shallow clone, the file list, and the few files that could hold a title: every `title.txt` (front/ or the root first), the first
heading of `front/intro.*`, root `intro.md`, `README.md`, and of the first one-level `<dir>/intro.md` / `<dir>/front/intro.md`. One JSON line each. Nothing is committed.
Usage: title_scan.py OUT.jsonl
"""
import json, os, re, subprocess, sys, tempfile, urllib.request
from concurrent.futures import ThreadPoolExecutor

API = os.environ.get("DATA_API_URL", "https://api.bibleineverylanguage.org/v1/graphql")
Q = '\nquery MyQuery {\n  git_repo(\n    where: {content: {wa_content_metadata: {status: {_eq: "Primary"}}}}\n  ) {\n    repo_url\n    content {\n      resource_type\n      language {\n        english_name\n        ietf_code\n        national_name\n        direction\n      }\n    }\n  }\n}\n    '
SAMPLE = set("nl ne es-419 fr pt-br id sw hi gu ru en ceb tl tpi vi bg am arb bn ha ilo km kn lo ml mr my or pa plt ta te th ur-deva as".split())
BIBLE = {"reg", "ulb", "udb"}


def catalog():
    req = urllib.request.Request(API, data=json.dumps({"query": Q}).encode(), headers={"content-type": "application/json", "user-agent": "wa-doc", "x-requested-with": "WA-Tool-Doc"})
    rows = json.load(urllib.request.urlopen(req, timeout=60))["data"]["git_repo"]
    print("catalog: live,", len(rows), "rows", file=sys.stderr)
    return rows


def pick(rows):
    out, seen = [], set()
    for r in rows:
        c = r.get("content") or {}
        if not c.get("language"):
            continue
        t, l = c.get("resource_type"), c["language"]["ietf_code"]
        if l not in SAMPLE:
            continue
        if t in BIBLE:
            if (l, t) in seen:
                continue
            seen.add((l, t))
        out.append((l, t, r["repo_url"]))
    return out


def heading(text):
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("#"):
            return s.lstrip("#").strip()[:160]
        if s:
            return "(no heading; first line) " + s[:160]
    return ""


def show(d, path, limit=4000):
    r = subprocess.run(["git", "-C", d, "show", "HEAD:" + path], capture_output=True, timeout=120)
    return r.stdout.decode("utf-8", "replace")[:limit]


def scan(item):
    lang, typ, url = item
    rec = {"lang": lang, "type": typ, "url": url}
    d = tempfile.mkdtemp()
    try:
        c = subprocess.run(["git", "clone", "--depth=1", "--filter=blob:none", "--no-checkout", "--quiet", url, d], capture_output=True, text=True, timeout=180)
        if c.returncode:
            rec["error"] = c.stderr.strip()[-200:]
            return rec
        names = [n for n in subprocess.run(["git", "-C", d, "ls-tree", "-r", "--name-only", "HEAD"], capture_output=True, text=True).stdout.split("\n") if n]
        rec["files"] = len(names)
        titles = [n for n in names if n.split("/")[-1].lower() == "title.txt"]
        titles.sort(key=lambda n: (0 if (n == "title.txt" or n.endswith("front/title.txt")) else 1, n.count("/"), n))
        rec["title_txt_count"] = len(titles)
        rec["title_txt_front_or_root"] = [n for n in titles if n == "title.txt" or n.endswith("front/title.txt")][:6]
        rec["title_txt"] = [{"path": n, "text": show(d, n, 300).strip()[:160]} for n in titles[:4]]
        intros = [n for n in names if re.search(r"(^|/)front/intro\.(md|txt)$", n)]
        root = [n for n in names if n in ("intro.md", "README.md", "readme.md", "LICENSE.md")][:3]
        onelevel = [n for n in names if re.fullmatch(r"[^/]+/intro\.md", n)][:2]
        rec["front_intro_count"] = len(intros)
        rec["intros"] = [{"path": n, "heading": heading(show(d, n))} for n in (intros[:3] + root + onelevel)[:6]]
        rec["top_level"] = sorted({n.split("/")[0] for n in names})[:15]
    except Exception as e:
        rec["error"] = repr(e)[:200]
    return rec


if __name__ == "__main__":
    items = pick(catalog())
    print("repositories to scan:", len(items), file=sys.stderr)
    with ThreadPoolExecutor(6) as ex, open(sys.argv[1], "w") as f:
        f.write(json.dumps({"scanned": len(items)}) + "\n")
        for rec in ex.map(scan, items):
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
