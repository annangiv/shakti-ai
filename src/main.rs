use actix_web::{post, web, App, HttpServer, Responder};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, RwLock, Semaphore};
use tokio::time::sleep;

#[derive(Deserialize)]
struct TranslateRequest {
    text: String,
    target_langs: Vec<String>,
}

#[derive(Serialize)]
struct TranslateResponse {
    translations: HashMap<String, String>,
}

#[derive(Serialize)]
struct LlamaRequest {
    prompt: String,
    temperature: f32,
    n_predict: i32,
    stop: Vec<String>,
    stream: bool,
}

#[derive(Deserialize)]
struct LlamaResponse {
    content: String,
}

// Indian language configuration
#[derive(Clone)]
struct IndianLanguageConfig {
    temperature: f32,
    n_predict: i32,
    stop_words: Vec<String>,
    native_name: String,
    script_complexity: u8, // 1-10 scale for processing difficulty
}

// Translation cache
struct TranslationCache {
    cache: RwLock<HashMap<String, String>>,
}

impl TranslationCache {
    fn new() -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
        }
    }
    
    fn cache_key(text: &str, lang: &str) -> String {
        format!("{}:{}", text.trim().to_lowercase(), lang.to_lowercase())
    }
    
    async fn get(&self, text: &str, lang: &str) -> Option<String> {
        let cache = self.cache.read().await;
        cache.get(&Self::cache_key(text, lang)).cloned()
    }
    
    async fn set(&self, text: &str, lang: &str, translation: &str) {
        let mut cache = self.cache.write().await;
        cache.insert(Self::cache_key(text, lang), translation.to_string());
    }
}

// Application state
struct AppState {
    llama_server: Arc<Mutex<Option<Child>>>,
    request_semaphore: Arc<Semaphore>,
    translation_cache: Arc<TranslationCache>,
}

// Get configuration for Indian languages
fn get_indian_language_config(lang: &str) -> Option<IndianLanguageConfig> {
    match lang.to_lowercase().as_str() {
        // ========== EXISTING LANGUAGES (PROVEN) ==========
        "hindi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "हिंदी".to_string(),
            script_complexity: 6,
        }),
        "bengali" => Some(IndianLanguageConfig {
            temperature: 0.04,
            n_predict: 450,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "বাংলা".to_string(),
            script_complexity: 7,
        }),
        "telugu" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 500,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "తెలుగు".to_string(),
            script_complexity: 8,
        }),
        "marathi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "मराठी".to_string(),
            script_complexity: 6,
        }),
        "tamil" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 500,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "தமிழ்".to_string(),
            script_complexity: 9,
        }),
        "gujarati" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "ગુજરાતી".to_string(),
            script_complexity: 6,
        }),
        "kannada" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 480,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "ಕನ್ನಡ".to_string(),
            script_complexity: 8,
        }),
        "malayalam" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 520,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "മലയാളം".to_string(),
            script_complexity: 9,
        }),
        "punjabi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "ਪੰਜਾਬੀ".to_string(),
            script_complexity: 5,
        }),
        "odia" | "oriya" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 600,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "ଓଡ଼ିଆ".to_string(),
            script_complexity: 7,
        }),
        "assamese" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 600,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "অসমীয়া".to_string(),
            script_complexity: 7,
        }),
        "urdu" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 500,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "اردو".to_string(),
            script_complexity: 8,
        }),

        // ========== NEW SCHEDULED LANGUAGES ==========
        "nepali" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "नेपाली".to_string(),
            script_complexity: 6, // Similar to Hindi
        }),
        "sanskrit" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 600,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "संस्कृतम्".to_string(),
            script_complexity: 8, // Complex classical language
        }),
        "sindhi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 450,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "सिन्धी".to_string(),
            script_complexity: 7,
        }),
        "konkani" => Some(IndianLanguageConfig {
            temperature: 0.01,  // ← Much lower (was 0.03)
            n_predict: 200,     // ← Much shorter (was 420) 
            stop_words: vec![
                "\\n\\n".to_string(), 
                "English:".to_string(), 
                "Translation:".to_string(),
                "Konkani:".to_string(),     // ← NEW: Stop when it says "Konkani:"
                "(".to_string(),            // ← NEW: Stop at opening parenthesis
                "\"(".to_string(),          // ← NEW: Stop at quote-parenthesis
                "actually".to_string(),     // ← NEW: Stop explanatory words
                "means".to_string(),        // ← NEW: Stop explanatory words
            ],
            native_name: "कोंकणी".to_string(),
            script_complexity: 6,
        }),
        "maithili" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 450,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "मैथिली".to_string(),
            script_complexity: 6,
        }),
        "manipuri" | "meitei" => Some(IndianLanguageConfig {
            temperature: 0.02,
            n_predict: 550,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "ꯃꯤꯇꯩ ꯃꯌꯦꯛ".to_string(),
            script_complexity: 9, // Unique Meitei script
        }),
        "kashmiri" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 500,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "کٲشِر".to_string(),
            script_complexity: 8, // Arabic-based script
        }),
        "dogri" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "डोगरी".to_string(),
            script_complexity: 6,
        }),
        "santali" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 500,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "ᱥᱟᱱᱛᱟᱲᱤ".to_string(),
            script_complexity: 8, // Ol Chiki script
        }),
        "bodo" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 450,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "बर'".to_string(),
            script_complexity: 6,
        }),

        // ========== BONUS LANGUAGES (HIGH VALUE) ==========
        "bhojpuri" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "भोजपुरी".to_string(),
            script_complexity: 5,
        }),
        "magahi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "मगही".to_string(),
            script_complexity: 5,
        }),
        "awadhi" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 400,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "अवधी".to_string(),
            script_complexity: 5,
        }),
        "rajasthani" => Some(IndianLanguageConfig {
            temperature: 0.03,
            n_predict: 420,
            stop_words: vec!["\n\n".to_string(), "English:".to_string(), "Translation:".to_string()],
            native_name: "राजस्थानी".to_string(),
            script_complexity: 6,
        }),

        _ => None,
    }
}

// Create optimized prompts for Indian languages
fn create_indian_language_prompt(text: &str, target_lang: &str, config: &IndianLanguageConfig) -> String {
    format!(
        "Translate this English text to {}: \"{}\"\n\n{}:",
        target_lang, text, target_lang
    )
}

// Enhanced cleaning specifically for Indian language translations
fn clean_indian_translation(text: String, target_lang: &str, config: &IndianLanguageConfig) -> String {
    let mut cleaned = text.trim().to_string();

    let target_lang_prefix = format!("{}:", target_lang);
    let native_name_prefix = format!("{}:", config.native_name);

    // Remove common prefixes that models add
    let prefixes_to_remove = vec![
        "We need to translate",
        "The translation is",
        "Here is the translation",
        "Translation:",
        "Answer:",
        "Output:",
        "Response:",
        &target_lang_prefix,
        &native_name_prefix,
        "Here is",
        "Here's",
        "Sure!",
        "Certainly!",
        "Of course!",
        "The English text:",
        "English text:",
    ];

    // Keep removing prefixes until we find the actual translation
    loop {
        let mut found_prefix = false;
        for prefix in &prefixes_to_remove {
            if cleaned.to_lowercase().starts_with(&prefix.to_lowercase()) {
                cleaned = cleaned[prefix.len()..].trim().to_string();
                cleaned = cleaned.trim_start_matches(':').trim().to_string();
                cleaned = cleaned.trim_start_matches('"').trim().to_string();
                found_prefix = true;
                break;
            }
        }
        if !found_prefix {
            break;
        }
    }

    // Remove everything after the first occurrence of "English text" or similar patterns
    let stop_patterns = vec![
        "English text:",
        "The English text:",
        "Original text:",
        "Source text:",
        "\n\nEnglish:",
        "\n\n\"",
        "\" to ",
    ];

    for pattern in &stop_patterns {
        if let Some(pos) = cleaned.find(pattern) {
            cleaned = cleaned[..pos].trim().to_string();
            break;
        }
    }

    // Clean up quotes and extra punctuation
    cleaned = cleaned.trim_matches('"').trim_matches('\'').trim().to_string();
    
    // Take only the first line if there are multiple lines
    if let Some(first_line) = cleaned.lines().next() {
        cleaned = first_line.trim().to_string();
    }

    // Remove any remaining artifacts
    if cleaned.is_empty() || cleaned.len() < 5 {
        return format!("Error: Translation failed for {}", target_lang);
    }

    cleaned
}

#[post("/translate")]
async fn translate(
    req: web::Json<TranslateRequest>,
    data: web::Data<AppState>
) -> impl Responder {
    let start = std::time::Instant::now();
    println!("🟢 Starting Indian language translation for {} languages", req.target_langs.len());
    
    // Validate that all requested languages are supported Indian languages
    let mut unsupported_langs = Vec::new();
    for lang in &req.target_langs {
        if get_indian_language_config(lang).is_none() {
            unsupported_langs.push(lang.clone());
        }
    }
    
    if !unsupported_langs.is_empty() {
        println!("❌ Unsupported languages: {:?}", unsupported_langs);
        return web::Json(TranslateResponse {
            translations: unsupported_langs.into_iter()
                .map(|lang| (lang.clone(), format!("Error: {} is not a supported Indian language", lang)))
                .collect(),
        });
    }
    
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(200)) // Generous timeout for complex Indian scripts
        .build()
        .unwrap();
    
    let mut tasks = Vec::new();
    
    for lang in &req.target_langs {
        let text_clone = req.text.clone();
        let lang_clone = lang.clone();
        let client_clone = client.clone();
        let semaphore = data.request_semaphore.clone();
        let cache = data.translation_cache.clone();
        
        let task = tokio::spawn(async move {
            // Check cache first
            if let Some(cached_translation) = cache.get(&text_clone, &lang_clone).await {
                println!("💾 Cache hit for {} ({})", lang_clone, get_indian_language_config(&lang_clone).unwrap().native_name);
                return (lang_clone, cached_translation);
            }
            
            let config = get_indian_language_config(&lang_clone).unwrap();
            
            // Acquire semaphore - more complex scripts get priority
            let _permit = semaphore.acquire().await.unwrap();
            println!("🔄 Processing {} ({}) - complexity: {}/10", 
                lang_clone, config.native_name, config.script_complexity);
            
            let prompt = create_indian_language_prompt(&text_clone, &lang_clone, &config);
            
            let llama_req = LlamaRequest {
                prompt,
                temperature: config.temperature,
                n_predict: std::cmp::min(config.n_predict, 200),
                stop: config.stop_words.clone(),
                stream: false,
            };
            
            match client_clone
                .post("http://localhost:8081/completion")
                .json(&llama_req)
                .send()
                .await
            {
                Ok(response) => {
                    match response.json::<LlamaResponse>().await {
                        Ok(result) => {
                            let cleaned = clean_indian_translation(result.content, &lang_clone, &config);
                            
                            // Only cache non-error results
                            if !cleaned.starts_with("Error:") && !cleaned.is_empty() {
                                cache.set(&text_clone, &lang_clone, &cleaned).await;
                            }
                            
                            println!("✅ Completed {} ({}) translation", lang_clone, config.native_name);
                            (lang_clone.clone(), cleaned)
                        }
                        Err(e) => {
                            println!("❌ Failed to parse response for {}: {}", lang_clone, e);
                            let error_msg = format!("Error: Failed to parse response for {}", lang_clone);
                            (lang_clone, error_msg)
                        }
                    }
                }
                Err(e) => {
                    println!("❌ Request failed for {}: {}", lang_clone, e);
                    let error_msg = format!("Error: Request failed for {}", lang_clone);
                    (lang_clone, error_msg)
                }
            }
        });
        
        tasks.push(task);
    }
    
    let mut results = HashMap::new();
    for task in tasks {
        match task.await {
            Ok((lang, translation)) => {
                results.insert(lang, translation);
            }
            Err(e) => {
                println!("❌ Task failed: {}", e);
            }
        }
    }
    
    let duration = start.elapsed();
    println!("🏁 Completed {} Indian language translations in {:?}", req.target_langs.len(), duration);
    
    web::Json(TranslateResponse { translations: results })
}

async fn start_llama_server_for_indian_languages() -> Result<Child, std::io::Error> {
    println!("🚀 Starting llama-server optimized for Indian languages...");
    
    let child = Command::new("./bin/llama-server")
        .args(&[
            "-m", "models/gpt-oss-20b-Q8_0.gguf",
            "-t", "12",                    // CPU threads
            "-c", "12288",                 // Large context for complex Indian scripts
            "-n", "3072",                  // More tokens for Indian languages
            "--host", "0.0.0.0",
            "--port", "8081",
            "--parallel", "5",             // Fewer parallel requests, more memory per request
            "--cont-batching",
            "--ctx-size", "12288",         // Large context window
            "--batch-size", "256",         // Smaller batches for stability
            "--cache-type-k", "f16",       // Memory optimization
            "--cache-type-v", "f16",       // Memory optimization
            "--rope-freq-scale", "0.5",    // Better handling of longer sequences
        ])
        .spawn()?;
    
    println!("⏳ Waiting for llama-server to initialize for Indian languages...");
    
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
        
    for i in 1..=40 { // More time for larger context
        sleep(Duration::from_secs(3)).await;
        
        match client.get("http://localhost:8081/health").send().await {
            Ok(response) if response.status().is_success() => {
                println!("✅ llama-server ready for Indian language processing!");
                return Ok(child);
            }
            Ok(_) => {
                println!("   Attempt {}/40: Server starting up...", i);
            }
            Err(_) => {
                println!("   Attempt {}/40: Waiting for server...", i);
            }
        }
    }
    
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "llama-server failed to start within 2 minutes"
    ))
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    println!("🇮🇳 Initializing Indian Languages Translation Service");
    println!("   Supported: Hindi, Bengali, Telugu, Tamil, Marathi, Gujarati, Kannada, Malayalam, Punjabi, Odia, Assamese");
    
    // Start llama-server
    let server_process = start_llama_server_for_indian_languages().await?;
    
    // Create shared state optimized for Indian languages
    let app_state = web::Data::new(AppState {
        llama_server: Arc::new(Mutex::new(Some(server_process))),
        request_semaphore: Arc::new(Semaphore::new(1)),
        translation_cache: Arc::new(TranslationCache::new()),
    });
    
    let state_for_shutdown = app_state.clone();
    
    println!("🌐 Starting HTTP server on 0.0.0.0:8080");
    
    let http_server = HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone())
            .service(translate)
    })
    .bind(("0.0.0.0", 8080))?
    .run();
    
    let server_handle = http_server.handle();
    let server_task = tokio::spawn(http_server);
    
    // Wait for Ctrl+C
    tokio::signal::ctrl_c().await?;
    println!("\n🛑 Shutting down Indian Languages Translation Service...");
    
    // Graceful shutdown
    server_handle.stop(true).await;
    
    let mut llama_server = state_for_shutdown.llama_server.lock().await;
    if let Some(mut child) = llama_server.take() {
        println!("🔪 Stopping llama-server...");
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(llama_server);
    
    let _ = server_task.await;
    println!("👋 Indian Languages Translation Service stopped");
    Ok(())
}