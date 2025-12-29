import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { marked } from "marked";
import "./App.css";

interface ChatMessage {
  id: string;
  role: string;
  content: string;
  timestamp: number;
}

interface SearchResult {
  title: string;
  url: string;
  snippet: string;
}

interface FullResponse {
  content: string;
  search_results: SearchResult[];
  extracted_contents: string;
}

interface ChatConfig {
  apiKey: string;
  apiBase: string;
  model: string;
  temperature: number;
  systemPrompt: string;
  disableWebSearch: boolean;
}

function App() {
  const [chatMessages, setChatMessages] = useState<ChatMessage[]>([]);
  const [messageInput, setMessageInput] = useState("");
  const [isLoading, setIsLoading] = useState(false);
  const [searchResults, setSearchResults] = useState<SearchResult[]>([]);
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [showSettings, setShowSettings] = useState(false);
  const [config, setConfig] = useState<ChatConfig>({
    apiKey: "",
    apiBase: "https://api.openai.com/v1",
    model: "gpt-3.5-turbo",
    temperature: 0.7,
    systemPrompt: "You are a helpful assistant.",
    disableWebSearch: false,
  });
  const [activeSuggestionIndex, setActiveSuggestionIndex] = useState(-1);
  const [scrolled, setScrolled] = useState(false);
  
  const suggestionsRef = useRef<HTMLDivElement>(null);
  const chatContainerRef = useRef<HTMLDivElement>(null);

  // Load config on app start
  useEffect(() => {
    loadConfig();
  }, []);

  // Handle click outside of suggestions
  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (
        suggestionsRef.current &&
        !suggestionsRef.current.contains(event.target as Node)
      ) {
        setSuggestions([]);
        setActiveSuggestionIndex(-1);
      }
    };

    document.addEventListener("mousedown", handleClickOutside);
    return () => {
      document.removeEventListener("mousedown", handleClickOutside);
    };
  }, []);

  const loadConfig = async () => {
    try {
      const loadedConfig = await invoke("load_config") as ChatConfig;
      setConfig({
        ...loadedConfig,
        disableWebSearch: loadedConfig.disableWebSearch || false
      });
      console.log("Config loaded:", loadedConfig);
    } catch (error) {
      console.error("Failed to load config:", error);
    }
  };

  const handleInput = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const query = e.target.value.trim();
    setMessageInput(query);

    if (query.length === 0) {
      setSuggestions([]);
      setActiveSuggestionIndex(-1);
      return;
    }

    try {
      const suggestions = await invoke("get_baidu_suggestions", { query }) as string[];
      setSuggestions(suggestions);
      setActiveSuggestionIndex(-1);
    } catch (error) {
      console.error("获取搜索建议失败:", error);
      setSuggestions([]);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (suggestions.length === 0) return;

    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setActiveSuggestionIndex(prev => 
          prev < suggestions.length - 1 ? prev + 1 : 0
        );
        break;
      case "ArrowUp":
        e.preventDefault();
        setActiveSuggestionIndex(prev => 
          prev > 0 ? prev - 1 : suggestions.length - 1
        );
        break;
      case "Enter":
        if (activeSuggestionIndex >= 0) {
          e.preventDefault();
          setMessageInput(suggestions[activeSuggestionIndex]);
          setSuggestions([]);
          setActiveSuggestionIndex(-1);
        }
        break;
      case "Escape":
        setSuggestions([]);
        setActiveSuggestionIndex(-1);
        break;
    }
  };

  const selectSuggestion = (suggestion: string) => {
    setMessageInput(suggestion);
    setSuggestions([]);
    setActiveSuggestionIndex(-1);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!messageInput.trim() || isLoading) return;

    // Check if input is a URL
    if (isUrl(messageInput.trim())) {
      try {
        await invoke("create_webview", { url: messageInput.trim() });
        setChatMessages([
          {
            id: Date.now().toString(),
            role: "assistant",
            content: `已在新窗口中打开网页: ${messageInput.trim()}`,
            timestamp: Date.now(),
          }
        ]);
        setSearchResults([]);
        setScrolled(true);
        setMessageInput("");
        setSuggestions([]);
        return;
      } catch (error) {
        console.error("Failed to open URL:", error);
      }
    }

    // Set scrolled to true to move search area to top
    setScrolled(true);

    // Clear previous results
    setChatMessages([]);
    setSearchResults([]);

    // Add user message
    const userMessage: ChatMessage = {
      id: Date.now().toString(),
      role: "user",
      content: messageInput,
      timestamp: Date.now(),
    };

    setChatMessages([userMessage]);
    setIsLoading(true);

    try {
      const response = await invoke("send_message", { message: messageInput }) as FullResponse;
      
      // Add assistant message
      const assistantMessage: ChatMessage = {
        id: Date.now().toString(),
        role: "assistant",
        content: response.content,
        timestamp: Date.now(),
      };

      setChatMessages([assistantMessage]);
      setSearchResults(response.search_results);
    } catch (error) {
      console.error("Failed to send message:", error);
      const errorMessage: ChatMessage = {
        id: Date.now().toString(),
        role: "assistant",
        content: `Sorry, I encountered an error: ${error}`,
        timestamp: Date.now(),
      };
      setChatMessages([errorMessage]);
    } finally {
      setIsLoading(false);
      setMessageInput("");
      setSuggestions([]);
    }
  };

  const isUrl = (input: string): boolean => {
    try {
      // Check if input starts with protocol
      if (input.startsWith("http://") || input.startsWith("https://")) {
        const url = new URL(input);
        return url.protocol === "http:" || url.protocol === "https:";
      } else {
        // Check if input looks like a domain without protocol
        if (input.includes('.') && !input.includes(' ') && !input.includes('/')) {
          const url = new URL(`https://${input}`);
          return url.hostname.includes('.');
        }
        return false;
      }
    } catch {
      return false;
    }
  };

  const handleSettingsSave = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await invoke("save_config", { config });
      console.log("Settings saved");
      setShowSettings(false);
    } catch (error) {
      console.error("Failed to save settings:", error);
    }
  };

  const handleOpenSearchResult = async (url: string) => {
    try {
      await invoke("create_webview", { url });
    } catch (error) {
      console.error("Failed to open search result:", error);
    }
  };

  return (
    <div className="app-container">
      {/* Top Navigation */}
      <div className="top-nav">
        <div className="nav-brand">Drift - AI Smart Browser</div>
        <div className="nav-actions">
          <button 
            className="nav-button" 
            onClick={() => setShowSettings(true)}
          >
            Settings
          </button>
        </div>
      </div>

      {/* Main Content */}
      <div className="main-content">
        {/* Search Area */}
        <div className={`search-area ${scrolled ? 'scrolled' : ''}`}>
          <div className="search-container">
            <form className="search-form" onSubmit={handleSubmit}>
              <input
                type="text"
                value={messageInput}
                onChange={handleInput}
                onKeyDown={handleKeyDown}
                placeholder="Ask me anything or enter a URL..."
                autoFocus
              />
              <button type="submit" className="search-button" disabled={isLoading}>
                {isLoading ? "Searching..." : "Search"}
              </button>
            </form>
            
            {/* Suggestions Container */}
            {suggestions.length > 0 && (
              <div className="suggestions-container active" ref={suggestionsRef}>
                {suggestions.map((suggestion, index) => (
                  <div
                    key={index}
                    className={`suggestion-item ${index === activeSuggestionIndex ? 'active' : ''}`}
                    onClick={() => selectSuggestion(suggestion)}
                  >
                    {suggestion}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Results Area */}
        <div className="results-area" ref={chatContainerRef}>
          <div className="chat-container">
            <div className="chat-messages">
              {/* Only show assistant messages, not user messages */}
              {chatMessages
                .filter(msg => msg.role === "assistant")
                .map((msg) => (
                <div key={msg.id} className={`message message-${msg.role}`}>
                  <div className="message-avatar">A</div>
                  <div 
                    className="message-content" 
                    dangerouslySetInnerHTML={{ __html: marked.parse(msg.content) as string }} 
                  />
                </div>
              ))}
              
              {isLoading && (
                <div className="message message-assistant">
                  <div className="message-avatar">A</div>
                  <div className="message-content">Searching...</div>
                </div>
              )}
            </div>
            
            {/* Search Results Panel */}
            <div className="search-results-panel">
              <h3>Related Results</h3>
              <div className="search-results-content">
                {searchResults.length > 0 ? (
                  searchResults.map((result, index) => (
                    <div key={index} className="search-result-item">
                      <div 
                        className="result-title" 
                        onClick={() => handleOpenSearchResult(result.url)}
                      >
                        {result.title}
                      </div>
                      <div className="result-url">{result.url}</div>
                      <div className="result-snippet">{result.snippet}</div>
                    </div>
                  ))
                ) : (
                  <p>No search results to display</p>
                )}
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Settings Panel */}
      {showSettings && (
        <div className="settings-panel active">
          <div className="settings-header">
            <h2>Settings</h2>
            <button 
              className="close-settings-btn" 
              onClick={() => setShowSettings(false)}
            >
              ×
            </button>
          </div>
          <form className="settings-form" onSubmit={handleSettingsSave}>
            <div className="form-group">
              <label htmlFor="api-key">API Key:</label>
              <input
                type="password"
                id="api-key"
                value={config.apiKey}
                onChange={(e) => setConfig({...config, apiKey: e.target.value})}
                required
              />
            </div>
            <div className="form-group">
              <label htmlFor="api-base">API Base URL:</label>
              <input
                type="text"
                id="api-base"
                value={config.apiBase}
                onChange={(e) => setConfig({...config, apiBase: e.target.value})}
                placeholder="https://api.openai.com/v1"
              />
            </div>
            <div className="form-group">
              <label htmlFor="model">Model:</label>
              <input
                type="text"
                id="model"
                value={config.model}
                onChange={(e) => setConfig({...config, model: e.target.value})}
                placeholder="gpt-3.5-turbo"
              />
            </div>
            <div className="form-group">
              <label htmlFor="temperature">Temperature:</label>
              <div style={{ display: 'flex', alignItems: 'center' }}>
                <input
                  type="range"
                  id="temperature"
                  min="0"
                  max="1"
                  step="0.1"
                  value={config.temperature}
                  onChange={(e) => setConfig({...config, temperature: parseFloat(e.target.value)})}
                  style={{ width: '70%' }}
                />
                <span style={{ width: '30%', textAlign: 'right', paddingLeft: '15px' }}>
                  {config.temperature}
                </span>
              </div>
            </div>
            <div className="form-group">
              <label htmlFor="system-prompt">System Prompt:</label>
              <textarea
                id="system-prompt"
                rows={3}
                value={config.systemPrompt}
                onChange={(e) => setConfig({...config, systemPrompt: e.target.value})}
              />
            </div>
            <div className="form-group">
              <label>
                <input
                  type="checkbox"
                  checked={!config.disableWebSearch}
                  onChange={(e) => setConfig({...config, disableWebSearch: !e.target.checked})}
                /> 
                Enable Web Search
              </label>
            </div>
            <button type="submit" id="save-settings">Save Settings</button>
          </form>
        </div>
      )}
    </div>
  );
}

export default App;