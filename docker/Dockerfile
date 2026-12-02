# ── Recurrency all-in-one ───────────────────────────────────
# One runtime process (the `recurrency` binary) plus the bundled PostgreSQL.
# The web frontend is embedded into the binary; there is no nginx.

# ── Frontend builder ─────────────────────────────────────
# The Native Shell app: a wasm bundle served by the binary.
FROM ubuntu:24.04 AS frontend-builder

ENV RUSTFLAGS="-C target-cpu=generic" \
    DEBIAN_FRONTEND=noninteractive \
    NSH_VERSION=v0.7.2

WORKDIR /build

# Packaging builds the app's host helpers too, and those link the Linux
# backend: GTK 4 and WebKitGTK headers are part of the job.
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential curl ca-certificates unzip zip \
    pkg-config libssl-dev libglib2.0-dev libgtk-4-dev libwebkitgtk-6.0-dev \
    xz-utils binaryen llvm clang lld \
    libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev && \
    rm -rf /var/lib/apt/lists/* && \
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal && \
    /root/.cargo/bin/rustup target add wasm32-unknown-unknown && \
    curl -fsSL https://nsh.dev/install.sh | sh && \
    ln -s /root/.nsh/bin/nsh /usr/local/bin/nsh && \
    /root/.cargo/bin/cargo install wasm-bindgen-cli --version 0.2.130 --locked && \
    ln -sf "$(ls /usr/lib/llvm-*/bin/llvm-ar | head -1)" /usr/bin/llvm-ar

ENV PATH="/root/.cargo/bin:${PATH}"

# `frontend` belongs to the workspace: cargo needs every member's manifest to
# read it, so the siblings come along as stubs.
COPY Cargo.toml Cargo.lock ./
# The workspace patches two crates from here, so cargo needs them present.
COPY vendor/ ./vendor/
COPY frontend/ ./frontend/
COPY backend/Cargo.toml backend/Cargo.toml
COPY dioxus/Cargo.toml dioxus/Cargo.toml
COPY tools/Cargo.toml tools/Cargo.toml
RUN mkdir -p backend/src && echo 'fn main() {}' > backend/src/main.rs
RUN mkdir -p dioxus/src && echo 'pub fn launch() {}' > dioxus/src/lib.rs
RUN mkdir -p tools/src && echo 'fn main() {}' > tools/src/main.rs

RUN cd frontend && nsh package . --target web --out dist \
      --name Recurrency --id com.badwatt.recurrency \
      --app-version "$(sed -n 's/^version = "\(.*\)"/\1/p' ../Cargo.toml | head -1)" \
      --icon ../dioxus/assets/icons/clock-1024.png && \
    test -f dist/Recurrency/index.html


# ── Application builder ──────────────────────────────────
FROM rust:1-bookworm AS app-builder

ENV RUSTFLAGS="-C target-cpu=generic"

WORKDIR /build

RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential pkg-config libssl-dev && \
    rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock* ./
COPY vendor/ ./vendor/
COPY backend/Cargo.toml backend/Cargo.toml
COPY frontend/Cargo.toml frontend/Cargo.toml
COPY dioxus/Cargo.toml dioxus/Cargo.toml
COPY tools/Cargo.toml tools/Cargo.toml
RUN mkdir -p backend/src && echo 'fn main() {}' > backend/src/main.rs
RUN mkdir -p frontend/src && echo 'pub fn App() {}' > frontend/src/lib.rs && \
    echo 'fn main() {}' > frontend/src/main.rs
RUN mkdir -p dioxus/src && echo 'pub fn launch() {}' > dioxus/src/lib.rs
RUN mkdir -p frontend/dist/Recurrency && \
    printf '<!doctype html><html></html>\n' > frontend/dist/Recurrency/index.html
RUN mkdir -p tools/src && echo 'fn main() {}' > tools/src/main.rs
RUN --mount=type=cache,target=/build/target cargo build --release -p backend --features embedded-web -j 4 2>/dev/null || true

COPY backend/ ./backend/
RUN rm -rf /build/frontend/dist
COPY --from=frontend-builder /build/frontend/dist ./frontend/dist
RUN --mount=type=cache,target=/build/target touch backend/src/main.rs && \
    cargo build --release -p backend --features embedded-web -j 4 && \
    cp /build/target/release/recurrency /build/recurrency

# ── Target: all-in-one ───────────────────────────────────
FROM debian:bookworm-slim AS all-in-one

ENV DEBIAN_FRONTEND=noninteractive

# Prevent services from auto-starting during build
RUN echo '#!/bin/sh\nexit 101' > /usr/sbin/policy-rc.d && chmod +x /usr/sbin/policy-rc.d
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    gnupg \
    && install -d /usr/share/postgresql-common/pgdg \
    && curl -fsSL -o /usr/share/postgresql-common/pgdg/apt.postgresql.org.asc \
        https://www.postgresql.org/media/keys/ACCC4CF8.asc \
    && echo "deb [signed-by=/usr/share/postgresql-common/pgdg/apt.postgresql.org.asc] https://apt.postgresql.org/pub/repos/apt bookworm-pgdg main" \
        > /etc/apt/sources.list.d/pgdg.list \
    && apt-get update \
    && apt-get install -y --no-install-recommends postgresql-18 postgresql-contrib-18 \
    && rm -rf /var/lib/apt/lists/*

# Single application binary: backend + embedded frontend.
COPY --from=app-builder /build/recurrency /usr/local/bin/recurrency
RUN chmod +x /usr/local/bin/recurrency

# Entrypoint
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod +x /usr/local/bin/entrypoint.sh

# PostgreSQL data directory (PG 18)
RUN mkdir -p /var/lib/postgresql/18/main && chown postgres:postgres /var/lib/postgresql/18/main
RUN mkdir -p /var/run/postgresql && chown postgres:postgres /var/run/postgresql
RUN mkdir -p /var/lib/recurrency/backups
VOLUME ["/var/lib/recurrency/backups"]

ENV APP_PORT=80 \
    RUST_LOG=info \
    ENABLE_WEB=true

HEALTHCHECK --interval=30s --timeout=5s --start-period=45s --retries=3 \
    CMD curl -fsS http://127.0.0.1:${APP_PORT:-80}/api/ready || exit 1

EXPOSE 80

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
