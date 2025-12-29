# AI智能浏览器 (AI Smart Browser)

AI智能浏览器是一个基于 Tauri 框架构建的桌面应用，结合了AI聊天、网页浏览和智能搜索功能。它不仅仅是一个聊天机器人，更是一个集成了AI能力的浏览器，可以智能地处理用户输入，无论是普通查询还是URL链接。

## 功能特性

### 1. AI聊天功能
- 支持自定义API密钥、模型、温度等参数
- 集成多种AI模型，支持自定义API基础URL
- 支持系统提示词自定义
- 智能对话能力，可回答用户问题

### 2. 网页浏览功能
- URL识别：自动检测用户输入是否为有效URL
- 内置浏览器：在新窗口中打开网页
- 页面行为监控：监控点击、表单提交、链接跳转等行为
- 窗口管理：支持多个WebView窗口，每个窗口有唯一标签
- 链接拦截：拦截`window.open`调用和`target="_blank"`链接，统一由后端处理

### 3. 智能搜索功能
- 集成百度搜索API，获取实时网络信息
- 提供搜索建议功能（基于百度搜索建议API）
- 从搜索结果中提取详细网页内容
- 搜索结果展示面板，显示标题、链接和摘要
- 搜索结果可直接在新窗口中打开

### 4. 配置管理
- 保存和加载API配置（密钥、基础URL、模型等）
- 配置持久化存储到用户数据目录
- 支持温度、系统提示词等参数配置
- 可启用/禁用网络搜索功能

### 5. 用户界面
- 现代化UI设计，暗色主题
- 响应式布局，支持不同屏幕尺寸
- 搜索建议下拉列表
- 聊天消息显示（区分用户和助手消息）
- 搜索结果面板
- 设置面板，可配置各项参数

## 技术架构

### 前端技术栈
- HTML/CSS/JavaScript (Vanilla JS)
- Tauri JavaScript API
- Marked.js (Markdown渲染)

### 后端技术栈
- Rust
- Tauri 2.0
- Reqwest (HTTP客户端)
- Scraper (HTML解析)
- Serde (序列化/反序列化)

### 核心文件结构

#### 前端文件
- [src/index.html](file:///e:/NestBrower/Chatbot/src/index.html) - 主页面结构，包含聊天界面、搜索区域和设置面板
- [src/main.js](file:///e:/NestBrower/Chatbot/src/main.js) - 前端逻辑，处理UI交互、消息提交、搜索建议、设置保存等
- [src/styles.css](file:///e:/NestBrower/Chatbot/src/styles.css) - 样式定义，包含完整的界面样式和响应式设计

#### 后端文件
- [src-tauri/src/main.rs](file:///e:/NestBrower/Chatbot/src-tauri/src/main.rs) - 应用入口点
- [src-tauri/src/lib.rs](file:///e:/NestBrower/Chatbot/src-tauri/src/lib.rs) - Tauri命令注册和应用初始化
- [src-tauri/src/chat.rs](file:///e:/NestBrower/Chatbot/src-tauri/src/chat.rs) - 核心功能实现，包括:
  - AI对话逻辑
  - 网络搜索功能
  - 网页内容提取
  - URL验证和处理
  - 配置管理
  - WebView窗口创建和管理
  - 用户行为监控

#### 配置文件
- [src-tauri/tauri.conf.json](file:///e:/NestBrower/Chatbot/src-tauri/tauri.conf.json) - Tauri应用配置
- [src-tauri/Cargo.toml](file:///e:/NestBrower/Chatbot/src-tauri/Cargo.toml) - Rust依赖管理
- [package.json](file:///e:/NestBrower/Chatbot/package.json) - 前端依赖和脚本命令

## 核心实现细节

### URL处理逻辑
- 检测输入是否为有效URL（支持带协议和不带协议的URL）
- 验证URL格式（协议层、格式层、主机名层）
- 对有效URL直接在新WebView窗口中打开
- 对无效URL执行AI对话和搜索流程

### WebView实现
- 使用Tauri的WebviewWindowBuilder创建新窗口
- 注入JavaScript监控脚本，捕获用户行为
- 拦截页面跳转和新窗口请求
- 统一通过Tauri IPC处理页面事件

### 搜索结果处理
- 并发提取搜索结果网页内容
- 使用scraper库解析HTML内容
- 提取标题、描述和段落内容
- 为AI提供更丰富的上下文信息

### 配置管理
- 将配置保存到用户数据目录的config.json文件
- 启动时从文件加载配置，确保重启后配置不丢失
- 同时更新内存状态和持久化文件

## 项目代码

### src/index.html
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <link rel="stylesheet" href="styles.css" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Chatbot</title>
    <script src="https://cdn.jsdelivr.net/npm/marked/marked.min.js"></script>
    <script type="module" src="/main.js" defer></script>
  </head>

  <body>
    <div class="app-container">
      <!-- 顶部导航栏 -->
      <div class="top-nav">
        <div class="nav-brand">Chatbot</div>
        <div class="nav-actions">
          <button id="settings-btn" class="nav-button">Settings</button>
        </div>
      </div>

      <!-- 主内容区域 -->
      <div class="main-content">
        <!-- 搜索区域 -->
        <div class="search-area" id="search-area">
          <div class="search-container">
            <form id="message-form" class="search-form">
              <input type="text" id="message-input" placeholder="Ask me anything..." autofocus />
              <button type="submit" class="search-button">Ask</button>
            </form>
            <!-- 搜索建议区域 -->
            <div class="suggestions-container" id="suggestions-container"></div>
          </div>
        </div>

        <!-- 结果区域 -->
        <div class="results-area" id="results-area">
          <div class="chat-container">
            <div class="chat-messages" id="chat-messages"></div>
            <div class="search-results-panel" id="search-results-panel"></div>
          </div>
        </div>

        <!-- 设置面板 -->
        <div class="settings-panel" id="settings-panel">
          <div class="settings-header">
            <h2>Settings</h2>
            <button id="close-settings-btn" class="close-settings-btn">×</button>
          </div>
          <form id="settings-form" class="settings-form">
            <div class="form-group">
              <label for="api-key">API Key:</label>
              <input type="password" id="api-key" required />
            </div>
            <div class="form-group">
              <label for="api-base">API Base URL:</label>
              <input type="text" id="api-base" placeholder="https://api.openai.com/v1" />
            </div>
            <div class="form-group">
              <label for="model">Model:</label>
              <input type="text" id="model" placeholder="gpt-3.5-turbo" />
            </div>
            <div class="form-group">
              <label for="temperature">Temperature:</label>
              <input type="range" id="temperature" min="0" max="1" step="0.1" />
              <span id="temperature-value">0.7</span>
            </div>
            <div class="form-group">
              <label for="system-prompt">System Prompt:</label>
              <textarea id="system-prompt" rows="3"></textarea>
            </div>
            <div class="form-group">
              <label>
                <input type="checkbox" id="web-search" checked /> 
                Enable Web Search (联网搜索)
              </label>
            </div>
            <button type="submit" id="save-settings">Save Settings</button>
          </form>
        </div>
      </div>
    </div>
  </body>
</html>
```

### src/main.js
```javascript
const { invoke } = window.__TAURI__.core;

// DOM 元素
let chatMessagesEl;
let searchResultsPanelEl;
let messageFormEl;
let messageInputEl;
let settingsPanelEl;
let settingsFormEl;
let settingsBtnEl;
let closeSettingsBtnEl;
let searchAreaEl;
let resultsAreaEl;
let suggestionsContainerEl;
let suggestionItems = [];

// 搜索建议相关
let activeSuggestionIndex = -1;

// 初始化应用
window.addEventListener("DOMContentLoaded", () => {
  // 获取 DOM 元素
  chatMessagesEl = document.querySelector("#chat-messages");
  searchResultsPanelEl = document.querySelector("#search-results-panel");
  messageFormEl = document.querySelector("#message-form");
  messageInputEl = document.querySelector("#message-input");
  settingsPanelEl = document.querySelector("#settings-panel");
  settingsFormEl = document.querySelector("#settings-form");
  settingsBtnEl = document.querySelector("#settings-btn");
  closeSettingsBtnEl = document.querySelector("#close-settings-btn");
  searchAreaEl = document.querySelector("#search-area");
  resultsAreaEl = document.querySelector("#results-area");
  suggestionsContainerEl = document.querySelector("#suggestions-container");

  // 绑定事件监听器
  messageFormEl.addEventListener("submit", handleMessageSubmit);
  settingsFormEl.addEventListener("submit", handleSettingsSave);
  settingsBtnEl.addEventListener("click", showSettings);
  closeSettingsBtnEl.addEventListener("click", hideSettings);

  // 输入框事件监听
  messageInputEl.addEventListener("input", handleInput);
  messageInputEl.addEventListener("keydown", handleKeydown);

  // 点击其他地方隐藏建议
  document.addEventListener("click", (e) => {
    if (!suggestionsContainerEl.contains(e.target) && e.target !== messageInputEl) {
      hideSuggestions();
    }
  });

  // 温度滑块事件
  const temperatureSlider = document.querySelector("#temperature");
  const temperatureValue = document.querySelector("#temperature-value");
  temperatureSlider.addEventListener("input", () => {
    temperatureValue.textContent = temperatureSlider.value;
  });

  // 加载配置
  loadConfig();
});

// 处理输入事件
async function handleInput(e) {
  const query = e.target.value.trim();
  
  if (query.length === 0) {
    hideSuggestions();
    return;
  }
  
  try {
    const suggestions = await invoke("get_baidu_suggestions", { query });
    showSuggestions(suggestions);
  } catch (error) {
    console.error("获取搜索建议失败:", error);
    hideSuggestions();
  }
}

// 显示搜索建议
function showSuggestions(suggestions) {
  if (suggestions.length === 0) {
    hideSuggestions();
    return;
  }
  
  // 清空之前的建议
  suggestionsContainerEl.innerHTML = '';
  suggestionItems = [];
  activeSuggestionIndex = -1;
  
  // 添加每个建议项
  suggestions.forEach((suggestion, index) => {
    const suggestionItem = document.createElement("div");
    suggestionItem.className = "suggestion-item";
    suggestionItem.textContent = suggestion;
    suggestionItem.addEventListener("click", () => {
      messageInputEl.value = suggestion;
      hideSuggestions();
      messageInputEl.focus();
    });
    suggestionsContainerEl.appendChild(suggestionItem);
    suggestionItems.push(suggestionItem);
  });
  
  suggestionsContainerEl.classList.add("active");
}

// 隐藏搜索建议
function hideSuggestions() {
  suggestionsContainerEl.classList.remove("active");
  suggestionItems = [];
  activeSuggestionIndex = -1;
}

// 处理键盘事件
function handleKeydown(e) {
  if (!suggestionsContainerEl.classList.contains("active")) return;
  
  switch (e.key) {
    case "ArrowDown":
      e.preventDefault();
      activeSuggestionIndex = (activeSuggestionIndex + 1) % suggestionItems.length;
      updateActiveSuggestion();
      break;
    case "ArrowUp":
      e.preventDefault();
      activeSuggestionIndex = (activeSuggestionIndex - 1 + suggestionItems.length) % suggestionItems.length;
      updateActiveSuggestion();
      break;
    case "Enter":
      if (activeSuggestionIndex >= 0) {
        e.preventDefault();
        messageInputEl.value = suggestionItems[activeSuggestionIndex].textContent;
        hideSuggestions();
        messageInputEl.focus();
      }
      break;
    case "Escape":
      hideSuggestions();
      break;
  }
}

// 更新激活的建议项
function updateActiveSuggestion() {
  // 移除所有激活状态
  suggestionItems.forEach(item => item.classList.remove("active"));
  
  // 激活当前项
  if (activeSuggestionIndex >= 0) {
    suggestionItems[activeSuggestionIndex].classList.add("active");
  }
}

// 处理消息提交
async function handleMessageSubmit(e) {
  e.preventDefault();
  
  const message = messageInputEl.value.trim();
  if (!message) return;
  
  // 隐藏搜索建议
  hideSuggestions();
  
  // 将搜索区域移到顶部
  searchAreaEl.classList.add("scrolled");
  
  // 在新搜索开始前清除之前的结果
  clearChatMessages();
  clearSearchResults();
  
  // 显示加载指示器
  showLoadingIndicator();
  
  // 调用后端发送消息并获取完整回复（包含搜索结果）
  try {
    const response = await invoke("send_message", { message });
    console.log("Full response:", response);
    
    removeLoadingIndicator();
    
    // 显示AI报告
    addMessageToUI("assistant", response.content);
    
    // 显示原始搜索结果
    if (response.search_results && response.search_results.length > 0) {
      console.log("Displaying search results:", response.search_results);
      displaySearchResults(response.search_results);
    } else {
      console.log("No search results to display");
      searchResultsPanelEl.innerHTML = '<h3>原始搜索结果</h3><p>没有找到相关的搜索结果</p>';
    }
  } catch (error) {
    console.error("Failed to send message:", error);
    removeLoadingIndicator();
    addMessageToUI("assistant", "Sorry, I encountered an error: " + error);
  }
}

// 显示搜索结果
function displaySearchResults(results) {
  // 清空搜索结果面板
  searchResultsPanelEl.innerHTML = '<h3>原始搜索结果</h3><div class="search-results-content"></div>';
  
  const searchResultsContent = searchResultsPanelEl.querySelector('.search-results-content');
  
  if (!results || results.length === 0) {
    searchResultsContent.innerHTML = '<p>没有找到相关的搜索结果</p>';
    return;
  }
  
  results.forEach((result, index) => {
    const resultItem = document.createElement("div");
    resultItem.className = "search-result-item";
    
    // 确保数据存在且安全
    const title = result.title || '无标题';
    const url = result.url || '#';
    const snippet = result.snippet || '无摘要';
    
    // 截取摘要的前150个字符，避免摘要过长
    const snippetText = snippet.length > 150 
      ? snippet.substring(0, 150) + '...' 
      : snippet;
    
    resultItem.innerHTML = `
      <a href="${url}" class="result-title" target="_blank" data-url="${url}">${title}</a>
      <div class="result-url">${url}</div>
      <div class="result-snippet">${snippetText}</div>
    `;
    
    // 为链接添加点击事件监听器，使用Tauri命令打开新窗口
    const linkElement = resultItem.querySelector('.result-title');
    linkElement.addEventListener('click', function(e) {
      e.preventDefault(); // 阻止默认行为
      const targetUrl = this.getAttribute('data-url');
      if (targetUrl && targetUrl !== '#') {
        // 使用Tauri命令在新窗口中打开URL
        invoke('create_webview', { url: targetUrl })
          .then(() => console.log('成功打开新窗口:', targetUrl))
          .catch(err => console.error('打开新窗口失败:', err));
      }
    });
    
    searchResultsContent.appendChild(resultItem);
  });
}

// 清空搜索结果面板
function clearSearchResults() {
  if (searchResultsPanelEl) {
    searchResultsPanelEl.innerHTML = '';
  }
}

// 添加消息到界面
function addMessageToUI(role, content) {
  // 只显示助手消息，忽略用户消息
  if (role !== "assistant") return;
  
  // 移除占位符（如果存在）
  const placeholder = chatMessagesEl.querySelector(".message-placeholder");
  if (placeholder) {
    placeholder.remove();
  }
  
  // 创建消息元素
  const messageEl = document.createElement("div");
  messageEl.className = `message message-${role}`;
  
  const avatarEl = document.createElement("div");
  avatarEl.className = "message-avatar";
  avatarEl.textContent = role === "user" ? "U" : "A";
  
  const contentEl = document.createElement("div");
  contentEl.className = "message-content";
  
  // 确保content是字符串类型，然后使用marked库渲染Markdown内容
  const contentString = typeof content === 'string' ? content : JSON.stringify(content);
  if (typeof marked !== 'undefined') {
    contentEl.innerHTML = marked.parse(contentString);
  } else {
    contentEl.textContent = contentString;
  }
  
  messageEl.appendChild(avatarEl);
  messageEl.appendChild(contentEl);
  
  chatMessagesEl.appendChild(messageEl);
  
  // 不再自动滚动到底部，让用户可以自由浏览内容
  // resultsAreaEl.scrollTop = resultsAreaEl.scrollHeight;
}

// 显示加载指示器
function showLoadingIndicator() {
  // 移除占位符（如果存在）
  const placeholder = chatMessagesEl.querySelector(".message-placeholder");
  if (placeholder) {
    placeholder.remove();
  }
  
  // 创建加载指示器元素
  const loadingEl = document.createElement("div");
  loadingEl.className = "message message-assistant";
  loadingEl.id = "loading-indicator";
  
  const avatarEl = document.createElement("div");
  avatarEl.className = "message-avatar";
  avatarEl.textContent = "A";
  
  const contentEl = document.createElement("div");
  contentEl.className = "message-content";
  contentEl.textContent = "Thinking...";
  
  loadingEl.appendChild(avatarEl);
  loadingEl.appendChild(contentEl);
  
  chatMessagesEl.appendChild(loadingEl);
  
  // 不再自动滚动到底部，让用户可以自由浏览内容
  // resultsAreaEl.scrollTop = resultsAreaEl.scrollHeight;
}

// 移除加载指示器
function removeLoadingIndicator() {
  const loadingEl = document.querySelector("#loading-indicator");
  if (loadingEl) {
    loadingEl.remove();
  }
}

// 重置搜索区域到初始位置
function resetSearchArea() {
  searchAreaEl.classList.remove("scrolled");
  messageInputEl.focus();
}

// 清空聊天消息显示
function clearChatMessages() {
  chatMessagesEl.innerHTML = '';
}

// 显示设置面板
function showSettings() {
  settingsPanelEl.classList.add("active");
}

// 隐藏设置面板
function hideSettings() {
  settingsPanelEl.classList.remove("active");
}

// 处理设置保存
async function handleSettingsSave(e) {
  e.preventDefault();
  
  const config = {
    apiKey: document.querySelector("#api-key").value || "",
    apiBase: document.querySelector("#api-base").value || "https://api.openai.com/v1",
    model: document.querySelector("#model").value || "gpt-3.5-turbo",
    temperature: parseFloat(document.querySelector("#temperature").value) || 0.7,
    systemPrompt: document.querySelector("#system-prompt").value || "You are a helpful assistant.",
    disableWebSearch: !document.querySelector("#web-search").checked // 取反因为是disable字段
  };
  
  try {
    await invoke("save_config", { config });
    console.log("Settings saved");
    hideSettings();
  } catch (error) {
    console.error("Failed to save settings:", error);
    alert("Failed to save settings: " + error);
  }
}

// 加载配置
async function loadConfig() {
  try {
    const config = await invoke("load_config");
    console.log("Loaded config:", config);
    
    // 填充表单
    document.querySelector("#api-key").value = config.api_key || "";
    document.querySelector("#api-base").value = config.api_base || "https://api.openai.com/v1";
    document.querySelector("#model").value = config.model || "gpt-3.5-turbo";
    document.querySelector("#temperature").value = config.temperature || 0.7;
    document.querySelector("#temperature-value").textContent = config.temperature || 0.7;
    document.querySelector("#system-prompt").value = config.system_prompt || "You are a helpful assistant.";
    // 联网搜索默认启用，所以disableWebSearch为false时应该勾选复选框
    document.querySelector("#web-search").checked = !config.disable_web_search;
  } catch (error) {
    console.error("Failed to load config:", error);
  }
}
```

### src/styles.css
```css
:root {
  --sidebar-bg: #202123;
  --sidebar-text: #fff;
  --sidebar-border: #444654;
  --main-bg: #343541;
  --chat-bg: #444654;
  --user-msg-bg: #343541;
  --assistant-msg-bg: #444654;
  --input-bg: #40414f;
  --button-bg: #10a37f;
  --button-hover: #0d8a6a;
  --text-primary: #ececf1;
  --text-secondary: #8e8ea0;
  --search-area-bg: #2d2f3d;
  --suggestion-bg: #40414f;
  --suggestion-hover: #555766;
}

* {
  margin: 0;
  padding: 0;
  box-sizing: border-box;
}

body {
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, Cantarell, 'Open Sans', 'Helvetica Neue', sans-serif;
  background-color: var(--main-bg);
  color: var(--text-primary);
  height: 100vh;
  overflow: hidden;
}

.app-container {
  display: flex;
  flex-direction: column;
  height: 100vh;
}

/* 顶部导航栏样式 */
.top-nav {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 15px 20px;
  background-color: var(--sidebar-bg);
  border-bottom: 1px solid var(--sidebar-border);
}

.nav-brand {
  font-size: 1.5rem;
  font-weight: bold;
}

.nav-actions {
  display: flex;
  gap: 10px;
}

.nav-button {
  padding: 8px 15px;
  background-color: transparent;
  border: 1px solid var(--text-secondary);
  color: var(--text-secondary);
  border-radius: 4px;
  cursor: pointer;
  font-size: 14px;
  transition: all 0.2s ease;
}

.nav-button:hover {
  background-color: var(--text-secondary);
  color: var(--sidebar-bg);
}


/* 主内容区域样式 */
.main-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  position: relative;
  overflow: hidden;
}

/* 搜索区域样式 */
.search-area {
  display: flex;
  justify-content: center;
  align-items: flex-start;
  height: 100%;
  padding-top: 20vh; /* 初始位置在视口垂直方向约20%的位置 */
  background-color: var(--search-area-bg);
  transition: all 0.3s ease;
  position: relative;
}

.search-area.scrolled {
  height: auto;
  padding: 15px 20px; /* 修改为四周都有一定间距 */
  position: sticky;
  top: 0;
  background-color: var(--main-bg);
  border-bottom: 1px solid var(--sidebar-border);
  z-index: 10;
  padding-top: 15px; /* 确保在滚动状态下顶部也有一定间距 */
}

.search-container {
  width: 100%;
  max-width: 700px;
  padding: 0 20px;
  position: relative;
}

.search-form {
  display: flex;
  gap: 10px;
}

.search-form input {
  flex: 1;
  padding: 15px 20px;
  background-color: var(--input-bg);
  border: 1px solid var(--sidebar-border);
  border-radius: 6px;
  color: var(--text-primary);
  font-size: 16px;
}

.search-form input:focus {
  outline: none;
  border-color: var(--button-bg);
}

.search-button {
  padding: 15px 30px;
  background-color: var(--button-bg);
  color: white;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font-size: 16px;
  transition: background-color 0.2s ease;
}

.search-button:hover {
  background-color: var(--button-hover);
}

/* 搜索建议样式 */
.suggestions-container {
  position: absolute;
  top: 100%;
  left: 0;
  right: 0;
  background-color: var(--suggestion-bg);
  border-radius: 6px;
  margin-top: 5px;
  z-index: 20;
  display: none;
}

.suggestions-container.active {
  display: block;
}

.suggestion-item {
  padding: 12px 20px;
  cursor: pointer;
  border-bottom: 1px solid var(--sidebar-border);
}

.suggestion-item:last-child {
  border-bottom: none;
}

.suggestion-item:hover,
.suggestion-item.active {
  background-color: var(--suggestion-hover);
}

/* 结果区域样式 */
.results-area {
  flex: 1;
  overflow-y: auto;
  padding: 20px;
  display: flex;
  flex-direction: column;
}

.chat-container {
  display: flex;
  gap: 20px;
  max-width: 1400px;
  margin: 0 auto;
  width: 100%;
}

.chat-messages {
  flex: 1;
  min-width: 0; /* 允许flex项目收缩到其内容的固有尺寸以下 */
}

.search-results-panel {
  width: 350px;
  background-color: var(--input-bg);
  border-radius: 8px;
  padding: 15px;
  flex-shrink: 0;
  height: auto; /* 改为自动高度 */
  min-height: fit-content; /* 至少适应内容高度 */
  display: flex;
  flex-direction: column;
}

.search-results-panel h3 {
  margin-top: 0;
  margin-bottom: 15px;
  color: var(--text-primary);
  border-bottom: 1px solid var(--sidebar-border);
  padding-bottom: 8px;
  flex-shrink: 0;
}

.search-results-content {
  overflow-y: visible; /* 内容可见，不单独滚动 */
  flex: 1;
}

.search-result-item {
  margin-bottom: 15px;
  padding-bottom: 15px;
  border-bottom: 1px solid var(--sidebar-border);
}

.search-result-item:last-child {
  border-bottom: none;
  margin-bottom: 0;
  padding-bottom: 0;
}

.search-result-item .result-title {
  color: #5e9bf6;
  text-decoration: underline;
  cursor: pointer;
  margin-bottom: 5px;
  display: block;
  font-weight: 500;
}

.search-result-item .result-url {
  color: var(--text-secondary);
  font-size: 0.85em;
  margin-bottom: 5px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-result-item .result-snippet {
  color: var(--text-primary);
  font-size: 0.9em;
  line-height: 1.4;
}

.message-placeholder {
  display: flex;
  justify-content: center;
  align-items: center;
  flex: 1;
  text-align: center;
  color: var(--text-secondary);
  font-size: 1.2rem;
}

.message {
  padding: 20px 0;
  display: flex;
}

.message-user {
  background-color: var(--user-msg-bg);
}

.message-assistant {
  background-color: var(--assistant-msg-bg);
}

.message-avatar {
  width: 30px;
  height: 30px;
  border-radius: 2px;
  display: flex;
  justify-content: center;
  align-items: center;
  margin: 0 15px;
  flex-shrink: 0;
  background-color: var(--button-bg);
  font-weight: bold;
  font-size: 12px;
}

/* 消息内容样式 */
.message-content {
  flex: 1;
  padding: 10px 15px;
  border-radius: 18px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-word;
}

/* Markdown内容样式 */
.message-content h1,
.message-content h2,
.message-content h3 {
  margin: 10px 0 5px 0;
}

.message-content p {
  margin: 0 0 10px 0;
}

.message-content ul,
.message-content ol {
  margin: 10px 0;
  padding-left: 20px;
}

.message-content li {
  margin-bottom: 5px;
}

.message-content pre {
  background-color: #f1f1f1;
  padding: 10px;
  border-radius: 5px;
  overflow-x: auto;
  margin: 10px 0;
}

.message-content code {
  font-family: 'Courier New', monospace;
  background-color: #f1f1f1;
  padding: 2px 4px;
  border-radius: 3px;
}

.message-content blockquote {
  border-left: 3px solid #007acc;
  padding-left: 10px;
  margin: 10px 0;
  color: #666;
}

.message-content a {
  color: #007acc;
  text-decoration: none;
}

.message-content a:hover {
  text-decoration: underline;
}

.message-content table {
  border-collapse: collapse;
  width: 100%;
  margin: 10px 0;
}

.message-content th,
.message-content td {
  border: 1px solid #ddd;
  padding: 8px;
  text-align: left;
}

.message-content th {
  background-color: #f2f2f2;
}

/* 设置面板样式 */
.settings-panel {
  position: absolute;
  top: 0;
  right: 0;
  width: 100%;
  height: 100%;
  background-color: var(--sidebar-bg);
  z-index: 10;
  padding: 20px;
  transform: translateX(100%);
  transition: transform 0.3s ease;
  overflow-y: auto;
}

.settings-panel.active {
  transform: translateX(0);
}

.settings-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 30px;
  padding-bottom: 15px;
  border-bottom: 1px solid var(--sidebar-border);
}

.close-settings-btn {
  background: none;
  border: none;
  color: var(--text-primary);
  font-size: 28px;
  cursor: pointer;
  width: 40px;
  height: 40px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
}

.close-settings-btn:hover {
  background-color: rgba(255, 255, 255, 0.1);
}

.settings-form {
  max-width: 600px;
  margin: 0 auto;
}

.form-group {
  margin-bottom: 20px;
}

.form-group label {
  display: block;
  margin-bottom: 8px;
  font-weight: 500;
}

.form-group input,
.form-group textarea {
  width: 100%;
  padding: 12px 15px;
  background-color: var(--input-bg);
  border: 1px solid var(--sidebar-border);
  border-radius: 6px;
  color: var(--text-primary);
  font-size: 16px;
}

.form-group input:focus,
.form-group textarea:focus {
  outline: none;
  border-color: var(--button-bg);
}

.form-group textarea {
  resize: vertical;
  min-height: 100px;
}

#temperature {
  width: 70%;
}

#temperature-value {
  display: inline-block;
  width: 30%;
  text-align: right;
  padding-right: 15px;
}

#save-settings {
  width: 100%;
  padding: 12px;
  background-color: var(--button-bg);
  color: white;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font-size: 16px;
  transition: background-color 0.2s ease;
  margin-top: 10px;
}

#save-settings:hover {
  background-color: var(--button-hover);
}

/* 响应式设计 */
@media (max-width: 768px) {
  .search-container {
    padding: 0 15px;
  }
  
  .search-form input {
    padding: 12px 15px;
  }
  
  .search-button {
    padding: 12px 20px;
  }
  
  .results-area {
    padding: 15px;
  }
}
```

### src-tauri/src/main.rs
```rust
// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    chatbot_lib::run()
}
```

### src-tauri/src/lib.rs
```rust
// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
mod chat;
use chat::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            chat::save_config,
            chat::load_config,
            chat::send_message,
            chat::get_baidu_suggestions,
            chat::create_webview,      // 添加新命令
            chat::handle_new_window,   // 添加新命令
            chat::log_user_action      // 添加新命令
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

### src-tauri/src/chat.rs
```rust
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

// 记录用户行为的命令
#[tauri::command]
pub async fn log_user_action(source: String, action: String, details: serde_json::Value) -> Result<(), String> {
    use std::time::SystemTime;
    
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
        
        // 注入JavaScript代码来监听页面行为 - 核心实现
        let js_script = format!(r#"
        (function() {{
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
        match baidu_search(&message).await {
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
    
    // 如果启用了联网搜索且有搜索结果，则更新系统提示以指导AI如何使用搜索结果
    if !disable_web_search && !search_results_context.is_empty() {
        // 构造指导AI使用搜索结果的系统指令
        let system_instruction = format!(
            "\n\n你是一个搜索引擎，可以访问实时的网络搜索结果。在回答用户问题时，请遵循以下原则：\n\
             1. 仔细阅读下面提供的网络搜索结果\n\
             2. 如果搜索结果与用户问题相关，请优先使用搜索结果中的信息回答\n\
             3. 如果搜索结果与用户问题无关，请忽略搜索结果，使用你的常识回答\n\
             4. 如果使用了搜索结果，请在最后标注来源\n\
             5. 保持回答的准确性和客观性\n\n\
             相关的网络搜索结果如下：\n\
             {}\n\
             请根据以上搜索结果和你的知识回答用户问题。最终输出的内容应该是应该Markdown格式的详细报告。输出格式：开头用一级标题字号尽可能完整且简洁的回答用户提问，后面再用简洁的语言尽可能详细说明，后面不需要总结（因为前面已经总结过了），但是需要注明信息来源",
            search_results_context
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
    
    // 返回完整响应
    let full_response = FullResponse {
        content: reply_content,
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
    
    let html = response.text().await.map_err(|e| format!("获取响应文本失败: {}", e))?;;
    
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

/// 执行百度搜索
async fn baidu_search(query: &str) -> Result<Vec<SearchResult>, String> {
    let client = Client::new();
    // 使用百度搜索API URL，tn=json 参数表示返回JSON格式结果
    let url = format!("https://www.baidu.com/s?wd={}&tn=json", query);
    
    let response = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Safari/537.36")
        .send()
        .await
        .map_err(|e| format!("搜索请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("搜索失败，HTTP状态码: {}", response.status()));
    }

    let json_value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("解析搜索结果失败: {}", e))?;

    let mut results = Vec::new();
    
    // 尝试从返回的JSON中提取搜索结果
    if let Some(entries) = json_value["feed"]["entry"].as_array() {
        for entry in entries {
            let title = entry["title"].as_str().unwrap_or("无标题").to_string();
            let url = entry["url"].as_str().unwrap_or("").to_string();
            let snippet = entry["abs"].as_str().unwrap_or("无摘要").to_string();
            
            results.push(SearchResult {
                title: title.clone(),
                url: url.clone(),
                snippet: snippet.clone(),
            });
        }
    }

    // 实时输出搜索结果到终端
    if !results.is_empty() {
        println!("搜索查询: {}", query);
        println!("找到 {} 个搜索结果:", results.len());
        for (i, result) in results.iter().enumerate() {
            println!("--- 搜索结果 {} ---", i + 1);
            println!("标题: {}", result.title);
            println!("摘要: {}", result.snippet);
            println!("链接: {}", result.url);
            println!();
        }
    } else {
        println!("搜索查询: {}", query);
        println!("未找到相关搜索结果");
    }

    // 如果没有找到预期格式的结果，返回空数组而不是错误
    Ok(results)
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

    let text = response.text().await.map_err(|e| format!("获取响应文本失败: {}", e))?;;
    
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
```

### src-tauri/tauri.conf.json
```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "chatbot",
  "version": "0.1.0",
  "identifier": "Lime",
  "build": {
    "frontendDist": "../src"
  },
  "app": {
    "withGlobalTauri": true,
    "windows": [
      {
        "title": "chatbot",
        "width": 1200,
        "height": 800
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": "all",
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ]
  }
}
```

### src-tauri/Cargo.toml
```toml
[package]
name = "chatbot"
version = "0.1.0"
description = "A Tauri App"
authors = ["you"]
edition = "2021"

# See more keys and their definitions at https://doc.rust-lang.org/cargo/reference/manifest.html

[lib]
# The `_lib` suffix may seem redundant but it is necessary
# to make the lib name unique and wouldn't conflict with the bin name.
# This seems to be only an issue on Windows, see https://github.com/rust-lang/cargo/issues/8519
name = "chatbot_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
serde = { version = "1.0", features = [ "derive" ] }
serde_json = "1.0"
reqwest = { version = "0.11", features = ["json"] }
tokio = { version = "1", features = ["full"] }
uuid = { version = "1.0", features = ["v4"] }
directories = "5.0"
futures-util = "0.3"
scraper = "0.18"
rand = "0.8"
tauri-plugin-opener = "2"
url = "2.5"  # 添加URL解析库

[features]
# This feature is used for production builds or when a dev server is not specified
# It is enabled by default
custom-protocol = ["tauri/custom-protocol"]
```

### package.json
```json
{
  "name": "chatbot",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "tauri": "tauri"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2"
  }
}
```

## 运行环境要求

- Node.js >= 16
- npm >= 8
- Rust >= 1.60

## 开发与构建命令

```bash
# 安装依赖
npm install

# 开发模式运行
npm run tauri dev

# 构建发布版本
npm run tauri build
```

## 项目特点

1. **前后端分离架构**：前端负责UI渲染，Rust后端处理业务逻辑
2. **安全IPC通信**：通过Tauri实现安全的前后端通信
3. **跨平台支持**：支持Windows、macOS、Linux平台
4. **轻量化设计**：使用Vanilla JS，避免前端框架的复杂性
5. **智能功能集成**：将AI聊天、搜索和浏览器功能整合到一个应用中

## 项目定位

该项目本质上是一个"智能浏览器"或"AI增强型浏览器"，不仅具备AI聊天功能，还集成了完整的浏览器能力，包括URL输入处理、多WebView窗口管理、页面行为监控、内部链接拦截与新窗口打开、搜索结果内容提取与AI整合等功能。

它是一个复合型应用，结合了AI能力、搜索功能和浏览器特性，为用户提供一站式的信息获取和处理体验。