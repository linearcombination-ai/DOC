# The Passages UI (stage 4 step 3). Build context: platform-rs/ (the package, the kit and the contract sit side by side):
#   docker build -f frontend-passages/Dockerfile .
# Same Node as DOC's frontend/Dockerfile, same SvelteKit adapter (node); the public settings are read at run time as DOC's are.
FROM node:26-bookworm-slim AS build-stage

WORKDIR /app/frontend-passages
COPY frontend-passages/package*.json ./
RUN npm ci
COPY frontend-passages/ ./
COPY frontend-kit/ /app/frontend-kit/
COPY contract/passages-openapi.json /app/contract/passages-openapi.json
# the web message catalog of doc-l10n (the English of the `common` and `passages` areas is compiled into the pages through the $catalog alias; the drafts are read by the kit's unit tests)
COPY crates/doc-l10n/catalog/web /app/crates/doc-l10n/catalog/web
RUN npm run check
RUN npm run build

FROM node:26-bookworm-slim AS production

WORKDIR /app
ARG PUBLIC_DOC_VERSION_ARG
ARG PUBLIC_DOC_BUILD_TIMESTAMP_ARG
ENV PUBLIC_DOC_VERSION=${PUBLIC_DOC_VERSION_ARG}
ENV PUBLIC_DOC_BUILD_TIMESTAMP=${PUBLIC_DOC_BUILD_TIMESTAMP_ARG}
COPY --from=build-stage /app/frontend-passages/package*.json ./
RUN npm ci --omit=dev
COPY --from=build-stage /app/frontend-passages/build ./build

ENV PORT=8001 HOST=0.0.0.0 NODE_ENV=production
EXPOSE 8001
USER 1000
CMD ["node", "build/index.js"]
