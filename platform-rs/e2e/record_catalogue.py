"""A pytest plugin that turns DOC's own end-to-end tests (tests/e2e/doc) into DATA: the catalogue the native Rust suite runs.

    PYTHONPATH=backend:tests:platform-rs/e2e pytest -p record_catalogue -m "<DOC's CI marker expression>" tests/e2e/doc \
        --catalogue-out platform-rs/e2e-native/catalogue.json

Every test is run in-process (no network, a second or less in all): `TestClient` is replaced by a recorder that notes each request and hands back
a fake task id, and the four `check_*` helpers of `tests/shared/utils.py` are replaced by recorders that note which check the test makes on which
response. A test whose body does anything else (its own assertions on a response, opening a file) fails against the fake response; it is recorded
as `custom` with the error, and gets a hand-written Rust counterpart. The catalogue also holds, per test, what pytest decided without running it
(a `skip` mark, a module level skip): `skip` with the reason. So the pass/skip table of the native suite is DOC's by construction, and the CI job
`e2e-native` compares it with the junit of DOC's own run of the same tests.

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import os
from collections.abc import Callable, Iterable
from types import TracebackType

import fastapi.testclient as testclient
import pytest
import usfm_repair_off

JsonValue = None | bool | int | float | str | list["JsonValue"] | dict[str, "JsonValue"]

CURRENT: list[dict[str, JsonValue]] = []  # the calls of the test being run
CATALOGUE: list[dict[str, JsonValue]] = []
OUT = [""]
SEQ = [0]


class FakeResponse:
    def __init__(self, rid: str, status: int = 200) -> None:
        self.rid = rid
        self.status_code = status
        self.text = ""
        self.content = b""

    def json(self) -> dict[str, JsonValue]:
        return {"task_id": self.rid}


class RecordingClient:
    def __init__(self, app: object = None, base_url: str = "", **kwargs: object) -> None:
        pass

    def __enter__(self) -> RecordingClient:
        return self

    def __exit__(self, et: type[BaseException] | None, ev: BaseException | None, tb: TracebackType | None) -> bool:
        return False

    def post(self, url: str, json: JsonValue = None, **kwargs: object) -> FakeResponse:
        SEQ[0] += 1
        rid = f"rec-{SEQ[0]}"
        CURRENT.append({"op": "post", "path": url, "json": json, "rid": rid})
        return FakeResponse(rid)

    def get(self, url: str, params: JsonValue = None, **kwargs: object) -> FakeResponse:
        SEQ[0] += 1
        rid = f"rec-{SEQ[0]}"
        CURRENT.append({"op": "get", "path": url, "params": params, "rid": rid})
        return FakeResponse(rid)


def _check(name: str) -> Callable[..., str]:
    def recorder(response: FakeResponse, suffix: str = "html", poll_duration: int = 4, **kwargs: object) -> str:
        CURRENT.append({"op": "check", "check": name, "rid": response.rid, "suffix": suffix})
        return "recorded-key"

    return recorder


def pytest_addoption(parser: pytest.Parser) -> None:
    parser.addoption("--catalogue-out", action="store", default="catalogue.json")


def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]) -> None:
    """The named allowance `usfm-repair-off` (see usfm_repair_off.py): the six documents are catalogued as skipped."""
    usfm_repair_off.apply(items)


def pytest_configure(config: pytest.Config) -> None:
    OUT[0] = str(config.getoption("--catalogue-out"))
    testclient.TestClient = RecordingClient  # type: ignore[misc,assignment]
    import tests.shared.utils as utils  # the module the tests import from (the repository root is the pytest rootdir)

    utils.check_result = _check("result")  # type: ignore[attr-defined]
    utils.check_finished_document_with_verses_success = _check("verses")  # type: ignore[attr-defined]
    utils.check_finished_document_without_verses_success = _check("no_verses")  # type: ignore[attr-defined]
    utils.check_finished_document_with_body_success = _check("body")  # type: ignore[attr-defined]


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup(item: pytest.Item) -> None:
    CURRENT.clear()


def _markers(item: pytest.Item) -> list[str]:
    return sorted({m.name for m in item.iter_markers()} - {"parametrize", "usefixtures", "filterwarnings"})


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item: pytest.Item, call: pytest.CallInfo[None]) -> Iterable[None]:
    outcome = yield
    report = outcome.get_result()
    if report.when == "setup" and report.skipped:
        reason = str(report.longrepr[2]) if isinstance(report.longrepr, tuple) else str(report.longrepr)
        CATALOGUE.append({"id": item.nodeid, "markers": _markers(item), "skip": reason, "calls": [], "custom": None})
    elif report.when == "call":
        error: str | None = None
        if report.failed:
            error = str(call.excinfo.exconly())[:300] if call.excinfo else "failed"
        CATALOGUE.append({"id": item.nodeid, "markers": _markers(item), "skip": None, "calls": [dict(c) for c in CURRENT], "custom": error})


def pytest_sessionfinish(session: pytest.Session, exitstatus: int) -> None:
    CATALOGUE.sort(key=lambda e: str(e["id"]))
    os.makedirs(os.path.dirname(OUT[0]) or ".", exist_ok=True)
    with open(OUT[0], "w", encoding="utf-8") as f:
        json.dump(CATALOGUE, f, indent=1, ensure_ascii=False)
        f.write("\n")
