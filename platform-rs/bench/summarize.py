#!/usr/bin/env python3
"""Print the cases of one or more bench output directories as Markdown tables (stdlib only).

    python3 bench/summarize.py ci-out [more dirs...]            one row per case
    python3 bench/summarize.py --raw ci-out                     the same, with the container end states and the kernel log lines of each case
"""

from __future__ import annotations

import json
import os
import sys


def load(d: str) -> list[dict[str, object]]:
    p = os.path.join(d, "results.jsonl")
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def g(d: object, *path: str) -> object:
    for k in path:
        if not isinstance(d, dict):
            return None
        d = d.get(k)
    return d


def fmt(v: object) -> str:
    if v is None:
        return ""
    if isinstance(v, float):
        return f"{v:.1f}" if abs(v) >= 10 else f"{v:.2f}"
    return str(v)


def main() -> int:
    raw = "--raw" in sys.argv
    dirs = [a for a in sys.argv[1:] if not a.startswith("--")]
    for d in dirs:
        rows = load(d)
        print(f"### {d}\n")
        print("| case | outcome | latency s | out MB | paragraphs | worker peak MB (cgroup) | worker peak CPU % | api peak MB | oom kills | restarts | biggest rw anon mapping RSS MB |")
        print("|---|---|---|---|---|---|---|---|---|---|---|")
        for r in rows:
            name = str(r.get("case"))
            if r.get("skipped"):
                print(f"| {name} | skipped: {r['skipped']} | | | | | | | | | |")
                continue
            if "usage" not in r:
                continue
            res = r.get("result")
            outcome = g(res, "outcome")
            lat = g(res, "latency_s") or g(res, "wall_s")
            if isinstance(res, dict) and "level" in res:
                lat = g(res, "latency_pooled", "p50")
                outcome = f"{outcome}; p95 {g(res, 'latency_pooled', 'p95')}; {g(res, 'throughput_per_s', 'median')}/s"
            nbytes = g(res, "bytes")
            out_mb = round(float(nbytes) / 1048576, 1) if isinstance(nbytes, (int, float)) else ""
            w = g(r, "usage", "worker")
            a = g(r, "usage", "api")
            oom = g(w, "oom_kill_events")
            rc = g(r, "containers", "worker", "restart_count")
            print(
                f"| {name} | {fmt(outcome)} | {fmt(lat)} | {out_mb} | {fmt(g(res, 'paragraphs'))} | {fmt(g(w, 'cgroup_memory_peak_mb'))} ({fmt(g(w, 'peak_mem_current_mb'))}) | "
                f"{fmt(g(w, 'peak_cpu_pct'))} | {fmt(g(a, 'cgroup_memory_peak_mb'))} | {fmt(oom)} | {fmt(rc)} | {fmt(g(w, 'largest_rw_anon_mapping_rss_peak_mb') or g(w, 'largest_rw_anon_mapping_rss_at_peak_mb'))} |"
            )
            if raw:
                print(f"|  | containers {json.dumps(r.get('containers'))} dmesg {json.dumps(r.get('dmesg_oom'))} | | | | | | | | | |")
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
