# ============================================================================
# BUILD STAGE - Compile Rust application
# ============================================================================
FROM rust:1.85-slim as builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy dependency manifests first for better layer caching
COPY Cargo.toml Cargo.lock ./

# Create dummy main.rs to build dependencies separately (cache optimization)
RUN mkdir -p src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Now copy actual source code
COPY src/ ./src/

# Build the actual application
# Touch main.rs to ensure rebuild
RUN touch src/main.rs && \
    cargo build --release && \
    strip target/release/shakti-ai

# ============================================================================
# RUNTIME STAGE - Minimal Ubuntu with only necessary dependencies
# ============================================================================
FROM ubuntu:22.04

# Install runtime dependencies only
RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    libgomp1 \
    libopenblas0 \
    libomp5 \
    libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && apt-get clean

# Create non-root user for security
RUN useradd -m -u 1000 -s /bin/bash shakti && \
    mkdir -p /app/models /app/build/bin && \
    chown -R shakti:shakti /app

WORKDIR /app

# Copy llama-server binary
COPY --chown=shakti:shakti build/ ./build/
RUN chmod +x ./build/bin/llama-server

# Copy the Rust binary from builder
COPY --from=builder --chown=shakti:shakti /app/target/release/shakti-ai /app/shakti-ai
RUN chmod +x /app/shakti-ai

# NOTE: Models directory is mounted as volume in docker-compose.yml
# The models/ directory already exists from mkdir above, so volume mount will work

# Create database file with correct permissions
RUN touch /app/languages.db && \
    chown shakti:shakti /app/languages.db

# Switch to non-root user
USER shakti

# Health check script
HEALTHCHECK --interval=30s --timeout=10s --start-period=120s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Expose application port
EXPOSE 8080

# Set environment variables
ENV RUST_LOG=info \
    RUST_BACKTRACE=1

# Run the application
CMD ["./shakti-ai"]