# Multi-stage build for the api-server and worker binaries.
#
# Pass --build-arg BIN_NAME=api-server (default) or BIN_NAME=worker to
# select which binary to ship. Both binaries are built in the same
# `cargo build` step so successive builds against either reuse the
# same cargo cache layer.
#
# Build context is the repo root (so the workspace + .sqlx/ are visible):
#     docker build -f deploy/docker/backend.Dockerfile \
#         --build-arg BIN_NAME=api-server -t usg-uem/api-server .

ARG BIN_NAME=api-server

# ─── Builder ─────────────────────────────────────────────────────────────
FROM rust:1-slim-bookworm AS builder
ARG BIN_NAME

ENV CARGO_TERM_COLOR=always \
    SQLX_OFFLINE=true

WORKDIR /work

# System deps for building. ca-certificates needed at build for crates that
# fetch git/registry deps; pkg-config + libssl-dev only required if a crate
# pulls in a C-linked SSL — current workspace uses rustls so they're not
# strictly needed, but keep them for forward-compat.
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
        ca-certificates pkg-config libssl-dev curl unzip \
 && rm -rf /var/lib/apt/lists/*

# Copy the workspace. We copy the whole backend/ tree (not just manifests)
# to avoid the cargo-chef layer-recipe dance for now; M6 / CI iteration
# can introduce that when build times warrant it.
COPY backend/ ./backend/

WORKDIR /work/backend

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/work/backend/target \
    cargo build --release --bin "${BIN_NAME}" \
 && cp "target/release/${BIN_NAME}" "/work/${BIN_NAME}"

# ─── Runtime ─────────────────────────────────────────────────────────────
FROM gcr.io/distroless/cc-debian12:nonroot AS runtime
ARG BIN_NAME

WORKDIR /app

# Migrations are needed at runtime — `uem_db::run_migrations` includes them
# via `sqlx::migrate!("../../migrations")` which embeds them at build time.
# The COPY here is defense-in-depth; if a future codepath reads them from
# disk, the file is present.
COPY --from=builder /work/backend/migrations ./migrations
COPY --from=builder "/work/${BIN_NAME}" /app/uem-bin

USER nonroot:nonroot

EXPOSE 8080
EXPOSE 9464

ENTRYPOINT ["/app/uem-bin"]
