#!/usr/bin/env bash
# Proof that the DEFAULT stack makes its documents with no Python code of DOC's: run in the directory of docker-compose.yml, after a stack started with no DOC_*
# overrides has answered a docx request and a PDF request (ci/smoke.sh with SMOKE_PRINCE=1). Reads the worker's log, the list of running services and the
# processes and files of the containers; prints one PROOF line and exits 1 with the reason when any assertion is false.
#   OUT=../ci-out bash ci/default-engine-proof.sh
# The only Python allowed in a production image is WeasyPrint (a pip package in a venv, run as the command `weasyprint`: the PDF fallback, not DOC code).
set -uo pipefail
OUT="${OUT:-ci-out}"; mkdir -p "$OUT"
log="$OUT/worker-default-engine.log"
docker compose logs --no-color worker > "$log" 2>&1
fail() { echo "FAIL default engine: $*"; exit 1; }

# 1. exactly the eight services (the second worker serves the STET and Passages kinds; the Passages and STET UIs are their own services)
services=$(docker compose ps --services | sort | tr '\n' ' ')
echo "running services: $services"
[ "$services" = "api frontend frontend-passages frontend-stet gateway valkey worker worker-apps " ] || fail "the running services are not exactly api frontend frontend-passages frontend-stet gateway valkey worker worker-apps: $services"

# 2. the documents: docx by the core, PDF by Prince run directly, no fallback
grep -q 'docx written by the core' "$log" || fail "no docx was written by the core"
grep -qE 'docx_worker\.py|pdf_worker\.py|seam_server\.py|python docx worker|persistent docx worker' "$log" && fail "a Python worker script was used"
grep -q '"engine":"prince"' "$log" || fail "no PDF was made by Prince itself"
grep -q 'pdf engine finished' "$log" || fail "no 'pdf engine finished' line: the PDF did not go through the direct path"
grep -q 'pdf_engine_fallback' "$log" && fail "Prince fell back to WeasyPrint in the smoke test"

# 3. no Python process of DOC in any container (every process's command line, read from /proc: the images have no ps). A `python ... weasyprint` process
# (the PDF fallback command) is the one allowed exception; there is none running when the PDF came from Prince.
procs='for p in /proc/[0-9]*; do [ -r "$p/cmdline" ] && echo "$(basename "$p") $(tr "\0" " " < "$p/cmdline")"; done'
for svc in worker api; do
  list=$(docker compose exec -T "$svc" sh -c "$procs" 2>/dev/null) || fail "cannot list the processes of $svc"
  echo "$list" > "$OUT/processes-$svc.txt"
  echo "processes in $svc: $(echo "$list" | wc -l)"
  echo "$list" | grep -i 'python' | grep -vi 'weasyprint' && fail "a Python process is running in $svc (above)"
done
docker compose exec -T worker sh -c 'ls /proc/[0-9]*/cmdline >/dev/null' || fail "worker /proc not readable"

# 4. WeasyPrint stays in the worker image as the PDF fallback command (a pip package in a venv, not DOC code)
wp=$(docker compose exec -T worker weasyprint --version 2>&1) || fail "weasyprint does not work in the worker container: $wp"
echo "weasyprint in the worker: $wp"

# 5. no DOC Python file anywhere in the worker and api images
for svc in worker api; do
  found=$(docker compose exec -T "$svc" sh -c "find / -xdev \( -name gen_docx.py -o -name docx_worker.py -o -name pdf_worker.py -o -name seam_server.py -o -name pdf_look.py \) 2>/dev/null")
  [ -z "$found" ] || fail "DOC Python files in $svc: $found"
  for path in /app/python /app/python/docx /python /python/docx /app/gen_docx.py /app/docx_worker.py; do
    docker compose exec -T "$svc" test ! -e "$path" || fail "$path exists in $svc"
  done
done
# the API image has no Python interpreter at all
docker compose exec -T api sh -c 'command -v python3 python' >/dev/null 2>&1 && fail "the api image contains a Python interpreter"

echo "PROOF: default stack (services: $services), docx written by the core inside doc-jobd, PDF by Prince run by the worker (direct), no DOC Python process or file in worker or api, weasyprint available as the fallback command ($wp)"
