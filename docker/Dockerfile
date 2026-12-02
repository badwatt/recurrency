# ── Recurrency all-in-one ───────────────────────────────────
# One runtime process (the `recurrency` binary) plus the bundled PostgreSQL.
# The web frontend is embedded into the binary; there is no nginx.
#
# The bundle is an input, not something this file builds: `nsh package` needs
# the Native Shell CLI, and mixing its version with the app's breaks the build.
# CI hands over the artifact the android job produces; locally, run
#   nsh package frontend --target web --out frontend/dist --name Recurrency
#     --id com.badwatt.recurrency --app-version "$(…) --icon dioxus/assets/icons/clock-1024.png
# before `docker build`.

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
# The app is not compiled here, so its manifest is a stub: resolving the real
# one would download the whole Native Shell stack for nothing.
RUN mkdir -p frontend/src && printf '[package]\nname = "frontend"\nversion = "0.0.0"\nedition = "2021"\n' > frontend/Cargo.toml && \
    echo 'pub fn App() {}' > frontend/src/lib.rs
RUN mkdir -p dioxus/src && printf '[package]\nname = "recurrency-dioxus"\nversion = "0.0.0"\nedition = "2021"\n[lib]\npath = "src/lib.rs"\n' > dioxus/Cargo.toml && \
    echo 'pub fn launch() {}' > dioxus/src/lib.rs
COPY frontend/dist/ ./frontend/dist/
RUN test -f frontend/dist/Recurrency/index.html
RUN mkdir -p tools/src && echo 'fn main() {}' > tools/src/main.rs
RUN --mount=type=cache,target=/build/target cargo build --release -p backend --features embedded-web -j 4 2>/dev/null || true

COPY backend/ ./backend/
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
