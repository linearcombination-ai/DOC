# syntax=docker/dockerfile:1.7
#
# The Rust shell + core + job runner (`doc-jobd`): one small image, two roles (DOC_JOBD_ROLE=api | worker).
# Build context: the repository root (the HTML header templates come from DOC's own backend/templates).
#
#   docker build -f platform-rs/containers/core.Dockerfile -t doc-rs/core:local .
#
# Stages: kitchen (read-only clone of scripture-kitchen, the core's dependency) -> planner/builder (cargo-chef: the
# dependency layer is cached until Cargo.lock changes) -> runtime (debian slim, git for clones, non-root, health check)
# -> worker (the runtime plus the PDF engines the worker runs itself: Prince, WeasyPrint's command line (the only Python, not DOC code), and the fonts).
# The LAST stage, `api`, is the default target and the API image (the runtime and nothing else); `--target worker` is the worker image (compose builds both).

ARG CHEF_IMAGE=lukemathwalker/cargo-chef:latest-rust-1.100.0-bookworm
ARG RUNTIME_IMAGE=debian:bookworm-slim
ARG KITCHEN_REPO=https://github.com/WycliffeAssociates/scripture-kitchen
ARG KITCHEN_REF=v0.1.24

# hadolint ignore=DL3006
FROM ${CHEF_IMAGE} AS chef
WORKDIR /build/platform-rs

FROM chef AS kitchen
ARG KITCHEN_REPO
ARG KITCHEN_REF
RUN git clone --depth 1 --branch "${KITCHEN_REF}" "${KITCHEN_REPO}" /build/platform-rs/_exp/kitchen \
 && git -C /build/platform-rs/_exp/kitchen rev-parse HEAD > /kitchen.rev \
 && rm -rf /build/platform-rs/_exp/kitchen/.git

FROM chef AS planner
COPY platform-rs/Cargo.toml platform-rs/Cargo.lock ./
COPY platform-rs/crates ./crates
COPY --from=kitchen /build/platform-rs/_exp ./_exp
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
ENV CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0
# The Cargo features of the build. EMPTY for every product image (the default, and the only value any product compose file or product job uses). The comparison jobs of CI
# (workflow job `build-parity`) pass the Python-parity feature here to build the image they compare with DOC's Python, tagged `:parity`; see the parity compose overlay of platform-rs.
ARG CARGO_FEATURES=""
COPY --from=planner /build/platform-rs/recipe.json recipe.json
COPY --from=kitchen /build/platform-rs/_exp ./_exp
RUN cargo chef cook --release --recipe-path recipe.json
COPY platform-rs/Cargo.toml platform-rs/Cargo.lock ./
COPY platform-rs/crates ./crates
RUN cargo build --release --locked -p doc-jobd ${CARGO_FEATURES:+--features "$CARGO_FEATURES"} \
 && strip target/release/doc-jobd

# hadolint ignore=DL3006
FROM ${RUNTIME_IMAGE} AS runtime
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl git \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 doc \
 && useradd --system --uid 10001 --gid 10001 --home-dir /app --shell /usr/sbin/nologin doc \
 && mkdir -p /app/document_output /app/assets_download /app/templates \
 && chown -R doc:doc /app
COPY --from=builder /build/platform-rs/target/release/doc-jobd /usr/local/bin/doc-jobd
COPY --from=kitchen /kitchen.rev /app/kitchen.rev
COPY --chown=doc:doc backend/templates/html /app/templates/html
# the STET word lists and the Reviewer's Guide files: data, read at run time (never compiled in); they stay where they are in the repository until the last stage
COPY --chown=doc:doc backend/stet/data /app/data/stet
COPY --chown=doc:doc backend/passages/data /app/data/passages

ENV DOC_SHELL_ADDR=0.0.0.0:8081 \
    DOC_JOBD_ROLE=all \
    DOC_SHELL_MODE=fixed \
    DOC_SHELL_LOG_FORMAT=json \
    DOC_TEMPLATES_DIR=/app/templates/html \
    DOC_STET_DIR=/app/data/stet \
    DOC_PASSAGES_DIR=/app/data/passages \
    DOC_JOBD_OUTPUT_DIR=/app/document_output \
    RESOURCE_ASSETS_DIR=/app/assets_download \
    DOC_HEALTH_URL=http://127.0.0.1:8081/health/status \
    RUST_LOG=info
WORKDIR /app
USER 10001:10001
EXPOSE 8081 8082
HEALTHCHECK --interval=10s --timeout=5s --start-period=15s --retries=6 \
  CMD ["sh", "-c", "curl -fsS \"$DOC_HEALTH_URL\" > /dev/null"]
STOPSIGNAL SIGTERM
ENTRYPOINT ["/usr/local/bin/doc-jobd"]

# The worker image: what the worker needs to make a PDF. Same base packages, same Prince .deb and the same extra fonts as DOC's own Dockerfile, so a PDF
# comes out of the same engine with the same fonts. Prince runs in its non-commercial mode (no licence file): its notice is on the first page.
# PYTHON IN THIS IMAGE: the ONLY Python in any production image is WeasyPrint, the PDF fallback engine: a pip package installed in a venv (/opt/weasyprint) and
# called as a command (`weasyprint in.html out.pdf`), plus the python3 interpreter that package needs. It is not DOC code: no DOC Python file (python/docx,
# gen_docx.py, pdf_look.py, ...) is copied into any image (the build context allowlist, core.Dockerfile.dockerignore, does not even contain the python dir).
# The docx is made by the Rust writer inside doc-jobd. The Prince .deb is for the image's own architecture and its absence does not fail the build: the
# worker then uses WeasyPrint and says so in a finding. Keep this stage's WeasyPrint: the proof (ci/default-engine-proof.sh) runs `weasyprint --version` here.
# hadolint ignore=DL3006
FROM runtime AS worker
ARG PRINCE_VERSION=16.1-1
ARG FONTS_REPO=https://github.com/Bible-Translation-Tools/ScriptureAppBuilder-pipeline
USER 0
RUN apt-get update && apt-get install -y --no-install-recommends \
    wget fontconfig python3 python3-venv \
    pango1.0-tools libpango-1.0-0 libpangoft2-1.0-0 libharfbuzz-subset0 \
    texlive-fonts-recommended \
    fonts-khmeros fonts-lklug-sinhala fonts-tlwg-garuda-otf fonts-lohit-orya fonts-lohit-mlym fonts-lohit-knda \
    fonts-lohit-telu fonts-lohit-taml fonts-lohit-gujr fonts-lohit-guru fonts-lohit-beng-bengali fonts-lohit-deva \
    fonts-noto fonts-noto-cjk fonts-dzongkha fonts-tibetan-machine fonts-baekmuk fonts-ipafont-mincho \
    fonts-arphic-uming fonts-opensymbol fonts-liberation2 \
    libaom3 libavif15 libgif7 libjpeg62-turbo liblcms2-2 libtiff6 libwebp7 libwebpdemux2 \
 && rm -rf /var/lib/apt/lists/*
RUN set -eu; \
    arch="$(dpkg --print-architecture)"; \
    deb="prince_${PRINCE_VERSION}_debian12_${arch}.deb"; \
    if wget -nv -O "/tmp/${deb}" "https://www.princexml.com/download/${deb}"; then \
      apt-get update; apt-get install -y --no-install-recommends "/tmp/${deb}"; \
      rm -f "/tmp/${deb}"; rm -rf /var/lib/apt/lists/*; \
      prince --version; \
    else \
      echo "WARNING: Prince ${PRINCE_VERSION} is not available for ${arch}; PDF output will use WeasyPrint" >&2; \
    fi
RUN git clone --depth 1 "${FONTS_REPO}" /tmp/ScriptureAppBuilder-pipeline \
 && cp /tmp/ScriptureAppBuilder-pipeline/ContainerImage/home/fonts/*.ttf /usr/share/fonts/ \
 && rm -rf /tmp/ScriptureAppBuilder-pipeline \
 && fc-cache -f
# WeasyPrint at DOC's pinned versions (backend/requirements.txt as a constraints file; pip refuses extras such as `fonttools[woff]` there).
COPY backend/requirements.txt /tmp/doc-requirements.txt
RUN python3 -m venv /opt/weasyprint \
 && sed -E 's/\[[^]]*\]//' /tmp/doc-requirements.txt > /tmp/constraints.txt \
 && /opt/weasyprint/bin/pip install --no-cache-dir --upgrade pip \
 && /opt/weasyprint/bin/pip install --no-cache-dir -c /tmp/constraints.txt weasyprint \
 && rm /tmp/doc-requirements.txt /tmp/constraints.txt \
 && ln -s /opt/weasyprint/bin/weasyprint /usr/local/bin/weasyprint \
 && weasyprint --version
ENV DOC_PRINCE_BIN=prince \
    DOC_WEASYPRINT_BIN=weasyprint
USER 10001:10001

# The API image: the runtime stage as it is (no PDF engines, no fonts, no Python at all). It is the last stage so that a build with no `--target` makes it.
# hadolint ignore=DL3006
FROM runtime AS api
