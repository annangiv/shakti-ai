use actix_web::{post, web, App, HttpResponse, HttpServer, Responder};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, RwLock, Semaphore};
use tokio::time::{sleep, timeout};
use tracing::{error, info, warn};

// ============================================================================
// REQUEST/RESPONSE TYPES
// ============================================================================

#[derive(Deserialize)]
struct TranslateRequest {
    text: String,
    target_langs: Vec<String>,
}

#[derive(Serialize)]
struct TranslateResponse {
    translations: HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warnings: Option<Vec<String>>,
}

#[derive(Deserialize)] 
struct ParseProfileRequest { 
    text: String
} 
#[derive(Serialize)] 
struct ParseProfileResponse { 
    profile: serde_json::Value
}

#[derive(Serialize)]
struct HealthResponse {
    status: String,
    supported_languages: Vec<String>,
    cache_size: usize,
}

#[derive(Serialize)]
struct LlamaRequest {
    prompt: String,
    temperature: f32,
    n_predict: i32,
    stop: Vec<String>,
    stream: bool,
}

#[derive(Deserialize, Debug)]
struct LlamaResponse {
    content: String,
    #[serde(default)]
    tokens_predicted: Option<i32>,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
    details: Option<String>,
}

// ============================================================================
// CONFIGURATION TYPES
// ============================================================================

#[derive(Clone, Debug)]
struct IndianLanguageConfig {
    temperature: f32,
    n_predict: i32,
    stop_words: Vec<String>,
    native_name: String,
    script_complexity: u8,
}

// ============================================================================
// TRANSLATION CACHE WITH SIZE LIMIT
// ============================================================================

struct TranslationCache {
    cache: RwLock<HashMap<String, CacheEntry>>,
    max_entries: usize,
}

#[derive(Clone)]
struct CacheEntry {
    translation: String,
    timestamp: std::time::Instant,
}

impl TranslationCache {
    fn new(max_entries: usize) -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
            max_entries,
        }
    }

    fn cache_key(text: &str, lang: &str) -> String {
        format!("{}:{}", text.trim().to_lowercase(), lang.to_lowercase())
    }

    async fn get(&self, text: &str, lang: &str) -> Option<String> {
        let cache = self.cache.read().await;
        cache.get(&Self::cache_key(text, lang)).map(|entry| entry.translation.clone())
    }

    async fn set(&self, text: &str, lang: &str, translation: &str) {
        let mut cache = self.cache.write().await;
        
        // Evict oldest entries if cache is full
        if cache.len() >= self.max_entries {
            if let Some(oldest_key) = cache
                .iter()
                .min_by_key(|(_, entry)| entry.timestamp)
                .map(|(k, _)| k.clone())
            {
                cache.remove(&oldest_key);
                info!("Cache eviction: removed oldest entry");
            }
        }

        cache.insert(
            Self::cache_key(text, lang),
            CacheEntry {
                translation: translation.to_string(),
                timestamp: std::time::Instant::now(),
            },
        );
    }

    async fn size(&self) -> usize {
        self.cache.read().await.len()
    }

    async fn clear(&self) {
        self.cache.write().await.clear();
        info!("Cache cleared");
    }
}

// ============================================================================
// APPLICATION STATE
// ============================================================================

struct AppState {
    llama_server: Arc<Mutex<Option<Child>>>,
    request_semaphore: Arc<Semaphore>,
    translation_cache: Arc<TranslationCache>,
    http_client: reqwest::Client,
    server_url: String,
}

// ============================================================================
// LANGUAGE CONFIGURATION
// ============================================================================

fn get_indian_language_config(lang: &str) -> Option<IndianLanguageConfig> {
    match lang.to_lowercase().as_str() {
        // ========== EXISTING LANGUAGES (PROVEN) ==========
        "hindi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "हिंदी".to_string(),
            script_complexity: 6,
        }),
        "bengali" => Some(IndianLanguageConfig {
            temperature: 0.04,
            n_predict: 450,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "বাংলা".to_string(),
            script_complexity: 7,
        }),
        "telugu" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 500,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "తెలుగు".to_string(),
            script_complexity: 8,
        }),
        "marathi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "मराठी".to_string(),
            script_complexity: 6,
        }),
        "tamil" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 500,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "தமிழ்".to_string(),
            script_complexity: 9,
        }),
        "gujarati" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "ગુજરાતી".to_string(),
            script_complexity: 6,
        }),
        "kannada" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 480,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "ಕನ್ನಡ".to_string(),
            script_complexity: 8,
        }),
        "malayalam" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 520,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "മലയാളം".to_string(),
            script_complexity: 9,
        }),
        "punjabi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "ਪੰਜਾਬੀ".to_string(),
            script_complexity: 5,
        }),
        "odia" | "oriya" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 600,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "ଓଡ଼ିଆ".to_string(),
            script_complexity: 7,
        }),
        "assamese" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 600,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "অসমীয়া".to_string(),
            script_complexity: 7,
        }),
        "urdu" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 500,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "اردو".to_string(),
            script_complexity: 8,
        }),

        // ========== NEW SCHEDULED LANGUAGES ==========
        "nepali" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "नेपाली".to_string(),
            script_complexity: 6,
        }),
        "sanskrit" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 600,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "संस्कृतम्".to_string(),
            script_complexity: 8,
        }),
        "sindhi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 450,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "सिन्धी".to_string(),
            script_complexity: 7,
        }),
        "konkani" => Some(IndianLanguageConfig {
            temperature: 0.01,
            n_predict: 200,
            stop_words: vec![
                "\\n\\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
                "Konkani:".to_string(),
                "(".to_string(),
                "\"(".to_string(),
                "actually".to_string(),
                "means".to_string(),
            ],
            native_name: "कोंकणी".to_string(),
            script_complexity: 6,
        }),
        "maithili" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 450,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "मैथिली".to_string(),
            script_complexity: 6,
        }),
        "manipuri" | "meitei" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 550,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "ꯃꯤꯇꯩ ꯃꯌꯦꯛ".to_string(),
            script_complexity: 9,
        }),
        "kashmiri" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 500,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "کٲشِر".to_string(),
            script_complexity: 8,
        }),
        "dogri" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "डोगरी".to_string(),
            script_complexity: 6,
        }),
        "santali" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 500,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "ᱥᱟᱱᱛᱟᱲᱤ".to_string(),
            script_complexity: 8,
        }),
        "bodo" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 450,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "बर'".to_string(),
            script_complexity: 6,
        }),

        // ========== BONUS LANGUAGES (HIGH VALUE) ==========
        "bhojpuri" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "भोजपुरी".to_string(),
            script_complexity: 5,
        }),
        "magahi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "मगही".to_string(),
            script_complexity: 5,
        }),
        "awadhi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "अवधी".to_string(),
            script_complexity: 5,
        }),
        "rajasthani" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec![
                "\n\n".to_string(),
                "English:".to_string(),
                "Translation:".to_string(),
            ],
            native_name: "राजस्थानी".to_string(),
            script_complexity: 6,
        }),

        _ => None,
    }
}

fn get_all_supported_languages() -> Vec<String> {
    vec![
        "hindi", "bengali", "telugu", "marathi", "tamil", "gujarati", "kannada",
        "malayalam", "punjabi", "odia", "assamese", "urdu", "nepali", "sanskrit",
        "sindhi", "konkani", "maithili", "manipuri", "kashmiri", "dogri", "santali",
        "bodo", "bhojpuri", "magahi", "awadhi", "rajasthani",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

// ============================================================================
// PROMPT GENERATION
// ============================================================================

fn create_indian_language_prompt(text: &str, target_lang: &str, config: &IndianLanguageConfig) -> String {
    // We explicitly tell the model NOT to use quotes and to provide only the text.
    format!(
        "Task: Translate English to {lang}\n\
         Rules: Provide only the {lang} translation. No quotes. No explanations.\n\
         English: {text}\n\
         {lang}:",
        lang = target_lang,
        text = text.trim()
    )
}

fn create_matrimony_prompt(text: &str) -> String {
    format!(
        "You are an information extraction engine.

Return ONLY valid JSON.
No comments. No explanations. No assumptions.

{{
  \"surname\": \"\",
  \"full_name\": \"\",
  \"gender\": \"\",
  \"date_of_birth\": \"\",
  \"time_of_birth\": \"\",
  \"place_of_birth\": \"\",
  \"star\": \"\",
  \"padam\": \"\",
  \"gothram\": \"\",
  \"sect\": \"\",
  \"height\": \"\",
  \"education\": \"\",
  \"job_title\": \"\",
  \"job_location\": \"\",
  \"salary\": \"\",
  \"marital_status\": \"\",
  \"visa_status\": \"\",
  \"father_name\": \"\",
  \"father_profession\": \"\",
  \"mother_name\": \"\",
  \"mother_profession\": \"\",
  \"parents_location\": \"\",
  \"phone_numbers\": [],
  \"requirements\": \"\",
  \"provided_by\": \"\",
  \"raw_text\": \"\"
}}

Extract the fields from the following text:

{text}
",
        text = text.trim()
    )
}


// ============================================================================
// TRANSLATION CLEANING
// ============================================================================

fn clean_indian_translation(text: String, target_lang: &str, _config: &IndianLanguageConfig) -> String {
    // 1. Initial trim and remove common "English-style" artifacts
    let mut cleaned = text.trim().to_string();

    // 2. Remove the target language prefix if the model repeated it (e.g., "Hindi: ...")
    let lang_prefix = format!("{}:", target_lang);
    if cleaned.to_lowercase().starts_with(&lang_prefix.to_lowercase()) {
        cleaned = cleaned[lang_prefix.len()..].trim().to_string();
    }

    // 3. Handle the "Quote Mirroring" issue
    // This removes leading/trailing quotes of any kind (Standard, Smart, or Backticks)
    cleaned = cleaned
        .trim_matches(|c: char| c == '"' || c == '\'' || c == '`' || c == '“' || c == '”')
        .trim()
        .to_string();

    // 4. Stop at the first newline or common separator
    // Models often add "Meaning: ..." or "Note: ..." on new lines
    if let Some(first_line) = cleaned.lines().next() {
        cleaned = first_line.trim().to_string();
    }

    // 5. Remove any trailing English explanatory text 
    // Sometimes models do: "नमस्ते (Hello)" - we want to strip the bracketed part
    if let Some(pos) = cleaned.find(" (") {
        cleaned = cleaned[..pos].trim().to_string();
    }

    cleaned
}

// ============================================================================
// TRANSLATION LOGIC
// ============================================================================

async fn translate_single_language(
    text: String,
    lang: String,
    client: reqwest::Client,
    semaphore: Arc<Semaphore>,
    cache: Arc<TranslationCache>,
    server_url: String,
) -> (String, String) {
    // Check cache first
    if let Some(cached_translation) = cache.get(&text, &lang).await {
        let config = get_indian_language_config(&lang).unwrap();
        info!(
            "Cache hit for {} ({})",
            lang, config.native_name
        );
        return (lang, cached_translation);
    }

    let config = match get_indian_language_config(&lang) {
        Some(c) => c,
        None => {
            error!("No config found for language: {}", lang);
            return (lang.clone(), format!("Error: Unsupported language {}", lang));
        }
    };

    // Acquire semaphore
    let _permit = match timeout(Duration::from_secs(60), semaphore.acquire()).await {
        Ok(Ok(permit)) => permit,
        Ok(Err(e)) => {
            error!("Semaphore acquisition error for {}: {}", lang, e);
            return (lang.clone(), format!("Error: Service overloaded"));
        }
        Err(_) => {
            error!("Semaphore acquisition timeout for {}", lang);
            return (lang.clone(), format!("Error: Request timeout"));
        }
    };

    info!(
        "Processing {} ({}) - complexity: {}/10",
        lang, config.native_name, config.script_complexity
    );

    let prompt = create_indian_language_prompt(&text, &lang, &config);

    let llama_req = LlamaRequest {
        prompt,
        temperature: config.temperature,
        n_predict: config.n_predict,
        stop: config.stop_words.clone(),
        stream: false,
    };

    // Make request with timeout
    let result = match timeout(
        Duration::from_secs(120),
        client
            .post(format!("{}/completion", server_url))
            .json(&llama_req)
            .send(),
    )
    .await
    {
        Ok(Ok(response)) => {
            if !response.status().is_success() {
                error!(
                    "Llama server returned error status {} for {}",
                    response.status(),
                    lang
                );
                return (
                    lang.clone(),
                    format!("Error: Server returned status {}", response.status()),
                );
            }

            match response.json::<LlamaResponse>().await {
                Ok(result) => {
                    info!("Raw response for {}: {:?}", lang, result);
                    let cleaned = clean_indian_translation(result.content, &lang, &config);

                    // Only cache non-error results
                    if !cleaned.starts_with("Error:") && !cleaned.is_empty() {
                        cache.set(&text, &lang, &cleaned).await;
                    }

                    info!("Completed {} ({}) translation", lang, config.native_name);
                    (lang, cleaned)
                }
                Err(e) => {
                    error!("Failed to parse response for {}: {}", lang, e);
                    (
                        lang.clone(),
                        format!("Error: Failed to parse response"),
                    )
                }
            }
        }
        Ok(Err(e)) => {
            error!("Request failed for {}: {}", lang, e);
            (lang.clone(), format!("Error: Network request failed"))
        }
        Err(_) => {
            error!("Request timeout for {}", lang);
            (lang.clone(), format!("Error: Request timeout"))
        }
    };

    result
}

// ============================================================================
// HTTP HANDLERS
// ============================================================================

#[post("/translate")]
async fn translate(req: web::Json<TranslateRequest>, data: web::Data<AppState>) -> impl Responder {
    let start = std::time::Instant::now();

    // Input validation
    if req.text.trim().is_empty() {
        warn!("Empty text received in translation request");
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "Text cannot be empty".to_string(),
            details: None,
        });
    }

    if req.text.len() > 10000 {
        warn!("Text too long: {} characters", req.text.len());
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "Text too long".to_string(),
            details: Some("Maximum 10,000 characters allowed".to_string()),
        });
    }

    if req.target_langs.is_empty() {
        warn!("No target languages specified");
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "No target languages specified".to_string(),
            details: None,
        });
    }

    if req.target_langs.len() > 10 {
        warn!("Too many languages requested: {}", req.target_langs.len());
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "Too many languages".to_string(),
            details: Some("Maximum 10 languages per request".to_string()),
        });
    }

    info!(
        "Starting translation for {} languages",
        req.target_langs.len()
    );

    // Validate supported languages
    let mut unsupported_langs = Vec::new();
    let mut valid_langs = Vec::new();

    for lang in &req.target_langs {
        if get_indian_language_config(lang).is_none() {
            unsupported_langs.push(lang.clone());
        } else {
            valid_langs.push(lang.clone());
        }
    }

    if !unsupported_langs.is_empty() {
        warn!("Unsupported languages requested: {:?}", unsupported_langs);
    }

    // If all languages are unsupported, return error
    if valid_langs.is_empty() {
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "No supported languages in request".to_string(),
            details: Some(format!(
                "Unsupported: {}. See /health for supported languages.",
                unsupported_langs.join(", ")
            )),
        });
    }

    // Create translation tasks
    let mut tasks = Vec::new();

    for lang in valid_langs {
        let text_clone = req.text.clone();
        let lang_clone = lang.clone();
        let client_clone = data.http_client.clone();
        let semaphore = data.request_semaphore.clone();
        let cache = data.translation_cache.clone();
        let server_url = data.server_url.clone();

        let task = tokio::spawn(async move {
            translate_single_language(
                text_clone,
                lang_clone,
                client_clone,
                semaphore,
                cache,
                server_url,
            )
            .await
        });

        tasks.push(task);
    }

    // Collect results
    let mut results = HashMap::new();
    let mut warnings = Vec::new();

    for task in tasks {
        match task.await {
            Ok((lang, translation)) => {
                if translation.starts_with("Error:") {
                    warnings.push(format!("{}: {}", lang, translation));
                }
                results.insert(lang, translation);
            }
            Err(e) => {
                error!("Task panicked: {}", e);
                warnings.push(format!("Internal error occurred"));
            }
        }
    }

    // Add unsupported language errors to results
    for lang in unsupported_langs {
        results.insert(
            lang.clone(),
            format!("Error: {} is not a supported language", lang),
        );
    }

    let duration = start.elapsed();
    info!(
        "Completed {} translations in {:?}",
        req.target_langs.len(),
        duration
    );

    let response = TranslateResponse {
        translations: results,
        warnings: if warnings.is_empty() {
            None
        } else {
            Some(warnings)
        },
    };

    HttpResponse::Ok().json(response)
}

#[actix_web::get("/health")]
async fn health(data: web::Data<AppState>) -> impl Responder {
    let cache_size = data.translation_cache.size().await;

    let response = HealthResponse {
        status: "healthy".to_string(),
        supported_languages: get_all_supported_languages(),
        cache_size,
    };

    HttpResponse::Ok().json(response)
}

#[actix_web::post("/cache/clear")]
async fn clear_cache(data: web::Data<AppState>) -> impl Responder {
    data.translation_cache.clear().await;
    HttpResponse::Ok().json(serde_json::json!({
        "status": "success",
        "message": "Cache cleared"
    }))
}

#[post("/parse_profile")]
async fn parse_profile(
    req: web::Json<ParseProfileRequest>,
    data: web::Data<AppState>,
) -> impl Responder {
    if req.text.trim().is_empty() {
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "Text cannot be empty".to_string(),
            details: None,
        });
    }

    let prompt = create_matrimony_prompt(&req.text);

    let llama_req = LlamaRequest {
        prompt,
        temperature: 0.0,
        n_predict: 800,
        stop: vec![],
        stream: false,
    };

    let response = match data
        .http_client
        .post(format!("{}/completion", data.server_url))
        .json(&llama_req)
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(e) => {
            return HttpResponse::InternalServerError().json(ErrorResponse {
                error: "Model request failed".to_string(),
                details: Some(e.to_string()),
            })
        }
    };

    let llama_output: LlamaResponse = match response.json().await {
        Ok(v) => v,
        Err(e) => {
            return HttpResponse::InternalServerError().json(ErrorResponse {
                error: "Failed to parse model response".to_string(),
                details: Some(e.to_string()),
            })
        }
    };

    let parsed_json: serde_json::Value = match serde_json::from_str(&llama_output.content) {
        Ok(v) => v,
        Err(e) => {
            return HttpResponse::InternalServerError().json(ErrorResponse {
                error: "Model did not return valid JSON".to_string(),
                details: Some(e.to_string()),
            })
        }
    };

    HttpResponse::Ok().json(ParseProfileResponse {
        profile: parsed_json,
    })
}


// ============================================================================
// CONFIGURATION & LLAMA SERVER MANAGEMENT
// ============================================================================

fn load_dotenv() {
    if let Ok(content) = std::fs::read_to_string(".env") {
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(pos) = line.find('=') {
                let key = line[..pos].trim();
                let val = line[pos + 1..].trim();
                // strip quotes if present
                let val = val.trim_matches(|c| c == '"' || c == '\'');
                std::env::set_var(key, val);
            }
        }
    }
}

async fn check_llama_server_health(url: &str, client: &reqwest::Client) -> bool {
    match timeout(
        Duration::from_secs(5),
        client.get(format!("{}/health", url)).send(),
    )
    .await
    {
        Ok(Ok(response)) => response.status().is_success(),
        _ => false,
    }
}

async fn start_llama_server_for_indian_languages() -> Result<Child, std::io::Error> {
    info!("Starting llama-server with configured parameters...");

    // Dynamic config from env vars with reasonable defaults for laptop deployment
    let model_path = std::env::var("MODEL_PATH")
        .unwrap_or_else(|_| "models/Meta-Llama-3.1-8B-Instruct-Q4_K_M.gguf".to_string());
    
    let threads = std::env::var("LLAMA_THREADS")
        .unwrap_or_else(|_| "4".to_string());
        
    let gpu_layers = std::env::var("LLAMA_GPU_LAYERS")
        .unwrap_or_else(|_| "99".to_string());
        
    let context_size = std::env::var("LLAMA_CONTEXT_SIZE")
        .unwrap_or_else(|_| "8192".to_string());
        
    let batch_size = std::env::var("LLAMA_BATCH_SIZE")
        .unwrap_or_else(|_| "512".to_string());
        
    let llama_port = std::env::var("LLAMA_PORT")
        .unwrap_or_else(|_| "8081".to_string());

    // Check if model file exists
    if !std::path::Path::new(&model_path).exists() {
        error!("Model file not found: {}", model_path);
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("Model file not found: {}", model_path),
        ));
    }

    // Check if llama-server binary exists
    let binary_path = "./build/bin/llama-server";
    if !std::path::Path::new(binary_path).exists() {
        error!("llama-server binary not found: {}", binary_path);
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("llama-server binary not found: {}", binary_path),
        ));
    }

    info!("Spawning llama-server: model={}, threads={}, gpu_layers={}, context_size={}, batch_size={}, port={}", 
        model_path, threads, gpu_layers, context_size, batch_size, llama_port);

    let child = Command::new(binary_path)
        .args(&[
            "-m",
            &model_path,
            "-t",
            &threads,
            "-c",
            &context_size,
            "-n",
            "3072", // Max tokens to predict
            "--host",
            "0.0.0.0",
            "--port",
            &llama_port,
            "--parallel",
            "3", // Fewer parallel requests for laptop memory safety
            "--cont-batching",
            "--ctx-size",
            &context_size,
            "--batch-size",
            &batch_size,
            "-ngl",
            &gpu_layers, // Add GPU layers support for Metal/CUDA acceleration
            "--cache-type-k",
            "f16", // Memory optimization
            "--cache-type-v",
            "f16", // Memory optimization
            "--rope-freq-scale",
            "0.5", // Better handling of longer sequences
            "--log-disable", // Disable verbose logging
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;

    info!("Waiting for llama-server to initialize...");

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

    let health_url = format!("http://localhost:{}", llama_port);

    // Wait for server to be ready
    for i in 1..=40 {
        sleep(Duration::from_secs(3)).await;

        if check_llama_server_health(&health_url, &client).await {
            info!("llama-server ready for translation processing!");
            return Ok(child);
        }

        info!("Attempt {}/40: Waiting for server at {}...", i, health_url);
    }

    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "llama-server failed to start within 2 minutes",
    ))
}

// ============================================================================
// MAIN
// ============================================================================

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Load config from local .env if present
    load_dotenv();

    // Initialize tracing
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .init();

    info!("🇮🇳 Initializing Indian Languages Translation Service");
    info!(
        "   Supported languages: {}",
        get_all_supported_languages().join(", ")
    );

    // Start llama-server with dynamic config
    let server_process = match start_llama_server_for_indian_languages().await {
        Ok(process) => process,
        Err(e) => {
            error!("Failed to start llama-server: {}", e);
            return Err(e);
        }
    };

    // Create HTTP client with connection pooling
    let http_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(10))
        .pool_idle_timeout(Duration::from_secs(90))
        .pool_max_idle_per_host(10)
        .build()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

    let app_port = std::env::var("APP_PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse::<u16>()
        .unwrap_or(8080);

    let llama_port = std::env::var("LLAMA_PORT")
        .unwrap_or_else(|_| "8081".to_string());

    let server_url = format!("http://localhost:{}", llama_port);

    // Create shared state
    let app_state = web::Data::new(AppState {
        llama_server: Arc::new(Mutex::new(Some(server_process))),
        request_semaphore: Arc::new(Semaphore::new(1)), // Allow 1 concurrent translation
        translation_cache: Arc::new(TranslationCache::new(1000)), // Cache up to 1000 entries
        http_client,
        server_url,
    });

    let state_for_shutdown = app_state.clone();

    info!("🌐 Starting HTTP server on 0.0.0.0:{}", app_port);

    let http_server = HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone())
            .app_data(web::JsonConfig::default().limit(1024 * 1024)) // 1MB limit
            .service(translate)
            .service(parse_profile)
            .service(health)
            .service(clear_cache)
    })
    .bind(("0.0.0.0", app_port))?
    .workers(4) // Use 4 worker threads
    .shutdown_timeout(30) // 30 second graceful shutdown
    .run();

    let server_handle = http_server.handle();
    let server_task = tokio::spawn(http_server);

    info!("✅ Service ready! Endpoints:");
    info!("   POST   /translate");
    info!("   POST   /profile-parser");
    info!("   GET    /health");
    info!("   POST   /cache/clear");

    // Wait for Ctrl+C
    match tokio::signal::ctrl_c().await {
        Ok(_) => {
            info!("Shutdown signal received");
        }
        Err(e) => {
            error!("Error waiting for shutdown signal: {}", e);
        }
    }

    info!("🛑 Shutting down Indian Languages Translation Service...");

    // Graceful shutdown
    server_handle.stop(true).await;

    let mut llama_server = state_for_shutdown.llama_server.lock().await;
    if let Some(mut child) = llama_server.take() {
        info!("Stopping llama-server...");
        if let Err(e) = child.kill() {
            warn!("Error killing llama-server: {}", e);
        }
        match child.wait() {
            Ok(status) => info!("llama-server exited with status: {}", status),
            Err(e) => warn!("Error waiting for llama-server: {}", e),
        }
    }
    drop(llama_server);

    match server_task.await {
        Ok(_) => info!("HTTP server stopped"),
        Err(e) => warn!("Error stopping HTTP server: {}", e),
    }

    info!("👋 Service stopped gracefully");
    Ok(())
}