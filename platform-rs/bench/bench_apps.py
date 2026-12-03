#!/usr/bin/env python3
"""Timing of the two app kinds, STET and Passages, on the Rust stack and on DOC's own FastAPI + Celery stack, over the same requests (stage 8; marker [bench]).

    python3 bench/bench_apps.py --rs-api http://localhost:5005 --py-api http://localhost:15005 --out ci-out/bench-apps [--rs-worker NAME --py-worker NAME]

Each stack in turn (so they never compete for the runner's CPUs), each app in turn, the same sequence of requests (bodies from `ci/loadgen.py`):
  cold      the first request of a language pair: the repositories are cloned (the Rust stack and DOC's Python both clone from the content server);
  cold2     the first request of a second pair (tpi), cloned as well;
  warm      three other documents of the cloned pairs (a different key, no clone): what a user waits for on a running service;
  cached    the first request again, three times: the stored document is served again (the same key);
  conc      three (STET) or four (Passages) different documents requested at once: the wall time until the last is done.
A request's time is POST to SUCCESS seen by polling every 0.1 s. Output: <out>/apps.json and a markdown table on stdout. Exit 1 when any request does not end in SUCCESS.
Python standard library only (and `docker` for the container memory, when the container names are given); no typing.Any.
"""

from __future__ import annotations

import argparse
import json
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "ci"))
import loadgen as lg  # noqa: E402  (the request bodies and the HTTP call)

Json = dict[str, object]

# the order of the variants of each app (indexes into loadgen's bodies): the first of each pair is a cold one
PLAN = {
    "stet": {"cold": [0], "cold2": [4], "warm": [1, 2, 3], "cached": [0, 0, 0], "conc": [5, 6, 7]},
    "passages": {"cold": [0], "cold2": [5], "warm": [1, 2, 3], "cached": [0, 0, 0], "conc": [4, 6, 7, 8]},
}


def one(api: str, kind: str, variant: int, timeout: float) -> Json:
    """One document: POST, then poll the app's status route every 0.1 s until it ends."""
    t0 = time.time()
    status, payload = lg.call(api + lg.PATH[kind], lg.body(kind, variant))
    if status != 200 or not isinstance(payload, dict) or not isinstance(payload.get("task_id"), str):
        return {"variant": variant, "state": f"POST_{status}", "seconds": round(time.time() - t0, 3)}
    task = str(payload["task_id"])
    state, result = "TIMEOUT", None
    while time.time() - t0 < timeout:
        state, result = lg.state_of(api, task, lg.STATUS_PREFIX[kind])
        if state in ("SUCCESS", "FAILURE"):
            break
        time.sleep(0.1)
    return {"variant": variant, "state": state, "seconds": round(time.time() - t0, 3), "result": result if isinstance(result, str) else None}


def memory(container: str) -> str:
    if not container:
        return ""
    p = subprocess.run(["docker", "stats", "--no-stream", "--format", "{{.MemUsage}}", container], capture_output=True, text=True, timeout=60, check=False)
    return p.stdout.strip()


def run_stack(name: str, api: str, worker: str, timeout: float) -> Json:
    out: Json = {"stack": name, "apps": {}}
    for kind, plan in PLAN.items():
        rec: dict[str, object] = {}
        for phase in ("cold", "cold2", "warm", "cached"):
            rec[phase] = [one(api, kind, v, timeout) for v in plan[phase]]
        t0 = time.time()
        results: list[Json] = [{} for _ in plan["conc"]]

        def go(i: int, kind: str = kind, results: list[Json] = results, conc: list[int] = plan["conc"]) -> None:
            results[i] = one(api, kind, conc[i], timeout)

        threads = [threading.Thread(target=go, args=(i,)) for i in range(len(plan["conc"]))]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        rec["conc"] = results
        rec["conc_wall_s"] = round(time.time() - t0, 3)
        out["apps"][kind] = rec  # type: ignore[index]
    out["worker_memory_after"] = memory(worker)
    return out


def median(rows: object) -> float | None:
    xs = [float(r["seconds"]) for r in rows if isinstance(r, dict) and r.get("state") == "SUCCESS"]  # type: ignore[union-attr,arg-type]
    return round(statistics.median(xs), 2) if xs else None


def failures(stack: Json) -> list[str]:
    bad: list[str] = []
    for kind, rec in stack["apps"].items():  # type: ignore[union-attr]
        for phase, rows in rec.items():
            if isinstance(rows, list):
                bad += [f"{stack['stack']} {kind} {phase} variant {r.get('variant')}: {r.get('state')}" for r in rows if r.get("state") != "SUCCESS"]
    return bad


def table(stacks: list[Json]) -> str:
    lines = ["| app | phase | " + " | ".join(f"{s['stack']} (s)" for s in stacks) + " | Python / Rust |", "|---|---|" + "---|" * (len(stacks) + 1)]
    for kind in PLAN:
        for phase in ("cold", "cold2", "warm", "cached", "conc"):
            cells: list[float | None] = []
            for s in stacks:
                rec = s["apps"][kind]  # type: ignore[index]
                cells.append(rec["conc_wall_s"] if phase == "conc" else median(rec[phase]))
            ratio = f"{cells[1] / cells[0]:.1f}x" if len(cells) == 2 and cells[0] and cells[1] else ""
            label = {"cold": "first request of a pair (clones)", "cold2": "first request of the second pair (clones)", "warm": "median of 3 new documents", "cached": "median of 3 repeats (cached)", "conc": f"{len(PLAN[kind]['conc'])} at once, wall time"}[phase]
            lines.append(f"| {kind} | {label} | " + " | ".join("" if c is None else str(c) for c in cells) + f" | {ratio} |")
    return "\n".join(lines)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--rs-api", required=True)
    ap.add_argument("--py-api", required=True)
    ap.add_argument("--rs-worker", default="", help="container of the Rust apps worker, for its memory at the end")
    ap.add_argument("--py-worker", default="", help="container of DOC's Celery worker")
    ap.add_argument("--out", default="ci-out/bench-apps")
    ap.add_argument("--timeout", type=float, default=900)
    a = ap.parse_args()
    stacks = [run_stack("Rust", a.rs_api.rstrip("/"), a.rs_worker, a.timeout), run_stack("Python", a.py_api.rstrip("/"), a.py_worker, a.timeout)]
    Path(a.out).mkdir(parents=True, exist_ok=True)
    (Path(a.out) / "apps.json").write_text(json.dumps(stacks, indent=2), encoding="utf-8")
    print(table(stacks))
    for s in stacks:
        print(f"memory after, {s['stack']}: {s['worker_memory_after']}")
    bad = [f for s in stacks for f in failures(s)]
    for f in bad:
        print("FAIL", f)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
