FROM rust:1.85 as builder

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src/ ./src/

# Build the Rust app
RUN cargo build --release

# Runtime stage - use Ubuntu to match the prebuilt binary
FROM ubuntu:22.04

RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    libgomp1 \
    libopenblas0 \
    libomp5 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy the prebuilt llama-server binary (no compilation needed!)
COPY build/ ./build/
RUN chmod +x ./build/bin/llama-server

# Copy the built Rust binary
COPY --from=builder /app/target/release/shakti-ai /app/shakti-ai
RUN chmod +x /app/shakti-ai

# Copy models
COPY models/ ./models/

# Expose shakti-ai port
EXPOSE 8080

CMD ["./shakti-ai"]