# The STET UI (stage 7). Build context: platform-rs/ (the package, the kit and the contract sit side by side):
#   docker build -f frontend-stet/Dockerfile .
# Same Node as DOC's frontend/Dockerfile, same SvelteKit adapter (node); the public settings are read at run time as DOC's are.
FROM node:26-bookworm-slim AS build-stage

WORKDIR /app/frontend-stet
COPY frontend-stet/package*.json ./
RUN npm ci
COPY frontend-stet/ ./
COPY frontend-kit/ /app/frontend-kit/
COPY contract/stet-openapi.json /app/contract/stet-openapi.json
# the message catalog of doc-l10n, read by src/lib/l10n.test.ts (svelte-check types the JSON imports)
COPY crates/doc-l10n/catalog/en.json /app/crates/doc-l10n/catalog/en.json
# the web message catalog of doc-l10n (the English of the `common` and `stet` areas is compiled into the pages through the $catalog alias; the drafts are read by the kit's unit tests)
COPY crates/doc-l10n/catalog/web /app/crates/doc-l10n/catalog/web
COPY crates/doc-l10n/tests/fixtures/sefer_style /app/crates/doc-l10n/tests/fixtures/sefer_style
RUN npm run check
RUN npm run build

FROM node:26-bookworm-slim AS production

WORKDIR /app
ARG PUBLIC_DOC_VERSION_ARG
ARG PUBLIC_DOC_BUILD_TIMESTAMP_ARG
ENV PUBLIC_DOC_VERSION=${PUBLIC_DOC_VERSION_ARG}
ENV PUBLIC_DOC_BUILD_TIMESTAMP=${PUBLIC_DOC_BUILD_TIMESTAMP_ARG}
COPY --from=build-stage /app/frontend-stet/package*.json ./
RUN npm ci --omit=dev
COPY --from=build-stage /app/frontend-stet/build ./build

ENV PORT=8002 HOST=0.0.0.0 NODE_ENV=production
EXPOSE 8002
USER 1000
CMD ["node", "build/index.js"]
