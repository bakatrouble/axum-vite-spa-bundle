# syntax=docker/dockerfile:1
#
# The `dir` feature: the Rust binary does not embed the frontend. The web
# build lands in /srv/dist, and the server reads it per request (SPA_DIST_DIR).
# Changing the frontend rebuilds only the web stage; the Rust stage is cached.
#
# Build from the crate root:
#   docker build -f examples/docker/Dockerfile -t spa-dir .
#   docker run --rm -p 3000:3000 spa-dir

# ---- web build (bun, Alpine) ----
FROM oven/bun:1-alpine AS web
WORKDIR /build
COPY examples/vite-app/package.json examples/vite-app/bun.lock ./
RUN bun install --frozen-lockfile
COPY examples/vite-app/ ./
# Build, then write a `.gz` sibling next to each text asset (busybox gzip,
# `-k` keeps the original). The server serves a sibling to clients that send
# `Accept-Encoding: gzip`, so no Node step is needed in this image.
RUN bun x tsc --noEmit \
    && bun x vite build \
    && find dist -type f \( -name '*.js' -o -name '*.css' -o -name '*.html' -o -name '*.json' -o -name '*.svg' -o -name '*.map' -o -name '*.txt' \) -exec gzip -9 -k {} +

# ---- Rust build (Alpine) ----
FROM rust:alpine AS rust
RUN apk add --no-cache musl-dev
WORKDIR /build
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/build/target,sharing=locked \
    cargo build --release --locked --no-default-features --features dir --example serve_dir \
    && cp target/release/examples/serve_dir /tmp/serve_dir

# ---- runtime (Alpine) ----
FROM alpine:3
RUN adduser -D -u 10001 -g 10001 app
COPY --from=rust /tmp/serve_dir /usr/local/bin/serve_dir
COPY --from=web /build/dist /srv/dist
ENV SPA_DIST_DIR=/srv/dist \
    PORT=3000
USER 10001
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/serve_dir"]
