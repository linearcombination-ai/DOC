"""What docker-compose.yml turns into when the host sets the old product's names (task doc-rs-env-vars-fixes). Needs the `docker compose` command (no container is started).

    python3 ci/check_compose_resolved.py [docker-compose.yml]      runs `docker compose config --format json` three times with different host variables
    python3 ci/check_compose_resolved.py --self-test               checks the assertions on hand-made answers (no docker needed)

Three scenarios, each one a way the old flow broke without a sound:

* old names only: IMAGE_TAG gives every image its tag, a host CELERY_BROKER_URL is ignored (the queue address stays the bundled Valkey), the four settings the code reads (and EMAIL_SEND_SUBJECT for the workers)
  reach the containers, and a host PUBLIC_DOC_VERSION does NOT reach the three frontends (it would replace the version baked into the image; see docker-compose.yml);
* the new names win: DOC_RS_TAG over IMAGE_TAG, DOC_JOBD_REDIS_URL is the queue address (CELERY_BROKER_URL, set too, changes nothing);
* nothing set: tag `local`, the bundled Valkey, and (as in every scenario) no PUBLIC_DOC_VERSION / PUBLIC_DOC_BUILD_TIMESTAMP in the frontends' environment, so the container keeps the
  commit and date baked into the image (a bare name would delete them, a default replace them: CI run 48419190039).

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys

OLD = {
    "IMAGE_TAG": "oldtag",
    "CELERY_BROKER_URL": "redis://broker-check:6379/1",
    "USER_AGENT_STR": "ua-check",
    "X_REQUESTED_WITH_VALUE": "xrw-check",
    "DATA_API_CACHE_TTL_SECONDS": "7",
    "ASSET_CACHING_ENABLED": "false",
    "EMAIL_SEND_SUBJECT": "subject-check",
    "PUBLIC_DOC_VERSION": "override-check",
    "PUBLIC_DOC_BUILD_TIMESTAMP": "date-check",
}
NEW = {**OLD, "DOC_RS_TAG": "newtag", "DOC_JOBD_REDIS_URL": "redis://new-check:6379/2"}
SCENARIOS: dict[str, dict[str, str]] = {"old names only": OLD, "new names win": NEW, "nothing set": {}}
CORE = ("api", "worker", "worker-apps")
FRONTENDS = ("frontend", "frontend-passages", "frontend-stet")


def as_dict(x: object) -> dict[str, object]:
    return {str(k): v for k, v in x.items()} if isinstance(x, dict) else {}


def verify(scenario: str, host: dict[str, str], resolved: object) -> list[str]:
    """The problems of one resolved compose file (the JSON of `docker compose config`) for the host variables `host`."""
    services = as_dict(as_dict(resolved).get("services"))
    problems: list[str] = []

    def env(svc: str) -> dict[str, object]:
        return as_dict(as_dict(services.get(svc)).get("environment"))

    def expect(svc: str, name: str, want: str | None) -> None:
        got = env(svc).get(name)
        if want is None:
            if got:  # null, absent or empty: the container is not handed a value
                problems.append(f"[{scenario}] {svc}: {name} is {got!r}, expected no value")
        elif got != want:
            problems.append(f"[{scenario}] {svc}: {name} is {got!r}, expected {want!r}")

    tag = host.get("DOC_RS_TAG") or host.get("IMAGE_TAG") or "local"
    for svc, body in services.items():
        image = as_dict(body).get("image")
        if isinstance(image, str) and image.startswith("doc-rs/") and not image.endswith(":" + tag):
            problems.append(f"[{scenario}] {svc}: image {image!r} should end in :{tag}")
    queue = host.get("DOC_JOBD_REDIS_URL") or "redis://valkey:6379/0"
    for svc in CORE:
        expect(svc, "DOC_JOBD_REDIS_URL", queue)
        for name in ("USER_AGENT_STR", "X_REQUESTED_WITH_VALUE", "DATA_API_CACHE_TTL_SECONDS", "ASSET_CACHING_ENABLED"):
            expect(svc, name, host.get(name))
    for svc in ("worker", "worker-apps"):
        expect(svc, "EMAIL_SEND_SUBJECT", host.get("EMAIL_SEND_SUBJECT"))
    for svc in FRONTENDS:
        for name in ("PUBLIC_DOC_VERSION", "PUBLIC_DOC_BUILD_TIMESTAMP"):
            if name in env(svc):
                problems.append(f"[{scenario}] {svc}: {name} is in the environment ({env(svc)[name]!r}); it replaces or deletes the value baked into the image")
    return problems


def resolve(compose_file: str, host: dict[str, str]) -> object:
    env = {k: v for k, v in os.environ.items() if k not in OLD and k not in NEW}
    env.update(host)
    out = subprocess.run(["docker", "compose", "-f", compose_file, "config", "--format", "json"], env=env, capture_output=True, text=True, check=True).stdout
    parsed: object = json.loads(out)
    return parsed


def fake(host: dict[str, str], tag_ignored: bool = False, mask_version: bool = False) -> dict[str, object]:
    """What a correct compose file resolves to for `host` (for the self-test); the flags build the two wrong ones."""
    tag = "local" if tag_ignored else (host.get("DOC_RS_TAG") or host.get("IMAGE_TAG") or "local")
    queue = host.get("DOC_JOBD_REDIS_URL") or "redis://valkey:6379/0"
    core = {"DOC_JOBD_REDIS_URL": queue}
    for name in ("USER_AGENT_STR", "X_REQUESTED_WITH_VALUE", "DATA_API_CACHE_TTL_SECONDS", "ASSET_CACHING_ENABLED"):
        core[name] = host.get(name, "")
    services: dict[str, object] = {}
    for svc in CORE:
        extra = {"EMAIL_SEND_SUBJECT": host.get("EMAIL_SEND_SUBJECT", "")} if svc != "api" else {}
        services[svc] = {"image": f"doc-rs/{svc}:{tag}", "environment": {**core, **extra}}
    for svc in FRONTENDS:
        version = {"PUBLIC_DOC_VERSION": "rs-build"} if mask_version else {}
        services[svc] = {"image": f"doc-rs/{svc}:{tag}", "environment": {"PUBLIC_BACKEND_API_URL": "http://localhost:5005", **version}}
    return {"services": services}


def self_test() -> int:
    failures: list[str] = []
    for name, host in SCENARIOS.items():
        found = verify(name, host, fake(host))
        if found:
            failures.append(f"the correct answer for {name!r} was refused: {found}")
    # a compose file that ignores IMAGE_TAG, one that masks the baked version with a default, one that drops the broker URL
    for want, resolved, host in (
        ("image", fake(OLD, tag_ignored=True), OLD),
        ("PUBLIC_DOC_VERSION", fake({}, mask_version=True), {}),
        ("DOC_JOBD_REDIS_URL", {"services": {"worker": {"environment": {"DOC_JOBD_REDIS_URL": "redis://valkey:6379/0"}}}}, OLD),
    ):
        if not any(want in p for p in verify("bad", host, resolved)):
            failures.append(f"a wrong answer mentioning {want} passed")
    for f in failures:
        print("SELF-TEST FAILED:", f)
    if not failures:
        print("self-test ok")
    return 1 if failures else 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    compose_file = argv[1] if len(argv) > 1 else "docker-compose.yml"
    problems: list[str] = []
    for name, host in SCENARIOS.items():
        found = verify(name, host, resolve(compose_file, host))
        print(f"{name}: {'ok' if not found else str(len(found)) + ' problem(s)'}")
        problems.extend(found)
    for p in problems:
        print(p)
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
