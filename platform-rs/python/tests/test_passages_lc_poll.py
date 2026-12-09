"""Tests of `ci/passages_lc.py:poll` and `ci/stet_lc.py:poll`: a `SUCCESS` without a result (DOC's `task_status` route reads the state twice, so a task that finishes in
between is answered `{"state": "SUCCESS"}`) is asked again and never taken for a document called `passages_null.docx`. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import itertools
import json
import sys
import time
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import passages_lc as plc  # noqa: E402
import stet_lc  # noqa: E402

Answer = tuple[int, dict[str, str]]


class Server:
    """Answers the polls one after the other (the last one repeats) and records the urls asked."""

    def __init__(self, answers: list[Answer]) -> None:
        self.answers = answers
        self.urls: list[str] = []

    def call(self, method: str, url: str, body: bytes | None = None) -> tuple[int, bytes]:
        assert method == "GET" and body is None
        self.urls.append(url)
        status, answer = self.answers[min(len(self.urls) - 1, len(self.answers) - 1)]
        return status, json.dumps(answer).encode()


@pytest.fixture(autouse=True)
def no_sleep(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(time, "sleep", lambda _seconds: None)


def serve(monkeypatch: pytest.MonkeyPatch, answers: list[Answer]) -> Server:
    server = Server(answers)
    monkeypatch.setattr(plc, "call", server.call)
    return server


def test_success_with_its_result_is_final(monkeypatch: pytest.MonkeyPatch) -> None:
    server = serve(monkeypatch, [(200, {"state": "PENDING"}), (200, {"state": "SUCCESS", "result": "en-es-419_gen_2passages_f2edb2549d70"})])
    assert plc.poll("http://py", "t1", 30.0) == ("SUCCESS", "en-es-419_gen_2passages_f2edb2549d70")
    assert server.urls == ["http://py/passages/task_status/t1"] * 2


def test_success_without_a_result_is_asked_again(monkeypatch: pytest.MonkeyPatch) -> None:
    """The window of DOC's route: first read PENDING, second SUCCESS, so `{"state": "SUCCESS"}` and no result. The old poll returned `json.dumps(None)`, the file name `null`."""
    server = serve(monkeypatch, [(200, {"state": "SUCCESS"}), (200, {"state": "SUCCESS", "result": "en-es-419_gen_4passages_917e6396a52e"})])
    assert plc.poll("http://py", "t2", 30.0) == ("SUCCESS", "en-es-419_gen_4passages_917e6396a52e")
    assert len(server.urls) == 2


def test_success_that_never_carries_a_result_is_named_at_the_bound(monkeypatch: pytest.MonkeyPatch) -> None:
    serve(monkeypatch, [(200, {"state": "SUCCESS"})])
    clock = itertools.count()
    monkeypatch.setattr(time, "time", lambda: float(next(clock)))
    assert plc.poll("http://py", "t3", 5.0) == ("SUCCESS-WITHOUT-RESULT", None)


def test_failure_and_timeout_are_unchanged(monkeypatch: pytest.MonkeyPatch) -> None:
    serve(monkeypatch, [(200, {"state": "PENDING"}), (200, {"state": "FAILURE"})])
    assert plc.poll("http://rs", "t4", 30.0) == ("FAILURE", None)
    serve(monkeypatch, [(200, {"state": "PENDING"})])
    clock = itertools.count()
    monkeypatch.setattr(time, "time", lambda: float(next(clock)))
    assert plc.poll("http://rs", "t5", 5.0) == ("TIMEOUT", None)


def test_stet_polls_its_own_route_with_the_same_rule(monkeypatch: pytest.MonkeyPatch) -> None:
    server = serve(monkeypatch, [(200, {"state": "SUCCESS"}), (200, {"state": "SUCCESS", "result": "stet_key"})])
    assert stet_lc.poll("http://py", "t6", 30.0) == ("SUCCESS", "stet_key")
    assert server.urls == ["http://py/stet/task_status/t6"] * 2
