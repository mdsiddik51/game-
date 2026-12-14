# ==============================================================================
# SIGNAL LOST — Rust Backend Production Dockerfile
# ==============================================================================
FROM rust:1.85-bookworm AS builder

WORKDIR /app

# Cache dependencies first
COPY Cargo.toml ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs
RUN cargo build --release || true
RUN rm -rf src

# Build actual application
COPY migrations ./migrations
COPY src ./src
RUN cargo build --release --bin signal-lost-server

# Minimal runtime image
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --shell /bin/bash appuser
WORKDIR /app

COPY --from=builder /app/target/release/signal-lost-server /usr/local/bin/signal-lost-server
COPY --from=builder /app/migrations ./migrations

USER appuser

ENV SERVER_HOST=0.0.0.0
ENV SERVER_PORT=8080
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8080/health || exit 1

CMD ["signal-lost-server"]
