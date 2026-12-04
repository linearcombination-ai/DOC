#!/usr/bin/env python3
"""Throwaway evidence job: what do the resource repositories' manifests say?

Fetches the live Primary catalog (the query DOC uses; falls back to the committed resources.json snapshot), picks every repository of a help/dictionary
type (tn, tq, tw, bc, ...) plus, for a sample of languages, one repository of each Bible type, reads only manifest.yaml of each (blobless shallow clone),
and writes one JSON line per repository: language, type, url, manifest found, identifier, title, subject, language title. Nothing is committed.
Usage: manifest_scan.py OUT.jsonl
"""
import json, os, subprocess, sys, tempfile, urllib.request
from concurrent.futures import ThreadPoolExecutor
import yaml

API = os.environ.get("DATA_API_URL", "https://api.bibleineverylanguage.org/v1/graphql")
Q = '\nquery MyQuery {\n  git_repo(\n    where: {content: {wa_content_metadata: {status: {_eq: "Primary"}}}}\n  ) {\n    repo_url\n    content {\n      resource_type\n      language {\n        english_name\n        ietf_code\n        national_name\n        direction\n      }\n    }\n  }\n}\n    '
SAMPLE = set("nl ne es-419 fr pt-br id sw hi gu ru en ceb tl tpi vi bg am arb bn ha ilo km kn lo ml mr my or pa plt ta te th ur-deva as".split())
BIBLE = {"reg", "ulb", "udb"}


def catalog():
    try:
        req = urllib.request.Request(API, data=json.dumps({"query": Q}).encode(), headers={"content-type": "application/json", "user-agent": "wa-doc", "x-requested-with": "WA-Tool-Doc"})
        rows = json.load(urllib.request.urlopen(req, timeout=60))["data"]["git_repo"]
        print("catalog: live,", len(rows), "rows", file=sys.stderr)
        return rows, "live"
    except Exception as e:
        print("catalog: live failed (%s); using resources.json" % e, file=sys.stderr)
        return json.load(open(os.path.join(os.path.dirname(__file__), "..", "..", "resources.json")))["git_repo"], "snapshot"


def pick(rows):
    out, seen = [], set()
    for r in rows:
        c = r.get("content") or {}
        if not c.get("language"):
            continue
        t, l = c.get("resource_type"), c["language"]["ietf_code"]
        if t in BIBLE:
            if l not in SAMPLE or (l, t) in seen:
                continue
            seen.add((l, t))
        out.append((l, t, r["repo_url"]))
    return out


def scan(item):
    lang, typ, url = item
    rec = {"lang": lang, "type": typ, "url": url, "manifest": False}
    d = tempfile.mkdtemp()
    try:
        c = subprocess.run(["git", "clone", "--depth=1", "--filter=blob:none", "--no-checkout", "--quiet", url, d], capture_output=True, text=True, timeout=120)
        if c.returncode:
            rec["error"] = c.stderr.strip()[-200:]
            return rec
        names = subprocess.run(["git", "-C", d, "ls-tree", "-r", "--name-only", "HEAD"], capture_output=True, text=True).stdout.split("\n")
        rec["has_usfm"] = any(n.endswith(".usfm") for n in names)
        m = [n for n in names if n.split("/")[-1] in ("manifest.yaml", "manifest.json")]
        if not m:
            return rec
        m.sort(key=lambda n: n.count("/"))
        raw = subprocess.run(["git", "-C", d, "show", "HEAD:" + m[0]], capture_output=True, text=True, timeout=120).stdout
        data = yaml.safe_load(raw) or {}
        dc = data.get("dublin_core") or {}
        lg = dc.get("language") or {}
        rec.update(manifest=True, path=m[0], identifier=dc.get("identifier"), title=dc.get("title"), subject=dc.get("subject"), mtype=dc.get("type"), lang_identifier=lg.get("identifier"), lang_title=lg.get("title"),
                   projects=len(data.get("projects") or []))
    except Exception as e:
        rec["error"] = repr(e)[:200]
    return rec


if __name__ == "__main__":
    rows, src = catalog()
    items = pick(rows)
    print("repositories to scan:", len(items), file=sys.stderr)
    with ThreadPoolExecutor(8) as ex, open(sys.argv[1], "w") as f:
        f.write(json.dumps({"catalog": src, "rows": len(rows), "scanned": len(items)}) + "\n")
        for rec in ex.map(scan, items):
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
