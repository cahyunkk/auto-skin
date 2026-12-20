# ============================================================
# SkinLab AI 3D Layer — multi-stage build
# Stage1: build binary Rust (server) + WASM renderer
# Stage2: image slim untuk runtime
# ============================================================

# ---------- Stage 1: builder ----------
FROM rust:1-bookworm AS builder

RUN rustup target add wasm32-unknown-unknown \
    && cargo install wasm-pack --locked

WORKDIR /app

# Salin manifest dulu agar lapisan dependency cache.
COPY Cargo.toml ./
COPY crates ./crates

# Build WASM renderer (fitur "wasm") ke web/pkg.
RUN wasm-pack build crates/skin-core --target web --out-dir ../../web/pkg --features wasm

# Build server (release).
RUN cargo build --release -p server

# Salin frontend statis.
COPY web ./web

# ---------- Stage 2: runtime slim ----------
FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/server ./server
COPY --from=builder /app/web ./web

ENV PORT=8080 \
    OPENAI_MODEL=gpt-4o-mini \
    TRUST_PROXY=false

EXPOSE 8080

# API key & konfigurasi lewat environment (-e OPENAI_API_KEY=...).
CMD ["./server"]
