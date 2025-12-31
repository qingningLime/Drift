# Drift

Drift 是一款基于 Tauri 和 React 构建的智能桌面搜索浏览器，结合了 AI 助手与网页浏览功能，提供一体化的智能搜索和浏览体验。

## 特性

- **智能搜索**: 集成 AI 助手，支持智能搜索建议和搜索结果
- **内置浏览器**: 可以在应用内打开和浏览网页
- **AI 驱动的网页分析**: 在新打开的网页中提供 AI 对话功能
- **Cookie 管理**: 支持导入 Cookie 以在内置浏览器中保持登录状态
- **搜索建议**: 提供实时的搜索建议功能
- **主题切换**: 支持亮色/暗色主题切换
- **响应式设计**: 适配不同屏幕尺寸

## 技术栈

- **前端**: React 18 + TypeScript
- **UI 框架**: Tailwind CSS
- **后端**: Rust
- **桌面框架**: Tauri 2.0
- **AI 集成**: OpenAI API 兼容接口
- **Markdown 渲染**: marked
- **动画效果**: Framer Motion

## 安装和运行

### 环境要求

- Node.js 18 或更高版本
- Rust (最新稳定版)
- npm 或 yarn

### 开发环境搭建

1. 克隆项目

```bash
git clone <repository-url>
cd drift
```

2. 安装依赖

```bash
npm install
```

3. 安装 Tauri CLI (如果尚未安装)

```bash
cargo install tauri-cli
```

4. 启动开发服务器

```bash
npm run dev
```

5. 在另一个终端中启动 Tauri 应用

```bash
npm run tauri dev
```

### 构建应用

要为您的平台构建应用，请运行：

```bash
npm run tauri build
```

构建后的应用将在 `src-tauri/target/release/bundle/` 目录中。

## 功能说明

### 智能搜索

Drift 提供了智能搜索功能，可以：
- 根据输入提供搜索建议
- 联网搜索并获取结果
- 使用 AI 助手总结和分析搜索结果

### 内置浏览器

- 点击链接或输入 URL 时，应用会在新窗口中打开网页
- 浏览器窗口具有独立的 AI 对话功能，可分析当前页面内容
- 支持 Cookie 管理，保持登录状态

### AI 对话功能

- 支持自定义 API 配置（API Key、Base URL、模型等）
- 可配置的系统提示词和温度参数
- 流式响应显示，实时查看 AI 回复

### Cookie 管理

- 支持手动输入域名和 Cookie
- 支持批量导入（JSON 格式或 Netscape 格式）
- 自动在浏览器窗口中应用相关 Cookie

## 配置

首次启动应用时，您需要配置：

- **API Base URL**: API 请求的基础 URL（默认为 `https://api.openai.com/v1`）
- **API Key**: 您的 API 密钥
- **模型**: 要使用的模型名称（如 `gpt-3.5-turbo` 或 `gpt-4o-mini`）
- **系统提示词**: AI 助手的系统提示词
- **温度**: 回复的随机性（0.0-2.0）

## 使用说明

1. 首次启动时，按照向导配置 API 设置
2. （可选）在设置中导入 Cookie 以保持登录状态
3. 在搜索框中输入查询或直接输入 URL
4. 查看 AI 生成的响应和相关搜索结果
5. 点击搜索结果或输入 URL 可在新窗口中打开网页

## 项目结构

```
drift/
├── src/                    # 前端源码
│   ├── components/         # React 组件
│   │   └── ui/            # UI 组件
│   ├── lib/               # 工具函数
│   ├── App.tsx            # 主应用组件
│   └── ...
├── src-tauri/             # Tauri 后端源码
│   ├── src/               # Rust 源码
│   │   ├── chat.rs        # 聊天和搜索功能
│   │   ├── lib.rs         # Tauri 库入口
│   │   └── main.rs        # 主函数
│   ├── tauri.conf.json    # Tauri 配置
│   └── Cargo.toml         # Rust 依赖
├── package.json           # Node.js 配置
└── README.md              # 项目说明
```

## 贡献

欢迎提交 Issue 和 Pull Request 来帮助改进 Drift！

## 许可证

此项目使用 MIT 许可证。

## 支持

如果您遇到问题或有功能请求，请在 GitHub 仓库中提交 Issue。