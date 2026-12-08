#!/usr/bin/env python3
"""DOC shell benchmark harness. ONE file, identical on exp/platform-ts and exp/platform-rs; it drives a running docker compose stack of either build
over DOC's public HTTP API only (nothing in either shell is touched) and samples the containers from the host (cgroup v2 files and /proc), so the same
code measures both. Python standard library only.

    python3 bench/bench.py <group> --compose-dir platform-ts --worker-mem-var WORKER_MEM_LIMIT --out ci-out [--budget-min 26]

Groups (each is one CI job of at most 30 minutes; a group stops starting new cases when its budget is used and records what it skipped):
    latency       cold start (x3), Luke ceb+en docx (x3) and PDF through Prince (x3)
    concurrency   1, 4, 12, 24 simultaneous docx requests, 3 waves each (5 for 1): medium documents, then tiny ones; every request a different document
    bible-docx    all 66 books ceb+en docx: at the compose memory limit (x3) and with a raised worker limit (x3)
    bible-conc    four different whole-Bible docx requests at once, with a raised worker limit and at the compose limit
    bible-types   the whole Bible one resource type at a time (where the two builds' documents differ), at the compose limit
    bible-pdf     all 66 books ceb+en as PDF (Prince): at the compose limit (one attempt) and with a raised worker limit (x3)
    nearcap       a docx request of 990 resources, raised worker limit (x3)
    limits        a ladder of growing requests at the compose memory limit until one fails, the failing rung again with a raised limit,
                  and the over-the-cap and over-the-body-size requests
    limits-heavy  1000 resources (the cap) chosen as the heaviest mix (notes, words, commentary first), at the compose limit and raised
    content       small requests by resource type and size: what each build puts in the document (paragraphs, size, findings)
    tw-ladder     the words (tw) alone, 264 / 528 / 792 / 1000 resources with the raised limit, then the 1000 at the compose limit
    ui-max        the catalogue's resource count per language (all 66 books, every type the language has), the largest request the wizard can build with two
                  languages and the largest three-language API request, then the two-language one run at the compose memory limit (docx)

Every case starts from a freshly created stack (containers recreated, output and queue volumes removed, git clones of the content kept), so each
cgroup's own memory.peak is that case's peak and an out-of-memory kill is visible (memory.events oom_kill, docker State.OOMKilled and RestartCount,
the kernel log). A failed or timed-out case is recorded as a finding, never retried. Results: <out>/results.jsonl (one record per case), <out>/env.json,
<out>/series/<case>.jsonl (the samples), <out>/logs/<case>.log (tail of the containers' logs), <out>/plans/*.json (the request lists, with sha256).
"""

from __future__ import annotations

import argparse
import glob
import hashlib
import itertools
import json
import os
import random
import re
import statistics
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
import zipfile

START = time.time()
Json = dict[str, object]

# ----------------------------------------------------------------------------------------------------------------------------------------------
# small helpers
# ----------------------------------------------------------------------------------------------------------------------------------------------


def log(msg: str) -> None:
    print(f"[{time.time() - START:7.1f}s] {msg}", flush=True)


def run(cmd: list[str], cwd: str | None = None, env: dict[str, str] | None = None, timeout: float = 300, check: bool = False) -> subprocess.CompletedProcess[str]:
    try:
        p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout, check=False)
    except subprocess.TimeoutExpired as e:
        p = subprocess.CompletedProcess(cmd, 124, (e.stdout or b"").decode() if isinstance(e.stdout, bytes) else (e.stdout or ""), "timeout")
    if check and p.returncode != 0:
        raise RuntimeError(f"{' '.join(cmd)} failed ({p.returncode}): {p.stderr[-400:]}")
    return p


def pct(xs: list[float], p: float) -> float:
    """Nearest-rank percentile."""
    s = sorted(xs)
    if not s:
        return float("nan")
    k = max(0, min(len(s) - 1, int(-(-p / 100 * len(s) // 1)) - 1))
    return s[k]


def summarize(xs: list[float]) -> Json:
    if not xs:
        return {"n": 0}
    return {
        "n": len(xs),
        "min": round(min(xs), 3),
        "median": round(statistics.median(xs), 3),
        "mean": round(statistics.fmean(xs), 3),
        "p95": round(pct(xs, 95), 3),
        "max": round(max(xs), 3),
        "spread": round(max(xs) - min(xs), 3),
    }


def http(method: str, url: str, body: object | None = None, timeout: float = 60) -> tuple[int, dict[str, str], bytes]:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(url, data=data, method=method, headers={"content-type": "application/json"} if data is not None else {})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:  # noqa: S310 (a URL given on the command line, http to the stack under test)
            return r.status, {k.lower(): v for k, v in r.headers.items()}, r.read()
    except urllib.error.HTTPError as e:
        return e.code, {k.lower(): v for k, v in e.headers.items()}, e.read()
    except Exception as e:  # noqa: BLE001 (connection refused, reset, timeout: all "no answer")
        return 0, {}, repr(e).encode()


def jloads(b: bytes) -> object:
    try:
        return json.loads(b.decode("utf-8", "replace"))
    except ValueError:
        return None


# ----------------------------------------------------------------------------------------------------------------------------------------------
# the stack: docker compose, started and reset from here
# ----------------------------------------------------------------------------------------------------------------------------------------------


class Stack:
    def __init__(self, a: argparse.Namespace) -> None:
        self.dir = a.compose_dir
        self.api = a.api
        self.services = a.services.split()
        self.mem_var = a.worker_mem_var
        self.env = dict(os.environ)
        self.ids: dict[str, str] = {}
        self.project = ""
        self.cur_mem: str | None = None

    def compose(self, *args: str, timeout: float = 600, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
        return run(["docker", "compose", *args], cwd=self.dir, env=env or self.env, timeout=timeout)

    def project_name(self) -> str:
        if not self.project:
            p = self.compose("config", "--format", "json")
            try:
                self.project = str(json.loads(p.stdout)["name"])
            except (ValueError, KeyError):
                self.project = os.path.basename(os.path.abspath(self.dir))
        return self.project

    def remove_volumes(self, names: list[str]) -> None:
        proj = self.project_name()
        for n in names:
            p = run(["docker", "volume", "ls", "-q", "--filter", f"label=com.docker.compose.project={proj}", "--filter", f"label=com.docker.compose.volume={n}"])
            for v in p.stdout.split():
                run(["docker", "volume", "rm", "-f", v])

    def down(self, assets: bool = False) -> None:
        self.compose("kill", timeout=120)
        self.compose("down", "-t", "2", timeout=180)
        self.remove_volumes(["output", "valkey-data", "work"] + (["assets"] if assets else []))
        self.ids = {}

    def refresh_ids(self) -> None:
        """One `docker ps` for the project's running containers: service -> container id."""
        p = run(["docker", "ps", "--no-trunc", "--filter", f"label=com.docker.compose.project={self.project_name()}", "--format", '{{.Label "com.docker.compose.service"}} {{.ID}}'], timeout=60)
        for line in p.stdout.splitlines():
            parts = line.split()
            if len(parts) == 2 and parts[0] in ("api", "worker", "valkey", "gateway"):
                self.ids[parts[0]] = parts[1]

    def all_healthy(self) -> bool:
        """One `docker inspect` of the four long-running containers: all running, and healthy where they have a health check."""
        if len(self.ids) < 4:
            return False
        p = run(["docker", "inspect", *self.ids.values(), "--format", "{{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{else}}none{{end}}"], timeout=30)
        rows = [ln.split() for ln in p.stdout.splitlines() if ln.strip()]
        return len(rows) == 4 and all(r[0] == "running" and r[1] in ("healthy", "none") for r in rows)

    def inspect(self, svc: str) -> Json:
        cid = self.ids.get(svc, "")
        if not cid:
            return {}
        p = run(["docker", "inspect", cid, "--format", "{{json .State}}|{{.RestartCount}}"], timeout=30)
        if p.returncode != 0 or "|" not in p.stdout:
            return {}
        state, restarts = p.stdout.strip().rsplit("|", 1)
        st = jloads(state.encode())
        d: Json = {"restart_count": int(restarts) if restarts.isdigit() else None}
        if isinstance(st, dict):
            for k in ("Status", "OOMKilled", "ExitCode", "Restarting", "StartedAt", "FinishedAt"):
                d[k] = st.get(k)
            h = st.get("Health")
            d["Health"] = h.get("Status") if isinstance(h, dict) else None
        return d

    def up(self, mem: str | None = None) -> Json:
        """Create the stack and time it: `up -d`, first answer of the gateway, first 200 of the health route, first 200 of the catalogue route, all healthy."""
        env = dict(self.env)
        if mem and self.mem_var:
            env[self.mem_var] = mem
        self.cur_mem = mem
        t0 = time.time()
        p = self.compose("up", "-d", "--no-build", *self.services, timeout=600, env=env)
        t_cmd = time.time() - t0
        out: Json = {"up_cmd_s": round(t_cmd, 2), "up_rc": p.returncode, "worker_mem_override": mem}
        if p.returncode != 0:
            out["up_stderr"] = p.stderr[-600:]
        self.refresh_ids()
        pend = {"first_byte_s", "health_200_s", "catalog_200_s", "all_healthy_s"}
        deadline = t0 + 300
        while pend and time.time() < deadline:
            now = time.time() - t0
            if "first_byte_s" in pend or "health_200_s" in pend:
                code, _, _ = http("GET", self.api + "/health/status", timeout=0.6)
                if code and "first_byte_s" in pend:
                    out["first_byte_s"] = round(now, 2)
                    pend.discard("first_byte_s")
                if code == 200 and "health_200_s" in pend:
                    out["health_200_s"] = round(now, 2)
                    pend.discard("health_200_s")
            if "catalog_200_s" in pend and "health_200_s" not in pend:
                code, _, _ = http("GET", self.api + "/language_codes_and_names", timeout=5)
                if code == 200:
                    out["catalog_200_s"] = round(time.time() - t0, 2)
                    pend.discard("catalog_200_s")
            if "all_healthy_s" in pend and self.all_healthy():
                out["all_healthy_s"] = round(time.time() - t0, 2)
                pend.discard("all_healthy_s")
            time.sleep(0.05)
        self.refresh_ids()
        out["timed_out"] = sorted(pend)
        return out

    def service_names(self) -> list[str]:
        p = self.compose("config", "--services", timeout=60)
        return p.stdout.split()

    def container_ip(self, svc: str) -> str:
        cid = self.ids.get(svc, "")
        p = run(["docker", "inspect", cid, "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}"], timeout=30)
        parts = p.stdout.split()
        return parts[0] if parts else ""

    def cold_start(self, api_port: int, worker_port: int, mem: str | None = None) -> Json:
        """The application's own start, not docker's health-check cadence (10 s): the stack is recreated, valkey (and a one-shot volume-init) first and untimed,
        then api and worker are started with --no-deps and the clock runs until the api answers, has the catalogue, and the worker's health route answers; the
        containers' own addresses are polled (the compose path through the gateway is `up` above)."""
        self.down()
        env = dict(self.env)
        if mem and self.mem_var:
            env[self.mem_var] = mem
        names = self.service_names()
        pre = [n for n in ("valkey", "volume-init") if n in names]
        self.compose("up", "-d", *pre, timeout=300, env=env)
        deadline = time.time() + 120
        while time.time() < deadline:
            self.refresh_ids()
            vid = self.ids.get("valkey")
            if vid:
                p = run(["docker", "inspect", vid, "--format", "{{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{end}}"], timeout=20)
                if p.stdout.split()[:2] == ["running", "healthy"]:
                    break
            time.sleep(0.5)
        if "volume-init" in names:
            time.sleep(2)  # the one-shot chown of the fresh volumes
        t0 = time.time()
        p = self.compose("up", "-d", "--no-deps", "api", "worker", timeout=300, env=env)
        out: Json = {"mode": "cold_start_direct", "up_api_worker_cmd_s": round(time.time() - t0, 2), "up_rc": p.returncode, "worker_mem_override": mem}
        self.refresh_ids()
        api_ip, wk_ip = self.container_ip("api"), self.container_ip("worker")
        out["api_ip"], out["worker_ip"] = bool(api_ip), bool(wk_ip)
        pend = {"api_first_byte_s", "api_health_200_s", "api_catalog_200_s", "worker_health_200_s"}
        while pend and time.time() < t0 + 120:
            now = time.time() - t0
            if api_ip and ("api_first_byte_s" in pend or "api_health_200_s" in pend):
                code, _, _ = http("GET", f"http://{api_ip}:{api_port}/health/status", timeout=0.5)
                if code and "api_first_byte_s" in pend:
                    out["api_first_byte_s"] = round(now, 2)
                    pend.discard("api_first_byte_s")
                if code == 200 and "api_health_200_s" in pend:
                    out["api_health_200_s"] = round(now, 2)
                    pend.discard("api_health_200_s")
            if api_ip and "api_catalog_200_s" in pend and "api_health_200_s" not in pend:
                code, _, _ = http("GET", f"http://{api_ip}:{api_port}/language_codes_and_names", timeout=5)
                if code == 200:
                    out["api_catalog_200_s"] = round(time.time() - t0, 2)
                    pend.discard("api_catalog_200_s")
            if wk_ip and "worker_health_200_s" in pend:
                code, _, _ = http("GET", f"http://{wk_ip}:{worker_port}/health/status", timeout=0.5)
                if code == 200:
                    out["worker_health_200_s"] = round(time.time() - t0, 2)
                    pend.discard("worker_health_200_s")
            time.sleep(0.02)
        out["timed_out"] = sorted(pend)
        t1 = time.time()
        self.compose("up", "-d", "gateway", timeout=300, env=env)
        out["gateway_start_s"] = round(time.time() - t1, 2)
        self.refresh_ids()
        deadline = time.time() + 60
        while time.time() < deadline:
            code, _, _ = http("GET", self.api + "/health/status", timeout=0.5)
            if code == 200:
                out["through_gateway_200_s"] = round(time.time() - t0, 2)
                break
            time.sleep(0.05)
        return out

    def reset(self, mem: str | None = None, assets: bool = False) -> Json:
        self.down(assets=assets)
        return self.up(mem=mem)

    def logs(self, tail: int = 400) -> str:
        p = self.compose("logs", "--no-color", "--timestamps", "--tail", str(tail), timeout=120)
        return p.stdout + p.stderr


# ----------------------------------------------------------------------------------------------------------------------------------------------
# the sampler: cgroup v2 files and /proc of the containers, read from the host
# ----------------------------------------------------------------------------------------------------------------------------------------------


def read_text(path: str) -> str:
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read()
    except OSError:
        return ""


def read_kv(path: str) -> dict[str, int]:
    d: dict[str, int] = {}
    for line in read_text(path).splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[1].lstrip("-").isdigit():
            d[parts[0]] = int(parts[1])
    return d


def find_cgroup(cid: str) -> str:
    for p in (f"/sys/fs/cgroup/system.slice/docker-{cid}.scope", f"/sys/fs/cgroup/docker/{cid}", f"/sys/fs/cgroup/docker-{cid}.scope"):
        if os.path.isdir(p):
            return p
    for p in glob.glob(f"/sys/fs/cgroup/**/*{cid}*", recursive=True):
        if os.path.isdir(p) and os.path.exists(p + "/memory.current"):
            return p
    return ""


def proc_status(pid: int) -> tuple[str, int, int]:
    comm = read_text(f"/proc/{pid}/comm").strip()
    rss = hwm = 0
    for line in read_text(f"/proc/{pid}/status").splitlines():
        if line.startswith("VmRSS:"):
            rss = int(line.split()[1])
        elif line.startswith("VmHWM:"):
            hwm = int(line.split()[1])
    return comm, rss, hwm


def smaps_biggest(pid: int) -> Json:
    """The largest read-write anonymous mapping of a process (for node this is the V8 heap or the wasm linear memory) and the anonymous total."""
    p = run(["sudo", "-n", "cat", f"/proc/{pid}/smaps"], timeout=20)
    if p.returncode != 0:
        return {}
    best = (0, 0, "")
    anon_total = 0
    cur_range, cur_perm, cur_size, cur_file = "", "", 0, ""
    maps: list[tuple[int, int, str]] = []
    for line in p.stdout.splitlines():
        parts = line.split()
        if parts and "-" in parts[0] and len(parts) >= 5 and re.match(r"^[0-9a-f]+-[0-9a-f]+$", parts[0]):
            cur_range, cur_perm = parts[0], parts[1]
            cur_file = parts[5] if len(parts) > 5 else ""
            cur_size = 0
        elif line.startswith("Size:"):
            cur_size = int(parts[1])
        elif line.startswith("Rss:"):
            rss = int(parts[1])
            if cur_perm.startswith("rw") and not cur_file.startswith("/"):
                maps.append((cur_size, rss, cur_range))
                anon_total += rss
                if cur_size > best[0]:
                    best = (cur_size, rss, cur_range)
    maps.sort(reverse=True)
    return {"largest_rw_anon_size_kb": best[0], "largest_rw_anon_rss_kb": best[1], "largest_range": best[2], "rw_anon_rss_total_kb": anon_total, "top3_size_kb": [m[0] for m in maps[:3]]}


class Sampler(threading.Thread):
    def __init__(self, stack: Stack, interval: float = 1.0, smaps_every: float = 3.0) -> None:
        super().__init__(daemon=True)
        self.stack = stack
        self.interval = interval
        self.smaps_every = smaps_every
        self.stop_ev = threading.Event()
        self.samples: list[Json] = []
        self.t0 = time.time()
        self.cg: dict[str, str] = {}
        self.last_smaps = 0.0
        self.final_peak: dict[str, int] = {}
        self.final_events: dict[str, dict[str, int]] = {}
        self.mem_max: dict[str, int | str] = {}

    def cgroup(self, svc: str) -> str:
        cid = self.stack.ids.get(svc, "")
        if not cid:
            return ""
        path = self.cg.get(svc, "")
        if not path or not os.path.isdir(path):
            path = find_cgroup(cid)
            self.cg[svc] = path
        return path

    def one(self) -> Json:
        t = time.time() - self.t0
        rec: Json = {"t": round(t, 2)}
        do_smaps = time.time() - self.last_smaps >= self.smaps_every
        for svc in ("worker", "api", "valkey", "gateway"):
            cg = self.cgroup(svc)
            if not cg:
                continue
            ms = read_kv(cg + "/memory.stat")
            ev = read_kv(cg + "/memory.events")
            cpu = read_kv(cg + "/cpu.stat")
            d: Json = {
                "mem": int(read_text(cg + "/memory.current").strip() or 0),
                "anon": ms.get("anon", 0),
                "file": ms.get("file", 0),
                "cpu_us": cpu.get("usage_usec", 0),
                "oom_kill": ev.get("oom_kill", 0),
                "oom": ev.get("oom", 0),
                "pids": int(read_text(cg + "/pids.current").strip() or 0),
            }
            if svc not in self.mem_max:
                self.mem_max[svc] = read_text(cg + "/memory.max").strip()
            if svc in ("worker", "api"):
                comms: dict[str, list[int]] = {}
                top = (0, 0, "")
                for pid_s in read_text(cg + "/cgroup.procs").split():
                    pid = int(pid_s)
                    comm, rss, hwm = proc_status(pid)
                    c = comms.setdefault(comm, [0, 0])
                    c[0] += rss
                    c[1] = max(c[1], hwm)
                    if rss > top[0]:
                        top = (rss, pid, comm)
                d["procs"] = {k: {"rss_kb": v[0], "hwm_kb": v[1]} for k, v in comms.items()}
                if do_smaps and top[0] > 100 * 1024:
                    sm = smaps_biggest(top[1])
                    if sm:
                        sm["pid"] = top[1]
                        sm["comm"] = top[2]
                        d["smaps"] = sm
            rec[svc] = d
        if do_smaps:
            self.last_smaps = time.time()
        return rec

    def run(self) -> None:
        while not self.stop_ev.is_set():
            t = time.time()
            try:
                self.samples.append(self.one())
            except Exception as e:  # noqa: BLE001 (a sampling failure must never fail a case)
                self.samples.append({"t": round(time.time() - self.t0, 2), "error": repr(e)})
            self.stop_ev.wait(max(0.05, self.interval - (time.time() - t)))

    def finish(self) -> Json:
        """Stop, read each container's own memory.peak and events once more, and summarize the series."""
        self.stop_ev.set()
        self.join(timeout=30)
        for svc in ("worker", "api", "valkey", "gateway"):
            cg = self.cgroup(svc)
            if cg:
                self.final_peak[svc] = int(read_text(cg + "/memory.peak").strip() or 0)
                self.final_events[svc] = read_kv(cg + "/memory.events")
        out: Json = {"samples": len(self.samples), "interval_s": self.interval}
        for svc in ("worker", "api", "valkey", "gateway"):
            rows = [(float(s["t"]), s[svc]) for s in self.samples if isinstance(s.get(svc), dict) and isinstance(s.get("t"), (int, float))]  # type: ignore[arg-type]
            if not rows:
                continue
            mem = [int(r[1]["mem"]) for r in rows]  # type: ignore[index, call-overload]
            anon = [int(r[1]["anon"]) for r in rows]  # type: ignore[index, call-overload]
            cpu_pcts: list[float] = []
            for (ta, a), (tb, b) in zip(rows, rows[1:]):
                dt = tb - ta
                if dt >= 0.4:
                    cpu_pcts.append(100.0 * (int(b["cpu_us"]) - int(a["cpu_us"])) / 1e6 / dt)  # type: ignore[index, call-overload]
            s_out: Json = {
                "peak_mem_current_mb": round(max(mem) / 1048576, 1),
                "peak_anon_mb": round(max(anon) / 1048576, 1),
                "cgroup_memory_peak_mb": round(self.final_peak.get(svc, 0) / 1048576, 1),
                "memory_max": self.mem_max.get(svc),
                "peak_cpu_pct": round(max(cpu_pcts), 1) if cpu_pcts else None,
                "mean_cpu_pct": round(statistics.fmean(cpu_pcts), 1) if cpu_pcts else None,
                "cpu_seconds": round((int(rows[-1][1]["cpu_us"]) - int(rows[0][1]["cpu_us"])) / 1e6, 2),  # type: ignore[index, call-overload]
                "peak_pids": max(int(r[1]["pids"]) for r in rows),  # type: ignore[index, call-overload]
                "oom_kill_events": self.final_events.get(svc, {}).get("oom_kill", 0),
                "max_oom_kill_seen": max(int(r[1]["oom_kill"]) for r in rows),  # type: ignore[index, call-overload]
            }
            if svc in ("worker", "api"):
                peak_by_comm: dict[str, int] = {}
                hwm_by_comm: dict[str, int] = {}
                for s in self.samples:
                    d = s.get(svc)
                    if isinstance(d, dict) and isinstance(d.get("procs"), dict):
                        for comm, v in d["procs"].items():  # type: ignore[union-attr]
                            peak_by_comm[comm] = max(peak_by_comm.get(comm, 0), int(v["rss_kb"]))
                            hwm_by_comm[comm] = max(hwm_by_comm.get(comm, 0), int(v["hwm_kb"]))
                s_out["peak_rss_mb_by_process"] = {k: round(v / 1024, 1) for k, v in sorted(peak_by_comm.items(), key=lambda kv: -kv[1])[:6]}
                s_out["vmhwm_mb_by_process"] = {k: round(v / 1024, 1) for k, v in sorted(hwm_by_comm.items(), key=lambda kv: -kv[1])[:6]}
                sm_rows = [s[svc]["smaps"] for s in self.samples if isinstance(s.get(svc), dict) and isinstance(s[svc].get("smaps"), dict)]  # type: ignore[union-attr, index]
                if sm_rows:
                    big = max(sm_rows, key=lambda m: int(m.get("largest_rw_anon_rss_kb", 0)))  # type: ignore[call-overload]
                    s_out["largest_rw_anon_mapping_rss_peak_mb"] = round(int(big["largest_rw_anon_rss_kb"]) / 1024, 1)  # type: ignore[call-overload]
                    s_out["largest_rw_anon_mapping_size_at_that_sample_mb"] = round(int(big["largest_rw_anon_size_kb"]) / 1024, 1)  # type: ignore[call-overload]
                    s_out["largest_rw_anon_mapping_size_peak_mb"] = round(max(int(m.get("largest_rw_anon_size_kb", 0)) for m in sm_rows) / 1024, 1)  # type: ignore[call-overload]
                    s_out["largest_mapping_process"] = big.get("comm")
                    s_out["smaps_samples"] = len(sm_rows)
            out[svc] = s_out
        return out


# ----------------------------------------------------------------------------------------------------------------------------------------------
# requests: build, submit, wait, fetch and check
# ----------------------------------------------------------------------------------------------------------------------------------------------

Req = dict[str, str]


def body_of(reqs: list[Req], kind: str, key_toggle: bool = False, limit_words: bool = True) -> Json:
    b: Json = {
        "email_address": None,
        "assembly_strategy_kind": "lbo",
        "assembly_layout_kind": "1c",
        "show_bc_chapter_commentary": not key_toggle,
        "generate_pdf": kind == "pdf",
        "generate_epub": False,
        "generate_docx": kind == "docx",
        "limit_words": limit_words,
        "document_request_source": "test",
        "resource_requests": reqs,
    }
    if kind == "pdf":
        b["use_prince"] = True
    return b


def path_of(kind: str) -> str:
    return "/documents_docx" if kind == "docx" else "/documents"


def digest(obj: object) -> str:
    return hashlib.sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def count_in_zip_member(zf: zipfile.ZipFile, name: str, patterns: dict[str, bytes]) -> tuple[dict[str, int], bytes]:
    """Count byte patterns in a zip member without holding it in memory; also returns the last 64 bytes."""
    counts = {k: 0 for k in patterns}
    carry = {k: b"" for k in patterns}
    tail = b""
    with zf.open(name) as f:
        while True:
            chunk = f.read(8 * 1024 * 1024)
            if not chunk:
                break
            tail = (tail + chunk)[-64:]
            for k, pat in patterns.items():
                buf = carry[k] + chunk
                counts[k] += buf.count(pat)
                carry[k] = buf[-(len(pat) - 1) :] if len(pat) > 1 else b""
    return counts, tail


def docx_stats(path: str) -> Json:
    try:
        with zipfile.ZipFile(path) as zf:
            names = zf.namelist()
            info = zf.getinfo("word/document.xml")
            c, tail = count_in_zip_member(
                zf,
                "word/document.xml",
                {"paragraphs_p_open": b"<w:p>", "paragraphs_p_attr": b"<w:p ", "chapters": b'<w:pStyle w:val="UlbChapterNumber"/>', "verses": b'<w:rStyle w:val="VerseNumber"/>', "sections": b"<w:sectPr"},
            )
            return {
                "parts": len(names),
                "document_xml_bytes": info.file_size,
                "paragraphs": c["paragraphs_p_open"] + c["paragraphs_p_attr"],
                "chapters": c["chapters"],
                "verses": c["verses"],
                "sections": c["sections"],
                "document_xml_complete": tail.rstrip().endswith(b"</w:document>"),
            }
    except Exception as e:  # noqa: BLE001
        return {"error": repr(e)}


def pdf_stats(path: str) -> Json:
    size = os.path.getsize(path)
    pages = 0
    carry = b""
    pat = re.compile(rb"/Type\s*/Page(?![s\w])")
    with open(path, "rb") as f:
        head = f.read(8)
        f.seek(0)
        if size < 400 * 1024 * 1024:
            while True:
                chunk = f.read(8 * 1024 * 1024)
                if not chunk:
                    break
                buf = carry + chunk
                pages += len(pat.findall(buf))
                carry = buf[-16:]
        f.seek(max(0, size - 1024))
        tail = f.read()
    return {"pdf_header": head.startswith(b"%PDF"), "pdf_eof": b"%%EOF" in tail, "pages_in_plain_objects": pages}


def fetch_file(files: str, key: str, ext: str, tmp: str) -> Json:
    t = time.time()
    path = os.path.join(tmp, f"{key}.{ext}")
    h = hashlib.sha256()
    size = 0
    req = urllib.request.Request(f"{files}/{key}.{ext}")
    try:
        with urllib.request.urlopen(req, timeout=600) as r, open(path, "wb") as out:  # noqa: S310
            status = r.status
            while True:
                chunk = r.read(1024 * 1024)
                if not chunk:
                    break
                size += len(chunk)
                h.update(chunk)
                out.write(chunk)
    except urllib.error.HTTPError as e:
        return {"fetch_status": e.code, "fetch_s": round(time.time() - t, 2)}
    except Exception as e:  # noqa: BLE001
        return {"fetch_status": 0, "fetch_error": repr(e), "fetch_s": round(time.time() - t, 2)}
    out_d: Json = {"fetch_status": status, "fetch_s": round(time.time() - t, 2), "bytes": size, "sha256": h.hexdigest()}
    out_d.update(docx_stats(path) if ext == "docx" else pdf_stats(path))
    try:
        os.remove(path)
    except OSError:
        pass
    return out_d


def cpu_calibration() -> Json:
    """A fixed single-thread job (sha256 over 256 MB and a 3-million-step Python loop), median of three, run on the idle runner before the stack starts: GitHub's
    runners are a mixed fleet (several AMD and Intel CPU models), so the time of this job says how fast the runner was and lets runs on different machines be read together."""
    buf = b"x" * (1 << 20)
    ts: list[float] = []
    for _ in range(3):
        t = time.perf_counter()
        h = hashlib.sha256()
        for _ in range(256):
            h.update(buf)
        x = 0
        for i in range(3_000_000):
            x += i * i % 7
        ts.append(time.perf_counter() - t)
    return {"calibration_s": round(statistics.median(ts), 3), "runs_s": [round(t, 3) for t in ts]}


class Ctx:
    def __init__(self, a: argparse.Namespace) -> None:
        self.a = a
        self.stack = Stack(a)
        self.api = a.api
        self.files = a.files
        self.out = a.out
        os.makedirs(os.path.join(self.out, "series"), exist_ok=True)
        os.makedirs(os.path.join(self.out, "logs"), exist_ok=True)
        os.makedirs(os.path.join(self.out, "plans"), exist_ok=True)
        self.tmp = os.path.join(self.out, "tmp")
        os.makedirs(self.tmp, exist_ok=True)
        self.deadline = START + a.budget_min * 60
        self.group = a.group
        self.results: list[Json] = []
        self.variant = 0
        self.longest_big_s = 0.0
        self.plans: dict[str, list[Req]] = {}

    def left(self) -> float:
        return self.deadline - time.time()

    def record(self, rec: Json) -> None:
        rec["group"] = self.group
        rec["at_s"] = round(time.time() - START, 1)
        self.results.append(rec)
        with open(os.path.join(self.out, "results.jsonl"), "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, sort_keys=True) + "\n")

    # --- one document request, end to end ---------------------------------------------------------------------------------------------------
    def submit(self, kind: str, body: Json) -> Json:
        t = time.time()
        code, headers, raw = http("POST", self.api + path_of(kind), body, timeout=120)
        j = jloads(raw)
        out: Json = {"submit_status": code, "submit_s": round(time.time() - t, 3), "t_submit": t}
        if headers.get("x-doc-coalesced"):
            out["coalesced"] = headers["x-doc-coalesced"]
        if code == 200 and isinstance(j, dict) and isinstance(j.get("task_id"), str):
            out["task_id"] = j["task_id"]
        else:
            out["submit_body"] = raw[:1500].decode("utf-8", "replace")
        return out

    def wait(self, task_id: str, timeout: float, poll: float = 0.25) -> Json:
        cut = max(30.0, self.left() - 90)
        budget_cut = cut < timeout
        timeout = min(timeout, cut)  # a case never runs past the group's budget (the job has a hard 30 minute limit)
        t0 = time.time()
        states: list[list[object]] = []
        polls = bad_polls = 0
        last = ""
        final: Json = {}
        while time.time() - t0 < timeout:
            code, _, raw = http("GET", f"{self.api}/task_status/{task_id}", timeout=30)
            polls += 1
            j = jloads(raw)
            if code == 200 and isinstance(j, dict) and isinstance(j.get("state"), str):
                st = str(j["state"])
                if st != last:
                    states.append([round(time.time() - t0, 2), st])
                    last = st
                if st in ("SUCCESS", "FAILURE"):
                    final = {"state": st, "result": j.get("result"), "attempt": j.get("attempt")}
                    break
            else:
                bad_polls += 1
            time.sleep(poll)
        if not final:
            final = {"state": "CLIENT_TIMEOUT", "last_state": last, "waited_s": round(time.time() - t0, 1), "cut_by_budget": budget_cut}
        final.update({"polls": polls, "bad_polls": bad_polls, "states": states[:12]})
        return final

    def doc(self, kind: str, body: Json, timeout: float, poll: float = 0.25, fetch: bool = True) -> Json:
        s = self.submit(kind, body)
        t_submit = float(s.pop("t_submit"))  # type: ignore[arg-type]
        rec: Json = dict(s)
        rec["resources"] = len(body["resource_requests"])  # type: ignore[arg-type]
        if "task_id" not in s:
            rec["outcome"] = f"rejected_{s['submit_status']}"
            rec["latency_s"] = round(time.time() - t_submit, 3)
            return rec
        w = self.wait(str(s["task_id"]), timeout, poll)
        rec["latency_s"] = round(time.time() - t_submit, 3)
        rec.update(w)
        if w["state"] == "SUCCESS" and isinstance(w.get("result"), str):
            rec["outcome"] = "success"
            if fetch:
                rec.update(fetch_file(self.files, str(w["result"]), "docx" if kind == "docx" else "pdf", self.tmp))
                rec["findings"] = self.findings(str(w["result"]))
        elif w["state"] == "FAILURE":
            r = w.get("result")
            rec["outcome"] = "typed_failure:" + (str(r.get("code")) if isinstance(r, dict) else "untyped")
        else:
            rec["outcome"] = "client_timeout"
        return rec

    def findings(self, key: str) -> Json:
        """The document's findings (what the shell says it skipped or could not do): their number and a tally by kind. The file server first, then the API route."""
        for url in (f"{self.files}/{key}.findings.json", f"{self.api}/findings/documents/{key}"):
            code, _, raw = http("GET", url, timeout=60)
            j = jloads(raw) if code == 200 else None
            if isinstance(j, dict) and isinstance(j.get("findings"), list):
                j = j["findings"]
            if isinstance(j, list):
                tally: dict[str, int] = {}
                for f in j:
                    k = "?"
                    if isinstance(f, dict):
                        k = str(f.get("kind") or f.get("code") or f.get("type") or f.get("finding") or "?")
                    tally[k] = tally.get(k, 0) + 1
                top = sorted(tally.items(), key=lambda kv: -kv[1])[:6]
                return {"count": len(j), "top": top, "first": j[0] if j and len(json.dumps(j[0])) < 400 else None}
        return {"count": None}

    # --- planning from the public API (what the wizard offers) -----------------------------------------------------------------------------
    def get(self, path: str) -> object:
        code, _, raw = http("GET", self.api + path, timeout=120)
        if code != 200:
            raise RuntimeError(f"GET {path} answered {code}: {raw[:200]!r}")
        return jloads(raw)

    def books66(self) -> list[str]:
        j = self.get("/chapters_in_books")
        assert isinstance(j, dict)
        return list(j.keys())

    def lang_requests(self, lang: str, books: list[str]) -> list[Req]:
        offered = self.get(f"/book_codes_for_lang/{lang}")
        have = {str(x[0]) for x in offered if isinstance(x, list) and x}  # type: ignore[union-attr]
        usable = [b for b in books if b in have]
        if not usable:
            return []
        rt = self.get(f"/resource_types/{lang}/{','.join(usable)}")
        types = [str(x[0]) for x in rt if isinstance(x, list) and x]  # type: ignore[union-attr]
        return [{"lang_code": lang, "resource_type": t, "book_code": b} for t in types for b in usable]

    def plan(self, name: str, build: object) -> list[Req]:
        if name not in self.plans:
            reqs = build()  # type: ignore[operator]
            self.plans[name] = reqs
            with open(os.path.join(self.out, "plans", f"{name}.json"), "w", encoding="utf-8") as f:
                json.dump({"name": name, "count": len(reqs), "sha256": digest(reqs), "languages": sorted({r["lang_code"] for r in reqs}), "requests": reqs}, f)
            log(f"plan {name}: {len(reqs)} resources sha256 {digest(reqs)[:16]}")
        return self.plans[name]

    def luke(self) -> list[Req]:
        return self.plan("luke_ceb_en", lambda: [r for lang in ("ceb", "en") for r in self.lang_requests(lang, ["luk"])])

    def bible(self, langs: tuple[str, ...] = ("ceb", "en")) -> list[Req]:
        books = self.books66()
        return self.plan("bible_" + "_".join(langs), lambda: [r for lang in langs for r in self.lang_requests(lang, books)])

    def big_ordered(self) -> list[Req]:
        """Every language's whole-Bible list, English first, then Cebuano, then the other candidates with most resources first; the ladder takes prefixes of it."""

        def build() -> list[Req]:
            books = self.books66()
            by_lang: dict[str, list[Req]] = {}
            for lang in ("en", "ceb", "fr", "es-419", "sw", "pt-br", "id", "hi", "ru", "ar", "tpi", "ne", "ta", "te", "bn", "am", "ha", "yo", "zu", "tl"):
                try:
                    reqs = self.lang_requests(lang, books)
                except RuntimeError:
                    reqs = []
                if reqs:
                    by_lang[lang] = reqs
            first = [l for l in ("en", "ceb") if l in by_lang]
            rest = sorted((l for l in by_lang if l not in first), key=lambda l: -len(by_lang[l]))
            return [r for l in first + rest for r in by_lang[l]]

        return self.plan("ordered_all_languages", build)

    def variant_body(self, i: int, kind: str = "docx") -> Json:
        """Distinct small documents (a cache miss each): 20 books x 5 resource sets x key toggle x limit_words = 400 variants, all English."""
        books = ["jud", "3jn", "2jn", "phm", "tit", "2th", "col", "1th", "php", "gal", "jas", "1pe", "2pe", "1jn", "eph", "2ti", "1ti", "jon", "oba", "nam"]
        sets = [("ulb", "tn"), ("ulb", "tn", "tq"), ("ulb", "tn", "tq", "tw"), ("ulb", "tq"), ("tn", "tq")]
        book = books[i % 20]
        ts = sets[(i // 20) % 5]
        key_toggle = (i // 100) % 2 == 1
        lw = (i // 200) % 2 == 0
        return body_of([{"lang_code": "en", "resource_type": t, "book_code": book} for t in ts], kind, key_toggle=key_toggle, limit_words=lw)

    def medium_body(self, i: int, kind: str = "docx") -> Json:
        """Distinct medium documents: two New Testament books (a different pair each time, 253 pairs) with English ulb, tn, tw and bc."""
        nt = ["mat", "mrk", "luk", "jhn", "act", "rom", "1co", "2co", "gal", "eph", "php", "col", "1th", "2th", "1ti", "2ti", "tit", "heb", "jas", "1pe", "2pe", "1jn", "rev"]
        pairs = list(itertools.combinations(nt, 2))
        random.Random(20260101).shuffle(pairs)
        a, b = pairs[i % len(pairs)]
        return body_of([{"lang_code": "en", "resource_type": t, "book_code": bk} for bk in (a, b) for t in ("ulb", "tn", "tw", "bc")], kind)

    def next_variant(self) -> int:
        self.variant += 1
        return self.variant - 1

    # --- a case: fresh stack, sampling, the work, the verdict -------------------------------------------------------------------------------
    def case(self, name: str, work: object, mem: str | None = None, fresh: bool | str = True, need_s: float = 120, interval: float = 1.0, **meta: object) -> Json | None:
        if self.left() < need_s:
            log(f"SKIP {name}: {self.left():.0f}s of budget left, needs about {need_s:.0f}s")
            self.record({"case": name, "skipped": "out of budget", "budget_left_s": round(self.left()), **meta})
            return None
        start: Json = {}
        if fresh == "cold":
            start = self.stack.cold_start(self.a.api_port, self.a.worker_port, mem=mem)
        elif fresh:
            start = self.stack.reset(mem=mem)
            if start.get("timed_out"):
                log(f"stack did not come up in {name}: {start}")
        log(f"CASE {name} (worker mem {mem or 'compose default'})")
        s = Sampler(self.stack, interval=interval)
        s.start()
        t0 = time.time()
        try:
            result = work()  # type: ignore[operator]
        except Exception as e:  # noqa: BLE001
            result = {"harness_error": repr(e)}
        wall = time.time() - t0
        res = s.finish()
        res["cgroups_found"] = sorted(k for k, v in s.cg.items() if v)
        containers = {svc: self.stack.inspect(svc) for svc in ("api", "worker", "valkey", "gateway")}
        dm = run(["bash", "-c", "sudo -n dmesg 2>/dev/null | grep -i -E 'out of memory|oom-kill|killed process' | tail -5"], timeout=20).stdout.strip().splitlines()
        with open(os.path.join(self.out, "series", f"{name}.jsonl"), "w", encoding="utf-8") as f:
            for row in s.samples:
                f.write(json.dumps(row) + "\n")
        with open(os.path.join(self.out, "logs", f"{name}.log"), "w", encoding="utf-8") as f:
            f.write(self.stack.logs(600))
        rec: Json = {"case": name, "worker_mem": mem or "compose default", "wall_s": round(wall, 2), "start": start, "result": result, "usage": res, "containers": containers, "dmesg_oom": dm, **meta}
        self.record(rec)
        brief = result.get("outcome") if isinstance(result, dict) else None
        w = res.get("worker") if isinstance(res.get("worker"), dict) else {}
        log(f"  -> {brief} wall {wall:.1f}s worker peak {w.get('cgroup_memory_peak_mb')} MB (sampled {w.get('peak_mem_current_mb')}), cpu {w.get('peak_cpu_pct')}%, oom_kill {w.get('oom_kill_events')}")
        return rec

    def warm(self, reqs: list[Req], what: str) -> None:
        """Clone the content repositories the cases need (network, door43) before anything is timed: one small request over the languages involved."""
        log(f"warm-up ({what}): one docx request, Jude, every resource type of {sorted({r['lang_code'] for r in reqs})}")
        by_lang = {l for l in (r["lang_code"] for r in reqs)}
        small: list[Req] = []
        for l in sorted(by_lang):
            small += self.lang_requests(l, ["jud"])
        r = self.doc("docx", body_of(small, "docx"), timeout=1500, poll=1.0, fetch=False)
        log(f"  warm-up {what}: {r.get('outcome')} in {r.get('latency_s')} s")
        self.record({"case": f"warmup_{what}", "result": r})

    def bootstrap(self) -> None:
        """First start of the group's stack on a fresh runner: images are loaded, volumes are empty (assets are cloned in the warm-up and then kept)."""
        calibration = cpu_calibration()
        self.stack.down(assets=True)
        first = self.stack.up()
        self.record({"case": "bootstrap_first_start", "start": first})
        env: Json = {"at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "group": self.group, "compose_dir": self.stack.dir}
        env["calibration"] = calibration
        env["uname"] = run(["uname", "-a"]).stdout.strip()
        env["nproc"] = run(["nproc"]).stdout.strip()
        env["cpu_model"] = run(["bash", "-c", "grep -m1 'model name' /proc/cpuinfo | cut -d: -f2"]).stdout.strip()
        env["mem_total_mb"] = run(["bash", "-c", "free -m | awk '/^Mem:/{print $2}'"]).stdout.strip()
        env["cgroup_fs"] = run(["bash", "-c", "stat -fc %T /sys/fs/cgroup"]).stdout.strip()
        env["docker"] = run(["docker", "version", "--format", "server {{.Server.Version}}"]).stdout.strip()
        env["compose"] = run(["docker", "compose", "version", "--short"]).stdout.strip()
        env["git_head"] = run(["git", "rev-parse", "HEAD"]).stdout.strip()
        imgs = {}
        p = self.stack.compose("config", "--images")
        for im in sorted(set(p.stdout.split())):
            q = run(["docker", "image", "inspect", im, "--format", "{{.Size}}|{{len .RootFS.Layers}}|{{.Id}}"])
            if q.returncode == 0 and "|" in q.stdout:
                size, layers, iid = q.stdout.strip().split("|")
                imgs[im] = {"bytes": int(size), "layers": int(layers), "id": iid}
        env["images"] = imgs
        env["compose_env"] = {k: v for k, v in os.environ.items() if k in ("IMAGE_TAG", "ASSET_CACHING_PERIOD", "WORKER_MEM_LIMIT", "WORKER_MEM")}
        with open(os.path.join(self.out, "env.json"), "w", encoding="utf-8") as f:
            json.dump(env, f, indent=1, sort_keys=True)
        log(f"env: {json.dumps(env)[:600]}")


# ----------------------------------------------------------------------------------------------------------------------------------------------
# groups
# ----------------------------------------------------------------------------------------------------------------------------------------------

LONG = 900.0  # seconds a client waits for one whole-Bible request before the case is stopped and recorded


def g_latency(c: Ctx) -> None:
    c.bootstrap()
    luke = c.luke()
    c.warm(luke, "luke")
    for i in range(3):
        # cold start: a recreated stack; the times in the case's `start` are the application's own (api and worker started with --no-deps, the container
        # addresses polled), the sampler then sees the stack at rest for 15 s, then the first small document
        def first_doc() -> Json:
            time.sleep(15)  # the stack at rest: the sampler's idle numbers
            return c.doc("docx", body_of(c.lang_requests("en", ["jud"])[:2], "docx"), timeout=300, fetch=True)

        c.case(f"cold_start_{i + 1}", first_doc, fresh="cold", need_s=90)
    for i in range(3):
        def luke_docx() -> Json:
            r = c.doc("docx", body_of(luke, "docx"), timeout=1500)
            # the second request of the same process: a different key (the show_bc_chapter_commentary toggle is hashed into it)
            r["second_request"] = c.doc("docx", body_of(luke, "docx", key_toggle=True), timeout=1500)
            return r

        c.case(f"luke_docx_{i + 1}", luke_docx, need_s=240)
    for i in range(3):
        def luke_pdf() -> Json:
            return c.doc("pdf", body_of(luke, "pdf"), timeout=1500)

        c.case(f"luke_pdf_{i + 1}", luke_pdf, need_s=240)


def g_concurrency(c: Ctx) -> None:
    c.bootstrap()
    c.warm(c.luke(), "luke")
    # two workloads: medium documents (two New Testament books with four English resource types) and tiny ones (Jude: about 10 ms of work, so what is measured is
    # the queue and the polling, not the writer)
    for label, make in (("", c.medium_body), ("tiny_", c.variant_body)):
        for level in (1, 4, 12, 24):
            waves = 5 if level == 1 else 3

            def run_level(level: int = level, waves: int = waves, make: object = make) -> Json:
                for _ in range(3):  # three sequential documents first: the process is warm for the waves
                    c.doc("docx", make(c.next_variant()), timeout=300, fetch=False)  # type: ignore[operator]
                out_waves: list[Json] = []
                for w in range(waves):
                    bodies = [make(c.next_variant()) for _ in range(level)]  # type: ignore[operator]
                    recs: list[Json] = [{} for _ in bodies]
                    t0 = time.time()

                    def one(i: int, bodies: list[Json] = bodies, recs: list[Json] = recs) -> None:
                        recs[i] = c.doc("docx", bodies[i], timeout=600, poll=0.5 if level > 1 else 0.25, fetch=True)

                    ths = [threading.Thread(target=one, args=(i,)) for i in range(len(bodies))]
                    for th in ths:
                        th.start()
                    for th in ths:
                        th.join()
                    wall = time.time() - t0
                    ok = [r for r in recs if r.get("outcome") == "success"]
                    lat = [float(r["latency_s"]) for r in ok]  # type: ignore[arg-type]
                    out_waves.append({
                        "wave": w + 1,
                        "wall_s": round(wall, 2),
                        "ok": len(ok),
                        "failed": len(recs) - len(ok),
                        "throughput_per_s": round(len(ok) / wall, 3) if wall > 0 else None,
                        "latency": summarize(lat),
                        "outcomes": sorted({str(r.get("outcome")) for r in recs}),
                        "latencies": [round(x, 2) for x in lat],
                        "paragraphs": [r.get("paragraphs") for r in recs][:3],
                        "bytes": [r.get("bytes") for r in recs][:3],
                    })
                    time.sleep(3)
                pooled = [float(x) for wv in out_waves for x in wv["latencies"]]  # type: ignore[union-attr]
                tp = [float(wv["throughput_per_s"]) for wv in out_waves if wv["throughput_per_s"] is not None]  # type: ignore[arg-type]
                return {
                    "level": level,
                    "waves": out_waves,
                    "latency_pooled": {**summarize(pooled), "p50": round(pct(pooled, 50), 3) if pooled else None, "p95": round(pct(pooled, 95), 3) if pooled else None},
                    "throughput_per_s": summarize(tp),
                    "outcome": "success" if all(wv["failed"] == 0 for wv in out_waves) else "some_failed",
                }

            c.case(f"conc_{label}{level}", run_level, need_s=150, interval=0.5)


def whole_bible_case(c: Ctx, name: str, reqs: list[Req], kind: str, mem: str | None, timeout: float = LONG, need_s: float = 200, **meta: object) -> Json | None:
    def work() -> Json:
        return c.doc(kind, body_of(reqs, kind), timeout=timeout, poll=1.0)

    need = max(need_s, 1.3 * c.longest_big_s + 60)  # a repeat needs room for the longest big case so far
    t0 = time.time()
    rec = c.case(name, work, mem=mem, need_s=need, resources=len(reqs), plan_sha256=digest(reqs), **meta)
    if rec is not None:
        c.longest_big_s = max(c.longest_big_s, time.time() - t0)
    return rec


def ok_of(r: Json | None) -> bool:
    res = r.get("result") if r else None
    return isinstance(res, dict) and res.get("outcome") == "success"


def g_bible_docx(c: Ctx) -> None:
    c.bootstrap()
    bible = c.bible()
    c.warm(bible, "bible")
    # one run at each limit first (the findings), the repeats after: the budget may not reach the last ones
    default_ok = ok_of(whole_bible_case(c, "all66_docx_default_1", bible, "docx", None, need_s=240))
    if not default_ok:
        log("all66 docx at the compose memory limit did not succeed: recorded as a finding, no repeats at that limit")
    whole_bible_case(c, "all66_docx_raised_1", bible, "docx", c.a.raised_mem, need_s=240)
    for rep in (2, 3):
        if default_ok:
            whole_bible_case(c, f"all66_docx_default_{rep}", bible, "docx", None, need_s=240)
        whole_bible_case(c, f"all66_docx_raised_{rep}", bible, "docx", c.a.raised_mem, need_s=240)


def g_bible_conc(c: Ctx) -> None:
    c.bootstrap()
    bible = c.bible()
    c.warm(bible, "bible")

    def four_at_once() -> Json:
        # four different whole-Bible documents at once (chapter-commentary and word-limit toggles: different keys, the same size); never more than 4
        combos = [(False, True), (True, True), (False, False), (True, False)]
        recs: list[Json] = [{} for _ in combos]

        def one(i: int) -> None:
            recs[i] = c.doc("docx", body_of(bible, "docx", key_toggle=combos[i][0], limit_words=combos[i][1]), timeout=600, poll=1.0, fetch=True)

        t0 = time.time()
        ths = [threading.Thread(target=one, args=(i,)) for i in range(4)]
        for th in ths:
            th.start()
        for th in ths:
            th.join()
        ok = [r for r in recs if r.get("outcome") == "success"]
        return {"wall_s": round(time.time() - t0, 2), "ok": len(ok), "failed": 4 - len(ok), "latency_s": [r.get("latency_s") for r in recs], "outcomes": [r.get("outcome") for r in recs], "outcome": "success" if len(ok) == 4 else "some_failed", "requests": recs}

    c.case("all66_docx_raised_x4_concurrent", four_at_once, mem=c.a.raised_mem, need_s=400, resources=len(bible))
    c.case("all66_docx_default_x4_concurrent", four_at_once, mem=None, need_s=400, resources=len(bible))


def g_bible_types(c: Ctx) -> None:
    """Whole Bible, one resource type at a time (ceb and en where the language offers it), at the compose memory limit: where the two builds' documents differ."""
    c.bootstrap()
    bible = c.bible()
    c.warm(bible, "bible")
    for t in ("ulb", "tn", "tw", "bc", "tn-condensed", "tq"):
        reqs = [r for r in bible if r["resource_type"] == t]
        if reqs:
            whole_bible_case(c, f"all66_type_{t}_docx", reqs, "docx", None, timeout=600, need_s=150, resource_type=t)


def g_bible_pdf(c: Ctx) -> None:
    c.bootstrap()
    bible = c.bible()
    c.warm(bible, "bible")
    whole_bible_case(c, "all66_pdf_default_1", bible, "pdf", None, timeout=420, need_s=300)
    for rep in (1, 2, 3):
        whole_bible_case(c, f"all66_pdf_raised_{rep}", bible, "pdf", c.a.raised_mem, timeout=900, need_s=300)


def g_nearcap(c: Ctx) -> None:
    c.bootstrap()
    big = c.big_ordered()
    target = int(os.environ.get("BENCH_NEARCAP", "990"))
    reqs = c.plan(f"nearcap_{target}", lambda: big[:target])
    c.warm(reqs, "nearcap")
    for rep in range(1, 4):
        r = whole_bible_case(c, f"nearcap_docx_raised_{rep}", reqs, "docx", c.a.raised_mem, timeout=1200, need_s=420)
        res = r.get("result") if r else None
        if rep == 1 and isinstance(res, dict) and res.get("outcome") != "success":
            log("the near-cap request did not succeed: recorded as a finding, no repeats")
            break


def g_limits(c: Ctx) -> None:
    c.bootstrap()
    big = c.big_ordered()
    c.warm(big[:1000], "ladder")
    sizes = [n for n in (100, 300, 594, 800, 1000) if n <= len(big)]
    failed: int | None = None
    for n in sizes:
        reqs = c.plan(f"ladder_{n}", lambda n=n: big[:n])  # type: ignore[misc]
        r = whole_bible_case(c, f"ladder_default_{n}", reqs, "docx", None, timeout=720, need_s=240, rung=n)
        res = r.get("result") if r else None
        if isinstance(res, dict) and res.get("outcome") != "success":
            failed = n
            log(f"ladder: {n} resources failed at the compose memory limit ({res.get('outcome')}); stopping the ladder here")
            break
    if failed is not None:
        reqs = c.plan(f"ladder_{failed}", lambda: big[:failed])
        whole_bible_case(c, f"ladder_raised_{failed}", reqs, "docx", c.a.raised_mem, timeout=900, need_s=300, rung=failed)

    def over_cap() -> Json:
        reqs = list(big[:1000]) + [big[0]]
        out: Json = {}
        r = c.submit("docx", body_of(reqs, "docx"))
        r.pop("t_submit", None)
        out["over_1000_resources"] = {"resources": len(reqs), **r}
        pad = body_of(big[:10], "docx")
        pad["email_address"] = "x" * 300_000
        code, _, raw = http("POST", c.api + "/documents_docx", pad, timeout=60)
        out["body_over_limit"] = {"bytes": 300_000, "status": code, "answer": raw[:400].decode("utf-8", "replace")}
        out["outcome"] = "checked"
        return out

    c.case("over_the_limits", over_cap, need_s=60)


def g_content(c: Ctx) -> None:
    """What each build puts in a document for the same request: small requests by resource type and by size (one book, five epistles, the New Testament, the whole
    Bible; ceb and en together, and each language alone for the whole Bible), docx paragraphs, size and findings. Cheap; it explains differences in the other cases."""
    c.bootstrap()
    bible = c.bible()
    c.warm(bible, "bible")
    nt = ["mat", "mrk", "luk", "jhn", "act", "rom", "1co", "2co", "gal", "eph", "php", "col", "1th", "2th", "1ti", "2ti", "tit", "heb", "jas", "1pe", "2pe", "1jn", "2jn", "3jn", "jud", "rev", "phm"]
    sizes = [("jud", ["jud"]), ("epistles5", ["jud", "3jn", "2jn", "phm", "tit"]), ("luk", ["luk"]), ("nt", nt), ("all66", [])]

    def probe() -> Json:
        out: list[Json] = []
        for t in ("ulb", "tn", "tq", "bc", "tw"):
            for label, books in sizes:
                reqs = [r for r in bible if r["resource_type"] == t and (not books or r["book_code"] in books)]
                if not reqs or c.left() < 120:
                    continue
                r = c.doc("docx", body_of(reqs, "docx"), timeout=300, poll=0.5)
                out.append({"type": t, "size": label, "resources": len(reqs), **{k: r.get(k) for k in ("outcome", "latency_s", "bytes", "paragraphs", "chapters", "verses", "sections", "findings")}})
        for lang in ("en", "ceb"):
            for t in ("tn", "ulb"):
                reqs = [r for r in bible if r["resource_type"] == t and r["lang_code"] == lang]
                if reqs and c.left() > 120:
                    r = c.doc("docx", body_of(reqs, "docx"), timeout=300, poll=0.5)
                    out.append({"type": t, "size": f"all66 {lang} only", "resources": len(reqs), **{k: r.get(k) for k in ("outcome", "latency_s", "bytes", "paragraphs", "chapters", "verses", "sections", "findings")}})
        return {"outcome": "success", "probes": out}

    c.case("content_probe", probe, mem=c.a.raised_mem, need_s=200)


def g_limits_heavy(c: Ctx) -> None:
    """1000 resources (the cap) chosen to be the heaviest mix the catalogue offers: the translation notes, words and Bible-commentary types first, across the languages
    (English, Cebuano, then the others by size), at the compose memory limit and with the raised one."""
    c.bootstrap()
    big = c.big_ordered()
    prio = {"tn": 0, "tw": 1, "tn-condensed": 2, "bc": 3, "tq": 4}
    heavy = sorted(big, key=lambda r: prio.get(r["resource_type"], 9))[:1000]
    reqs = c.plan("heavy_1000", lambda: heavy)
    c.warm(reqs, "heavy")
    whole_bible_case(c, "heavy1000_default", reqs, "docx", None, timeout=720, need_s=300, rung=1000)
    whole_bible_case(c, "heavy1000_raised", reqs, "docx", c.a.raised_mem, timeout=900, need_s=300, rung=1000)


def g_tw_ladder(c: Ctx) -> None:
    """The words (tw) alone over the languages that have them, 264 to 1000 resources: whole-Bible parsing of the words was the biggest memory user in the per-type cases.
    With the raised worker limit first (where does the build's own ceiling come), then the 1000 at the compose limit."""
    c.bootstrap()
    big = c.big_ordered()
    tw = [r for r in big if r["resource_type"] == "tw"][:1000]
    c.warm(tw, "tw")
    for n in (264, 528, 792, 1000):
        if n <= len(tw):
            reqs = c.plan(f"tw_{n}", lambda n=n: tw[:n])  # type: ignore[misc]
            r = whole_bible_case(c, f"tw{n}_raised", reqs, "docx", c.a.raised_mem, timeout=720, need_s=240, rung=n)
            if r is not None and not ok_of(r):
                log(f"tw ladder: {n} did not succeed with the raised limit; stopping the raised ladder")
                break
    reqs = c.plan("tw_1000", lambda: tw[:1000])
    whole_bible_case(c, "tw1000_default", reqs, "docx", None, timeout=360, need_s=240, rung=len(tw[:1000]))


CATALOGUE_CANDIDATES = ("en", "ceb", "fr", "es-419", "sw", "pt-br", "id", "hi", "ru", "ar", "tpi", "ne", "ta", "te", "bn", "am", "ha", "yo", "zu", "tl")


def g_ui_max(c: Ctx) -> None:
    """What the wizard can build at most, from the real catalogue: the pairs (book, resource type) each language offers over the 66 books; the wizard takes at most two
    languages and lists the books both have, so its largest request is the best pair of languages over their shared books; an API request can name more languages (the
    sum of the top three is an upper bound for three). The largest two-language request is then built as the wizard builds it and run at the compose memory limit."""
    c.bootstrap()
    books = c.books66()
    by_lang: dict[str, list[Req]] = {}
    for lang in CATALOGUE_CANDIDATES:
        try:
            reqs = c.lang_requests(lang, books)
        except RuntimeError:
            reqs = []
        if reqs:
            by_lang[lang] = reqs
    ranked = sorted(by_lang, key=lambda l: -len(by_lang[l]))
    types_of = {l: sorted({r["resource_type"] for r in by_lang[l]}) for l in ranked}
    books_of = {l: {r["book_code"] for r in by_lang[l]} for l in ranked}
    for l in ranked:
        log(f"catalogue {l}: {len(by_lang[l])} resources, {len(books_of[l])} books, types {types_of[l]}")
    best: list[Req] = []
    best_pair: tuple[str, str] = ("", "")
    for a, b in itertools.combinations(ranked[:8], 2):
        shared = books_of[a] & books_of[b]
        reqs = [r for l in (a, b) for r in by_lang[l] if r["book_code"] in shared]
        if len(reqs) > len(best):
            best, best_pair = reqs, (a, b)
    top3 = sum(len(by_lang[l]) for l in ranked[:3])
    summary: Json = {
        "per_language": {l: {"resources": len(by_lang[l]), "books": len(books_of[l]), "types": types_of[l]} for l in ranked},
        "ui_max_two_languages": {"languages": list(best_pair), "resources": len(best)},
        "two_largest_unshared_sum": sum(len(by_lang[l]) for l in ranked[:2]),
        "api_three_languages_upper_bound": top3,
        "wizard_types": 6,
    }
    with open(os.path.join(c.out, "ui_max.json"), "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=1)
    log(f"ui-max: {json.dumps(summary)}")
    if best:
        reqs = c.plan("ui_max", lambda: best)
        c.warm(reqs, "ui_max")
        whole_bible_case(c, "ui_max_default", reqs, "docx", None, timeout=900, need_s=300, rung=len(reqs))
        # the wizard also offers a PDF (Prince) of the same selection: the engine holds the whole document, so it is the larger user of memory
        whole_bible_case(c, "ui_max_pdf_default", reqs, "pdf", None, timeout=900, need_s=400, rung=len(reqs))


def ui_max_requests(c: Ctx) -> list[Req]:
    """The largest request the wizard can build from the catalogue (two languages, the books both have, every type): en and fr, 66 books, 330 each."""
    c.bootstrap()
    books = c.books66()
    reqs = [r for lang in ("en", "fr") for r in c.lang_requests(lang, books)]
    return c.plan("ui_max", lambda: reqs)


def g_ui_max_pdf8(c: Ctx) -> None:
    reqs = ui_max_requests(c)
    c.warm(reqs, "ui_max")
    whole_bible_case(c, "ui_max_pdf_8g", reqs, "pdf", "8g", timeout=1200, need_s=400, rung=len(reqs))


def g_ui_max_pdf10(c: Ctx) -> None:
    reqs = ui_max_requests(c)
    c.warm(reqs, "ui_max")
    whole_bible_case(c, "ui_max_pdf_10g", reqs, "pdf", "10g", timeout=1200, need_s=400, rung=len(reqs))


GROUPS = {
    "latency": g_latency,
    "concurrency": g_concurrency,
    "bible-docx": g_bible_docx,
    "bible-conc": g_bible_conc,
    "bible-types": g_bible_types,
    "bible-pdf": g_bible_pdf,
    "nearcap": g_nearcap,
    "limits": g_limits,
    "limits-heavy": g_limits_heavy,
    "content": g_content,
    "tw-ladder": g_tw_ladder,
    "ui-max": g_ui_max,
    "ui-max-pdf8": g_ui_max_pdf8,
    "ui-max-pdf10": g_ui_max_pdf10,
}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("group", choices=sorted(GROUPS))
    ap.add_argument("--compose-dir", required=True)
    ap.add_argument("--services", default="api worker gateway", help="services to bring up (their dependencies come with them)")
    ap.add_argument("--worker-mem-var", required=True, help="the compose variable that sets the worker container's memory limit (WORKER_MEM_LIMIT, WORKER_MEM)")
    ap.add_argument("--raised-mem", default="10g", help="the raised worker limit for the cases that say so")
    ap.add_argument("--api-port", type=int, required=True, help="the api container's own port (TS 18301, RS 8081), for the cold-start probe")
    ap.add_argument("--worker-port", type=int, required=True, help="the worker container's health port (TS 18302, RS 8082)")
    ap.add_argument("--api", default="http://localhost:5005")
    ap.add_argument("--files", default="http://localhost:8089")
    ap.add_argument("--out", default="ci-out")
    ap.add_argument("--budget-min", type=float, default=26)
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    c = Ctx(a)
    rc = 0
    try:
        GROUPS[a.group](c)
    except Exception as e:  # noqa: BLE001
        log(f"GROUP FAILED: {e!r}")
        c.record({"case": "group_error", "error": repr(e)})
        rc = 1
    finally:
        c.stack.down()
        n_ok = sum(1 for r in c.results if isinstance(r.get("result"), dict) and r["result"].get("outcome") == "success")  # type: ignore[union-attr, index]
        log(f"group {a.group} done: {len(c.results)} records, {n_ok} successful cases, {c.left():.0f}s of budget left")
    return rc


if __name__ == "__main__":
    sys.exit(main())
