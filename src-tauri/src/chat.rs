use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tokio::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use reqwest::Client;
use scraper::{Html, Selector};
use url::Url; // 添加URL解析库
use tauri::{WebviewWindowBuilder, WebviewUrl};
use tauri::Manager;
use std::time::SystemTime;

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

fn cookie_for_url(app_handle: &tauri::AppHandle, url: &Url) -> Option<String> {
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
                return Some(cookie);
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
pub async fn handle_new_window(app_handle: tauri::AppHandle, url: String) -> Result<String, String> {
    println!("处理新窗口请求: {}", url);
    create_webview(app_handle, url).await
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
    
    // 创建WebView窗口
    let webview = WebviewWindowBuilder::new(
        &app_handle,
        label.clone(),
        WebviewUrl::External(parsed_url)
    )
    .title(format!("Browser - {}", url))
    .inner_size(1024.0, 768.0)
    .center()
    .build()
    .map_err(|e| e.to_string())?;
    
    let webview_label = webview.label().to_string();
    
    // 异步注入JavaScript代码来监控页面行为
    tauri::async_runtime::spawn(async move {
        // 等待页面加载完成
        tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;

        let cookie_inject_script = if let Some(cookie) = cookie_header {
            let cookie_json = serde_json::to_string(&cookie).unwrap_or_else(|_| "\"\"".to_string());
            format!(
                r#"
            try {{
                if (!window.__DRIFT_COOKIES_APPLIED) {{
                    const raw = {cookie_json};
                    const parts = raw.split(';').map(s => s.trim()).filter(Boolean);
                    for (const part of parts) {{
                        const eq = part.indexOf('=');
                        if (eq <= 0) continue;
                        const name = part.slice(0, eq).trim();
                        const value = part.slice(eq + 1).trim();
                        if (!name) continue;
                        document.cookie = `${{name}}=${{value}}; path=/`;
                    }}
                    window.__DRIFT_COOKIES_APPLIED = true;
                    setTimeout(() => {{
                        try {{ location.reload(); }} catch (_) {{}}
                    }}, 0);
                }}
            }} catch (_) {{}}
            "#
            )
        } else {
            String::new()
        };
        
        // 注入JavaScript代码来监听页面行为 - 核心实现
        let js_script = format!(r#"
        (function() {{
            {cookie_inject_script}
            // 重写window.open方法
            const originalOpen = window.open;
            window.open = function(url, target, features) {{
                // 在阻止默认行为前记录信息
                window.__TAURI__.core.invoke('log_user_action', {{
                    source: '{webview_label}',
                    action: 'window_open',
                    details: {{
                        url: url,
                        target: target,
                        features: features
                    }}
                }});
                
                console.log("拦截到window.open调用:", url, target);
                // 通过Tauri IPC通知后端
                window.__TAURI__.core.invoke('handle_new_window', {{ url: url.toString() }});
                return null; // 阻止默认行为
            }};
            
            // 特别监控所有链接点击，包括那些会导致页面跳转的链接 - 核心实现
            document.addEventListener('click', function(e) {{
                const link = e.target.closest('a[href]');
                if (link) {{
                    // 在preventDefault之前记录链接信息
                    window.__TAURI__.core.invoke('log_user_action', {{
                        source: '{webview_label}',
                        action: 'webview_link_click',
                        details: {{
                            href: link.href,
                            target: link.target || '_self',
                            text: link.textContent.substring(0, 100)
                        }}
                    }});
                    
                    // 处理新窗口打开的链接
                    if (link.target === '_blank') {{
                        e.preventDefault();
                        console.log("拦截到新窗口链接点击:", link.href);
                        window.__TAURI__.core.invoke('handle_new_window', {{ url: link.href }});
                    }}
                }}
            }}, true); // 使用捕获阶段确保在默认行为前捕获
            
            // 监控所有点击事件并报告给主应用
            document.addEventListener('click', function(e) {{
                window.__TAURI__.core.invoke('log_user_action', {{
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
            
            // 监控表单提交
            document.addEventListener('submit', function(e) {{
                window.__TAURI__.core.invoke('log_user_action', {{
                    source: '{webview_label}',
                    action: 'webview_form_submit',
                    details: {{
                        formId: e.target.id || null,
                        action: e.target.action || null,
                        method: e.target.method || null
                    }}
                }});
                
                // 如果表单会在新窗口打开，阻止并使用我们的方法处理
                if (e.target.target === '_blank') {{
                    e.preventDefault();
                    const formData = new FormData(e.target);
                    const params = new URLSearchParams(formData).toString();
                    const action = e.target.action || window.location.href;
                    const url = action + (params ? (action.includes('?') ? '&' : '?') + params : '');
                    window.__TAURI__.core.invoke('handle_new_window', {{ url }});
                }}
            }});
            
            console.log("监控脚本注入成功");
        }})();
        "#);
        
        if let Err(e) = webview.eval(js_script) {
            eprintln!("Webview {} 脚本注入失败: {}", webview.label(), e);
        }
    });
    
    Ok(label)
}

// 发送消息并获取完整响应（包含AI回复和搜索结果）
#[tauri::command]
pub async fn send_message(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    message: String,
) -> Result<FullResponse, String> {
    // 检查输入是否为URL
    if is_valid_url(&message) && !state.chat.lock().await.config.disable_web_search {
        // 如果输入是URL，直接打开新窗口浏览该网页
        println!("检测到URL输入: {}", message);
        match create_webview(app_handle, message.clone()).await {
            Ok(window_label) => {
                println!("已在新窗口中打开网页: {} (标签: {})", message, window_label);
                // 返回一个提示信息，告诉用户已在新窗口打开网页
                return Ok(FullResponse {
                    content: format!("已在新窗口中打开网页: {}", message),
                    search_results: vec![],
                    extracted_contents: String::new(),
                });
            },
            Err(e) => {
                eprintln!("打开网页失败: {}", e);
                return Ok(FullResponse {
                    content: format!("无法打开网页 {}: {}", message, e),
                    search_results: vec![],
                    extracted_contents: String::new(),
                });
            }
        }
    }
    
    // 克隆需要的数据，然后释放锁
    let (api_key, api_base, model, temperature, system_prompt, disable_web_search) = {
        let chat_state = state.chat.lock().await;
        
        // 获取配置
        let config = &chat_state.config;
        
        // 检查API密钥
        if config.api_key.is_empty() {
            return Err("API key is not configured".to_string());
        }
        
        (config.api_key.clone(), config.api_base.clone(), 
         config.model.clone(), config.temperature, 
         config.system_prompt.clone(), config.disable_web_search)
    };
    
    // 创建HTTP客户端
    let client = Client::new();
    
    // 构造请求消息
    let mut messages = vec![];
    
    // 添加系统消息
    if !system_prompt.is_empty() {
        messages.push(serde_json::json!({
            "role": "system",
            "content": system_prompt
        }));
    }
    
    // 执行联网搜索获取相关信息
    let mut search_results_context = String::new();
    let mut search_results = Vec::new();
    
    if !disable_web_search && !message.is_empty() {
        // 执行联网搜索
        match web_search(&message).await {
            Ok(results) => {
                if !results.is_empty() {
                    search_results = results.clone();
                    // 并发提取搜索结果网页内容
                    let detailed_content = extract_content_from_search_results(&results).await;
                    search_results_context.push_str(&detailed_content);
                }
            }
            Err(e) => {
                eprintln!("搜索执行失败: {}", e);
            }
        }
    }
    
    // 添加用户消息
    messages.push(serde_json::json!({
        "role": "user",
        "content": message
    }));

    let formatting_instruction = r#"

【输出格式要求】
- 只输出 Markdown，不要输出 HTML
- 第一行用一级标题 `#` 给出最简洁的结论
- 后续用二级标题 `##` 分段：背景/分析/步骤/结论/来源（按需）
- 列表使用 `-`，必要时用表格
- 链接用 `[标题](URL)`，不要裸露长链接
- 引用信息时在末尾单独列出 `## 信息来源`（只列你实际用到的）
"#;
    
    // 如果启用了联网搜索且有搜索结果，则更新系统提示以指导AI如何使用搜索结果
    if !disable_web_search && !search_results_context.is_empty() {
        // 构造指导AI使用搜索结果的系统指令
        let system_instruction = format!(
            r#"
{}

你可以访问下面提供的网络搜索结果。在回答用户问题时请遵循：
- 优先使用搜索结果中与问题直接相关的信息
- 如果搜索结果片面或冲突，要补充常识并指出不确定点
- 如果使用了搜索结果，必须在 `## 信息来源` 中列出对应链接

【重要：自动打开网站】
- 当用户明确要打开某个具体网站/服务/官网时，在回复第一行输出：
  COMMAND_OPEN_URL: https://example.com
- 否则不要输出该格式

## 可用搜索结果（原始材料）
{}
"#,
            formatting_instruction, search_results_context
        );
        
        // 更新系统消息或添加新的系统消息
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
        
        // 如果没有找到系统消息，则添加一个新的
        if !found_system_msg {
            messages.insert(0, serde_json::json!({
                "role": "system",
                "content": system_instruction
            }));
        }
    } else {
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
    
    // 构造请求体
    let request_body = serde_json::json!({
        "model": model,
        "messages": messages,
        "temperature": temperature,
        "stream": false
    });
    
    // 发送请求
    let response = client
        .post(format!("{}/chat/completions", api_base.trim_end_matches('/')))
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("Failed to send request: {}", e))?;
    
    // 检查响应状态
    let status = response.status();
    if !status.is_success() {
        let error_text = response.text().await
            .unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!("API request failed with status {}: {}", status, error_text));
    }
    
    // 解析响应
    let response_json: serde_json::Value = response.json().await
        .map_err(|e| format!("Failed to parse response: {}", e))?;
    
    // 提取回复内容
    let reply_content = response_json["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("Failed to extract reply content")?
        .to_string();

    let mut final_content = reply_content;

    // 检查并处理 COMMAND_OPEN_URL 指令
    if final_content.starts_with("COMMAND_OPEN_URL:") {
        if let Some(end_of_line) = final_content.find('\n') {
            let command_line = &final_content[..end_of_line];
            let url = command_line.trim_start_matches("COMMAND_OPEN_URL:").trim().to_string();
            
            // 在后台调用 create_webview 打开窗口
            let app_handle_clone = app_handle.clone();
            let url_clone = url.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = create_webview(app_handle_clone, url_clone).await {
                    eprintln!("Failed to auto-open URL: {}", e);
                }
            });

            // 移除指令行，保留剩余内容
            final_content = final_content[end_of_line..].trim_start().to_string();
        } else {
            // 如果只有一行指令
            let url = final_content.trim_start_matches("COMMAND_OPEN_URL:").trim().to_string();
            
            let app_handle_clone = app_handle.clone();
            let url_clone = url.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = create_webview(app_handle_clone, url_clone).await {
                    eprintln!("Failed to auto-open URL: {}", e);
                }
            });
             
            final_content = String::new(); 
        }
    }
    
    // 返回完整响应
    let full_response = FullResponse {
        content: final_content,
        search_results,
        extracted_contents: search_results_context,
    };
    
    Ok(full_response)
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
