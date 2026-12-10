"""Check that docker-compose.yml passes on every variable the RUNBOOK's devops table promises (task doc-rs-env-vars-fixes).

    python3 ci/check_compose_env.py [--runbook docs/RUNBOOK.md] [--compose docker-compose.yml]
    python3 ci/check_compose_env.py --self-test

Compose hands a container only the names listed under its `environment:`, so a name that devops sets on the host but that nobody listed never arrives and the
code's default is used without a word. The table "For devops" in section 2 of the RUNBOOK is the list devops is told about; this script reads it and fails when:

* a name in a row marked `container` is not a key of an `environment:` block of some service, nor interpolated (`${NAME`) in the value of one (the page's
  `PUBLIC_SOURCE_FIX_HINT: ${DOC_SOURCE_FIX_HINT:-neutral}` is how DOC_SOURCE_FIX_HINT arrives);
* a name in a row marked `compose` (the image tag, the published ports, the memory and CPU limits: compose's own settings) is not interpolated anywhere in the file;
* a name in a row marked `image` (the footer's version and date: baked into the image at build time, no compose setting) is passed on anywhere in the `environment:` blocks;
* a row is not marked, or the table is missing or empty.

It also keeps four rules of the compose file itself that devops depends on (each one a way the old flow broke without a sound):

* the image tag is `DOC_RS_TAG`, else `IMAGE_TAG` (the old product's name), on every `image:` of this project;
* `DOC_JOBD_REDIS_URL` is the only queue-store setting (default: the bundled Valkey); `CELERY_BROKER_URL` is not read by compose;
* the footer's `PUBLIC_DOC_VERSION` and `PUBLIC_DOC_BUILD_TIMESTAMP` are in no service's `environment:`, so the commit and date baked into the image are what a container has
  (a `${...:-default}`, even an empty default, replaces them; a bare name passes "delete this variable" to Docker when the host has none: found by CI run 48419190039);
* the settings the code reads but compose once did not pass (`EMAIL_SEND_SUBJECT` to both workers, the other four to the api and both workers) are passed on.

Standard library plus PyYAML; mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

import yaml

HEADING = "### For devops: the variables a deployment supplies"
NAME = re.compile(r"`([A-Z][A-Z0-9_]*)`")
INTERPOLATED = re.compile(r"\$\{([A-Z][A-Z0-9_]*)")
FRONTENDS = ("frontend", "frontend-passages", "frontend-stet")
VERSION_NAMES = ("PUBLIC_DOC_VERSION", "PUBLIC_DOC_BUILD_TIMESTAMP")
WORKERS = ("worker", "worker-apps")
# (names, services that must pass each one)
PASSED_ON: tuple[tuple[tuple[str, ...], tuple[str, ...]], ...] = (
    (("EMAIL_SEND_SUBJECT",), WORKERS),
    (("USER_AGENT_STR", "X_REQUESTED_WITH_VALUE", "DATA_API_CACHE_TTL_SECONDS", "ASSET_CACHING_ENABLED"), ("api",) + WORKERS),
)


def as_dict(x: object) -> dict[str, object]:
    return {str(k): v for k, v in x.items()} if isinstance(x, dict) else {}


def runbook_rows(text: str) -> list[tuple[str, list[str], int]]:
    """(reaches, names, line number) of each row of the devops table: the table under HEADING, columns Variable | Reaches | ..."""
    lines = text.splitlines()
    try:
        start = lines.index(HEADING)
    except ValueError:
        return []
    rows: list[tuple[str, list[str], int]] = []
    seen_table = False
    for i in range(start + 1, len(lines)):
        line = lines[i]
        if line.startswith("|"):
            seen_table = True
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) < 2 or set(cells[0]) <= set("-: ") or cells[0].lower() == "variable":
                continue
            rows.append((cells[1].strip("` ").lower(), NAME.findall(cells[0]), i + 1))
        elif seen_table and line.strip():
            break  # first non-table text after the table
        elif line.startswith("#"):
            break
    return rows


def environments(compose: dict[str, object]) -> dict[str, dict[str, object]]:
    """service -> its environment as a dict (the list form `NAME` / `NAME=value` too; a bare NAME is None)."""
    out: dict[str, dict[str, object]] = {}
    for svc, body in as_dict(compose.get("services")).items():
        env = as_dict(body).get("environment")
        if isinstance(env, list):
            out[svc] = {(e.split("=", 1)[0]): (e.split("=", 1)[1] if "=" in e else None) for e in env if isinstance(e, str)}
        else:
            out[svc] = as_dict(env)
    return out


def code_lines(compose_text: str) -> str:
    """The compose file without its comment lines and trailing comments (a name in a comment is not a name that is passed)."""
    kept: list[str] = []
    for line in compose_text.splitlines():
        stripped = line.lstrip()
        if stripped.startswith("#"):
            continue
        kept.append(re.sub(r"\s+#.*$", "", line))
    return "\n".join(kept)


def check(runbook_text: str, compose_text: str) -> list[str]:
    problems: list[str] = []
    compose = as_dict(yaml.safe_load(compose_text))
    envs = environments(compose)
    keys = {k for env in envs.values() for k in env}
    in_values = {n for env in envs.values() for v in env.values() if isinstance(v, str) for n in INTERPOLATED.findall(v)}
    anywhere = set(INTERPOLATED.findall(code_lines(compose_text)))

    rows = runbook_rows(runbook_text)
    if not rows:
        problems.append(f"RUNBOOK: no table under {HEADING!r}")
    for reaches, names, line in rows:
        if not names:
            problems.append(f"RUNBOOK line {line}: a row of the devops table names no variable (names go in backticks in the first column)")
        for name in names:
            if reaches == "container":
                if name not in keys and name not in in_values:
                    problems.append(f"RUNBOOK line {line}: {name} is in the devops table as a container variable but no `environment:` block of docker-compose.yml passes it")
            elif reaches == "image":
                if name in keys:
                    problems.append(f"RUNBOOK line {line}: {name} is baked into the image (row marked `image`) but an `environment:` block of docker-compose.yml passes it, which replaces or deletes the baked value")
            elif reaches == "compose":
                if name not in anywhere:
                    problems.append(f"RUNBOOK line {line}: {name} is in the devops table as a compose setting but docker-compose.yml never interpolates ${{{name}}}")
            else:
                problems.append(f"RUNBOOK line {line}: the second column of the devops table must be `container`, `compose` or `image`, not {reaches!r}")

    services = as_dict(compose.get("services"))
    for svc, body in services.items():
        image = as_dict(body).get("image")
        if isinstance(image, str) and image.startswith("doc-rs/") and not re.search(r"\$\{DOC_RS_TAG:-\$\{IMAGE_TAG:-[^}]+\}\}$", image):
            problems.append(f"compose: {svc} image {image!r} must end in ${{DOC_RS_TAG:-${{IMAGE_TAG:-...}}}} (DOC_RS_TAG, else the old name IMAGE_TAG)")
    core = as_dict(compose.get("x-core-env"))
    redis = core.get("DOC_JOBD_REDIS_URL")
    if not (isinstance(redis, str) and re.match(r"\$\{DOC_JOBD_REDIS_URL:-[^}$]+\}$", redis)):
        problems.append(f"compose: x-core-env DOC_JOBD_REDIS_URL must be ${{DOC_JOBD_REDIS_URL:-<valkey>}} (no CELERY_BROKER_URL), not {redis!r}")
    for svc in FRONTENDS:
        env = envs.get(svc)
        if env is None:
            problems.append(f"compose: service {svc} not found")
            continue
        for name in VERSION_NAMES:
            if name in env:
                problems.append(f"compose: {svc} lists {name} ({env[name]!r}); a default replaces the version baked into the image and a bare name deletes it: leave the name out")
    for wanted, svcs in PASSED_ON:
        for svc in svcs:
            for name in wanted:
                if name not in envs.get(svc, {}):
                    problems.append(f"compose: {svc} does not pass {name} on (a value set on the host would never reach the container)")
    return problems


SELF_RUNBOOK = f"""## 2. Configuration

{HEADING}

| Variable | Reaches | Required | Default | Purpose |
|---|---|---|---|---|
| `DATA_API_URL` | container | yes | none | data API |
| `DOC_SOURCE_FIX_HINT` | container | no | `neutral` | hint |
| `DOC_RS_TAG` (alias `IMAGE_TAG`) | compose | no | `local` | tag |
| `PUBLIC_DOC_VERSION` | image | no | the sha | footer |
| `API_MEM`, `API_CPUS` | compose | no | 768m | sizing |

Text after the table.
"""

SELF_COMPOSE = """
x-core-env: &core-env
  DATA_API_URL: ${DATA_API_URL:-x}
  DOC_JOBD_REDIS_URL: ${DOC_JOBD_REDIS_URL:-redis://valkey:6379/0}
  USER_AGENT_STR: ${USER_AGENT_STR:-}
  X_REQUESTED_WITH_VALUE: ${X_REQUESTED_WITH_VALUE:-}
  DATA_API_CACHE_TTL_SECONDS: ${DATA_API_CACHE_TTL_SECONDS:-}
  ASSET_CACHING_ENABLED: ${ASSET_CACHING_ENABLED:-}
services:
  api:
    image: doc-rs/core:${DOC_RS_TAG:-${IMAGE_TAG:-local}}
    environment: {<<: *core-env}
    mem_limit: ${API_MEM:-768m}
    cpus: ${API_CPUS:-1.0}
  worker:
    image: doc-rs/worker:${DOC_RS_TAG:-${IMAGE_TAG:-local}}
    environment: {<<: *core-env, EMAIL_SEND_SUBJECT: "${EMAIL_SEND_SUBJECT:-}"}
  worker-apps:
    image: doc-rs/worker:${DOC_RS_TAG:-${IMAGE_TAG:-local}}
    environment: {<<: *core-env, EMAIL_SEND_SUBJECT: "${EMAIL_SEND_SUBJECT:-}"}
  frontend:
    image: doc-rs/frontend:${DOC_RS_TAG:-${IMAGE_TAG:-local}}
    environment:
      PUBLIC_SOURCE_FIX_HINT: ${DOC_SOURCE_FIX_HINT:-neutral}
  frontend-passages:
    image: doc-rs/frontend-passages:${DOC_RS_TAG:-${IMAGE_TAG:-local}}
    environment: [PUBLIC_BACKEND_API_URL]
  frontend-stet:
    image: doc-rs/frontend-stet:${DOC_RS_TAG:-${IMAGE_TAG:-local}}
    environment:
      PUBLIC_BACKEND_API_URL: ${PUBLIC_BACKEND_API_URL:-x}
"""


def self_test() -> int:
    failures: list[str] = []

    def expect(label: str, runbook: str, compose: str, fragment: str | None) -> None:
        found = check(runbook, compose)
        if fragment is None and found:
            failures.append(f"{label}: expected a pass, got {found}")
        if fragment is not None and not any(fragment in p for p in found):
            failures.append(f"{label}: expected a problem containing {fragment!r}, got {found}")

    expect("good", SELF_RUNBOOK, SELF_COMPOSE, None)
    expect("missing container name", SELF_RUNBOOK + "", SELF_COMPOSE.replace("  DATA_API_URL: ${DATA_API_URL:-x}\n", ""), "DATA_API_URL is in the devops table")
    expect("compose-only name never interpolated", SELF_RUNBOOK, SELF_COMPOSE.replace("${API_CPUS:-1.0}", "1.0"), "API_CPUS is in the devops table as a compose setting")
    expect("a name only in a comment does not count", SELF_RUNBOOK, SELF_COMPOSE.replace("${API_CPUS:-1.0}", "1.0") + "# ${API_CPUS}\n", "API_CPUS")
    expect("unmarked row", SELF_RUNBOOK.replace("| container | yes | none", "| somewhere | yes | none"), SELF_COMPOSE, "must be `container`, `compose` or `image`")
    expect("no table", "## nothing\n", SELF_COMPOSE, "no table under")
    expect("tag without the old name", SELF_RUNBOOK, SELF_COMPOSE.replace("doc-rs/core:${DOC_RS_TAG:-${IMAGE_TAG:-local}}", "doc-rs/core:${DOC_RS_TAG:-local}"), "must end in")
    expect("queue address without its own name", SELF_RUNBOOK, SELF_COMPOSE.replace("${DOC_JOBD_REDIS_URL:-redis://valkey:6379/0}", "redis://valkey:6379/0"), "DOC_JOBD_REDIS_URL must be")
    expect("queue address falls back to the Celery name", SELF_RUNBOOK, SELF_COMPOSE.replace("${DOC_JOBD_REDIS_URL:-redis://valkey:6379/0}", "${DOC_JOBD_REDIS_URL:-${CELERY_BROKER_URL:-redis://valkey:6379/0}}"), "DOC_JOBD_REDIS_URL must be")
    expect("a default replaces the baked version", SELF_RUNBOOK, SELF_COMPOSE.replace("  frontend-stet:\n    image: doc-rs/frontend-stet:${DOC_RS_TAG:-${IMAGE_TAG:-local}}\n    environment:\n", "  frontend-stet:\n    image: doc-rs/frontend-stet:${DOC_RS_TAG:-${IMAGE_TAG:-local}}\n    environment:\n      PUBLIC_DOC_VERSION: ${PUBLIC_DOC_VERSION:-rs-build}\n"), "frontend-stet lists PUBLIC_DOC_VERSION")
    expect("a bare name deletes the baked version", SELF_RUNBOOK, SELF_COMPOSE.replace("environment: [PUBLIC_BACKEND_API_URL]", "environment: [PUBLIC_BACKEND_API_URL, PUBLIC_DOC_BUILD_TIMESTAMP]"), "frontend-passages lists PUBLIC_DOC_BUILD_TIMESTAMP")
    expect("an image row that compose passes", SELF_RUNBOOK, SELF_COMPOSE.replace("environment: [PUBLIC_BACKEND_API_URL]", "environment: [PUBLIC_BACKEND_API_URL, PUBLIC_DOC_VERSION]"), "baked into the image")
    expect("a worker without the subject", SELF_RUNBOOK, SELF_COMPOSE.replace('environment: {<<: *core-env, EMAIL_SEND_SUBJECT: "${EMAIL_SEND_SUBJECT:-}"}\n  worker-apps', "environment: {<<: *core-env}\n  worker-apps"), "worker does not pass EMAIL_SEND_SUBJECT")
    for f in failures:
        print("SELF-TEST FAILED:", f)
    if not failures:
        print("self-test ok (12 cases)")
    return 1 if failures else 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    here = Path(__file__).resolve().parent.parent
    runbook = here / "docs" / "RUNBOOK.md"
    compose = here / "docker-compose.yml"
    args = iter(argv[1:])
    for a in args:
        if a == "--runbook":
            runbook = Path(next(args))
        elif a == "--compose":
            compose = Path(next(args))
        else:
            print(__doc__)
            return 2
    problems = check(runbook.read_text(encoding="utf-8"), compose.read_text(encoding="utf-8"))
    for p in problems:
        print(p)
    rows = runbook_rows(runbook.read_text(encoding="utf-8"))
    if not problems:
        print(f"ok: {sum(len(n) for _, n, _ in rows)} names of the devops table in {len(rows)} rows are passed on by {compose.name}")
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
