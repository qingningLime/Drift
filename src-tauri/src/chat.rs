use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use tokio::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use reqwest::Client;
use scraper::{Html, Selector};
use url::Url;
use tauri::{webview::PageLoadEvent, Emitter, WebviewUrl, WebviewWindowBuilder, Window};
use tauri::Manager;
use std::time::SystemTime;
use std::io::Write;
use futures_util::StreamExt;
use base64::prelude::*;
use pulldown_cmark::{Parser, Options, html};

// 用于生成唯一的webview标签
static WINDOW_COUNT: AtomicUsize = AtomicUsize::new(0);

// 聊天消息结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: String, // "user" or "assistant"
    pub content: String,
    pub timestamp: u64,
}

// 联网搜索结果结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

// 完整响应结构，包含AI回复和搜索结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullResponse {
    pub content: String,        // AI生成的内容
    pub search_results: Vec<SearchResult>,  // 原始搜索结果
    pub extracted_contents: String,         // 提取的网页内容
}

// 聊天配置结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatConfig {
    #[serde(rename = "apiKey")]
    pub api_key: String,
    #[serde(rename = "apiBase")]
    pub api_base: String,
    pub model: String,
    pub temperature: f32,
    #[serde(rename = "systemPrompt")]
    pub system_prompt: String,
    #[serde(rename = "disableWebSearch")]
    pub disable_web_search: bool, // false 表示启用联网搜索（默认）
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CookieImport {
    pub domain: String,
    pub cookie: String,
    pub updated_at: u64,
}

impl Default for ChatConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            api_base: "https://api.openai.com/v1".to_string(),
            model: "gpt-3.5-turbo".to_string(),
            temperature: 0.7,
            system_prompt: "You are a helpful assistant.".to_string(),
            disable_web_search: false, // 默认启用联网搜索
        }
    }
}

// 主要的聊天状态结构 - 移除历史记录功能
pub struct ChatState {
    pub config: ChatConfig,
}

impl ChatState {
    pub fn new() -> Self {
        Self {
            config: ChatConfig::default(),
        }
    }
}

// Tauri状态包装器
pub struct AppState {
    pub chat: Arc<Mutex<ChatState>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            chat: Arc::new(Mutex::new(ChatState::new())),
        }
    }
}

// 获取应用数据目录
pub fn get_data_dir(app_handle: &tauri::AppHandle) -> PathBuf {
    let app_name = &app_handle.config().identifier.clone();
    let mut data_dir = directories::BaseDirs::new()
        .map(|base_dirs| base_dirs.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    data_dir.push(app_name);
    fs::create_dir_all(&data_dir).unwrap_or_else(|_| {});
    data_dir
}

fn get_cache_dir(app_handle: &tauri::AppHandle) -> PathBuf {
    let app_name = &app_handle.config().identifier.clone();
    let mut cache_dir = directories::BaseDirs::new()
        .map(|base_dirs| base_dirs.cache_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    cache_dir.push(app_name);
    cache_dir
}

fn get_cookies_path(app_handle: &tauri::AppHandle) -> PathBuf {
    get_data_dir(app_handle).join("cookies.json")
}

fn load_cookie_imports_internal(app_handle: &tauri::AppHandle) -> Vec<CookieImport> {
    let path = get_cookies_path(app_handle);
    if !path.exists() {
        return vec![];
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return vec![];
    };
    serde_json::from_str::<Vec<CookieImport>>(&text).unwrap_or_default()
}

#[derive(Clone)]
struct CookieMatch {
    domain: String,
    cookie: String,
}

fn cookie_for_url(app_handle: &tauri::AppHandle, url: &Url) -> Option<CookieMatch> {
    let host = url.host_str()?.to_lowercase();
    let imports = load_cookie_imports_internal(app_handle);
    for entry in imports {
        let domain = entry.domain.trim().trim_start_matches('.').to_lowercase();
        if domain.is_empty() {
            continue;
        }
        if host == domain || host.ends_with(&format!(".{}", domain)) {
            let cookie = entry.cookie.trim().to_string();
            if !cookie.is_empty() {
                return Some(CookieMatch { domain, cookie });
            }
        }
    }
    None
}

// 保存聊天配置
#[tauri::command]
pub async fn save_config(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    config: ChatConfig,
) -> Result<(), String> {
    let mut chat_state = state.chat.lock().await;
    chat_state.config = config.clone();
    
    // 保存到文件
    let data_dir = get_data_dir(&app_handle);
    let config_path = data_dir.join("config.json");
    std::fs::write(
        config_path,
        serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    
    Ok(())
}

// 加载聊天配置
#[tauri::command]
pub async fn load_config(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ChatConfig, String> {
    let mut chat_state = state.chat.lock().await;
    
    // 从文件加载
    let data_dir = get_data_dir(&app_handle);
    let config_path = data_dir.join("config.json");
    
    if config_path.exists() {
        let config_str = std::fs::read_to_string(config_path).map_err(|e| e.to_string())?;
        let config: ChatConfig = serde_json::from_str(&config_str).map_err(|e| e.to_string())?;
        chat_state.config = config.clone();
        Ok(config)
    } else {
        Ok(chat_state.config.clone())
    }
}

#[tauri::command]
pub async fn save_cookie_import(
    app_handle: tauri::AppHandle,
    domain: String,
    cookie: String,
) -> Result<(), String> {
    let normalized_domain = domain.trim().trim_start_matches('.').to_string();
    if normalized_domain.is_empty() {
        return Err("domain is empty".to_string());
    }
    if cookie.trim().is_empty() {
        return Err("cookie is empty".to_string());
    }

    let mut imports = load_cookie_imports_internal(&app_handle);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis() as u64;

    let mut found = false;
    for entry in imports.iter_mut() {
        if entry.domain.trim().trim_start_matches('.').eq_ignore_ascii_case(&normalized_domain) {
            entry.cookie = cookie.clone();
            entry.updated_at = now;
            found = true;
            break;
        }
    }

    if !found {
        imports.push(CookieImport {
            domain: normalized_domain,
            cookie,
            updated_at: now,
        });
    }

    let path = get_cookies_path(&app_handle);
    std::fs::write(
        path,
        serde_json::to_string_pretty(&imports).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

#[derive(Debug, Deserialize)]
struct JsonCookie {
    domain: String,
    name: String,
    value: String,
}

#[tauri::command]
pub async fn import_cookies_from_text(
    app_handle: tauri::AppHandle,
    text: String,
) -> Result<usize, String> {
    let mut new_cookies: std::collections::HashMap<String, Vec<(String, String)>> = std::collections::HashMap::new();

    // 1. 尝试解析为 JSON
    if let Ok(json_cookies) = serde_json::from_str::<Vec<JsonCookie>>(&text) {
        for c in json_cookies {
            let domain = c.domain.trim().trim_start_matches('.').to_string();
            if !domain.is_empty() && !c.name.is_empty() && !c.value.is_empty() {
                new_cookies.entry(domain).or_default().push((c.name, c.value));
            }
        }
    } else {
        // 2. 尝试解析为 Netscape 格式 (Tab 分隔)
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 7 {
                // domain, flag, path, secure, expiration, name, value
                let domain = parts[0].trim().trim_start_matches('.').to_string();
                let name = parts[5].trim().to_string();
                let value = parts[6].trim().to_string();

                if !domain.is_empty() && !name.is_empty() {
                    new_cookies.entry(domain).or_default().push((name, value));
                }
            }
        }
    }

    if new_cookies.is_empty() {
        return Err("未识别到有效的 Cookie 数据 (支持 JSON 或 Netscape 格式)".to_string());
    }

    // 3. 合并到现有 Cookie
    let mut imports = load_cookie_imports_internal(&app_handle);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis() as u64;

    let mut count = 0;
    for (domain, pairs) in new_cookies {
        // 构建 Cookie 字符串: key1=value1; key2=value2
        let cookie_str = pairs
            .into_iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join("; ");

        let mut found = false;
        for entry in imports.iter_mut() {
            if entry.domain.trim().trim_start_matches('.').eq_ignore_ascii_case(&domain) {
                // 简单的覆盖逻辑，理想情况下应该解析旧 Cookie 并合并，但这里直接覆盖更简单且通常符合预期
                entry.cookie = cookie_str.clone();
                entry.updated_at = now;
                found = true;
                break;
            }
        }

        if !found {
            imports.push(CookieImport {
                domain,
                cookie: cookie_str,
                updated_at: now,
            });
        }
        count += 1;
    }

    let path = get_cookies_path(&app_handle);
    std::fs::write(
        path,
        serde_json::to_string_pretty(&imports).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(count)
}

#[tauri::command]
pub async fn load_cookie_imports(
    app_handle: tauri::AppHandle,
) -> Result<Vec<CookieImport>, String> {
    Ok(load_cookie_imports_internal(&app_handle))
}

#[tauri::command]
pub async fn wipe_all_memory(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    {
        let mut chat_state = state.chat.lock().await;
        chat_state.config = ChatConfig::default();
    }

    let windows = app_handle.webview_windows();
    for (label, window) in windows {
        // 尝试清除所有 webview 的浏览数据（包括 cookie、缓存等）
        // Tauri v2 API: clear_all_browsing_data()
        // 注意：即使是 main window，清除数据也不会影响 localStorage/IndexedDB (除非 webview 单独配置了)
        // 但通常我们希望清除的是 webview 窗口的 session/cookies
        let _ = window.clear_all_browsing_data();
        
        if label != "main" {
            let _ = window.close();
        }
    }

    tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;

    let data_dir = get_data_dir(&app_handle);
    let cache_dir = get_cache_dir(&app_handle);

    let _ = std::fs::remove_dir_all(&data_dir);
    let _ = std::fs::remove_dir_all(&cache_dir);

    Ok(())
}

// 记录用户行为的命令
#[tauri::command]
pub async fn log_user_action(source: String, action: String, details: serde_json::Value) -> Result<(), String> {
    #[derive(Debug, Serialize, Deserialize)]
    struct UserAction {
        action: String,
        #[serde(flatten)]
        details: serde_json::Value,
        timestamp: u64,
        source: String,
    }

    let user_action = UserAction {
        action,
        details,
        timestamp: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_millis() as u64,
        source,
    };
    
    match user_action.action.as_str() {
        "click" => {
            let target_type = user_action.details.get("targetType").and_then(|v| v.as_str()).unwrap_or("未知");
            let x = user_action.details.get("x").and_then(|v| v.as_u64()).unwrap_or(0);
            let y = user_action.details.get("y").and_then(|v| v.as_u64()).unwrap_or(0);
            println!("[用户点击] 来源:{} 元素:{} 位置:({}, {})", 
                     user_action.source, target_type, x, y);
        },
        "webview_click" => {
            let target_type = user_action.details.get("targetType").and_then(|v| v.as_str()).unwrap_or("未知");
            let x = user_action.details.get("x").and_then(|v| v.as_u64()).unwrap_or(0);
            let y = user_action.details.get("y").and_then(|v| v.as_u64()).unwrap_or(0);
            println!("[网页点击] 来源:{} 元素:{} 位置:({}, {})", 
                     user_action.source, target_type, x, y);
        },
        "form_submit" | "webview_form_submit" => {
            let action = user_action.details.get("action").and_then(|v| v.as_str()).unwrap_or("未知");
            println!("[表单提交] 来源:{} 动作:{}", user_action.source, action);
        },
        "link_click" | "webview_link_click" => {
            let href = user_action.details.get("href").and_then(|v| v.as_str()).unwrap_or("未知");
            let target = user_action.details.get("target").and_then(|v| v.as_str()).unwrap_or("_self");
            println!("[链接点击] 来源:{} 链接:{} 目标:{}", user_action.source, href, target);
        },
        "window_open" => {
            let url = user_action.details.get("url").and_then(|v| v.as_str()).unwrap_or("未知");
            println!("[窗口打开] 来源:{} URL:{}", user_action.source, url);
        },
        _ => {
            println!("[用户行为] 来源:{} 类型:{} 详情:{:?}", 
                     user_action.source, user_action.action, user_action.details);
        }
    }
    
    Ok(())
}

// 处理新窗口请求的命令
#[tauri::command]
pub async fn handle_new_window(app_handle: tauri::AppHandle, url: String, base_url: Option<String>) -> Result<String, String> {
    let url = url.trim().to_string();
    println!("处理新窗口请求: {} (base: {:?})", url, base_url);

    if url.is_empty() {
        return Ok("ignored".to_string());
    }
    let lower = url.to_lowercase();
    if lower == "about:blank"
        || lower.starts_with("about:")
        || lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("blob:")
    {
        return Ok("ignored".to_string());
    }
    
    // 尝试解析 URL
    let resolved_url = match url::Url::parse(&url) {
        Ok(u) => u,
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            // 如果是相对路径，尝试结合 base_url 解析
            if let Some(base) = base_url {
                match url::Url::parse(&base) {
                    Ok(base_u) => match base_u.join(&url) {
                        Ok(u) => u,
                        Err(e) => return Err(format!("Failed to resolve relative URL: {}", e)),
                    },
                    Err(e) => return Err(format!("Invalid base URL: {}", e)),
                }
            } else {
                return Err("Relative URL provided without base URL".to_string());
            }
        },
        Err(e) => return Err(format!("Invalid URL: {}", e)),
    };

    if resolved_url.scheme() != "http" && resolved_url.scheme() != "https" {
        return Ok("ignored".to_string());
    }

    let resolved_url_str = resolved_url.to_string();
    println!("解析后的 URL: {}", resolved_url_str);
    create_webview(app_handle, resolved_url_str).await
}

// 发送 Webview 内的 AI 对话消息
#[tauri::command]
pub async fn send_webview_chat_message(
    window: Window,
    state: tauri::State<'_, AppState>,
    message: String,
    context: String,
) -> Result<(), String> {
    let (api_key, api_base, model, temperature, system_prompt) = {
        let chat_state = state.chat.lock().await;
        let config = &chat_state.config;
        if config.api_key.is_empty() {
            return Err("API key is not configured".to_string());
        }
        (config.api_key.clone(), config.api_base.clone(), 
         config.model.clone(), config.temperature, 
         config.system_prompt.clone())
    };

    tauri::async_runtime::spawn(async move {
        // 构建提示词
        let mut messages = vec![];
        let mut full_system_prompt = system_prompt.clone();
        if full_system_prompt.is_empty() {
            full_system_prompt = "You are a helpful AI assistant embedded in a web browser.".to_string();
        }
        
        full_system_prompt.push_str("\n\nHere is the content of the current webpage the user is viewing. Use this context to answer the user's questions:\n\n");
        full_system_prompt.push_str(&context);
        
        messages.push(serde_json::json!({
            "role": "system",
            "content": full_system_prompt
        }));
        
        messages.push(serde_json::json!({
            "role": "user",
            "content": message
        }));

        println!("\n[Webview AI] 开始生成回复...");
        let client = Client::new();
        let request_body = serde_json::json!({
            "model": model,
            "messages": messages,
            "temperature": temperature,
            "stream": true
        });

        match client
            .post(format!("{}/chat/completions", api_base.trim_end_matches('/')))
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await 
        {
            Ok(response) => {
                if !response.status().is_success() {
                    let _ = window.emit("webview-ai-response", format!("<p class='error'>Error: API returned status {}</p>", response.status()));
                } else {
                    let mut stream = response.bytes_stream();
                    let mut full_content = String::new();
                    let mut buffer = String::new();

                    while let Some(item) = stream.next().await {
                        if let Ok(chunk) = item {
                            buffer.push_str(&String::from_utf8_lossy(&chunk));
                            while let Some(pos) = buffer.find('\n') {
                                let line = buffer[..pos].to_string();
                                buffer = buffer[pos + 1..].to_string();
                                let line = line.trim();
                                if line.starts_with("data: ") {
                                    let data = line.trim_start_matches("data: ").trim();
                                    if data == "[DONE]" { continue; }
                                    if let Ok(json) = serde_json::from_str::<Value>(data) {
                                        if let Some(content) = json["choices"][0]["delta"]["content"].as_str() {
                                            print!("{}", content);
                                            let _ = std::io::stdout().flush();
                                            full_content.push_str(content);
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Convert Markdown to HTML
                    let mut options = Options::empty();
                    options.insert(Options::ENABLE_TABLES);
                    options.insert(Options::ENABLE_FOOTNOTES);
                    options.insert(Options::ENABLE_STRIKETHROUGH);
                    options.insert(Options::ENABLE_TASKLISTS);
                    
                    let parser = Parser::new_ext(&full_content, options);
                    let mut html_output = String::new();
                    html::push_html(&mut html_output, parser);

                    let _ = window.emit("webview-ai-response", html_output);
                }
            }
            Err(e) => {
                let _ = window.emit("webview-ai-response", format!("<p class='error'>Error sending request: {}</p>", e));
            }
        }
        println!("\n[Webview AI] 回复结束\n");
    });

    Ok(())
}

// 创建WebView的命令 - 核心实现
#[tauri::command]
pub async fn create_webview(app_handle: tauri::AppHandle, url: String) -> Result<String, String> {
    // 生成唯一的窗口标签
    let count = WINDOW_COUNT.fetch_add(1, Ordering::Relaxed);
    let label = format!("webview-{}", count);
    
    // 解析URL以确保它是有效的
    let parsed_url = url::Url::parse(&url).map_err(|e| e.to_string())?;
    let cookie_header = cookie_for_url(&app_handle, &parsed_url);

    let webview_label = label.clone();

        let cookie_inject_script = if let Some(cookie_match) = cookie_header {
            let cookie_json = serde_json::to_string(&cookie_match.cookie).unwrap_or_else(|_| "\"\"".to_string());
            let domain_json = serde_json::to_string(&cookie_match.domain).unwrap_or_else(|_| "\"\"".to_string());
            format!(
                r#"
            try {{
                const raw = {cookie_json};
                const key = '__DRIFT_COOKIES_APPLIED__:' + {domain_json} + ':' + location.origin;
                if (raw && localStorage.getItem(key) !== raw) {{
                    const parts = raw.split(';').map(s => s.trim()).filter(Boolean);
                    for (const part of parts) {{
                        const eq = part.indexOf('=');
                        if (eq <= 0) continue;
                        const name = part.slice(0, eq).trim();
                        const value = part.slice(eq + 1).trim();
                        if (!name) continue;
                        document.cookie = `${{name}}=${{value}}; path=/`;
                    }}
                    localStorage.setItem(key, raw);
                    setTimeout(() => {{
                        try {{ location.reload(); }} catch (_) {{}}
                    }}, 0);
                    return;
                }}
            }} catch (_) {{}}
            "#
            )
        } else {
            String::new()
        };
        
        // 注入JavaScript代码来监听页面行为 - 核心实现
        let icon_b64 = {
            const ICON_BYTES: &[u8] = include_bytes!("../icons/128x128.png");
            BASE64_STANDARD.encode(ICON_BYTES)
        };
        let js_script = format!(r#"
        (function() {{
            {cookie_inject_script}
            const invoke = (cmd, payload) => {{
                try {{
                    const core = window.__TAURI__ && window.__TAURI__.core;
                    if (core && typeof core.invoke === 'function') {{
                        return core.invoke(cmd, payload);
                    }}
                }} catch (_) {{}}
                return Promise.resolve();
            }};

            if (!window.__DRIFT_MONITOR_INSTALLED) {{
                window.__DRIFT_MONITOR_INSTALLED = true;

                if (!window.__DRIFT_SCROLL_GUARD) {{
                    window.__DRIFT_SCROLL_GUARD = true;
                    const guardWheel = (e) => {{
                        try {{
                            if (e && e.__DRIFT_GUARDED) return;
                            const path = e.composedPath ? e.composedPath() : [];
                            let inWidget = false;
                            for (const n of path) {{
                                if (n && n.id === 'drift-widget-host') {{
                                    inWidget = true;
                                    break;
                                }}
                            }}
                            if (!inWidget) return;
                            if (!window.__DRIFT_CHAT_OPEN) return;

                            if (!e.cancelable) return;

                            let targetInput = null;
                            let targetMessages = null;
                            for (const n of path) {{
                                if (!n || !n.classList) continue;
                                if (!targetInput && n.classList.contains('drift-chat-input')) targetInput = n;
                                if (!targetMessages && n.classList.contains('drift-chat-messages')) targetMessages = n;
                            }}

                            const deltaY = e.deltaY || 0;
                            const deltaX = e.deltaX || 0;

                            const scrollElem = (el) => {{
                                if (!el) return false;
                                const beforeTop = el.scrollTop;
                                const beforeLeft = el.scrollLeft;
                                if (deltaY) el.scrollTop += deltaY;
                                if (deltaX) el.scrollLeft += deltaX;
                                return el.scrollTop !== beforeTop || el.scrollLeft !== beforeLeft;
                            }};

                            const scroller = targetMessages || window.__DRIFT_SCROLL_CONTAINER;
                            const didScrollInput = targetInput && targetInput.scrollHeight > targetInput.clientHeight && scrollElem(targetInput);
                            const didScrollMessages = !didScrollInput && scrollElem(scroller);

                            if (didScrollInput || didScrollMessages) {{
                                try {{ e.__DRIFT_GUARDED = true; }} catch (_) {{}}
                                e.preventDefault();
                                e.stopImmediatePropagation();
                            }}
                        }} catch (_) {{}}
                    }};
                    window.addEventListener('wheel', guardWheel, {{ capture: true, passive: false }});
                }}

                if (!window.__DRIFT_WINDOW_OPEN_PATCHED) {{
                    window.__DRIFT_WINDOW_OPEN_PATCHED = true;
                    window.open = function(url, target, features) {{
                        let strUrl = '';
                        try {{ strUrl = url ? url.toString() : ''; }} catch (_) {{ try {{ strUrl = String(url); }} catch (_) {{ strUrl = ''; }} }}
                        invoke('log_user_action', {{
                            source: '{webview_label}',
                            action: 'window_open',
                            details: {{
                                url: strUrl || "",
                                target: target,
                                features: features
                            }}
                        }});
                        
                        const isBlankLike = (u) => {{
                            if (!u) return true;
                            const s = String(u).trim().toLowerCase();
                            return !s || s === 'about:blank' || s.startsWith('about:') || s.startsWith('javascript:') || s.startsWith('data:') || s.startsWith('blob:');
                        }};

                        const openNow = (u) => {{
                            const s = (u || '').toString();
                            if (isBlankLike(s)) return;
                            invoke('handle_new_window', {{
                                url: s,
                                baseUrl: window.location.href
                            }});
                        }};

                        const makeFakeWindow = (initialUrl) => {{
                            let last = initialUrl || '';
                            const locObj = {{}};
                            Object.defineProperty(locObj, 'href', {{
                                get() {{ return last; }},
                                set(v) {{
                                    try {{
                                        const next = v ? v.toString() : '';
                                        last = next;
                                        openNow(next);
                                    }} catch (_) {{}}
                                }}
                            }});
                            locObj.assign = (v) => {{ try {{ locObj.href = v; }} catch (_) {{}} }};
                            locObj.replace = (v) => {{ try {{ locObj.href = v; }} catch (_) {{}} }};
                            locObj.toString = () => last;

                            const base = {{
                                closed: false,
                                close() {{ this.closed = true; }},
                                focus() {{}},
                                blur() {{}}
                            }};

                            Object.defineProperty(base, 'location', {{
                                get() {{ return locObj; }},
                                set(v) {{
                                    try {{
                                        const next = v ? v.toString() : '';
                                        last = next;
                                        openNow(next);
                                    }} catch (_) {{}}
                                }}
                            }});

                            const docObj = {{
                                open() {{}},
                                close() {{}},
                                write() {{}}
                            }};

                            return new Proxy(base, {{
                                get(t, p) {{
                                    if (p === 'document') return docObj;
                                    if (p in t) return t[p];
                                    return undefined;
                                }},
                                set(t, p, v) {{
                                    try {{ t[p] = v; }} catch (_) {{}}
                                    return true;
                                }}
                            }});
                        }};

                        console.log("拦截到window.open调用:", strUrl, target);

                        if (!isBlankLike(strUrl)) {{
                            openNow(strUrl);
                        }}

                        return makeFakeWindow(strUrl);
                    }};
                }}
                
                if (!window.__DRIFT_LINK_CAPTURED) {{
                    window.__DRIFT_LINK_CAPTURED = true;
                    document.addEventListener('click', function(e) {{
                        const link = e.target.closest('a[href]');
                        if (link) {{
                            invoke('log_user_action', {{
                                source: '{webview_label}',
                                action: 'webview_link_click',
                                details: {{
                                    href: link.href,
                                    target: link.target || '_self',
                                    text: link.textContent.substring(0, 100)
                                }}
                            }});
                            
                            if (link.target === '_blank') {{
                                e.preventDefault();
                                console.log("拦截到新窗口链接点击:", link.href);
                                invoke('handle_new_window', {{ 
                                    url: link.href,
                                    baseUrl: window.location.href 
                                }});
                            }}
                        }}
                    }}, true);
                }}
                
                if (!window.__DRIFT_CLICK_LOGGER) {{
                    window.__DRIFT_CLICK_LOGGER = true;
                    document.addEventListener('click', function(e) {{
                        invoke('log_user_action', {{
                            source: '{webview_label}',
                            action: 'webview_click',
                            details: {{
                                targetType: e.target.tagName,
                                targetClass: e.target.className || null,
                                targetId: e.target.id || null,
                                x: e.clientX,
                                y: e.clientY
                            }}
                        }});
                    }});
                }}
                
                if (!window.__DRIFT_SUBMIT_MONITOR) {{
                    window.__DRIFT_SUBMIT_MONITOR = true;
                    document.addEventListener('submit', function(e) {{
                        invoke('log_user_action', {{
                            source: '{webview_label}',
                            action: 'webview_form_submit',
                            details: {{
                                formId: e.target.id || null,
                                action: e.target.action || null,
                                method: e.target.method || null
                            }}
                        }});
                        
                        if (e.target.target === '_blank') {{
                            e.preventDefault();
                            const formData = new FormData(e.target);
                            const params = new URLSearchParams(formData).toString();
                            const action = e.target.action || window.location.href;
                            const url = action + (params ? (action.includes('?') ? '&' : '?') + params : '');
                            invoke('handle_new_window', {{ 
                                url: url,
                                baseUrl: window.location.href 
                            }});
                        }}
                    }});
                }}
                
                console.log("监控脚本注入成功");
            }}

            // --- 通知弹窗逻辑开始 ---
            const installWidget = () => {{
                if (!document.body) {{
                    document.addEventListener('DOMContentLoaded', installWidget, {{ once: true }});
                    return;
                }}
                if (window.top !== window) return;

                const allHosts = document.querySelectorAll('#drift-widget-host');
                if (allHosts.length > 1) {{
                    for (let i = 1; i < allHosts.length; i++) {{
                        allHosts[i].remove();
                    }}
                }}

                let host = window.__DRIFT_WIDGET_HOST || document.getElementById('drift-widget-host');
                if (host && host.id !== 'drift-widget-host') host = null;
                if (!host) {{
                    host = document.createElement('div');
                    host.id = 'drift-widget-host';
                    host.style.cssText = 'position: fixed; top: 0; left: 0; width: 1px; height: 1px; overflow: visible; z-index: 2147483647; pointer-events: none;';
                }}
                window.__DRIFT_WIDGET_HOST = host;
                if (host.parentNode !== document.body) document.body.appendChild(host);
                let shadow = host.shadowRoot;
                if (shadow) {{
                    const existing = shadow.querySelector('.drift-widget-container');
                    if (existing) return;
                }} else {{
                    shadow = host.attachShadow({{ mode: 'open' }});
                }}

                // 注入样式到 Shadow DOM
                const style = document.createElement('style');
                style.textContent = `
                    /* Reset & Base Styles */
                    * {{ box-sizing: border-box; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }}
                    
                    .drift-widget-container {{ 
                        position: fixed; 
                        top: 20px; 
                        right: 20px; 
                        display: flex; 
                        flex-direction: column; 
                        align-items: flex-end; 
                        pointer-events: none; 
                        width: auto; 
                        height: auto; 
                        max-height: 100vh;
                    }}
                    
                    /* Notification Card */
                    .drift-notification {{
                        pointer-events: auto;
                        width: 320px;
                        background: rgba(255, 255, 255, 0.65);
                        backdrop-filter: blur(25px) saturate(180%);
                        -webkit-backdrop-filter: blur(25px) saturate(180%);
                        border-radius: 16px;
                        padding: 16px;
                        box-shadow: 0 8px 32px rgba(0, 0, 0, 0.12), 0 2px 8px rgba(0, 0, 0, 0.04);
                        display: flex;
                        align-items: center;
                        gap: 12px;
                        transition: all 0.5s cubic-bezier(0.16, 1, 0.3, 1);
                        transform: translateX(120%);
                        opacity: 0;
                        border: 1px solid rgba(255, 255, 255, 0.4);
                        cursor: pointer;
                        position: relative;
                        overflow: hidden;
                    }}
                    .drift-notification:hover {{
                        transform: scale(1.02) translateX(0) !important;
                        box-shadow: 0 12px 40px rgba(0, 0, 0, 0.15);
                        border-color: rgba(255, 255, 255, 0.9);
                    }}
                    /* Mouse Tracking Glow */
                    .drift-card-glow {{
                        position: absolute;
                        top: 0; left: 0; right: 0; bottom: 0;
                        border-radius: inherit;
                        pointer-events: none;
                        z-index: -1;
                        background: radial-gradient(
                            600px circle at var(--mouse-x, 50%) var(--mouse-y, 50%), 
                            rgba(255, 255, 255, 0.4), 
                            transparent 40%
                        );
                        opacity: 0;
                        transition: opacity 0.3s;
                    }}
                    .drift-notification:hover .drift-card-glow {{
                        opacity: 1;
                    }}
                    
                    /* Chat Interface */
                    .drift-chat-interface {{
                        pointer-events: auto;
                        width: 380px;
                        height: 600px;
                        background: rgba(255, 255, 255, 0.65);
                        backdrop-filter: blur(40px) saturate(180%);
                        -webkit-backdrop-filter: blur(40px) saturate(180%);
                        border-radius: 20px;
                        box-shadow: 0 20px 60px rgba(0, 0, 0, 0.2);
                        display: flex;
                        flex-direction: column;
                        transform: translateX(120%);
                        opacity: 0;
                        transition: all 0.5s cubic-bezier(0.16, 1, 0.3, 1);
                        border: 1px solid rgba(255, 255, 255, 0.4);
                        position: absolute;
                        top: 0;
                        right: 0;
                        overflow: hidden;
                    }}
                    .drift-chat-header {{
                        padding: 16px 20px;
                        border-bottom: 1px solid rgba(0, 0, 0, 0.05);
                        display: flex;
                        justify-content: space-between;
                        align-items: center;
                        background: rgba(255, 255, 255, 0.3);
                    }}
                    .drift-chat-title {{ font-weight: 600; font-size: 16px; color: #111; }}
                    .drift-close-btn {{ 
                        cursor: pointer; padding: 4px; border-radius: 50%; width: 24px; height: 24px; display: flex; align-items: center; justify-content: center;
                        transition: background 0.2s; color: #666;
                    }}
                    .drift-close-btn:hover {{ background: rgba(0,0,0,0.05); color: #000; }}
                    
                    .drift-chat-messages {{
                        flex: 1;
                        overflow-y: auto;
                        padding: 20px;
                        display: flex;
                        flex-direction: column;
                        gap: 16px;
                        scroll-behavior: smooth;
                        overscroll-behavior: contain;
                    }}
                    /* Custom Scrollbar for Messages */
                    .drift-chat-messages::-webkit-scrollbar {{
                        width: 4px;
                        background: transparent;
                    }}
                    .drift-chat-messages::-webkit-scrollbar-track {{
                        background: transparent;
                    }}
                    .drift-chat-messages::-webkit-scrollbar-thumb {{
                        background: rgba(0, 0, 0, 0.1);
                        border-radius: 4px;
                    }}
                    .drift-chat-messages::-webkit-scrollbar-thumb:hover {{
                        background: rgba(0, 0, 0, 0.2);
                    }}
                    
                    .drift-message {{
                        max-width: 85%;
                        padding: 10px 14px;
                        border-radius: 12px;
                        font-size: 14px;
                        line-height: 1.5;
                        word-wrap: break-word;
                    }}
                    .drift-message.user {{
                        align-self: flex-end;
                        background: #007AFF;
                        color: white;
                        border-bottom-right-radius: 4px;
                    }}
                    .drift-message.assistant {{
                        align-self: flex-start;
                        background: rgba(255, 255, 255, 0.4);
                        color: #111;
                        border-bottom-left-radius: 4px;
                    }}
                    
                    /* Thinking Animation */
                    .drift-thinking-container {{
                        display: flex;
                        align-items: center;
                        gap: 4px;
                        padding: 4px 8px;
                    }}
                    .drift-thinking-dot {{
                        width: 6px;
                        height: 6px;
                        background: #666;
                        border-radius: 50%;
                        animation: driftPulse 1.4s infinite ease-in-out both;
                    }}
                    .drift-thinking-dot:nth-child(1) {{ animation-delay: -0.32s; }}
                    .drift-thinking-dot:nth-child(2) {{ animation-delay: -0.16s; }}
                    @keyframes driftPulse {{
                        0%, 80%, 100% {{ transform: scale(0); opacity: 0.5; }}
                        40% {{ transform: scale(1); opacity: 1; }}
                    }}

                    /* Markdown Styles */
                    .drift-markdown p {{ margin: 0 0 10px 0; }}
                    .drift-markdown p:last-child {{ margin-bottom: 0; }}
                    .drift-markdown ul, .drift-markdown ol {{ margin: 0 0 10px 20px; padding: 0; }}
                    .drift-markdown li {{ margin-bottom: 4px; }}
                    .drift-markdown code {{ background: rgba(0,0,0,0.06); padding: 2px 4px; border-radius: 4px; font-family: monospace; font-size: 0.9em; }}
                    .drift-markdown pre {{ background: rgba(0,0,0,0.06); padding: 10px; border-radius: 8px; overflow-x: auto; margin: 10px 0; }}
                    .drift-markdown pre code {{ background: transparent; padding: 0; }}
                    .drift-markdown h1, .drift-markdown h2, .drift-markdown h3 {{ margin: 16px 0 8px 0; font-weight: 600; line-height: 1.3; }}
                    .drift-markdown h1 {{ font-size: 1.4em; }}
                    .drift-markdown h2 {{ font-size: 1.2em; }}
                    .drift-markdown h3 {{ font-size: 1.1em; }}
                    .drift-markdown a {{ color: #007AFF; text-decoration: none; }}
                    .drift-markdown a:hover {{ text-decoration: underline; }}
                    .drift-markdown table {{ border-collapse: collapse; width: 100%; margin: 10px 0; font-size: 0.9em; }}
                    .drift-markdown th, .drift-markdown td {{ border: 1px solid rgba(0,0,0,0.1); padding: 6px 10px; text-align: left; }}
                    .drift-markdown th {{ background: rgba(0,0,0,0.05); }}

                    /* Animation */
                    @keyframes driftFadeIn {{
                        from {{ opacity: 0; transform: translateY(10px); }}
                        to {{ opacity: 1; transform: translateY(0); }}
                    }}
                    .drift-fade-in {{
                        animation: driftFadeIn 0.5s cubic-bezier(0.16, 1, 0.3, 1) forwards;
                    }}
                    @keyframes messageSlideIn {{
                        from {{ opacity: 0; transform: translateY(10px); }}
                        to {{ opacity: 1; transform: translateY(0); }}
                    }}
                    
                    .drift-chat-input-area {{
                        padding: 16px;
                        border-top: 1px solid rgba(0, 0, 0, 0.05);
                        background: rgba(255, 255, 255, 0.4);
                        display: flex;
                        flex-direction: column;
                        gap: 12px;
                        position: relative;
                        z-index: 10;
                    }}
                    .drift-input-wrapper {{
                        position: relative;
                        width: 100%;
                        display: flex;
                        align-items: center;
                        background: rgba(255, 255, 255, 0.72);
                        backdrop-filter: blur(22px) saturate(180%);
                        -webkit-backdrop-filter: blur(22px) saturate(180%);
                        border-radius: 24px;
                        border: 1px solid rgba(0, 0, 0, 0.08);
                        box-shadow: 0 1px 0 rgba(0, 0, 0, 0.04), 0 12px 30px rgba(0, 0, 0, 0.06);
                        transition: border-color 0.2s ease, box-shadow 0.2s ease, background 0.2s ease;
                    }}
                    .drift-input-wrapper:focus-within {{
                        background: rgba(255, 255, 255, 0.82);
                        border-color: rgba(0, 122, 255, 0.35);
                        box-shadow: 0 1px 0 rgba(0, 0, 0, 0.04), 0 14px 34px rgba(0, 0, 0, 0.08);
                    }}
                    .drift-chat-input {{
                        width: 100%;
                        padding: 14px 48px 14px 16px;
                        border-radius: 24px;
                        border: none;
                        background: transparent;
                        outline: none;
                        font-size: 14.5px;
                        line-height: 20px;
                        resize: none;
                        min-height: 48px;
                        height: 48px;
                        max-height: 180px;
                        overflow-y: hidden;
                        scrollbar-width: none;
                        color: #111;
                    }}
                    .drift-chat-input::-webkit-scrollbar {{
                        display: none;
                    }}
                    .drift-send-btn {{
                        position: absolute;
                        right: 6px;
                        bottom: 6px;
                        width: 36px;
                        height: 36px;
                        border-radius: 50%;
                        background: rgba(0, 0, 0, 0.06);
                        color: rgba(0, 0, 0, 0.35);
                        border: none;
                        cursor: pointer;
                        display: flex;
                        align-items: center;
                        justify-content: center;
                        transition: opacity 0.2s ease, transform 0.2s ease, background 0.2s ease, color 0.2s ease;
                        box-shadow: none;
                        opacity: 0.9;
                        transform: scale(1);
                    }}
                    .drift-input-wrapper.has-text .drift-send-btn {{
                        opacity: 1;
                        transform: scale(1);
                        background: rgba(0, 122, 255, 0.95);
                        color: rgba(255, 255, 255, 0.98);
                    }}
                    .drift-send-btn:hover {{
                        opacity: 1;
                    }}
                    .drift-send-btn:active {{
                        transform: scale(0.95);
                    }}
                    .drift-send-btn svg {{
                        fill: currentColor;
                        width: 18px;
                        height: 18px;
                    }}
                    .drift-suggestions {{
                        height: 24px;
                        overflow: hidden;
                        position: relative;
                        margin-left: 4px;
                    }}
                    .drift-suggestion-track {{
                        display: flex;
                        flex-direction: column;
                        transition: transform 0.5s ease;
                    }}
                    .drift-suggestion-item {{
                        height: 24px;
                        line-height: 24px;
                        font-size: 13px;
                        color: #666;
                        cursor: pointer;
                        white-space: nowrap;
                        overflow: hidden;
                        text-overflow: ellipsis;
                        transition: color 0.2s;
                    }}
                    .drift-suggestion-item:hover {{
                        color: #007AFF;
                    }}
                    
                    /* Minimized Handle */
                    .drift-minimized-handle {{
                        pointer-events: auto;
                        position: absolute;
                        top: 10px;
                        right: 0;
                        width: 8px;
                        height: 40px;
                        background: rgba(100, 100, 100, 0.2);
                        border-top-left-radius: 4px;
                        border-bottom-left-radius: 4px;
                        cursor: pointer;
                        transition: all 0.3s;
                        backdrop-filter: blur(4px);
                    }}
                    .drift-minimized-handle:hover {{
                        opacity: 0;
                    }}

                    /* Dark Mode */
                    @media (prefers-color-scheme: dark) {{
                        .drift-notification {{ background: rgba(30, 30, 30, 0.65); border-color: rgba(255, 255, 255, 0.1); color: #f3f4f6; }}
                        .drift-chat-interface {{ background: rgba(30, 30, 30, 0.65); border-color: rgba(255, 255, 255, 0.1); color: #f3f4f6; }}
                        .drift-chat-header {{ background: rgba(30, 30, 30, 0.3); border-bottom-color: rgba(255, 255, 255, 0.1); }}
                        .drift-chat-title {{ color: #f3f4f6; }}
                        .drift-close-btn {{ color: #aaa; }}
                        .drift-close-btn:hover {{ background: rgba(255,255,255,0.1); color: #fff; }}
                        .drift-message.assistant {{ background: rgba(255, 255, 255, 0.1); color: #f3f4f6; }}
                        .drift-chat-input-area {{ background: rgba(30, 30, 30, 0.6); border-top-color: rgba(255, 255, 255, 0.1); }}
                        .drift-input-wrapper {{ background: rgba(0, 0, 0, 0.22); border-color: rgba(255, 255, 255, 0.12); }}
                        .drift-input-wrapper:focus-within {{ border-color: rgba(90, 200, 250, 0.45); }}
                        .drift-chat-input {{ color: rgba(255, 255, 255, 0.92); }}
                        .drift-send-btn {{ background: rgba(255, 255, 255, 0.10); color: rgba(255, 255, 255, 0.45); }}
                        .drift-input-wrapper.has-text .drift-send-btn {{ background: rgba(90, 200, 250, 0.95); color: rgba(0, 0, 0, 0.9); }}
                        
                        .drift-markdown code {{ background: rgba(255,255,255,0.15); }}
                        .drift-markdown pre {{ background: rgba(255,255,255,0.1); }}
                        .drift-markdown th, .drift-markdown td {{ border-color: rgba(255,255,255,0.1); }}
                        .drift-markdown th {{ background: rgba(255,255,255,0.1); }}
                        .drift-markdown a {{ color: #5AC8FA; }}

                        .drift-chat-messages::-webkit-scrollbar-thumb {{ background: rgba(255, 255, 255, 0.15); }}
                        .drift-chat-messages::-webkit-scrollbar-thumb:hover {{ background: rgba(255, 255, 255, 0.25); }}
                    }}
                `;
                shadow.appendChild(style);

                const root = document.createElement('div');
                root.className = 'drift-widget-container';
                shadow.appendChild(root);

                // --- Notification UI ---
                const notification = document.createElement('div');
                notification.className = 'drift-notification';
                notification.innerHTML = `
                    <div class="drift-card-glow"></div>
                    <img style="width: 40px; height: 40px; border-radius: 10px; object-fit: cover; flex-shrink: 0; box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);" src="data:image/png;base64,{icon_b64}" />
                    <div style="flex: 1; min-width: 0;">
                        <div style="font-weight: 600; font-size: 14px; margin-bottom: 2px; line-height: 1.2;">Drift</div>
                        <div style="font-size: 13px; opacity: 0.8; line-height: 1.4; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; text-overflow: ellipsis;">
                            Opened: ${{document.title || window.location.hostname}}
                        </div>
                    </div>
                    <div style="font-size: 11px; opacity: 0.5; white-space: nowrap; margin-left: 8px;">Click to Chat</div>
                `;
                root.appendChild(notification);

                // --- Chat Interface UI ---
                const chatInterface = document.createElement('div');
                chatInterface.className = 'drift-chat-interface';
                chatInterface.innerHTML = `
                    <div class="drift-chat-header">
                        <div class="drift-chat-title">Drift</div>
                        <div class="drift-close-btn">×</div>
                    </div>
                    <div class="drift-chat-messages">
                        <div class="drift-message assistant">
                            Hi! I'm reading this page with you. Ask me anything about it.
                        </div>
                    </div>
                    <div class="drift-chat-input-area">
                        <div class="drift-input-wrapper">
                            <textarea class="drift-chat-input" placeholder="Ask about this page..."></textarea>
                            <button class="drift-send-btn">
                                <svg viewBox="0 0 24 24"><path d="M2.01 21L23 12 2.01 3 2 10l15 2-15 2z"></path></svg>
                            </button>
                        </div>
                        <div class="drift-suggestions">
                            <div class="drift-suggestion-track">
                                <div class="drift-suggestion-item">Please help me summarize this webpage</div>
                                <div class="drift-suggestion-item">What is the main content of this article?</div>
                                <div class="drift-suggestion-item">Explain the key concepts here</div>
                                <div class="drift-suggestion-item">Are there any actionable steps mentioned?</div>
                            </div>
                        </div>
                    </div>
                `;
                root.appendChild(chatInterface);

                // --- Minimized Handle ---
                const handle = document.createElement('div');
                handle.className = 'drift-minimized-handle';
                root.appendChild(handle);

                // --- Logic ---
                let isHovered = false;
                let autoHideTimer;
                const messagesContainer = chatInterface.querySelector('.drift-chat-messages');
                const input = chatInterface.querySelector('.drift-chat-input');
                const inputWrapper = chatInterface.querySelector('.drift-input-wrapper');
                const closeBtn = chatInterface.querySelector('.drift-chat-header .drift-close-btn');
                const sendBtn = chatInterface.querySelector('.drift-send-btn');
                const suggestionTrack = chatInterface.querySelector('.drift-suggestion-track');
                const suggestionItems = chatInterface.querySelectorAll('.drift-suggestion-item');
                window.__DRIFT_SCROLL_CONTAINER = messagesContainer;

                // Mouse Tracking
                const updateMousePosition = (e) => {{
                    const rect = e.currentTarget.getBoundingClientRect();
                    const x = e.clientX - rect.left;
                    const y = e.clientY - rect.top;
                    e.currentTarget.style.setProperty('--mouse-x', `${{x}}px`);
                    e.currentTarget.style.setProperty('--mouse-y', `${{y}}px`);
                }};
                notification.addEventListener('mousemove', updateMousePosition);
                chatInterface.addEventListener('mousemove', updateMousePosition);

                // Suggestions Carousel
                const itemHeight = 24;
                let currentSuggestion = 0;
                
                // Clone first item for seamless loop
                if (suggestionItems.length > 0) {{
                    const firstItemClone = suggestionItems[0].cloneNode(true);
                    suggestionTrack.appendChild(firstItemClone);
                    
                    setInterval(() => {{
                        currentSuggestion++;
                        suggestionTrack.style.transition = 'transform 0.5s cubic-bezier(0.16, 1, 0.3, 1)';
                        suggestionTrack.style.transform = `translateY(-${{currentSuggestion * itemHeight}}px)`;

                        // If we reached the clone (which is at index length)
                        if (currentSuggestion === suggestionItems.length) {{
                            // Wait for animation to finish then reset instantly
                            setTimeout(() => {{
                                suggestionTrack.style.transition = 'none';
                                currentSuggestion = 0;
                                suggestionTrack.style.transform = 'translateY(0)';
                            }}, 500);
                        }}
                    }}, 4000);
                }}

                // Event delegation for suggestions (handles clones too)
                suggestionTrack.addEventListener('click', (e) => {{
                    const item = e.target.closest('.drift-suggestion-item');
                    if (item) {{
                        input.value = item.textContent.trim();
                        handleSend(); // Use the handleSend wrapper
                    }}
                }});

                // 显示通知
                requestAnimationFrame(() => {{
                    notification.style.transform = 'translateX(0)';
                    notification.style.opacity = '1';
                }});

                const startAutoHide = (delay = 5000) => {{
                    clearTimeout(autoHideTimer);
                    autoHideTimer = setTimeout(() => {{
                        if (!isHovered && chatInterface.style.opacity !== '1') {{
                            notification.style.transform = 'translateX(120%)';
                            notification.style.opacity = '0';
                        }}
                    }}, delay);
                }};

                startAutoHide(5000);

                notification.addEventListener('mouseenter', () => {{ isHovered = true; clearTimeout(autoHideTimer); }});
                notification.addEventListener('mouseleave', () => {{ isHovered = false; startAutoHide(1000); }});

                // 打开聊天
                const openChat = () => {{
                    window.__DRIFT_CHAT_OPEN = true;
                    notification.style.transform = 'translateX(120%)';
                    notification.style.opacity = '0';
                    
                    // Hide handle when chat is open
                    handle.style.opacity = '0';
                    handle.style.pointerEvents = 'none';
                    
                    chatInterface.style.display = 'flex';
                    // Force reflow
                    chatInterface.offsetHeight; 
                    chatInterface.style.transform = 'translateX(0)';
                    chatInterface.style.opacity = '1';
                    
                    setTimeout(() => input.focus(), 300);
                }};

                notification.addEventListener('click', openChat);
                handle.addEventListener('click', openChat);
                handle.addEventListener('mouseenter', () => {{
                     if (chatInterface.style.opacity !== '1') {{
                        notification.style.transform = 'translateX(0)';
                        notification.style.opacity = '1';
                        startAutoHide(1000);
                     }}
                }});

                // 关闭聊天
                closeBtn.addEventListener('click', () => {{
                    window.__DRIFT_CHAT_OPEN = false;
                    chatInterface.style.transform = 'translateX(120%)';
                    chatInterface.style.opacity = '0';
                    
                    // Show handle when chat is closed
                    handle.style.opacity = '';
                    handle.style.pointerEvents = 'auto';

                    setTimeout(() => {{
                        // chatInterface.style.display = 'none'; // Keep it to allow transition out
                    }}, 500);
                }});

                // 发送消息逻辑
                let currentAssistantMessage = null;
                
                const appendMessage = (role, html) => {{
                    const div = document.createElement('div');
                    div.className = `drift-message ${{role}}`;
                    div.innerHTML = html;
                    messagesContainer.appendChild(div);
                    messagesContainer.scrollTop = messagesContainer.scrollHeight;
                    return div;
                }};

                const sendMessage = () => {{
                    const text = input.value.trim();
                    if (!text) return;

                    // User message is plain text, escape it
                    const escapedText = text.replace(/&/g, "&amp;")
                                        .replace(/</g, "&lt;")
                                        .replace(/>/g, "&gt;")
                                        .replace(/"/g, "&quot;")
                                        .replace(/'/g, "&#039;");
                    appendMessage('user', escapedText);
                    input.value = '';
                    input.style.height = '48px';
                    input.style.overflowY = 'hidden';
                    inputWrapper.classList.remove('has-text');
                    
                    // 准备 AI 回复容器 (Thinking Animation)
                    currentAssistantMessage = appendMessage('assistant', `
                        <div class="drift-thinking-container">
                            <div class="drift-thinking-dot"></div>
                            <div class="drift-thinking-dot"></div>
                            <div class="drift-thinking-dot"></div>
                        </div>
                    `);
                    
                    // 获取页面内容上下文
                    const pageContext = document.body.innerText.substring(0, 10000);

                    // 调用后端
                    invoke('send_webview_chat_message', {{
                        message: text,
                        context: pageContext
                    }});
                }};
                
                // Auto-expand textarea
                const MIN_INPUT_HEIGHT = 48;
                const MAX_INPUT_HEIGHT = 160;
                let resizeRaf = 0;
                const resizeInput = () => {{
                    if (resizeRaf) cancelAnimationFrame(resizeRaf);
                    resizeRaf = requestAnimationFrame(() => {{
                        if (!input.value) {{
                            input.style.height = `${{MIN_INPUT_HEIGHT}}px`;
                            input.style.overflowY = 'hidden';
                            return;
                        }}
                        input.style.height = 'auto';
                        const next = Math.min(MAX_INPUT_HEIGHT, Math.max(MIN_INPUT_HEIGHT, input.scrollHeight));
                        input.style.height = `${{next}}px`;
                        input.style.overflowY = next >= MAX_INPUT_HEIGHT ? 'auto' : 'hidden';
                    }});
                }};

                input.addEventListener('input', function() {{
                    resizeInput();
                    if (this.value.trim() === '') {{
                        inputWrapper.classList.remove('has-text');
                    }} else {{
                        inputWrapper.classList.add('has-text');
                    }}
                }});
                input.addEventListener('focus', resizeInput);
                resizeInput();

                input.addEventListener('keydown', (e) => {{
                    if (e.key === 'Enter' && !e.shiftKey) {{
                        e.preventDefault();
                        sendMessage();
                    }}
                }});
                
                const handleSend = () => {{
                     sendMessage();
                     inputWrapper.classList.remove('has-text');
                }};
                
                sendBtn.addEventListener('click', handleSend);

                // 监听后端回复（一次性接收完整 HTML）
                window.__TAURI__.event.listen('webview-ai-response', (event) => {{
                    if (currentAssistantMessage) {{
                        // 替换 Loading 状态
                        currentAssistantMessage.innerHTML = event.payload;
                        // 添加 Markdown 样式类
                        currentAssistantMessage.classList.add('drift-markdown');
                        // 添加淡入动画 (Slide up)
                        currentAssistantMessage.style.animation = 'messageSlideIn 0.5s cubic-bezier(0.16, 1, 0.3, 1) forwards';
                        
                        messagesContainer.scrollTop = messagesContainer.scrollHeight;
                        currentAssistantMessage = null;
                    }}
                }});
                
                // MutationObserver to ensure host stays
                if (!window.__DRIFT_WIDGET_OBSERVER) {{
                    window.__DRIFT_WIDGET_OBSERVER = new MutationObserver(() => {{
                        try {{
                            const h = window.__DRIFT_WIDGET_HOST;
                            if (!h) return;
                            const exists = document.getElementById('drift-widget-host');
                            if (!exists && document.body) document.body.appendChild(h);
                        }} catch (_) {{}}
                    }});
                    window.__DRIFT_WIDGET_OBSERVER.observe(document.documentElement, {{ childList: true, subtree: true }});
                }}

            }};
            try {{ installWidget(); }} catch (_) {{}}
            if (!window.__DRIFT_WIDGET_ENSURE) {{
                window.__DRIFT_WIDGET_ENSURE = true;
                let tries = 0;
                const tick = () => {{
                    tries++;
                    try {{
                        if (window.top !== window) return;
                        const host = window.__DRIFT_WIDGET_HOST || document.getElementById('drift-widget-host');
                        if (host && document.body && host.parentNode !== document.body) document.body.appendChild(host);
                        const liveHost = document.getElementById('drift-widget-host');
                        const ready = liveHost && liveHost.shadowRoot && liveHost.shadowRoot.querySelector('.drift-widget-container');
                        if (!ready) {{
                            try {{ installWidget(); }} catch (_) {{}}
                        }}
                    }} catch (_) {{}}
                    if (tries < 80) setTimeout(tick, 500);
                }};
                setTimeout(tick, 500);
            }}
            // --- 通知弹窗逻辑结束 ---
        }})();
        "#);

    let _webview = WebviewWindowBuilder::new(&app_handle, label.clone(), WebviewUrl::External(parsed_url))
        .title(format!("Browser - {}", url))
        .inner_size(1024.0, 768.0)
        .center()
        .initialization_script(&js_script)
        .on_page_load({
            let js_script = js_script.clone();
            move |window, payload| {
                if matches!(payload.event(), PageLoadEvent::Finished) {
                    if let Err(e) = window.eval(&js_script) {
                        eprintln!("Webview {} 脚本注入失败: {}", window.label(), e);
                    }
                }
            }
        })
        .build()
        .map_err(|e| e.to_string())?;

    Ok(label)
}

// 发送消息并启动流式响应
#[tauri::command]
pub async fn send_message(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    message: String,
) -> Result<(), String> {
    // 检查输入是否为URL
    if is_valid_url(&message) && !state.chat.lock().await.config.disable_web_search {
        let app_handle_clone = app_handle.clone();
        let message_clone = message.clone();
        tauri::async_runtime::spawn(async move {
            println!("检测到URL输入: {}", message_clone);
            match create_webview(app_handle_clone.clone(), message_clone.clone()).await {
                Ok(window_label) => {
                    println!("已在新窗口中打开网页: {} (标签: {})", message_clone, window_label);
                    let _ = app_handle_clone.emit("ai-response-chunk", format!("已在新窗口中打开网页: {}", message_clone));
                },
                Err(e) => {
                    eprintln!("打开网页失败: {}", e);
                    let _ = app_handle_clone.emit("ai-response-chunk", format!("无法打开网页 {}: {}", message_clone, e));
                }
            }
            let _ = app_handle_clone.emit("ai-response-done", ());
        });
        return Ok(());
    }
    
    // 克隆需要的数据
    let (api_key, api_base, model, temperature, system_prompt, disable_web_search) = {
        let chat_state = state.chat.lock().await;
        let config = &chat_state.config;
        if config.api_key.is_empty() {
            return Err("API key is not configured".to_string());
        }
        (config.api_key.clone(), config.api_base.clone(), 
         config.model.clone(), config.temperature, 
         config.system_prompt.clone(), config.disable_web_search)
    };
    
    // 启动异步任务处理请求
    tauri::async_runtime::spawn(async move {
        if let Err(e) = process_chat_stream(
            app_handle,
            message,
            api_key,
            api_base,
            model,
            temperature,
            system_prompt,
            disable_web_search
        ).await {
            eprintln!("Chat stream error: {}", e);
            // 这里我们不emit error，因为可能已经发送了一些chunk。
            // 可以在前端通过 monitor "ai-response-done" to stop loading.
            // 或者发送一个专门的 error chunk
        }
    });
    
    Ok(())
}

async fn process_chat_stream(
    app_handle: tauri::AppHandle,
    message: String,
    api_key: String,
    api_base: String,
    model: String,
    temperature: f32,
    system_prompt: String,
    disable_web_search: bool,
) -> Result<(), String> {
    // 1. 构造消息
    let mut messages = vec![];
    
    if !system_prompt.is_empty() {
        messages.push(serde_json::json!({
            "role": "system",
            "content": system_prompt
        }));
    }
    
    // 2. 联网搜索
    let mut search_results_context = String::new();
    
    if !disable_web_search && !message.is_empty() {
        if let Ok(results) = web_search(&message).await {
            if !results.is_empty() {
                // 发送搜索结果给前端
                let _ = app_handle.emit("search-results", &results);
                
                println!("\n=== 搜索结果 ===");
                for (i, res) in results.iter().enumerate() {
                    println!("{}. {} ({})", i + 1, res.title, res.url);
                }
                println!("==================\n");

                // 提取内容
                let detailed_content = extract_content_from_search_results(&results).await;
                search_results_context.push_str(&detailed_content);
            }
        }
    }
    
    messages.push(serde_json::json!({
        "role": "user",
        "content": message
    }));

    let formatting_instruction = r#"

【输出格式要求】
- 只输出 Markdown，不要输出 HTML
- 用一级标题 `#` 给出准确具体但是简洁的答案
- 后续用二级标题 `##` 分析补充
- 结尾不需要总结
- 列表使用 `-`，必要时用表格
- 链接用 `[标题](URL)`，不要裸露长链接
- 引用信息时在末尾单独列出 `## 信息来源`（只列你实际用到的）
"#;
    
    // 注入 Context
    if !disable_web_search && !search_results_context.is_empty() {
        let system_instruction = format!(
            r#"
{}

你可以访问下面提供的网络搜索结果。在回答用户问题时请遵循：
- 优先使用搜索结果中与问题直接相关的信息
- 如果搜索结果片面或冲突，要补充常识并指出不确定点
- 如果使用了搜索结果，必须在 `## 信息来源` 中列出对应链接

【重要：自动打开网站】
- 当用户明确搜索某个具体网站/服务/官网（比如说某某官网）时，在回复第一行（必须是第一行）输出：
  COMMAND_OPEN_URL: https://example.com
- 否则不要输出该格式

## 可用搜索结果（原始材料）
{}
"#,
            formatting_instruction, search_results_context
        );
        
        let mut found_system_msg = false;
        for msg in messages.iter_mut() {
            if msg["role"] == "system" {
                if let Some(content) = msg["content"].as_str() {
                    msg["content"] = serde_json::Value::String(format!("{}{}", content, system_instruction));
                }
                found_system_msg = true;
                break;
            }
        }
        if !found_system_msg {
            messages.insert(0, serde_json::json!({
                "role": "system",
                "content": system_instruction
            }));
        }
    } else {
        // 无搜索结果时的注入
        let mut found_system_msg = false;
        for msg in messages.iter_mut() {
            if msg["role"] == "system" {
                if let Some(content) = msg["content"].as_str() {
                    msg["content"] = serde_json::Value::String(format!("{}{}", content, formatting_instruction));
                }
                found_system_msg = true;
                break;
            }
        }
        if !found_system_msg {
            messages.insert(0, serde_json::json!({
                "role": "system",
                "content": formatting_instruction
            }));
        }
    }
    
    // 3. 发送流式请求
    let client = Client::new();
    let request_body = serde_json::json!({
        "model": model,
        "messages": messages,
        "temperature": temperature,
        "stream": true
    });
    
    let response = client
        .post(format!("{}/chat/completions", api_base.trim_end_matches('/')))
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("Failed to send request: {}", e))?;
        
    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_default();
        let _ = app_handle.emit("ai-response-chunk", format!("Error: API returned status {}: {}", status, error_text));
        let _ = app_handle.emit("ai-response-done", ());
        return Err(format!("API error: {}", error_text));
    }

    println!("\n=== AI 回复开始 ===");
    let mut stream = response.bytes_stream();
    let mut buffer = String::new();

    while let Some(item) = stream.next().await {
        let chunk = item.map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&chunk);
        buffer.push_str(&s);

        while let Some(pos) = buffer.find('\n') {
            let line = buffer[..pos].trim().to_string();
            buffer = buffer[pos + 1..].to_string();

            if line.starts_with("data: ") {
                let data = line.trim_start_matches("data: ").trim();
                if data == "[DONE]" {
                    continue;
                }
                
                if let Ok(json) = serde_json::from_str::<Value>(data) {
                    if let Some(content) = json["choices"][0]["delta"]["content"].as_str() {
                        print!("{}", content);
                        let _ = std::io::stdout().flush();
                        let _ = app_handle.emit("ai-response-chunk", content);
                    }
                }
            }
        }
    }
    
    // 处理 buffer 中剩余的内容 (虽然 SSE 通常以换行符结束，但以防万一)
    if !buffer.is_empty() {
        // 通常 SSE 最后一行也是 data: ... \n
        // 但如果只有一半，可能就是断了。这里简单处理
    }

    println!("\n=== AI 回复结束 ===\n");
    let _ = app_handle.emit("ai-response-done", ());
    Ok(())
}

// 检查字符串是否为有效URL
fn is_valid_url(input: &str) -> bool {
    // 首先检查是否包含协议
    if input.starts_with("http://") || input.starts_with("https://") {
        // 如果有协议，尝试解析URL
        match Url::parse(input) {
            Ok(url) => {
                // 确保协议是http或https
                let scheme = url.scheme();
                scheme == "http" || scheme == "https"
            },
            Err(_) => false
        }
    } else {
        // 如果没有协议，检查输入是否像一个域名
        // 域名必须包含至少一个点号，且不包含空格
        if input.contains('.') && !input.contains(' ') && !input.contains('/') {
            // 尝试添加协议前缀进行检查
            match Url::parse(&format!("https://{}", input)) {
                Ok(url) => {
                    // 验证主机名是有效的域名格式
                    if let Some(host) = url.host_str() {
                        // 检查是否包含至少一个点（即顶级域名）
                        host.contains('.')
                    } else {
                        false
                    }
                },
                Err(_) => false
            }
        } else {
            false
        }
    }
}

// 提取搜索结果网页内容的函数
async fn extract_content_from_search_results(results: &[SearchResult]) -> String {
    let mut all_content = String::new();
    all_content.push_str("以下是相关的网络搜索结果（详细内容）:\n");
    
    // 并发处理所有搜索结果
    let tasks: Vec<_> = results.iter()
        .map(|result| extract_webpage_content(result))
        .collect();
    
    let contents = futures_util::future::join_all(tasks).await;
    
    for (i, (result, content_result)) in results.iter().zip(contents).enumerate() {
        all_content.push_str(&format!("\n--- 搜索结果 {} ---\n", i + 1));
        all_content.push_str(&format!("标题: {}\n", result.title));
        all_content.push_str(&format!("链接: {}\n", result.url));
        
        match content_result {
            Ok(content) => {
                all_content.push_str(&format!("内容: {}\n", content));
                println!("成功提取网页内容 - 标题: {}", result.title);
            },
            Err(e) => {
                // 如果提取失败，使用原始摘要
                all_content.push_str(&format!("内容提取失败，使用原始摘要: {}\n", result.snippet));
                println!("网页内容提取失败 - URL: {}, 错误: {}", result.url, e);
            }
        }
    }
    
    all_content
}

// 提取单个网页内容的函数
async fn extract_webpage_content(result: &SearchResult) -> Result<String, String> {
    let client = Client::new();
    
    // 添加随机延迟，模拟人类行为，避免被识别为爬虫
    let delay = tokio::time::Duration::from_millis(500 + rand::random::<u64>() % 1000);
    tokio::time::sleep(delay).await;
    
    let response = client
        .get(&result.url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Safari/537.36")
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;
    
    if !response.status().is_success() {
        return Err(format!("HTTP请求失败: {}", response.status()));
    }
    
    let html = response.text().await.map_err(|e| format!("获取响应文本失败: {}", e))?;
    
    // 使用scraper解析HTML
    let document = Html::parse_document(&html);
    
    // 提取标题
    let title_selector = Selector::parse("title").unwrap_or_else(|_| Selector::parse("h1").expect("Invalid selector"));
    let title = document
        .select(&title_selector)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();
    
    // 提取元描述
    let desc_selector = Selector::parse("meta[name='description']").ok();
    let description = if let Some(desc_selector) = desc_selector {
        document
            .select(&desc_selector)
            .next()
            .and_then(|el| el.attr("content"))
            .unwrap_or_default()
            .to_string()
    } else {
        String::new()
    };
    
    // 提取段落内容（长度大于20字符的段落）
    let paragraph_selector = Selector::parse("p").ok().ok_or("无法解析段落选择器")?;
    let paragraphs: Vec<String> = document
        .select(&paragraph_selector)
        .filter_map(|el| {
            let text = el.text().collect::<String>().trim().to_string();
            if text.len() > 20 { Some(text) } else { None }
        })
        .take(10) // 只取前10个段落，避免内容过多
        .collect();
    
    // 组合提取的内容
    let mut content = String::new();
    if !title.is_empty() {
        content.push_str(&format!("页面标题: {}\n", title));
    }
    
    if !description.is_empty() {
        content.push_str(&format!("页面描述: {}\n", description));
    }
    
    if !paragraphs.is_empty() {
        content.push_str("页面内容:\n");
        for (i, paragraph) in paragraphs.iter().enumerate() {
            content.push_str(&format!("{}. {}\n", i + 1, paragraph));
        }
    } else {
        // 如果没有提取到段落，使用原始摘要
        content.push_str(&format!("页面内容: {}\n", result.snippet));
    }
    
    Ok(content)
}

fn compact_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn looks_like_antispider(html: &str) -> bool {
    let lower = html.to_lowercase();
    lower.contains("antispider")
        || lower.contains("verify")
        || lower.contains("captcha")
        || html.contains("请输入验证码")
        || html.contains("安全验证")
}

async fn baidu_search(query: &str) -> Result<Vec<SearchResult>, String> {
    let encoded_query: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!("https://www.baidu.com/s?wd={}", encoded_query);

    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let mut last_err: Option<String> = None;

    for attempt in 0..3u32 {
        if attempt > 0 {
            let jitter = 200 + (rand::random::<u64>() % 600);
            tokio::time::sleep(tokio::time::Duration::from_millis(jitter)).await;
        }

        let response = client
            .get(&url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36",
            )
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8")
            .header("Referer", "https://www.baidu.com/")
            .send()
            .await;

        let response = match response {
            Ok(r) => r,
            Err(e) => {
                last_err = Some(format!("搜索请求失败: {}", e));
                continue;
            }
        };

        if !response.status().is_success() {
            last_err = Some(format!("搜索失败，HTTP状态码: {}", response.status()));
            continue;
        }

        let html = match response.text().await {
            Ok(t) => t,
            Err(e) => {
                last_err = Some(format!("获取响应文本失败: {}", e));
                continue;
            }
        };

        if looks_like_antispider(&html) {
            last_err = Some("百度返回疑似反爬/验证页面".to_string());
            continue;
        }

        let document = Html::parse_document(&html);
        let result_selector =
            Selector::parse("#content_left .result, #content_left .result-op").map_err(|e| e.to_string())?;
        let title_link_selector = Selector::parse("h3 a").map_err(|e| e.to_string())?;
        let snippet_selector = Selector::parse(".c-abstract, .content-right_8Zs40, .c-span-last").ok();

        let mut results = Vec::new();

        for result_el in document.select(&result_selector) {
            let Some(a) = result_el.select(&title_link_selector).next() else {
                continue;
            };

            let title = compact_text(&a.text().collect::<String>());
            let href = a.value().attr("href").unwrap_or("").to_string();
            if title.is_empty() || href.is_empty() {
                continue;
            }

            let snippet = if let Some(sel) = &snippet_selector {
                result_el
                    .select(sel)
                    .next()
                    .map(|el| compact_text(&el.text().collect::<String>()))
                    .unwrap_or_else(|| compact_text(&result_el.text().collect::<String>()))
            } else {
                compact_text(&result_el.text().collect::<String>())
            };

            let snippet = if snippet.len() > 220 {
                snippet.chars().take(220).collect::<String>()
            } else {
                snippet
            };

            results.push(SearchResult {
                title,
                url: href,
                snippet: if snippet.is_empty() { "无摘要".to_string() } else { snippet },
            });

            if results.len() >= 10 {
                break;
            }
        }

        return Ok(results);
    }

    Err(last_err.unwrap_or_else(|| "百度搜索失败".to_string()))
}

async fn bing_search(query: &str) -> Result<Vec<SearchResult>, String> {
    let encoded_query: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!("https://www.bing.com/search?q={}&setlang=zh-hans", encoded_query);

    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let response = client
        .get(&url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36",
        )
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        )
        .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8")
        .send()
        .await
        .map_err(|e| format!("搜索请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("搜索失败，HTTP状态码: {}", response.status()));
    }

    let html = response.text().await.map_err(|e| format!("获取响应文本失败: {}", e))?;
    let document = Html::parse_document(&html);

    let item_selector = Selector::parse("li.b_algo").map_err(|e| e.to_string())?;
    let title_link_selector = Selector::parse("h2 a").map_err(|e| e.to_string())?;
    let snippet_selector = Selector::parse("p").map_err(|e| e.to_string())?;

    let mut results = Vec::new();

    for item in document.select(&item_selector) {
        let Some(a) = item.select(&title_link_selector).next() else {
            continue;
        };
        let title = compact_text(&a.text().collect::<String>());
        let href = a.value().attr("href").unwrap_or("").to_string();
        if title.is_empty() || href.is_empty() {
            continue;
        }

        let snippet = item
            .select(&snippet_selector)
            .next()
            .map(|el| compact_text(&el.text().collect::<String>()))
            .unwrap_or_else(|| "无摘要".to_string());

        results.push(SearchResult { title, url: href, snippet });
        if results.len() >= 10 {
            break;
        }
    }

    Ok(results)
}

async fn web_search(query: &str) -> Result<Vec<SearchResult>, String> {
    match baidu_search(query).await {
        Ok(results) if !results.is_empty() => Ok(results),
        _ => bing_search(query).await.or(Ok(vec![])),
    }
}

// 获取百度搜索建议
#[tauri::command]
pub async fn get_baidu_suggestions(
    query: String,
) -> Result<Vec<String>, String> {
    if query.is_empty() {
        return Ok(vec![]);
    }
    
    let client = Client::new();
    let url = "https://suggestion.baidu.com/su";
    
    // 修复类型错误，将字面量字符串转换为String
    let json_param = "1".to_string();
    
    let response = client
        .get(url)
        .query(&[("wd", &query), ("json", &json_param)])
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Safari/537.36")
        .header("Referer", "https://www.baidu.com/")
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("请求失败，HTTP状态码: {}", response.status()));
    }

    let text = response.text().await.map_err(|e| format!("获取响应文本失败: {}", e))?;
    
    // 解析百度返回的JS格式数据: window.sug({q:"微信",p:false,s:["微信","微信公众号",...]}))
    if text.starts_with("window.") && text.ends_with(");") {
        let start_pos = text.find('(').ok_or("格式错误")?;
        let json_str = &text[start_pos + 1..text.len() - 2];
        let data: serde_json::Value = serde_json::from_str(json_str).map_err(|e| format!("解析JSON失败: {}", e))?;
        
        if let Some(suggestions) = data["s"].as_array() {
            let result: Vec<String> = suggestions
                .iter()
                .filter_map(|s| s.as_str())
                .map(|s| s.to_string())
                .collect();
            Ok(result)
        } else {
            Ok(vec![])
        }
    } else {
        Err("返回内容格式异常".to_string())
    }
}
