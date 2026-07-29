#!/bin/bash

# ============================================================================
# Shakti AI Translation Service - Setup Script
# ============================================================================
# This script automates the initial setup and deployment
# Usage: ./setup.sh

set -e  # Exit on error

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Functions
log_info() {
    echo -e "${BLUE}ℹ${NC} $1"
}

log_success() {
    echo -e "${GREEN}✓${NC} $1"
}

log_warning() {
    echo -e "${YELLOW}⚠${NC} $1"
}

log_error() {
    echo -e "${RED}✗${NC} $1"
}

check_command() {
    if command -v $1 &> /dev/null; then
        log_success "$1 is installed"
        return 0
    else
        log_error "$1 is not installed"
        return 1
    fi
}

# ============================================================================
# HEADER
# ============================================================================

echo ""
echo "╔════════════════════════════════════════════════════════╗"
echo "║     Shakti AI Translation Service - Setup Script      ║"
echo "╚════════════════════════════════════════════════════════╝"
echo ""

# ============================================================================
# STEP 1: CHECK DEPENDENCIES
# ============================================================================

log_info "Step 1: Checking dependencies..."
echo ""

DEPS_OK=true

if ! check_command docker; then
    DEPS_OK=false
    log_warning "Install Docker: https://docs.docker.com/get-docker/"
fi

if ! check_command docker-compose; then
    DEPS_OK=false
    log_warning "Install Docker Compose: https://docs.docker.com/compose/install/"
fi

check_command curl || log_warning "curl not found (optional, but recommended)"
check_command jq || log_warning "jq not found (optional, but recommended for testing)"
check_command make || log_warning "make not found (optional, but recommended)"

if [ "$DEPS_OK" = false ]; then
    log_error "Missing required dependencies. Please install them and try again."
    exit 1
fi

echo ""
log_success "All required dependencies are installed"
echo ""

# ============================================================================
# STEP 2: CHECK SYSTEM RESOURCES
# ============================================================================

log_info "Step 2: Checking system resources..."
echo ""

# Check available memory
TOTAL_MEM=$(free -g | awk '/^Mem:/{print $2}')
if [ "$TOTAL_MEM" -lt 12 ]; then
    log_warning "Available RAM: ${TOTAL_MEM}GB (Recommended: 12GB+)"
    log_warning "Service may run slowly or crash with insufficient memory"
    read -p "Do you want to continue? (y/N) " -n 1 -r
    echo
    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        log_info "Setup cancelled"
        exit 1
    fi
else
    log_success "Available RAM: ${TOTAL_MEM}GB"
fi

# Check available disk space
AVAILABLE_DISK=$(df -BG . | awk 'NR==2 {print $4}' | sed 's/G//')
if [ "$AVAILABLE_DISK" -lt 20 ]; then
    log_warning "Available disk space: ${AVAILABLE_DISK}GB (Recommended: 20GB+)"
else
    log_success "Available disk space: ${AVAILABLE_DISK}GB"
fi

# Check CPU cores
CPU_CORES=$(nproc)
log_success "CPU cores: $CPU_CORES"

echo ""

# ============================================================================
# STEP 3: CREATE DIRECTORY STRUCTURE
# ============================================================================

log_info "Step 3: Creating directory structure..."
echo ""

mkdir -p models
mkdir -p backups
mkdir -p logs

log_success "Created models/ directory"
log_success "Created backups/ directory"
log_success "Created logs/ directory"

echo ""

# ============================================================================
# STEP 4: CHECK MODEL FILE
# ============================================================================

log_info "Step 4: Checking model file..."
echo ""

MODEL_PATH="models/gpt-oss-20b-Q8_0.gguf"

if [ -f "$MODEL_PATH" ]; then
    MODEL_SIZE=$(du -h "$MODEL_PATH" | cut -f1)
    log_success "Model file found: $MODEL_PATH ($MODEL_SIZE)"
else
    log_error "Model file not found: $MODEL_PATH"
    log_warning "Please download the model and place it in the models/ directory"
    log_info "Expected location: $MODEL_PATH"
    echo ""
    read -p "Do you want to continue without the model? (y/N) " -n 1 -r
    echo
    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        log_info "Setup cancelled"
        exit 1
    fi
fi

echo ""

# ============================================================================
# STEP 5: CHECK LLAMA SERVER BINARY
# ============================================================================

log_info "Step 5: Checking llama-server binary..."
echo ""

LLAMA_BINARY="build/bin/llama-server"

if [ -f "$LLAMA_BINARY" ]; then
    log_success "llama-server binary found: $LLAMA_BINARY"
    chmod +x "$LLAMA_BINARY"
else
    log_error "llama-server binary not found: $LLAMA_BINARY"
    log_warning "Please build llama.cpp and place the binary in build/bin/"
    log_info "Build instructions: https://github.com/ggerganov/llama.cpp"
    echo ""
    read -p "Do you want to continue without the binary? (y/N) " -n 1 -r
    echo
    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        log_info "Setup cancelled"
        exit 1
    fi
fi

echo ""

# ============================================================================
# STEP 6: CREATE ENVIRONMENT FILE
# ============================================================================

log_info "Step 6: Creating environment file..."
echo ""

if [ ! -f ".env" ]; then
    if [ -f ".env.template" ]; then
        cp .env.template .env
        log_success "Created .env from template"
    else
        # Create minimal .env
        cat > .env << EOF
# Shakti AI Configuration
RUST_LOG=info
RUST_BACKTRACE=1
MEMORY_LIMIT=12G
MEMORY_RESERVATION=8G
CPU_LIMIT=12
CPU_RESERVATION=8
EOF
        log_success "Created .env with default settings"
    fi
else
    log_warning ".env already exists, skipping"
fi

echo ""

# ============================================================================
# STEP 7: CREATE DATABASE FILE
# ============================================================================

log_info "Step 7: Creating database file..."
echo ""

if [ ! -f "languages.db" ]; then
    touch languages.db
    log_success "Created languages.db"
else
    log_warning "languages.db already exists, skipping"
fi

echo ""

# ============================================================================
# STEP 8: BUILD DOCKER IMAGE
# ============================================================================

log_info "Step 8: Building Docker image..."
echo ""

read -p "Do you want to build the Docker image now? (Y/n) " -n 1 -r
echo
if [[ ! $REPLY =~ ^[Nn]$ ]]; then
    if command -v make &> /dev/null; then
        make build
    else
        docker-compose build
    fi
    log_success "Docker image built successfully"
else
    log_warning "Skipping Docker build"
fi

echo ""

# ============================================================================
# STEP 9: START SERVICE
# ============================================================================

log_info "Step 9: Starting service..."
echo ""

read -p "Do you want to start the service now? (Y/n) " -n 1 -r
echo
if [[ ! $REPLY =~ ^[Nn]$ ]]; then
    if command -v make &> /dev/null; then
        make up
    else
        docker-compose up -d
    fi
    
    log_success "Service started"
    echo ""
    log_info "Waiting for service to be ready..."
    sleep 10
    
    # Check health
    if curl -sf http://localhost:8080/health > /dev/null 2>&1; then
        log_success "Service is healthy!"
    else
        log_warning "Service may still be starting. Check logs: make logs"
    fi
else
    log_warning "Service not started"
fi

echo ""

# ============================================================================
# STEP 10: SUMMARY
# ============================================================================

echo "╔════════════════════════════════════════════════════════╗"
echo "║                  Setup Complete!                       ║"
echo "╚════════════════════════════════════════════════════════╝"
echo ""

log_info "Service Information:"
echo "  • API endpoint: http://localhost:8080"
echo "  • Health check: http://localhost:8080/health"
echo "  • Translate endpoint: http://localhost:8080/translate"
echo ""

log_info "Quick Commands:"
echo "  • View logs:        make logs"
echo "  • Check health:     make health"
echo "  • Test translation: make test-translate"
echo "  • Stop service:     make down"
echo "  • Restart service:  make restart"
echo "  • See all commands: make help"
echo ""

log_info "Next Steps:"
echo "  1. Test the translation service:"
echo "     curl -X POST http://localhost:8080/translate \\"
echo "       -H 'Content-Type: application/json' \\"
echo "       -d '{\"text\":\"Hello\",\"target_langs\":[\"hindi\"]}'"
echo ""
echo "  2. Check the logs:"
echo "     make logs"
echo ""
echo "  3. Read the documentation:"
echo "     • README.md - Application overview"
echo "     • DOCKER_GUIDE.md - Docker deployment guide"
echo ""

log_success "Setup script completed successfully!"
echo ""