# Quick Docker Build & Run Guide

## Building the Image

### Standard Build (Models via Volume Mount - Recommended)

```bash
# This is the standard way - models are mounted as volumes
docker-compose build

# Or with make
make build
```

This approach:
- ✅ Faster builds (no copying large model files)
- ✅ Easy model updates (just replace file on host)
- ✅ Smaller image size
- ✅ Models persist across container recreations

### Directory Structure Required

```
project/
├── build/
│   └── bin/
│       └── llama-server          # Required
├── models/
│   └── gpt-oss-20b-Q8_0.gguf    # Will be mounted as volume
├── src/
│   └── main.rs                   # Required
├── Cargo.toml                    # Required
├── Cargo.lock                    # Required
├── Dockerfile                    # Required
└── docker-compose.yml            # Required
```

## Common Build Errors & Solutions

### Error 1: "models/ not found" during COPY

**Problem**: Dockerfile tries to copy models directory that doesn't exist

**Solution**: The fixed Dockerfile doesn't copy models - they're mounted as volumes instead.

**Verify your Dockerfile has**:
```dockerfile
# Models directory is mounted as volume in docker-compose.yml
# The models/ directory already exists from mkdir above
```

### Error 2: "build/ not found"

**Problem**: llama-server binary directory missing

**Solution**:
```bash
# Make sure you have the llama-server binary
ls -la build/bin/llama-server

# If missing, build llama.cpp:
git clone https://github.com/ggerganov/llama.cpp
cd llama.cpp
make
mkdir -p ../build/bin
cp ./build/bin/llama-server ../build/bin/
```

### Error 3: "failed to compute cache key"

**Problem**: Docker trying to copy a file/directory that doesn't exist

**Solutions**:
1. Make sure all required files exist
2. Check .dockerignore isn't excluding needed files
3. Use the provided Dockerfile which handles missing directories

### Error 4: "Cargo.lock not found"

**Problem**: Cargo.lock missing from build context

**Solution**:
```bash
# Generate Cargo.lock
cargo build

# Or create it
touch Cargo.lock
```

## Running the Container

### Quick Start

```bash
# Start service
docker-compose up -d

# Check logs
docker-compose logs -f

# Check health
curl http://localhost:8080/health
```

### Common Runtime Errors & Solutions

### Error 1: Container exits immediately

**Check logs**:
```bash
docker logs shakti-ai
```

**Common causes**:
1. Model file missing in mounted volume
   ```bash
   ls -la models/gpt-oss-20b-Q8_0.gguf
   ```

2. llama-server binary not executable
   ```bash
   chmod +x build/bin/llama-server
   docker-compose restart
   ```

3. Port 8080 already in use
   ```bash
   lsof -i :8080
   # Change port in docker-compose.yml if needed
   ```

### Error 2: "Out of memory" or container killed

**Solution**:
```yaml
# In docker-compose.yml, increase memory:
deploy:
  resources:
    limits:
      memory: 16G  # Increase this
```

### Error 3: Health check failing

**Debug**:
```bash
# Check if service is responding
docker exec shakti-ai curl http://localhost:8080/health

# Check if llama-server is running
docker exec shakti-ai ps aux | grep llama-server

# Check logs for errors
docker logs shakti-ai --tail 100
```

### Error 4: "Permission denied" errors

**Solution**:
```bash
# Fix permissions on host
sudo chown -R $USER:$USER ./models
sudo chown -R $USER:$USER ./languages.db

# Restart container
docker-compose restart
```

## Verification Checklist

Before building, verify:

- [ ] `build/bin/llama-server` exists and is executable
- [ ] `models/` directory exists (can be empty, will mount volume)
- [ ] `src/main.rs` exists
- [ ] `Cargo.toml` exists
- [ ] `Cargo.lock` exists
- [ ] `Dockerfile` exists
- [ ] `docker-compose.yml` exists

```bash
# Quick check script
echo "Checking required files..."
[ -f "build/bin/llama-server" ] && echo "✓ llama-server" || echo "✗ llama-server MISSING"
[ -d "models" ] && echo "✓ models/" || echo "✗ models/ MISSING"
[ -f "src/main.rs" ] && echo "✓ main.rs" || echo "✗ main.rs MISSING"
[ -f "Cargo.toml" ] && echo "✓ Cargo.toml" || echo "✗ Cargo.toml MISSING"
[ -f "Cargo.lock" ] && echo "✓ Cargo.lock" || echo "✗ Cargo.lock MISSING"
[ -f "Dockerfile" ] && echo "✓ Dockerfile" || echo "✗ Dockerfile MISSING"
[ -f "docker-compose.yml" ] && echo "✓ docker-compose.yml" || echo "✗ docker-compose.yml MISSING"
```

## Quick Commands Reference

```bash
# Build
docker-compose build              # Standard build
docker-compose build --no-cache   # Clean build

# Run
docker-compose up -d              # Start in background
docker-compose up                 # Start with logs

# Debug
docker-compose logs -f            # Follow logs
docker-compose ps                 # Show status
docker exec -it shakti-ai bash    # Shell into container

# Stop
docker-compose down               # Stop and remove
docker-compose restart            # Restart

# Clean up
docker-compose down -v            # Remove volumes too
docker system prune -af           # Clean everything
```

## Testing After Build

```bash
# 1. Check container is running
docker ps | grep shakti-ai

# 2. Check health
curl http://localhost:8080/health

# 3. Test translation
curl -X POST http://localhost:8080/translate \
  -H "Content-Type: application/json" \
  -d '{"text":"Hello","target_langs":["hindi"]}'

# 4. Check logs
docker logs shakti-ai --tail 50
```

## Still Having Issues?

1. **Clean rebuild**:
   ```bash
   docker-compose down -v
   docker system prune -af
   docker-compose build --no-cache
   docker-compose up -d
   ```

2. **Check Docker resources**:
   ```bash
   docker info | grep -A 5 "Memory"
   ```

3. **Increase Docker memory** (Docker Desktop):
   - Settings → Resources → Memory → Increase to 12GB+

4. **Check all files are in place**:
   ```bash
   tree -L 3
   # Should show all required files
   ```

## Getting Help

If you're still stuck:
1. Run `docker-compose logs` and save output
2. Run `docker inspect shakti-ai` and save output
3. Check file permissions: `ls -la`
4. Verify Docker version: `docker --version`