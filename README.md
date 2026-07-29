# Shakti AI

A production-ready, high-performance translation service supporting 26+ Indian languages, built in Rust (Actix) and powered by llama.cpp.

## Features

✅ **26+ Indian Languages** - Hindi, Bengali, Telugu, Tamil, Marathi, Gujarati, Kannada, Malayalam, Punjabi, Odia, Assamese, Urdu, Nepali, Sanskrit, Sindhi, Konkani, Maithili, Manipuri, Kashmiri, Dogri, Santali, Bodo, Bhojpuri, Magahi, Awadhi, Rajasthani

✅ **Production-Ready** - Comprehensive error handling, input validation, graceful shutdown

✅ **High Performance** - Connection pooling, concurrent processing, intelligent caching

✅ **Robust** - Timeouts, semaphore-based rate limiting, automatic cache eviction

✅ **Observable** - Structured logging with tracing, health checks, metrics

## Prerequisites

1. **Rust** (1.70+)
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. **llama.cpp** - Build from source
   ```bash
   git clone https://github.com/ggerganov/llama.cpp
   cd llama.cpp
   make
   ```

3. **Model** - GPT-OSS-20B (Q8_0 quantization)
   - Place in `models/gpt-oss-20b-Q8_0.gguf`

## Setup

1. **Clone and build**
   ```bash
   cargo build --release
   ```

2. **Directory structure**
   ```
   project/
   ├── build/
   │   └── bin/
   │       └── llama-server
   ├── models/
   │   └── gpt-oss-20b-Q8_0.gguf
   ├── Cargo.toml
   └── src/
       └── main.rs
   ```

3. **Run the service**
   ```bash
   cargo run --release
   ```

## API Endpoints

### POST /translate

Translate text to multiple Indian languages.

**Request:**
```json
{
  "text": "Hello, how are you?",
  "target_langs": ["hindi", "bengali", "tamil"]
}
```

**Response:**
```json
{
  "translations": {
    "hindi": "नमस्ते, आप कैसे हैं?",
    "bengali": "হ্যালো, আপনি কেমন আছেন?",
    "tamil": "வணக்கம், நீங்கள் எப்படி இருக்கிறீர்கள்?"
  }
}
```

**Limits:**
- Max text length: 10,000 characters
- Max languages per request: 10
- Concurrent translations: 3

**Error Response:**
```json
{
  "error": "Text too long",
  "details": "Maximum 10,000 characters allowed"
}
```

### GET /health

Check service health and get supported languages.

**Response:**
```json
{
  "status": "healthy",
  "supported_languages": ["hindi", "bengali", ...],
  "cache_size": 42
}
```

### POST /cache/clear

Clear the translation cache (useful for testing).

**Response:**
```json
{
  "status": "success",
  "message": "Cache cleared"
}
```

## Supported Languages

| Language | Native Name | Script Complexity |
|----------|-------------|-------------------|
| Hindi | हिंदी | 6/10 |
| Bengali | বাংলা | 7/10 |
| Telugu | తెలుగు | 8/10 |
| Tamil | தமிழ் | 9/10 |
| Marathi | मराठी | 6/10 |
| Gujarati | ગુજરાતી | 6/10 |
| Kannada | ಕನ್ನಡ | 8/10 |
| Malayalam | മലയാളം | 9/10 |
| Punjabi | ਪੰਜਾਬੀ | 5/10 |
| Odia | ଓଡ଼ିଆ | 7/10 |
| Assamese | অসমীয়া | 7/10 |
| Urdu | اردو | 8/10 |
| Nepali | नेपाली | 6/10 |
| Sanskrit | संस्कृतम् | 8/10 |
| Sindhi | सिन्धी | 7/10 |
| Konkani | कोंकणी | 6/10 |
| Maithili | मैथिली | 6/10 |
| Manipuri | ꯃꯤꯇꯩ ꯃꯌꯦꯛ | 9/10 |
| Kashmiri | کٲشِر | 8/10 |
| Dogri | डोगरी | 6/10 |
| Santali | ᱥᱟᱱᱛᱟᱲᱤ | 8/10 |
| Bodo | बर' | 6/10 |
| Bhojpuri | भोजपुरी | 5/10 |
| Magahi | मगही | 5/10 |
| Awadhi | अवधी | 5/10 |
| Rajasthani | राजस्थानी | 6/10 |

## Configuration

### llama-server Parameters

The service is optimized for Indian language processing:

```
-m models/gpt-oss-20b-Q8_0.gguf  # Model path
-t 12                              # CPU threads
-c 12288                           # Context size (large for complex scripts)
-n 3072                            # Max tokens to predict
--parallel 5                       # Parallel requests (conservative)
--batch-size 256                   # Batch size (stable)
--cache-type-k f16                 # Key cache type (memory efficient)
--cache-type-v f16                 # Value cache type (memory efficient)
--rope-freq-scale 0.5              # Better handling of long sequences
```

### Language-Specific Configuration

Each language has optimized parameters:

- **Temperature**: 0.01-0.04 (very low for consistent translations)
- **n_predict**: 200-600 (varies by script complexity)
- **Stop words**: Prevents model from over-generating
- **Script complexity**: Used for resource prioritization

## Performance

### Benchmarks

- **Single translation**: ~2-5 seconds
- **3 languages**: ~4-8 seconds (parallel)
- **10 languages**: ~12-20 seconds (parallel)

### Caching

- In-memory LRU cache (1000 entries)
- Automatic eviction of oldest entries
- Cache key: `text:language` (case-insensitive)

### Concurrent Processing

- Semaphore-based rate limiting (3 concurrent)
- Per-request timeouts (120 seconds)
- Connection pooling for HTTP client

## Error Handling

The service handles:

✅ **Input validation** - Empty text, too long, too many languages
✅ **Network errors** - Timeouts, connection failures
✅ **Server errors** - llama-server crashes, unavailable
✅ **Parsing errors** - Invalid JSON, unexpected responses
✅ **Resource limits** - Memory, CPU, semaphores
✅ **Graceful shutdown** - Clean exit on SIGINT

## Logging

Structured logging with multiple levels:

```
INFO  - Service startup, requests, completions
WARN  - Validation failures, cache evictions
ERROR - Request failures, server errors
```

Example output:
```
INFO  Starting translation for 3 languages
INFO  Cache hit for hindi (हिंदी)
INFO  Processing bengali (বাংলা) - complexity: 7/10
INFO  Completed bengali (বাংলা) translation
INFO  Completed 3 translations in 4.2s
```

## Monitoring

Use the `/health` endpoint for monitoring:

```bash
# Check health
curl http://localhost:8080/health

# Watch logs
tail -f logs/service.log
```

## Troubleshooting

### llama-server won't start

**Problem**: Model file not found
```
ERROR Model file not found: models/gpt-oss-20b-Q8_0.gguf
```

**Solution**: Verify model path and file exists
```bash
ls -lh models/gpt-oss-20b-Q8_0.gguf
```

### Translations are garbage

**Problem**: Model generating wrong output

**Solutions**:
1. Lower temperature (already very low at 0.01-0.04)
2. Add more stop words to language config
3. Check model quality/quantization
4. Clear cache: `curl -X POST http://localhost:8080/cache/clear`

### Service is slow

**Problem**: Taking too long to respond

**Solutions**:
1. Increase CPU threads (`-t` parameter)
2. Reduce context size (`-c` parameter)
3. Increase concurrent requests (semaphore limit)
4. Use faster model quantization (Q4_0 instead of Q8_0)

### Out of memory

**Problem**: llama-server crashes with OOM

**Solutions**:
1. Reduce context size: `-c 8192` instead of `12288`
2. Reduce parallel requests: `--parallel 3` instead of `5`
3. Use smaller quantization: Q4_0 instead of Q8_0
4. Reduce batch size: `--batch-size 128`

## Development

### Adding a new language

1. Add to `get_indian_language_config()`:
```rust
"newlang" => Some(IndianLanguageConfig {
    temperature: 0.03,
    n_predict: 400,
    stop_words: vec!["\n\n".to_string(), "English:".to_string()],
    native_name: "नेटिवनाम".to_string(),
    script_complexity: 6,
}),
```

2. Add to `get_all_supported_languages()`:
```rust
vec!["hindi", "bengali", ..., "newlang"]
```

3. Test:
```bash
curl -X POST http://localhost:8080/translate \
  -H "Content-Type: application/json" \
  -d '{"text":"Hello","target_langs":["newlang"]}'
```

### Running tests

```bash
cargo test
```

### Building optimized binary

```bash
cargo build --release
# Binary at: target/release/shakti-ai
```

## Production Deployment

### Systemd Service

Create `/etc/systemd/system/translation.service`:

```ini
[Unit]
Description=Shakti AI - Indian languages translation service
After=network.target

[Service]
Type=simple
User=translation
WorkingDirectory=/opt/translation
ExecStart=/opt/translation/target/release/shakti-ai
Restart=always
RestartSec=10
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=multi-user.target
```

Enable and start:
```bash
sudo systemctl enable translation
sudo systemctl start translation
sudo journalctl -u translation -f
```

### Docker

```dockerfile
FROM rust:1.80 AS builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM ubuntu:24.04
RUN apt-get update && apt-get install -y libssl3 ca-certificates
COPY --from=builder /app/target/release/shakti-ai /usr/local/bin/
COPY --from=builder /app/build /opt/build
COPY --from=builder /app/models /opt/models
WORKDIR /opt
CMD ["shakti-ai"]
```

### Reverse Proxy (nginx)

```nginx
upstream translation {
    server localhost:8080;
}

server {
    listen 80;
    server_name translate.example.com;

    location / {
        proxy_pass http://translation;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_connect_timeout 10s;
        proxy_send_timeout 120s;
        proxy_read_timeout 120s;
    }
}
```

## License

MIT — see [LICENSE](./LICENSE).

## Contributing

Issues and pull requests are welcome.

## Support

For issues or questions, open a [GitHub issue](https://github.com/annangiv/shakti-ai/issues).

---

Built and maintained by [@annangiv](https://github.com/annangiv).