#!/usr/bin/env bash
# Operations scenarios against the running compose stack (run in the directory of docker-compose.yml, after the stack is healthy):
#   OUT=ci-out SOAK_MINUTES=8 bash ci/ops.sh [scenario ...]        scenarios: limits apps appkill drain kill engine valkey api burst rollback soak   (default: all, in that order)
# One line per check: PASS/FAIL name seconds detail. Exit 1 if any FAIL. Evidence (logs, JSON) goes to $OUT/ops-*.
# The scenarios are the P6 fault tests carried over to containers: SIGTERM drain, SIGKILL mid-job (docker kill and a crash inside the container), Valkey restart, API crash, burst, soak, rollback.
set -uo pipefail
API="${API:-http://localhost:5005}"; FILES="${FILES:-http://localhost:8089}"
OUT="${OUT:-ci-out}"; mkdir -p "$OUT"
SOAK_MINUTES="${SOAK_MINUTES:-8}"; SOAK_RATE="${SOAK_RATE:-1}"
lg() { python3 ci/loadgen.py "$1" "$API" "${@:2}"; }   # lg <command> <args...>: loadgen takes the command first, then the API address
fail=0
now() { date +%s; }
pass() { printf 'PASS %-34s %5ss %s\n' "$1" "$2" "${3:-}"; }
bad() { printf 'FAIL %-34s %5ss %s\n' "$1" "$2" "${3:-}"; fail=1; }
cid() { docker compose ps -a -q "$1" | head -1; }
state_text() { curl -fsS --max-time 10 "$API/task_status/$1" 2>/dev/null | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["state"])' 2>/dev/null || echo UNREACHABLE; }
wait_running() { # service seconds: running (and healthy when it has a check)
  local svc="$1" deadline=$(( $(now) + $2 )) id h s
  while [ "$(now)" -lt "$deadline" ]; do
    id=$(cid "$svc"); s=$(docker inspect -f '{{.State.Status}}' "$id" 2>/dev/null); h=$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{end}}' "$id" 2>/dev/null)
    [ "$s" = running ] && { [ -z "$h" ] || [ "$h" = healthy ]; } && return 0
    sleep 2
  done
  return 1
}
crash() { # service process-pattern: SIGKILL the service's main process from inside its container (a crash; `docker kill` counts as a manual stop and is not restarted)
  docker exec "$(cid "$1")" sh -c "for p in /proc/[0-9]*; do pid=\${p#/proc/}; [ \"\$pid\" = \"\$\$\" ] && continue; if tr '\\0' ' ' < \$p/cmdline 2>/dev/null | grep -q '$2'; then kill -9 \$pid; fi; done" >/dev/null 2>&1
}
wait_api() { # until the API answers through the gateway (a recreated container needs a moment before the gateway reaches it)
  for _ in $(seq 1 45); do curl -fsS --max-time 3 "$API/health/status" >/dev/null 2>&1 && return 0; sleep 2; done
  return 1
}
restart_gateway() { # the gateway resolves the API's address once, when it starts: after the API container is recreated, restart it and wait until the API answers through it
  docker compose restart gateway >/dev/null 2>&1; wait_running gateway 60
  wait_api || bad gateway-after-api-recreate 0 "the API does not answer through the gateway after the gateway was restarted"
}
restart_count() { docker inspect -f '{{.RestartCount}}' "$(cid "$1")" 2>/dev/null; }
until_processing() { # task id, timeout: wait until the job has left the queue and is working (any state but the first two)
  local deadline=$(( $(now) + $2 )) st
  while [ "$(now)" -lt "$deadline" ]; do
    st=$(curl -fsS --max-time 10 "$API/task_status/$1" 2>/dev/null | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["state"])' 2>/dev/null)
    case "$st" in ""|PENDING|"Receiving request"|SUCCESS|FAILURE) ;; *) echo "$st"; return 0;; esac
    sleep 0.3
  done
  return 1
}
until_state() { # task id, state substring, timeout: wait until the job reports a state that contains the text (the job is then inside that stage)
  local deadline=$(( $(now) + $3 )) st
  while [ "$(now)" -lt "$deadline" ]; do
    st=$(curl -fsS --max-time 10 "$API/task_status/$1" 2>/dev/null | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["state"])' 2>/dev/null)
    case "$st" in *"$2"*) echo "$st"; return 0;; SUCCESS|FAILURE) return 1;; esac
    sleep 0.2
  done
  return 1
}
until_app() { # task id, stet|passages, timeout: wait until the app job has left the queue and is working (its progress string is any state but PENDING)
  local deadline=$(( $(now) + $3 )) st
  while [ "$(now)" -lt "$deadline" ]; do
    st=$(curl -fsS --max-time 10 "$API/$2/task_status/$1" 2>/dev/null | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["state"])' 2>/dev/null)
    case "$st" in ""|PENDING|"Receiving request"|SUCCESS|FAILURE) ;; *) echo "$st"; return 0;; esac
    sleep 0.3
  done
  echo "(not seen working)"; return 1
}
ALL=(limits apps appkill drain kill engine valkey api burst rollback soak)
LIST=("$@"); [ "${#LIST[@]}" -eq 0 ] && LIST=("${ALL[@]}")
want() { for w in "${LIST[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want limits; then
  t=$(now); docker compose ps -a > "$OUT/ops-ps-start.txt"
  # resource limits actually applied (docker inspect), restart policy and stop grace period per container
  {
    echo "service memory_limit_mb nano_cpus restart_policy stop_timeout"
    for s in valkey api worker worker-apps gateway frontend; do
      id=$(cid "$s"); [ -z "$id" ] && continue
      mem=$(docker inspect -f '{{.HostConfig.Memory}}' "$id")
      echo "$s $(( mem / 1048576 )) $(docker inspect -f '{{.HostConfig.NanoCpus}} {{.HostConfig.RestartPolicy.Name}} {{index .Config "StopTimeout"}}' "$id")"
    done
  } | tee "$OUT/ops-limits.txt"
  if awk 'NR>1 && $2==0 {bad=1} END {exit bad}' "$OUT/ops-limits.txt"; then pass limits-applied "$(( $(now) - t ))" "every service has a memory limit"; else bad limits-applied "$(( $(now) - t ))" "a service runs without a memory limit"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
# The second worker (same image, DOC_JOBD_KINDS=stet.docx,passages.docx): it is up next to the DOC worker, has a memory limit of its own, and DOC's documents
# are made with it stopped and again with it running (each kind is on its own stream, so neither worker can take the other's jobs).
if want apps; then
  t=$(now)
  ups=$(curl -fsS --max-time 10 "$API/metrics" 2>/dev/null | grep -c '^doc_worker_up{.*role="worker"} 1$')
  mem_doc=$(docker inspect -f '{{.HostConfig.Memory}}' "$(cid worker)"); mem_apps=$(docker inspect -f '{{.HostConfig.Memory}}' "$(cid worker-apps)")
  kinds_doc=$(docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$(cid worker)" | grep '^DOC_JOBD_KINDS='); kinds_apps=$(docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$(cid worker-apps)" | grep '^DOC_JOBD_KINDS=')
  if [ "$ups" -ge 2 ] && [ "$mem_apps" != 0 ] && [ "$mem_apps" != "$mem_doc" ]; then pass two-workers-up "$(( $(now) - t ))" "$ups workers report alive; limits $(( mem_doc / 1048576 )) MB (DOC) and $(( mem_apps / 1048576 )) MB (apps); $kinds_doc; $kinds_apps"; else bad two-workers-up "$(( $(now) - t ))" "workers up=$ups doc=$mem_doc apps=$mem_apps"; fi
  t=$(now); docker compose stop -t 30 worker-apps >/dev/null 2>&1
  id=$(lg submit doc 7); with_apps_down=$(lg wait "$id" 180 | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  docker compose start worker-apps >/dev/null 2>&1; wait_running worker-apps 120
  id=$(lg submit doc 8); with_apps_up=$(lg wait "$id" 180 | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  if [ "$with_apps_down" = SUCCESS ] && [ "$with_apps_up" = SUCCESS ]; then pass doc-with-apps-worker-down-and-up "$(( $(now) - t ))" "a DOC document is made with worker-apps stopped ($with_apps_down) and running ($with_apps_up)"; else bad doc-with-apps-worker-down-and-up "$(( $(now) - t ))" "stopped=$with_apps_down running=$with_apps_up"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
# Stage 8: a STET job and a Passages job in flight on the apps worker (DOC_JOBD_KINDS=stet.docx,passages.docx) while it is killed, twice: `docker kill -s KILL` (a manual
# stop: started again by hand) and a crash of the process inside the container (the restart policy acts). Both documents must arrive (retry, lease, fencing: the jobs of
# the other worker are untouched), a DOC document made on the other worker meanwhile must arrive too, and a repeated request must be a cache hit with the same key.
if want appkill; then
  appstate() { python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null; }
  wait_app() { lg wait "$1" "$2" "$3" | appstate; } # task id, timeout, stet|passages
  for how in kill crash; do
    t=$(now)
    sid=$(lg submit stet $([ "$how" = kill ] && echo 0 || echo 4) 2>/dev/null) || sid=$(lg submit stet 0)
    pid=$(lg submit passages $([ "$how" = kill ] && echo 0 || echo 1))
    sst=$(until_app "$sid" stet 90); pst=$(until_app "$pid" passages 90)
    echo "appkill($how): stet $sid in '$sst', passages $pid in '$pst' when worker-apps is killed"
    if [ "$how" = kill ]; then docker kill -s KILL "$(cid worker-apps)" >/dev/null 2>&1; before=0
    else before=$(restart_count worker-apps); crash worker-apps '^/usr/local/bin/doc-jobd'; fi
    k0=$(now)
    if [ "$how" = kill ]; then
      restarted=no; for _ in $(seq 1 15); do sleep 2; [ "$(docker inspect -f '{{.State.Status}}' "$(cid worker-apps)" 2>/dev/null)" = running ] && { restarted=yes; break; }; done
      [ "$restarted" = no ] && docker compose start worker-apps >/dev/null 2>&1
    else
      restarted=no; for _ in $(seq 1 30); do sleep 2; [ "$(restart_count worker-apps)" != "$before" ] && [ "$(docker inspect -f '{{.State.Status}}' "$(cid worker-apps)" 2>/dev/null)" = running ] && { restarted=yes; break; }; done
    fi
    wait_running worker-apps 120
    # a DOC document on the other worker, made while the apps worker was down and coming back
    did=$(lg submit doc $(( 30 + $([ "$how" = kill ] && echo 0 || echo 1) ))); dstate=$(lg wait "$did" 240 | appstate)
    sres=$(wait_app "$sid" 600 stet); pres=$(wait_app "$pid" 600 passages)
    docker compose logs --no-color --timestamps worker-apps > "$OUT/ops-appkill-$how-worker-apps.log" 2>&1
    if [ "$sres" = SUCCESS ] && [ "$pres" = SUCCESS ] && [ "$dstate" = SUCCESS ]; then
      pass "appkill-$how-midjob-recovery" "$(( $(now) - t ))" "STET $sres (was '$sst') and Passages $pres (was '$pst') arrived after worker-apps was killed ($how); DOC document on the other worker $dstate; policy restarted by itself: $restarted"
    else bad "appkill-$how-midjob-recovery" "$(( $(now) - t ))" "stet=$sres passages=$pres doc=$dstate"; fi
    # the same request again is the cached document: same key, and no new work
    t=$(now)
    sid2=$(lg submit stet $([ "$how" = kill ] && echo 0 || echo 4)); sres2=$(wait_app "$sid2" 120 stet)
    k1=$(curl -fsS "$API/stet/task_status/$sid" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("result"))' 2>/dev/null)
    k2=$(curl -fsS "$API/stet/task_status/$sid2" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("result"))' 2>/dev/null)
    if [ "$sres2" = SUCCESS ] && [ -n "$k1" ] && [ "$k1" = "$k2" ]; then pass "appkill-$how-cache-hit" "$(( $(now) - t ))" "the repeated STET request returned the same document key ($k1)"; else bad "appkill-$how-cache-hit" "$(( $(now) - t ))" "keys '$k1' and '$k2', state $sres2"; fi
  done
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want drain; then
  t=$(now)
  id=$(lg submit doc 29) && stage=$(until_processing "$id" 60)
  echo "drain: task $id in state '$stage' when SIGTERM is sent"
  s0=$(now); docker compose stop -t 130 worker >/dev/null 2>&1; stop_s=$(( $(now) - s0 ))
  code=$(docker inspect -f '{{.State.ExitCode}}' "$(cid worker)" 2>/dev/null)
  docker compose logs --no-color --timestamps worker > "$OUT/ops-drain-worker.log" 2>&1
  final=$(state_text "$id")
  # a job in flight when SIGTERM arrives either finishes during the drain or is recovered by the restarted worker: it must end SUCCESS either way
  docker compose start worker >/dev/null 2>&1; wait_running worker 120
  after=$(lg wait "$id" 180 | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  if [ "$code" = 0 ] && grep -q "draining" "$OUT/ops-drain-worker.log" && [ "$after" = SUCCESS ]; then pass sigterm-drain "$(( $(now) - t ))" "exit $code after ${stop_s}s; state at exit: $final; final: $after"; else bad sigterm-drain "$(( $(now) - t ))" "exit=$code stop=${stop_s}s state_at_exit=$final final=$after"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want kill; then
  # (a) `docker kill -s KILL`: the engine treats it as a manual stop, so the restart policy does not act; an operator starts the service again. The job must still be recovered.
  t=$(now)
  id=$(lg submit docx 28) && stage=$(until_processing "$id" 60)
  echo "kill: task $id in state '$stage' when the worker is SIGKILLed with docker kill"
  docker kill -s KILL "$(cid worker)" >/dev/null 2>&1; k0=$(now)
  restarted=no; for _ in $(seq 1 15); do sleep 2; [ "$(docker inspect -f '{{.State.Status}}' "$(cid worker)" 2>/dev/null)" = running ] && { restarted=yes; break; }; done
  [ "$restarted" = no ] && docker compose start worker >/dev/null 2>&1
  wait_running worker 120
  res=$(lg wait "$id" 240); state=$(echo "$res" | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  docker compose logs --no-color --timestamps worker > "$OUT/ops-kill-worker.log" 2>&1
  if [ "$state" = SUCCESS ]; then pass sigkill-midjob-recovery "$(( $(now) - t ))" "document arrived after docker kill -s KILL; restart policy acted by itself: $restarted (manual kill: started by hand, healthy after $(( $(now) - k0 ))s)"; else bad sigkill-midjob-recovery "$(( $(now) - t ))" "state=$state restarted_by_policy=$restarted $res"; fi
  # (b) a crash of the worker process inside its container (what an OOM kill or a segfault looks like to the engine): the restart policy acts and the job is recovered
  t=$(now)
  id=$(lg submit docx 26) && stage=$(until_processing "$id" 60)
  before=$(restart_count worker)
  echo "crash: task $id in state '$stage' when the worker process is SIGKILLed inside its container"
  crash worker '^/usr/local/bin/doc-jobd'; k0=$(now)
  ok=no; for _ in $(seq 1 30); do sleep 2; [ "$(restart_count worker)" != "$before" ] && [ "$(docker inspect -f '{{.State.Status}}' "$(cid worker)" 2>/dev/null)" = running ] && { ok=yes; break; }; done
  wait_running worker 120; r_s=$(( $(now) - k0 ))
  res=$(lg wait "$id" 240); state=$(echo "$res" | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  docker compose logs --no-color --timestamps worker > "$OUT/ops-crash-worker.log" 2>&1
  if [ "$ok" = yes ]; then pass restart-policy-worker "$r_s" "unless-stopped restarted the crashed worker (restart count $before -> $(restart_count worker)), healthy again after ${r_s}s"; else bad restart-policy-worker "$r_s" "no restart by the policy within 60 s"; fi
  if [ "$state" = SUCCESS ]; then pass crash-midjob-recovery "$(( $(now) - t ))" "document arrived after the worker process crashed mid-job"; else bad crash-midjob-recovery "$(( $(now) - t ))" "state=$state $res"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want engine; then
  # The DEFAULT path: the PDF engine (WeasyPrint here: the load generator does not ask for Prince) is a child of the worker; it is SIGKILLed mid-conversion. The worker is not
  # restarted (it is not the process that died); the attempt fails as a transient error (`pdf_engine_crashed`), is retried and the job ends with a PDF.
  t=$(now)
  id=$(lg submit pdf 25) && stage=$(until_state "$id" "Converting to PDF" 120)
  before=$(restart_count worker)
  echo "engine: task $id in state '$stage' when the PDF engine (a child of the worker) is SIGKILLed"
  crash worker 'weasyprint'; k0=$(now)
  res=$(lg wait "$id" 300); state=$(echo "$res" | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  docker compose logs --no-color --timestamps worker > "$OUT/ops-engine-crash.log" 2>&1
  if grep -q 'pdf_engine_crashed' "$OUT/ops-engine-crash.log"; then pass engine-crash-detected "$(( $(now) - k0 ))" "the worker saw the engine die (pdf_engine_crashed) and retried"; else bad engine-crash-detected "$(( $(now) - k0 ))" "no pdf_engine_crashed in the worker log (the engine was not running when it was killed?)"; fi
  if [ "$state" = SUCCESS ]; then pass engine-crash-midjob-recovery "$(( $(now) - t ))" "PDF arrived after its engine was killed mid-conversion; worker restarts $before -> $(restart_count worker)"; else bad engine-crash-midjob-recovery "$(( $(now) - t ))" "state=$state $res"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want valkey; then
  t=$(now)
  old=$(lg submit doc 1) && lg wait "$old" 120 >/dev/null
  pending=$(lg submit docx 27)       # in flight across the restart
  docker compose restart valkey >/dev/null 2>&1; wait_running valkey 60
  kept=$(state_text "$old")
  fin=$(lg wait "$pending" 240 | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  new=$(lg submit doc 12) && ns=$(lg wait "$new" 120 | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  docker compose exec -T valkey sh -c 'valkey-cli info persistence | grep -E "aof_enabled|aof_last_write_status|loading"' > "$OUT/ops-valkey-persistence.txt" 2>&1
  if [ "$kept" = SUCCESS ] && [ "$fin" = SUCCESS ] && [ "$ns" = SUCCESS ]; then pass valkey-restart "$(( $(now) - t ))" "old record $kept, in-flight job $fin, new job $ns (AOF)"; else bad valkey-restart "$(( $(now) - t ))" "old=$kept in_flight=$fin new=$ns"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want api; then
  t=$(now)
  before=$(restart_count api)
  crash api '^/usr/local/bin/doc-jobd'; k0=$(now)
  ok=no; for _ in $(seq 1 30); do sleep 2; [ "$(restart_count api)" != "$before" ] && [ "$(docker inspect -f '{{.State.Status}}' "$(cid api)" 2>/dev/null)" = running ] && { ok=yes; break; }; done
  wait_running api 120; r_s=$(( $(now) - k0 ))
  new=$(lg submit doc 14) && ns=$(lg wait "$new" 120 | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  # SIGTERM on the API (docker compose stop): exits 0 promptly
  s0=$(now); docker compose stop -t 30 api >/dev/null 2>&1; stop_s=$(( $(now) - s0 )); code=$(docker inspect -f '{{.State.ExitCode}}' "$(cid api)" 2>/dev/null)
  docker compose start api >/dev/null 2>&1; wait_running api 120
  if [ "$ok" = yes ] && [ "$ns" = SUCCESS ] && [ "$code" = 0 ]; then pass api-crash-and-sigterm "$(( $(now) - t ))" "the policy restarted the crashed API (healthy after ${r_s}s); new job $ns; SIGTERM exit $code in ${stop_s}s"; else bad api-crash-and-sigterm "$(( $(now) - t ))" "restarted=$ok new=$ns sigterm_exit=$code"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want burst; then
  t=$(now)
  bash ci/stats-sampler.sh "$OUT/ops-burst-stats.csv" 2 & sampler=$!
  res=$(lg burst 24 600); rc=$?; res=$(echo "$res" | tail -1)
  kill "$sampler" 2>/dev/null
  echo "$res" > "$OUT/ops-burst.json"
  if [ "$rc" = 0 ]; then pass burst-24 "$(( $(now) - t ))" "$res"; else bad burst-24 "$(( $(now) - t ))" "$res"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want rollback; then
  t=$(now)
  old=$(lg submit doc 5) && lg wait "$old" 120 >/dev/null; key=$(curl -fsS "$API/task_status/$old" | python3 -c 'import sys,json; print(json.load(sys.stdin)["result"])')
  before=$(docker run --rm -v doc-rs_output:/o:ro alpine sh -c 'ls /o | wc -l')
  # the rollback mechanism (the only one: there is no engine switch any more): another image tag for the same service, same volumes, same Valkey
  docker tag "doc-rs/core:${DOC_RS_TAG:-local}" "doc-rs/core:rollback"
  docker tag "doc-rs/worker:${DOC_RS_TAG:-local}" "doc-rs/worker:rollback"
  DOC_RS_TAG=rollback docker compose up -d --no-build api worker >/dev/null 2>&1
  wait_running api 120; wait_running worker 120
  restart_gateway   # a recreated API container may get another address and the gateway resolves it once, at start (RUNBOOK, rolling back)
  img=$(docker inspect -f '{{.Config.Image}}' "$(cid worker)")
  code=$(curl -s -o /dev/null -w '%{http_code}' "$FILES/$key.html")
  new=$(lg submit doc 16) && ns=$(lg wait "$new" 120 | python3 -c 'import sys,json; print(json.load(sys.stdin)["state"])' 2>/dev/null)
  after=$(docker run --rm -v doc-rs_output:/o:ro alpine sh -c 'ls /o | wc -l')
  DOC_RS_TAG="${DOC_RS_TAG:-local}" docker compose up -d --no-build api worker >/dev/null 2>&1; wait_running api 120; wait_running worker 120; restart_gateway
  if [ "$code" = 200 ] && [ "$ns" = SUCCESS ] && [ "$after" -ge "$before" ]; then pass rollback-image-tag "$(( $(now) - t ))" "worker ran $img on the same volumes: earlier document still served ($code), new document $ns, files $before -> $after; switched back"; else bad rollback-image-tag "$(( $(now) - t ))" "earlier=$code new=$ns files $before -> $after image=$img"; fi
fi

# ---------------------------------------------------------------------------------------------------------------------------------------------
if want soak; then
  t=$(now)
  restarts_before=$(for s in api worker valkey gateway; do docker inspect -f '{{.RestartCount}}' "$(cid "$s")"; done | tr '\n' ' ')
  bash ci/stats-sampler.sh "$OUT/ops-soak-stats.csv" 10 & sampler=$!
  lg soak "$SOAK_MINUTES" "$SOAK_RATE" "$OUT/ops-soak.json" > "$OUT/ops-soak.txt" 2>&1; rc=$?
  kill "$sampler" 2>/dev/null
  restarts_after=$(for s in api worker valkey gateway; do docker inspect -f '{{.RestartCount}}' "$(cid "$s")"; done | tr '\n' ' ')
  docker compose ps -a > "$OUT/ops-ps-end.txt"
  sum=$(tail -1 "$OUT/ops-soak.txt" | cut -c1-400)
  if [ "$rc" = 0 ] && [ "$restarts_before" = "$restarts_after" ]; then pass "soak-${SOAK_MINUTES}min" "$(( $(now) - t ))" "$sum restarts $restarts_before-> $restarts_after"; else bad "soak-${SOAK_MINUTES}min" "$(( $(now) - t ))" "rc=$rc restarts $restarts_before-> $restarts_after $sum"; fi
fi

[ "$fail" = 0 ] && echo "OPS: all scenarios passed" || echo "OPS: FAILED"
exit "$fail"
