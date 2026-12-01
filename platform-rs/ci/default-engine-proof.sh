#!/usr/bin/env bash
# Proof that the DEFAULT stack makes its documents without Python: run in the directory of docker-compose.yml, after a stack started with no DOC_* overrides has
# answered a docx request and a PDF request (ci/smoke.sh with SMOKE_PRINCE=1). Reads the worker's log and the list of running services; prints one PROOF line and
# exits 1 with the reason when any assertion is false.
#   OUT=../ci-out bash ci/default-engine-proof.sh
set -uo pipefail
OUT="${OUT:-ci-out}"; mkdir -p "$OUT"
log="$OUT/worker-default-engine.log"
docker compose logs --no-color worker > "$log" 2>&1
fail() { echo "FAIL default engine: $*"; exit 1; }
services=$(docker compose ps --services)
echo "running services: $(echo "$services" | tr '\n' ' ')"
echo "$services" | grep -qx pyworker && fail "the Python service (pyworker) is running in the default stack"
echo "DOC_DOCX_ENGINE / DOC_PDF_PATH / DOC_PDF_ENGINE in the worker: $(docker compose exec -T worker sh -c 'echo "$DOC_DOCX_ENGINE $DOC_PDF_PATH $DOC_PDF_ENGINE"')"
grep -q 'docx_engine=Core' "$log" || fail "the worker did not start with docx_engine=Core: $(grep -m1 'docx_engine' "$log" | cut -c1-300)"
grep -q 'docx written by the core' "$log" || fail "no docx was written by the core"
grep -q 'persistent docx worker started' "$log" && fail "a Python docx pool was started"
grep -q 'docx engines identical' "$log" && fail "the worker ran in compare mode"
grep -qE 'docx_worker\.py|pdf_worker\.py|seam_server\.py|python docx worker' "$log" && fail "a Python worker script was used"
grep -q '"engine":"prince"' "$log" || fail "no PDF was made by Prince itself"
grep -q 'pdf engine finished' "$log" || fail "no 'pdf engine finished' line: the PDF did not go through the direct path"
grep -q 'pdf_engine_fallback' "$log" && fail "Prince fell back to WeasyPrint in the smoke test"
echo "PROOF: default stack (no pyworker running), docx made by engine core in the worker, PDF made by Prince run by the worker itself (direct path)"
