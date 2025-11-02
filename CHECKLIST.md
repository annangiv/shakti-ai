# Pre-Deployment Checklist

Use this checklist before building and deploying to ensure everything is ready.

## ✅ System Requirements

- [ ] **Docker** installed (20.10+)
  ```bash
  docker --version
  ```

- [ ] **Docker Compose** installed (2.0+)
  ```bash
  docker-compose --version
  ```

- [ ] **Sufficient RAM** (12GB+ available)
  ```bash
  free -h
  ```

- [ ] **Sufficient Disk** (20GB+ available)
  ```bash
  df -h .
  ```

- [ ] **CPU** (8+ cores recommended)
  ```bash
  nproc
  ```

## ✅ Required Files

- [ ] **llama-server binary** exists
  ```bash
  ls -la build/bin/llama-server
  chmod +x build/bin/llama-server
  ```

- [ ] **Model file** exists (or will be added later)
  ```bash
  ls -la models/gpt-oss-20b-Q8_0.gguf
  # OR create empty models directory
  mkdir -p models
  ```

- [ ] **Source code** exists
  ```bash
  ls -la src/main.rs
  ```

- [ ] **Cargo files** exist
  ```bash
  ls -la Cargo.toml Cargo.lock
  # If Cargo.lock missing:
  cargo build
  ```

- [ ] **Dockerfile** exists (FIXED VERSION)
  ```bash
  ls -la Dockerfile
  # Should NOT have: COPY models/ 2>/dev/null || true
  ```

- [ ] **docker-compose.yml** exists
  ```bash
  ls -la docker-compose.yml
  ```

## ✅ Directory Structure

Your directory should look like this:

```
project/
├── build/
│   └── bin/
│       └── llama-server         ✓ Executable
├── models/
│   └── gpt-oss-20b-Q8_0.gguf   ✓ Large file (or empty dir)
├── src/
│   └── main.rs                  ✓ Provided
├── Cargo.toml                   ✓ Provided
├── Cargo.lock                   ✓ Generated or provided
├── Dockerfile                   ✓ Provided (FIXED)
├── docker-compose.yml           ✓ Provided
├── Makefile                     ✓ Provided
├── setup.sh                     ✓ Provided (chmod +x)
├── .dockerignore                ✓ Provided
└── README.md                    ✓ Provided
```

## ✅ File Permissions

- [ ] **llama-server** is executable
  ```bash
  chmod +x build/bin/llama-server
  ```

- [ ] **setup.sh** is executable
  ```bash
  chmod +x setup.sh
  ```

- [ ] **models directory** is readable
  ```bash
  ls -la models/
  # Should NOT show "Permission denied"
  ```

- [ ] **Current user** owns the files
  ```bash
  ls -la
  # Should show your username, not root
  ```

## ✅ Configuration

- [ ] **Review docker-compose.yml** memory limits
  ```yaml
  # Adjust based on your system
  limits:
    memory: 12G  # Your system has enough?
  ```

- [ ] **Review Dockerfile** - make sure it's the FIXED version
  ```bash
  # Should NOT contain this line:
  grep "2>/dev/null" Dockerfile
  # Should return nothing (empty)
  ```

- [ ] **Create .env file** (optional)
  ```bash
  cp .env.template .env
  # Edit if needed
  ```

## ✅ Port Availability

- [ ] **Port 8080** is available
  ```bash
  lsof -i :8080
  # Should return nothing or kill the process
  ```

- [ ] **Port 8081** is available (internal llama-server)
  ```bash
  lsof -i :8081
  # Should return nothing
  ```

## ✅ Pre-Build Tests

- [ ] **Docker daemon** is running
  ```bash
  docker ps
  # Should not error
  ```

- [ ] **Docker has enough resources** allocated
  ```bash
  # Docker Desktop: Settings → Resources
  # - Memory: 12GB+
  # - CPUs: 8+
  # - Disk: 50GB+
  ```

- [ ] **Can pull base images**
  ```bash
  docker pull rust:1.85-slim
  docker pull ubuntu:22.04
  ```

## ✅ Network Access

- [ ] **Can reach Docker Hub**
  ```bash
  docker pull hello-world
  ```

- [ ] **No proxy issues**
  ```bash
  # If behind proxy, configure:
  # ~/.docker/config.json
  ```

## ✅ Documentation Review

- [ ] Read **START_HERE.md** (Quick overview)
- [ ] Read **DOCKER_QUICKSTART.md** (Build/run guide)
- [ ] Skimmed **DOCKER_GUIDE.md** (Detailed guide)
- [ ] Know where **README.md** is (API reference)

## 🚀 Ready to Build?

If all items above are checked:

### Automated Setup
```bash
./setup.sh
```

### Manual Setup
```bash
make build
make up
make health
```

### Verify It Works
```bash
# Check container is running
docker ps | grep shakti-ai

# Check health
curl http://localhost:8080/health

# Test translation
curl -X POST http://localhost:8080/translate \
  -H "Content-Type: application/json" \
  -d '{"text":"Hello","target_langs":["hindi"]}'
```

## ❌ Common Pre-Build Issues

### ❌ Missing llama-server
**Symptom**: `build/bin/llama-server not found`

**Fix**:
```bash
# Build llama.cpp
git clone https://github.com/ggerganov/llama.cpp
cd llama.cpp
make
mkdir -p ../build/bin
cp ./llama-server ../build/bin/
```

### ❌ Docker Error: "Cannot connect to Docker daemon"
**Symptom**: `docker ps` fails

**Fix**:
```bash
# Start Docker
sudo systemctl start docker

# Or Docker Desktop: Just start the app

# Add user to docker group
sudo usermod -aG docker $USER
# Then logout and login again
```

### ❌ Permission Denied on models/
**Symptom**: Cannot read model file

**Fix**:
```bash
sudo chown -R $USER:$USER ./models
chmod -R 755 ./models
```

### ❌ Cargo.lock missing
**Symptom**: Build fails with "Cargo.lock not found"

**Fix**:
```bash
cargo build
# This generates Cargo.lock
```

### ❌ Port 8080 in use
**Symptom**: "Address already in use"

**Fix**:
```bash
# Find what's using it
lsof -i :8080

# Kill it or change port in docker-compose.yml
```

## 📝 Notes

- **Models as volumes**: The model file is NOT copied into the image. It's mounted at runtime from your host machine.

- **Database as volume**: Same for languages.db - it's mounted, not copied.

- **Why this matters**: 
  - ✅ Faster builds (don't copy 20GB model)
  - ✅ Smaller images (2-3GB vs 25GB+)
  - ✅ Easy updates (just replace file on host)

## 🎯 Final Check

Before running `docker-compose build`:

```bash
# Run this command:
[ -f "build/bin/llama-server" ] && \
[ -f "src/main.rs" ] && \
[ -f "Cargo.toml" ] && \
[ -f "Dockerfile" ] && \
[ -f "docker-compose.yml" ] && \
echo "✅ All required files present!" || \
echo "❌ Missing required files!"
```

If you see "✅ All required files present!", you're ready to build!

## 🚀 Go!

```bash
# Option 1: Automated
./setup.sh

# Option 2: Manual with Make
make install

# Option 3: Pure Docker
docker-compose build && docker-compose up -d
```

Good luck! 🎉