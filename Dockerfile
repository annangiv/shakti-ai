# ============================================================================
# BUILD STAGE - Compile Rust application
# ============================================================================
FROM rust:1.85-slim AS builder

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
# LLAMA STAGE - Fetch a prebuilt llama.cpp matched to the target architecture
# ============================================================================
# The old vendored build/ directory was x86-64 only and predated Gemma 4
# (arch "gemma4"), so it could not load the model at all. Pinned by tag so
# builds stay reproducible - bump LLAMA_VERSION to upgrade.
FROM ubuntu:24.04 AS llama

ARG TARGETARCH
ARG LLAMA_VERSION=b10235

RUN apt-get update && apt-get install -y \
    curl \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN case "$TARGETARCH" in \
        amd64) LLAMA_ARCH=x64 ;; \
        arm64) LLAMA_ARCH=arm64 ;; \
        *) echo "Unsupported TARGETARCH: $TARGETARCH" >&2; exit 1 ;; \
    esac && \
    curl -fL --retry 5 --retry-delay 5 -o /tmp/llama.tar.gz \
        "https://github.com/ggml-org/llama.cpp/releases/download/${LLAMA_VERSION}/llama-${LLAMA_VERSION}-bin-ubuntu-${LLAMA_ARCH}.tar.gz" && \
    mkdir -p /llama && \
    tar xzf /tmp/llama.tar.gz -C /llama --strip-components=1 && \
    rm /tmp/llama.tar.gz && \
    test -x /llama/llama-server

# ============================================================================
# RUNTIME STAGE - Minimal Ubuntu with only necessary dependencies
# ============================================================================
# 24.04, not 22.04: the llama.cpp release binaries need glibc >= 2.38 and
# GLIBCXX_3.4.32. 22.04 ships glibc 2.35 and fails at load time.
FROM ubuntu:24.04

# Install runtime dependencies only
RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    libgomp1 \
    libopenblas0 \
    libssl3t64 \
    && rm -rf /var/lib/apt/lists/* \
    && apt-get clean

# Create non-root user for security.
# 24.04 ships a default "ubuntu" user already holding uid 1000, so drop it first.
RUN userdel -r ubuntu 2>/dev/null || true && \
    useradd -m -u 1000 -s /bin/bash shakti && \
    mkdir -p /app/models /app/build/bin && \
    chown -R shakti:shakti /app

WORKDIR /app

# Copy llama-server + its ggml shared libraries.
# They must land in the same directory: the binaries resolve their .so files
# via an $ORIGIN rpath. src/main.rs expects ./build/bin/llama-server.
COPY --from=llama --chown=shakti:shakti /llama/ ./build/bin/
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