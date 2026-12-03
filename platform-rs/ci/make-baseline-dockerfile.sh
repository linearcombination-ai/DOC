#!/usr/bin/env bash
# Print DOC's own Dockerfile (repository root) with the `mypy --strict` RUN lines removed, nothing else changed (they type-check DOC's own code
# and are not part of what the end-to-end tests compare).
# The result is used (a) as the image DOC's FastAPI + Celery baseline stack runs, and (b) as the test-runner image (DOC's tests import DOC's own
# `doc` package) for both stacks. Usage: bash ci/make-baseline-dockerfile.sh > /tmp/Dockerfile.baseline && docker build -f /tmp/Dockerfile.baseline <repo root>
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
sed \
  -e '/^RUN mypy --strict/d' \
  "$HERE/Dockerfile"
