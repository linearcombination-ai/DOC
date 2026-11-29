"""Turn DOC's end-to-end pytest files (tests/e2e/doc) into data the native TypeScript suite runs (platform-ts/e2e/cases.json).

    python tools/e2e/extract_cases.py [--tests ../tests/e2e/doc] [--out e2e/cases.json] [--check]

DOC's tests are one shape: POST a document request (or GET a lookup), then call one of four helpers from tests/shared/utils.py. This script reads
them with `ast` (stdlib only, nothing of DOC is imported or run), keeps DOC's own test ids (`tests/e2e/doc/test_api.py::test_name[param]`) and DOC's
own selection (the CI marker expression `not all and not randomized and not english_randomized`, `pytest.mark.skip`, module-level skips), and writes
one JSON file. `--check` compares the result with the file on disk and fails when they differ, so the native suite cannot drift from the Python
tests, which stay in the repository as the parity oracle. A test whose body is not one of the known shapes stops the extraction with its name: nothing
is silently dropped.

mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import ast
import json
import sys
from pathlib import Path

JsonValue = str | int | float | bool | None | list["JsonValue"] | dict[str, "JsonValue"]
Json = dict[str, JsonValue]

EXCLUDED_MARKS = {"all", "randomized", "english_randomized"}  # DOC's CI marker expression: not all and not randomized and not english_randomized
HELPERS = {
    "check_finished_document_with_verses_success": "verses",
    "check_finished_document_without_verses_success": "without_verses",
    "check_finished_document_with_body_success": "body",
    "check_result": "result",
}
EMAIL_TOKEN = "$TO_EMAIL_ADDRESS"


class Unsupported(Exception):
    pass


def enum_values(model_py: Path) -> dict[str, str]:
    """`AssemblyStrategyEnum.INTERLEAVE_BY_BOOK` -> `lbo`: the string enums of DOC's model module, read as text."""
    out: dict[str, str] = {}
    for node in ast.parse(model_py.read_text(encoding="utf-8")).body:
        if isinstance(node, ast.ClassDef) and any(isinstance(b, ast.Name) and b.id == "Enum" for b in node.bases):
            for stmt in node.body:
                if isinstance(stmt, ast.Assign) and isinstance(stmt.targets[0], ast.Name) and isinstance(stmt.value, ast.Constant) and isinstance(stmt.value.value, str):
                    out[f"{node.name}.{stmt.targets[0].id}"] = stmt.value.value
    return out


def dotted(node: ast.expr) -> str:
    if isinstance(node, ast.Attribute):
        return f"{dotted(node.value)}.{node.attr}"
    if isinstance(node, ast.Name):
        return node.id
    raise Unsupported(f"not a dotted name: {ast.dump(node)[:80]}")


def name_or_empty(node: ast.expr) -> str:
    try:
        return dotted(node)
    except Unsupported:
        return ""


def evaluate(node: ast.expr, enums: dict[str, str], env: dict[str, JsonValue] | None = None) -> JsonValue:
    """The value of a literal-ish expression: constants, dict/list/tuple displays, DOC's enums and `settings.TO_EMAIL_ADDRESS`."""
    if isinstance(node, ast.Constant):
        value = node.value
        if isinstance(value, (str, int, float, bool)) or value is None:
            return value
        raise Unsupported(f"constant {value!r}")
    if isinstance(node, ast.Dict):
        out: Json = {}
        for k, v in zip(node.keys, node.values, strict=True):
            if k is None:
                raise Unsupported("dict unpacking")
            key = evaluate(k, enums, env)
            if not isinstance(key, str):
                raise Unsupported("non-string dict key")
            out[key] = evaluate(v, enums, env)
        return out
    if isinstance(node, (ast.List, ast.Tuple)):
        return [evaluate(e, enums, env) for e in node.elts]
    if isinstance(node, ast.Attribute):
        name = dotted(node)
        if name == "settings.TO_EMAIL_ADDRESS":
            return EMAIL_TOKEN
        for prefix in ("model.", "domain.model."):
            if name.startswith(prefix) and name[len(prefix) :] in enums:
                return enums[name[len(prefix) :]]
        raise Unsupported(f"unknown attribute {name}")
    if isinstance(node, ast.Name) and env is not None and node.id in env:
        return env[node.id]
    if isinstance(node, ast.Subscript) and env is not None:
        base = evaluate(node.value, enums, env)
        index = evaluate(node.slice, enums, env)
        if isinstance(base, list) and isinstance(index, int):
            return base[index]
    raise Unsupported(f"cannot evaluate {ast.dump(node)[:100]}")


def marks_of(fn: ast.FunctionDef) -> tuple[set[str], list[ast.Call]]:
    names: set[str] = set()
    parametrize: list[ast.Call] = []
    for d in fn.decorator_list:
        target = d.func if isinstance(d, ast.Call) else d
        name = dotted(target)
        if name.startswith("pytest.mark."):
            mark = name.removeprefix("pytest.mark.")
            names.add(mark)
            if mark == "parametrize" and isinstance(d, ast.Call):
                parametrize.append(d)
    return names, parametrize


def module_skipped(tree: ast.Module) -> bool:
    for node in tree.body:
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.Call) and dotted(node.value.func) == "pytest.skip":
            return any(kw.arg == "allow_module_level" for kw in node.value.keywords)
    return False


def helper_call(call: ast.Call) -> tuple[str, str, int]:
    """(kind, suffix, poll) of a call to one of tests/shared/utils.py's check helpers: `check_x(response, suffix=..., poll_duration=...)`."""
    kind = HELPERS[dotted(call.func)]
    suffix, poll = "html", 4
    positional = call.args[1:]
    for i, arg in enumerate(positional):
        value = evaluate(arg, {})
        if i == 0 and isinstance(value, str):
            suffix = value
        elif i == 1 and isinstance(value, int):
            poll = value
    for kw in call.keywords:
        value = evaluate(kw.value, {})
        if kw.arg == "suffix" and isinstance(value, str):
            suffix = value
        elif kw.arg == "poll_duration" and isinstance(value, int):
            poll = value
    return kind, suffix, poll


def steps_of(fn: ast.FunctionDef, enums: dict[str, str], env: dict[str, JsonValue]) -> list[Json]:
    """The test body as an ordered list of operations; raises `Unsupported` for anything that is not one of the known shapes."""
    steps: list[Json] = []
    statements: list[ast.stmt] = []
    for stmt in fn.body:
        if isinstance(stmt, ast.Expr) and isinstance(stmt.value, ast.Constant):
            continue  # docstring
        if isinstance(stmt, ast.With):
            statements.extend(stmt.body)
        else:
            statements.append(stmt)
    i = 0
    while i < len(statements):
        stmt = statements[i]
        i += 1
        if isinstance(stmt, ast.Assign) and isinstance(stmt.value, ast.Call) and isinstance(stmt.value.func, ast.Attribute) and dotted(stmt.value.func) in ("client.post", "client.get"):
            call = stmt.value
            method = dotted(call.func).split(".")[1]
            path = evaluate(call.args[0], enums, env)
            step: Json = {"op": method, "path": path}
            for kw in call.keywords:
                if kw.arg == "json":
                    step["json"] = evaluate(kw.value, enums, env)
                else:
                    raise Unsupported(f"request keyword {kw.arg}")
            steps.append(step)
        elif isinstance(stmt, ast.Expr) and isinstance(stmt.value, ast.Call) and dotted(stmt.value.func) in HELPERS:
            kind, suffix, poll = helper_call(stmt.value)
            steps.append({"op": "check", "kind": kind, "suffix": suffix, "poll_seconds": poll})
        elif isinstance(stmt, ast.Assign) and isinstance(stmt.value, ast.Call) and dotted(stmt.value.func) == "check_result":
            kind, suffix, poll = helper_call(stmt.value)
            steps.append({"op": "check", "kind": "result", "suffix": suffix, "poll_seconds": poll, "remember": True})
            # the one test that then reads the html and measures the distance between two phrases (by-chapter algorithm check)
            rest = ast.unparse(ast.Module(body=statements[i:], type_ignores=[]))
            if "is_within_distance" in rest:
                call = next(c for c in ast.walk(ast.Module(body=statements[i:], type_ignores=[])) if isinstance(c, ast.Call) and name_or_empty(c.func) == "is_within_distance")
                phrase1, phrase2, distance = (evaluate(a, enums, env) for a in call.args[1:4])
                steps.append({"op": "within_distance", "phrase1": phrase1, "phrase2": phrase2, "distance": distance})
                i = len(statements)
            else:
                raise Unsupported("check_result whose key is used by something else")
        elif isinstance(stmt, ast.Assert):
            test = stmt.test
            if (
                isinstance(test, ast.Compare)
                and isinstance(test.left, ast.Attribute)
                and dotted(test.left) == "response.status_code"
                and isinstance(test.ops[0], ast.Eq)
            ):
                steps.append({"op": "assert_status", "status": evaluate(test.comparators[0], enums, env)})
            elif isinstance(test, ast.Call) and dotted(test.func) == "response.json":
                steps.append({"op": "assert_json_truthy"})
            else:
                raise Unsupported(f"assert {ast.unparse(test)[:80]}")
        else:
            raise Unsupported(f"statement {ast.unparse(stmt)[:100]}")
    return steps


def param_rows(call: ast.Call, module_values: dict[str, JsonValue], enums: dict[str, str]) -> tuple[list[str], list[list[JsonValue]]]:
    """Names and rows of a `@pytest.mark.parametrize(names, values)` whose values are a call of a module function we know how to evaluate."""
    names_value = evaluate(call.args[0], enums)
    if not isinstance(names_value, str):
        raise Unsupported("parametrize names")
    names = [n.strip() for n in names_value.split(",")]
    values = call.args[1]
    if isinstance(values, ast.Call) and isinstance(values.func, ast.Name) and values.func.id in module_values:
        rows_value = module_values[values.func.id]
    else:
        rows_value = evaluate(values, enums)
    if not isinstance(rows_value, list):
        raise Unsupported("parametrize values")
    rows: list[list[JsonValue]] = [list(r) if isinstance(r, list) else [r] for r in rows_value]
    return names, rows


def pytest_id(values: list[JsonValue]) -> str:
    return "-".join(str(v) for v in values)


def literal_assign(tree: ast.Module, name: str, enums: dict[str, str]) -> JsonValue | None:
    for node in tree.body:
        if isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name) and node.target.id == name and node.value is not None:
            return evaluate(node.value, enums)
        if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name) and node.targets[0].id == name:
            return evaluate(node.value, enums)
    return None


def extract(tests_dir: Path, model_py: Path, defects_py: Path) -> Json:
    enums = enum_values(model_py)
    defects = literal_assign(ast.parse(defects_py.read_text(encoding="utf-8")), "RESOURCES_WITH_USFM_DEFECTS", enums)
    if not isinstance(defects, list):
        raise Unsupported("RESOURCES_WITH_USFM_DEFECTS")
    langs = sorted({str(r[0]) for r in defects if isinstance(r, list)})
    module_values: dict[str, JsonValue] = {"resources_with_usfm_defects_": defects, "languages_with_usfm_defects": [[lang] for lang in langs]}
    cases: list[Json] = []
    module_skips: list[str] = []
    for path in sorted(tests_dir.glob("test_*.py")):
        tree = ast.parse(path.read_text(encoding="utf-8"))
        module = path.stem
        if module_skipped(tree):
            module_skips.append(f"tests.e2e.doc.{module}")
            continue
        # a name defined twice in one module is one test in Python: the later definition replaces the earlier one
        last: dict[str, ast.FunctionDef] = {n.name: n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name.startswith("test_")}
        for fn in last.values():
            marks, parametrize = marks_of(fn)
            if marks & EXCLUDED_MARKS:
                continue
            skipped = "skip" in marks
            rows: list[tuple[str, dict[str, JsonValue]]] = [("", {})]
            if parametrize:
                names, value_rows = param_rows(parametrize[0], module_values, enums)
                ids = [pytest_id(r) for r in value_rows]
                seen: dict[str, int] = {}
                unique: list[str] = []
                for i in ids:  # pytest numbers ids that occur more than once: `x0`, `x1`
                    if ids.count(i) > 1:
                        unique.append(f"{i}{seen.get(i, 0)}")
                        seen[i] = seen.get(i, 0) + 1
                    else:
                        unique.append(i)
                rows = [(f"[{u}]", dict(zip(names, r, strict=True))) for u, r in zip(unique, value_rows, strict=True)]
            for suffix, env in rows:
                case: Json = {"module": module, "name": f"{fn.name}{suffix}", "id": f"tests/e2e/doc/{module}.py::{fn.name}{suffix}", "status": "skip" if skipped else "run"}
                try:
                    case["steps"] = steps_of(fn, enums, env)  # type: ignore[assignment]
                except Unsupported as e:
                    if not skipped:
                        raise Unsupported(f"{path.name}::{fn.name}: {e}") from e
                    case["steps"] = []
                    case["note"] = "skipped in DOC and its body is not one of the known shapes; not ported (it never runs)"
                cases.append(case)
    return {"source": "tests/e2e/doc", "marker_expression": "not all and not randomized and not english_randomized", "module_skips": module_skips, "cases": cases}  # type: ignore[dict-item]


def main() -> int:
    here = Path(__file__).resolve().parent
    repo = here.parent.parent.parent
    ap = argparse.ArgumentParser()
    ap.add_argument("--tests", type=Path, default=repo / "tests/e2e/doc")
    ap.add_argument("--out", type=Path, default=here.parent.parent / "e2e/cases.json")
    ap.add_argument("--check", action="store_true", help="fail when --out differs from what the Python tests say now")
    args = ap.parse_args()
    data = extract(args.tests, repo / "backend/doc/domain/model.py", repo / "backend/doc/domain/usfm_error_detection_and_fixes.py")
    text = json.dumps(data, indent=1, ensure_ascii=False) + "\n"
    cases = data["cases"]
    assert isinstance(cases, list)
    if args.check:
        if not args.out.exists() or args.out.read_text(encoding="utf-8") != text:
            sys.stderr.write(f"{args.out} is out of date: run tools/e2e/extract_cases.py\n")
            return 1
        sys.stdout.write(f"{args.out} matches the Python tests ({len(cases)} cases)\n")
        return 0
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(text, encoding="utf-8")
    run = sum(1 for c in cases if isinstance(c, dict) and c["status"] == "run")
    sys.stdout.write(f"{len(cases)} cases ({run} run, {len(cases) - run} skipped), {len(data['module_skips'])} modules skipped as a whole -> {args.out}\n")  # type: ignore[arg-type]
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
