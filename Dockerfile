# Stage 1: Build optimized Rust binary
FROM rust:slim-bookworm AS builder
WORKDIR /app

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY static ./static

RUN cargo build --release

# Stage 2: Minimal secure runtime image
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/senkron-tech /usr/local/bin/senkron-tech
COPY --from=builder /app/static/cesni /app/static/cesni

ENV PORT=10000
EXPOSE 10000

CMD ["senkron-tech"]
