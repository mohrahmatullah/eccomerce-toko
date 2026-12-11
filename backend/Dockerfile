# syntax=docker/dockerfile:1
# Image backend DariDanKe (satu biner `api`: --mode api|worker|all). Konteks build: backend/
#   docker build -t daridanke-api:local backend/
# Tanpa secret di image: semua konfigurasi dari environment saat run (lihat backend/.env.example).
# Migrasi dijalankan terpisah (`sqlx migrate run`), bukan oleh image ini. Tidak ada query! makro, jadi build tidak butuh DB.

FROM rust:1-bookworm AS build
WORKDIR /src
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} CARGO_TERM_COLOR=never
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY migrations ./migrations
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p api \
    && install -D target/release/api /out/api

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin app
COPY --from=build /out/api /usr/local/bin/api
USER 10001:10001
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
# Cocok untuk --mode api|all; untuk --mode worker (tanpa HTTP) nonaktifkan dengan `--no-healthcheck` / probe orkestrator sendiri.
HEALTHCHECK --interval=15s --timeout=3s --start-period=20s --retries=3 \
  CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/8080 && printf 'GET /healthz HTTP/1.0\\r\\n\\r\\n' >&3 && head -n1 <&3 | grep -q ' 200 '"]
ENTRYPOINT ["api"]
CMD ["--mode", "all"]
