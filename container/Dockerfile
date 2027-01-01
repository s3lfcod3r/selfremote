# SelfRemote server. Build from the root of the repository:
#   docker build -f container/Dockerfile -t selfremote-server .
FROM rust:1-slim-bookworm AS browser
RUN rustup target add wasm32-unknown-unknown \
  && cargo install wasm-bindgen-cli --version 0.2.130 --locked
WORKDIR /build
COPY proto ./proto
COPY crates/selfremote-web ./crates/selfremote-web
COPY crates/selfremote-core/src/transport/delivery.rs ./crates/selfremote-core/src/transport/
COPY crates/selfremote-core/src/assist.rs ./crates/selfremote-core/src/
RUN RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo build --locked --release \
      --manifest-path crates/selfremote-web/Cargo.toml --target wasm32-unknown-unknown \
  && wasm-bindgen --target web --no-typescript --out-dir /pkg \
      crates/selfremote-web/target/wasm32-unknown-unknown/release/selfremote_web.wasm

FROM node:24-alpine AS packages
WORKDIR /app/container
COPY container/package.json container/package-lock.json ./
RUN npm ci --omit=dev --ignore-scripts --no-audit --no-fund

FROM node:24-alpine
# Security updates first. After that only node itself is needed to run, and
# openssl once for the certificate of the web interface.
RUN apk upgrade --no-cache && apk add --no-cache openssl \
  && rm -rf /usr/local/lib/node_modules /opt/yarn* /usr/local/bin/npm /usr/local/bin/npx \
      /usr/local/bin/corepack /usr/local/bin/yarn /usr/local/bin/yarnpkg \
  && mkdir /data && chown node:node /data
WORKDIR /app/container
COPY --from=packages /app/container/node_modules ./node_modules
COPY container/package.json ./
COPY container/src ./src
COPY container/web ./web
COPY --from=browser /pkg ./web/pkg
COPY worker/package.json /app/worker/
COPY worker/src /app/worker/src
LABEL org.opencontainers.image.source="https://github.com/s3lfcod3r/selfremote" \
  org.opencontainers.image.title="SelfRemote" \
  org.opencontainers.image.licenses="MIT"
COPY LICENSE /app/
ENV NODE_ENV=production DATA_DIR=/data PORT=8080 WEB_PORT=8081
USER node
VOLUME /data
EXPOSE 8080 8081
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s \
  CMD ["node", "-e", "fetch(`http://127.0.0.1:${process.env.PORT}/health`).then((r) => process.exit(r.ok ? 0 : 1), () => process.exit(1))"]
CMD ["node", "src/main.js"]
