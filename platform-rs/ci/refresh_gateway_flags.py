"""Write (or with --check, verify) `crates/doc-l10n/catalog/gateway_flags.json`: the languages the API itself flags as gateways, at a date.

Source: the Hasura service DOC uses, `https://api.bibleineverylanguage.org/v1/graphql`, `language.wa_language_metadata.is_gateway` (read only, no login). The flag is a Boolean on
each language; the API does not say who sets it or when, so the file is **dated** and a refresh is a decision (`gen_gateways.py --check` and the resolver's tests say what moves).
`catalog/gateway_flags.json` is the *set* of the gateway-language resolver (`doc_l10n::resolve_gateway`): 37 flagged languages on 2026-12-05, English among them (the source);
the 36 others are the languages the round drafts words for.

It also writes, from a second request of the same polite kind, the list of languages that have **content** in DOC's own sense (at least one `Primary` content row with a git
repository, the filter of `resource_lookup.fetch_source_data`): `crates/doc-l10n/tests/fixtures/gateway_flags/primary_content_languages.json`. Nothing at run time reads it; the
resolver's regression test counts the outcomes over exactly the languages that have content, which is how the gateway scout's table (section 2.4) was counted.

Two ways to give it the responses, both producing the same bytes for the same responses:

* `--flags-response FILE --content-response FILE`: saved GraphQL responses (what CI and the tests use: **CI never calls the live API**; the saved responses are committed beside the
  expected files in `crates/doc-l10n/tests/fixtures/gateway_flags/`).
* `--live`: ask the API, **two requests** with a pause between them (`curl`: the API's front door refuses Python's default client), and save the raw responses where
  `--save-responses` says (default: the fixture directory), so the next run can be offline.

`--date YYYY-MM-DD` (the day the responses were read) is required; the date is never taken from the clock. `--check` writes nothing and fails when either committed file is not what the
responses give. A response with `errors`, a flagged language twice, a code that is empty, or a direction that is not `ltr` or `rtl` stops the run: nothing is written half-checked.

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FLAGS_OUT = ROOT / "crates" / "doc-l10n" / "catalog" / "gateway_flags.json"
FIXTURES = ROOT / "crates" / "doc-l10n" / "tests" / "fixtures" / "gateway_flags"
CONTENT_OUT = FIXTURES / "primary_content_languages.json"
URL = "https://api.bibleineverylanguage.org/v1/graphql"
FLAGS_QUERY = (
    "query{ language(where:{wa_language_metadata:{is_gateway:{_eq:true}}},order_by:{ietf_code:asc}){"
    " ietf_code english_name national_name direction wa_language_metadata{is_gateway} } }"
)
CONTENT_QUERY = (
    'query{ language(where:{contents:{wa_content_metadata:{status:{_eq:"Primary"}},git_repo:{repo_url:{_is_null:false}}}},order_by:{ietf_code:asc}){ ietf_code } }'
)
NOTE = (
    "The API's own gateway flag (a Boolean on each language; the API does not say who sets it or when). This is the SET of the gateway-language resolver, "
    "doc_l10n::resolve_gateway. `en` is the source language: the languages to draft words for are the flagged ones other than `en`. "
    "Written by platform-rs/ci/refresh_gateway_flags.py; CI never calls the API."
)
DEFINITION = (
    "languages that have at least one content row with status Primary and a git repository (DOC's own definition of `has content`, resource_lookup.fetch_source_data); "
    "used only by the resolver's regression test, never at run time"
)


def as_dict(value: object, what: str) -> dict[str, object]:
    if not isinstance(value, dict):
        raise SystemExit(f"{what}: not an object")
    return {str(k): v for k, v in value.items()}


def as_list(value: object, what: str) -> list[object]:
    if not isinstance(value, list):
        raise SystemExit(f"{what}: not a list")
    return list(value)


def as_str(value: object, what: str) -> str:
    if not isinstance(value, str) or value == "":
        raise SystemExit(f"{what}: not a non-empty string")
    return value


def language_rows(body: object, what: str) -> list[object]:
    """The `language` rows of one GraphQL response body; an `errors` entry or a missing table is a stop."""
    top = as_dict(body, what)
    if "errors" in top:
        raise SystemExit(f"{what}: the API answered with errors: {top['errors']}")
    data = as_dict(top.get("data"), f"{what}: data")
    return as_list(data.get("language"), f"{what}: data.language")


def flags(rows: list[object]) -> dict[str, dict[str, str]]:
    """`code -> {english_name, national_name, direction}` for the languages the API flags as gateways, in code order."""
    out: dict[str, dict[str, str]] = {}
    for i, raw in enumerate(rows):
        row = as_dict(raw, f"flag row {i}")
        code = as_str(row.get("ietf_code"), f"flag row {i}: ietf_code")
        meta = as_dict(row.get("wa_language_metadata"), f"flag row {i} ({code}): wa_language_metadata")
        if meta.get("is_gateway") is not True:
            raise SystemExit(f"flag row {i} ({code}): is_gateway is not true")
        if code in out:
            raise SystemExit(f"flag row {i}: {code!r} is listed twice")
        direction = as_str(row.get("direction"), f"flag row {i} ({code}): direction")
        if direction not in ("ltr", "rtl"):
            raise SystemExit(f"flag row {i} ({code}): direction {direction!r} is neither ltr nor rtl")
        out[code] = {
            "english_name": as_str(row.get("english_name"), f"flag row {i} ({code}): english_name"),
            "national_name": as_str(row.get("national_name"), f"flag row {i} ({code}): national_name"),
            "direction": direction,
        }
    if not out:
        raise SystemExit("the API flags no language as a gateway: refusing to write an empty set")
    return dict(sorted(out.items()))


def content_languages(rows: list[object]) -> list[str]:
    codes: list[str] = []
    for i, raw in enumerate(rows):
        code = as_str(as_dict(raw, f"content row {i}").get("ietf_code"), f"content row {i}: ietf_code")
        codes.append(code)
    if len(set(codes)) != len(codes):
        raise SystemExit("a language is listed twice in the content response")
    if not codes:
        raise SystemExit("the API lists no language with Primary content: refusing to write an empty list")
    return sorted(codes)


def render_flags(found: dict[str, dict[str, str]], date: str) -> str:
    """The snapshot's text: header fields first, then one line per flagged language; always the same bytes for the same input."""
    head = [("_source", f"{URL} (language.wa_language_metadata.is_gateway; read only, no login)"), ("_query", FLAGS_QUERY), ("_date", date), ("_note", NOTE)]
    lines = ["{"]
    for key, value in head:
        lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    lines.append(f'  "_flagged": {len(found)},')
    lines.append('  "flags": {')
    items = list(found.items())
    for i, (code, info) in enumerate(items):
        comma = "," if i + 1 < len(items) else ""
        lines.append(f"    {json.dumps(code, ensure_ascii=False)}: {json.dumps(info, ensure_ascii=False)}{comma}")
    lines.append("  }")
    lines.append("}")
    return "\n".join(lines) + "\n"


def render_content(codes: list[str], date: str) -> str:
    lines = ["{"]
    for key, value in (("_source", f"{URL} (language.contents, status Primary, git_repo set; read only, no login)"), ("_query", CONTENT_QUERY), ("_date", date), ("_definition", DEFINITION)):
        lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    lines.append(f'  "_count": {len(codes)},')
    lines.append('  "languages": [')
    for i, code in enumerate(codes):
        lines.append(f"    {json.dumps(code, ensure_ascii=False)}{',' if i + 1 < len(codes) else ''}")
    lines.append("  ]")
    lines.append("}")
    return "\n".join(lines) + "\n"


def ask(query: str) -> str:
    """One request to the live API (curl); the raw response text."""
    done = subprocess.run(
        ["curl", "-sS", "--fail", "-m", "180", "-H", "content-type: application/json", "-H", "User-Agent: doc-l10n-gateway-flags/1.0 (read-only snapshot, platform-rs/ci)", "--data", json.dumps({"query": query}), URL],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        raise SystemExit(f"curl failed ({done.returncode}): {done.stderr.strip()}")
    return done.stdout


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0] if __doc__ else "")
    src = ap.add_mutually_exclusive_group(required=True)
    src.add_argument("--live", action="store_true", help="ask the live API, two requests (never in CI)")
    src.add_argument("--flags-response", type=Path, help="saved GraphQL response of the flag query (with --content-response)")
    ap.add_argument("--content-response", type=Path, help="saved GraphQL response of the content query")
    ap.add_argument("--date", required=True, help="YYYY-MM-DD, the day the responses were read (never taken from the clock)")
    ap.add_argument("--out", type=Path, default=FLAGS_OUT, help="the flag snapshot (default: the catalog file)")
    ap.add_argument("--content-out", type=Path, default=CONTENT_OUT, help="the content-language list (default: the test fixture)")
    ap.add_argument("--save-responses", type=Path, default=FIXTURES, help="with --live: where the raw responses are saved (flags_response.json, content_response.json)")
    ap.add_argument("--check", action="store_true", help="write nothing; fail if --out or --content-out is not what the responses give")
    args = ap.parse_args(argv)
    if len(args.date) != 10 or args.date[4] != "-" or args.date[7] != "-" or not (args.date[:4] + args.date[5:7] + args.date[8:]).isdigit():
        raise SystemExit("--date must be YYYY-MM-DD")
    if args.live:
        if args.check:
            raise SystemExit("--check works on saved responses, not on the live API")
        flags_text = ask(FLAGS_QUERY)
        time.sleep(2)
        content_text = ask(CONTENT_QUERY)
        args.save_responses.mkdir(parents=True, exist_ok=True)
        (args.save_responses / "flags_response.json").write_text(flags_text, encoding="utf-8")
        (args.save_responses / "content_response.json").write_text(content_text, encoding="utf-8")
    else:
        if args.content_response is None:
            raise SystemExit("--flags-response needs --content-response")
        flags_text = args.flags_response.read_text(encoding="utf-8")
        content_text = args.content_response.read_text(encoding="utf-8")
    found = flags(language_rows(json.loads(flags_text), "flag response"))
    codes = content_languages(language_rows(json.loads(content_text), "content response"))
    want = [(args.out, render_flags(found, args.date)), (args.content_out, render_content(codes, args.date))]
    if args.check:
        bad = 0
        for path, text in want:
            have = path.read_text(encoding="utf-8") if path.exists() else ""
            if have != text:
                print(f"{path}: is not what these responses give", file=sys.stderr)
                bad += 1
        if bad == 0:
            print(f"up to date: {len(found)} flagged languages, {len(codes)} languages with Primary content")
        return 1 if bad else 0
    for path, text in want:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        print(f"wrote {path}")
    print(f"{len(found)} flagged languages, {len(codes)} languages with Primary content")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
