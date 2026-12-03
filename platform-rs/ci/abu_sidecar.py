"""CI-only, run INSIDE DOC's Python worker (`python3 - USFM < abu_sidecar.py`): asks DOC's dotnet USFM sidecar to convert variants of the abu 1 Thessalonians chapter 1 file and
prints what it answers, to tell a chapter the sidecar cannot parse from a place it cannot write to."""

import os
import sys

import requests

src = sys.argv[1]
directory = os.path.dirname(src)
with open(src, encoding="utf-8") as f:
    text = f.read()
cases = {
    "control": "\\c 1\n\\p\n\\v 1 Test text.\n",
    "from-v2": "\\c 1\n" + text[text.index("\\v 2"):],
    "with-p-first": "\\c 1\n\\p\n" + text[len("\\c 1\n"):],
}
for name, body in cases.items():
    inp, out = os.path.join(directory, f"abu_diag_{name}.usfm"), os.path.join(directory, f"abu_diag_{name}.html")
    with open(inp, "w", encoding="utf-8") as f:
        f.write(body)
    r = requests.post("http://usfmparserapi:80/api/converter/convert", json={"InputFile": inp, "OutputFile": out})
    print("sidecar", name, r.status_code, r.text[:60], "html bytes:", os.path.getsize(out) if os.path.exists(out) else "none")
