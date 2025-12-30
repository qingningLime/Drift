import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "framer-motion";
import { 
  Search, 
  Settings, 
  Sparkles, 
  ArrowRight, 
  ArrowLeft,
  Library,
  AlignLeft,
  Sun,
  Moon,
} from "lucide-react";
import { marked } from "marked";
import { cn } from "./lib/utils";
import { Button } from "./components/ui/button";
import { Input } from "./components/ui/input";
import { Card, CardContent } from "./components/ui/card";

marked.setOptions({ gfm: true, breaks: true });

const QUOTES = [
  "学而不思则罔，思而不学则殆。",
  "Knowledge is power.",
  "吾生也有涯，而知也无涯。",
  "The only true wisdom is in knowing you know nothing.",
  "路漫漫其修远兮，吾将上下而求索。",
  "Stay hungry, stay foolish.",
  "知之者不如好之者，好之者不如乐之者。",
  "I think, therefore I am."
];

// Types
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

interface ChatConfig {
  apiKey: string;
  apiBase: string;
  model: string;
  temperature: number;
  systemPrompt: string;
  disableWebSearch: boolean;
}

interface CookieImport {
  domain: string;
  cookie: string;
  updated_at: number;
}

function App() {
  // State
  const [chatMessages, setChatMessages] = useState<ChatMessage[]>([]);
  const [messageInput, setMessageInput] = useState("");
  const [isLoading, setIsLoading] = useState(false);
  const [searchResults, setSearchResults] = useState<SearchResult[]>([]);
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [showSettings, setShowSettings] = useState(false);
  const [showWelcome, setShowWelcome] = useState(false);
  const [welcomeStep, setWelcomeStep] = useState<1 | 2 | 3>(1);
  const [welcomeBusy, setWelcomeBusy] = useState(false);
  const [welcomeError, setWelcomeError] = useState<string | null>(null);
  const [cookieImportDomain, setCookieImportDomain] = useState("");
  const [cookieImportValue, setCookieImportValue] = useState("");
  const [cookieImports, setCookieImports] = useState<CookieImport[]>([]);
  const [wipeConfirm, setWipeConfirm] = useState(false);
  const [wipeBusy, setWipeBusy] = useState(false);
  const [config, setConfig] = useState<ChatConfig>({
    apiKey: "",
    apiBase: "https://api.openai.com/v1",
    model: "gpt-3.5-turbo",
    temperature: 0.7,
    systemPrompt: "You are a helpful assistant.",
    disableWebSearch: false,
  });
  const [activeSuggestionIndex, setActiveSuggestionIndex] = useState(-1);
  const [hasInteracted, setHasInteracted] = useState(false);
  const [theme, setTheme] = useState<"light" | "dark">("dark");
  const [currentQuoteIndex, setCurrentQuoteIndex] = useState(0);
  const contentRef = useRef<HTMLDivElement>(null);
  const headerSearchFormRef = useRef<HTMLFormElement>(null);
  const heroSearchFormRef = useRef<HTMLFormElement>(null);

  // Derived state
  const userQuery = chatMessages.find(m => m.role === "user")?.content || messageInput;
  const aiResponse = chatMessages.find(m => m.role === "assistant")?.content || "";

  const [isStreaming, setIsStreaming] = useState(false);
  const streamBuffer = useRef<string>("");
  const isLoopRunning = useRef(false);

  // Handle link clicks in markdown
  useEffect(() => {
    const element = contentRef.current;
    if (!element) return;

    const handleLinkClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement;
      const anchor = target.closest('a');
      
      if (anchor && anchor.href) {
        e.preventDefault();
        invoke("create_webview", { url: anchor.href });
      }
    };

    element.addEventListener('click', handleLinkClick);

    return () => {
      element.removeEventListener('click', handleLinkClick);
    };
  }, [aiResponse, isLoading]);

  // Load config
  useEffect(() => {
    loadConfig();
    
    // Check system preference and add listener
    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    const handleChange = (e: MediaQueryListEvent) => {
      setTheme(e.matches ? 'dark' : 'light');
    };
    
    // Set initial based on system
    setTheme(mediaQuery.matches ? 'dark' : 'light');

    // Add listener
    mediaQuery.addEventListener('change', handleChange);
    
    // Set random initial quote
    setCurrentQuoteIndex(Math.floor(Math.random() * QUOTES.length));

    return () => mediaQuery.removeEventListener('change', handleChange);
  }, []);

  // Quote rotation effect
  useEffect(() => {
    let timeoutId: number;

    const scheduleNextRotation = () => {
      // Random duration between 8000ms and 15000ms
      const duration = Math.floor(Math.random() * (15000 - 8000 + 1)) + 8000;
      
      timeoutId = window.setTimeout(() => {
        setCurrentQuoteIndex(prev => (prev + 1) % QUOTES.length);
        scheduleNextRotation();
      }, duration);
    };

    scheduleNextRotation();

    return () => {
      if (timeoutId) clearTimeout(timeoutId);
    };
  }, []);

  // Apply theme
  useEffect(() => {
    const root = window.document.documentElement;
    root.classList.remove("light", "dark");
    root.classList.add(theme);
  }, [theme]);

  useEffect(() => {
    if (suggestions.length === 0) return;

    const handlePointerDown = (e: PointerEvent) => {
      const target = e.target as Node | null;
      if (!target) return;

      const inHeader = headerSearchFormRef.current?.contains(target) ?? false;
      const inHero = heroSearchFormRef.current?.contains(target) ?? false;

      if (!inHeader && !inHero) {
        setSuggestions([]);
        setActiveSuggestionIndex(-1);
      }
    };

    document.addEventListener("pointerdown", handlePointerDown);
    return () => document.removeEventListener("pointerdown", handlePointerDown);
  }, [suggestions.length]);

  const loadConfig = async () => {
    try {
      const loadedConfig = await invoke("load_config") as ChatConfig;
      setConfig({
        ...loadedConfig,
        disableWebSearch: loadedConfig.disableWebSearch || false
      });
      const shouldShowWelcome = !loadedConfig.apiKey?.trim();
      setShowWelcome(prev => prev || shouldShowWelcome);
      try {
        const imports = await invoke("load_cookie_imports") as CookieImport[];
        setCookieImports(imports);
      } catch {
        setCookieImports([]);
      }
    } catch (error) {
      console.error("Failed to load config:", error);
    }
  };

  const handleInput = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const query = e.target.value;
    setMessageInput(query);

    if (query.trim().length === 0) {
      setSuggestions([]);
      setActiveSuggestionIndex(-1);
      return;
    }

    try {
      const suggestions = await invoke("get_baidu_suggestions", { query: query.trim() }) as string[];
      setSuggestions(suggestions.slice(0, 6)); // Limit to 6 suggestions
    } catch (error) {
      console.error("Failed to get suggestions:", error);
      setSuggestions([]);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (suggestions.length === 0) return;

    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setActiveSuggestionIndex(prev => prev < suggestions.length - 1 ? prev + 1 : 0);
        break;
      case "ArrowUp":
        e.preventDefault();
        setActiveSuggestionIndex(prev => prev > 0 ? prev - 1 : suggestions.length - 1);
        break;
      case "Enter":
        if (activeSuggestionIndex >= 0) {
          e.preventDefault();
          const selected = suggestions[activeSuggestionIndex];
          setMessageInput(selected);
          setSuggestions([]);
        }
        break;
      case "Escape":
        setSuggestions([]);
        break;
    }
  };

  const unwrapMarkdownCodeFence = (text: string) => {
    const trimmed = text.trim();
    const match = trimmed.match(/^```(?:markdown|md)?\s*[\r\n]+([\s\S]*?)\s*```$/i);
    return match ? match[1].trim() : text;
  };

  const removeCommandLines = (text: string) => {
    return text.replace(/COMMAND_OPEN_URL:.*(?:\n|$)/g, '').trim();
  };

  const getOpenableUrl = (input: string): string | null => {
    const raw = input.trim();
    if (!raw) return null;
    if (/\s/.test(raw)) return null;

    const hasScheme = /^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(raw);
    const candidate = hasScheme ? raw : `https://${raw.replace(/^\/\//, "")}`;

    try {
      const url = new URL(candidate);
      if (url.protocol !== "http:" && url.protocol !== "https:") return null;
      const hostname = url.hostname;
      if (!hostname) return null;

      const isLocalhost = hostname === "localhost";
      const isIPv4 =
        /^(?:\d{1,3}\.){3}\d{1,3}$/.test(hostname) &&
        hostname.split(".").every(octet => {
          const n = Number(octet);
          return Number.isInteger(n) && n >= 0 && n <= 255;
        });
      const hasDot = hostname.includes(".");

      if (!isLocalhost && !isIPv4 && !hasDot) return null;

      return url.href;
    } catch {
      return null;
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!messageInput.trim() || isLoading) return;

    setHasInteracted(true);
    setSuggestions([]);

    if (!config.apiKey.trim()) {
      setShowWelcome(true);
      setWelcomeStep(1);
      return;
    }

    const openUrl = getOpenableUrl(messageInput);
    if (openUrl) {
      try {
        await invoke("create_webview", { url: openUrl });
        setChatMessages(prev => [
          ...prev,
          {
            id: Date.now().toString(),
            role: "assistant",
            content: `Opening ${openUrl}...`,
            timestamp: Date.now(),
          }
        ]);
        setMessageInput(""); // Clear input only for URL action
      } catch (error) {
        console.error("Failed to open URL:", error);
      }
      return;
    }

    // Chat Logic
    const userMessage: ChatMessage = {
      id: Date.now().toString(),
      role: "user",
      content: messageInput,
      timestamp: Date.now(),
    };

    setChatMessages([userMessage]); // Reset chat for new search context
    setSearchResults([]);
    setIsLoading(true);
    setIsStreaming(true);
    streamBuffer.current = "";

    let commandProcessed = false;
    const unlistenFns: Array<() => void> = [];

    // Smooth streaming loop
    const startStreamingLoop = () => {
      if (isLoopRunning.current) return;
      isLoopRunning.current = true;

      const processBuffer = () => {
        if (!isLoopRunning.current) return;

        if (streamBuffer.current.length > 0) {
          // Dynamic speed: faster if buffer is large
          const bufferLen = streamBuffer.current.length;
          const chunkSize = bufferLen > 200 ? 10 : bufferLen > 50 ? 5 : bufferLen > 20 ? 2 : 1;
          const chunk = streamBuffer.current.slice(0, chunkSize);
          streamBuffer.current = streamBuffer.current.slice(chunkSize);

          setChatMessages(prev => {
            const assistantIndex = prev.findIndex(m => m.role === "assistant");
            let newContent = chunk;
            let newMessages = [...prev];

            if (assistantIndex !== -1) {
              newContent = newMessages[assistantIndex].content + chunk;
            }

            // Check for command
            if (!commandProcessed) {
              const match = newContent.match(/COMMAND_OPEN_URL:\s*(.*?)(?:\n|$)/);
              if (match) {
                const url = match[1].trim();
                // Only execute if we have a complete line (newline) or if it's a very long url that likely finished but no newline yet (fallback, but risky)
                // Actually, for safety, let's strictly require newline or ensure it looks like a full URL
                if (url && match[0].includes('\n')) {
                  console.log("Auto-opening URL from command:", url);
                  invoke("create_webview", { url }).catch(err => {
                    console.error("Failed to auto-open URL:", err);
                  });
                  commandProcessed = true;
                }
              }
            }

            if (assistantIndex !== -1) {
              newMessages[assistantIndex] = {
                ...newMessages[assistantIndex],
                content: newContent
              };
              return newMessages;
            } else {
              return [...prev, {
                id: Date.now().toString(),
                role: "assistant",
                content: newContent,
                timestamp: Date.now()
              }];
            }
          });
        }

        requestAnimationFrame(processBuffer);
      };

      requestAnimationFrame(processBuffer);
    };

    startStreamingLoop();

    const cleanupListeners = () => {
      unlistenFns.forEach(fn => fn());
      unlistenFns.length = 0;
    };

    try {
      const unlistenChunk = await listen<string>("ai-response-chunk", (event) => {
        streamBuffer.current += event.payload;
      });
      unlistenFns.push(unlistenChunk);

      const unlistenResults = await listen<SearchResult[]>("search-results", (event) => {
        setSearchResults(event.payload.filter(r => {
          const title = r.title?.trim();
          if (!title) return false;
          const lowerTitle = title.toLowerCase();
          return !["无标题", "untitled", "no title"].some(t => lowerTitle.includes(t));
        }));
      });
      unlistenFns.push(unlistenResults);

      const unlistenDone = await listen("ai-response-done", () => {
        // Wait for buffer to clear before finishing
        const checkBuffer = () => {
          if (streamBuffer.current.length === 0) {
            setIsLoading(false);
            setIsStreaming(false);
            isLoopRunning.current = false;
            cleanupListeners();
          } else {
            requestAnimationFrame(checkBuffer);
          }
        };
        checkBuffer();
      });
      unlistenFns.push(unlistenDone);

      await invoke("send_message", { message: messageInput });
      
    } catch (error) {
      console.error("Failed to send message:", error);
      setIsLoading(false);
      setIsStreaming(false);
      isLoopRunning.current = false;
      setChatMessages(prev => [...prev, {
        id: Date.now().toString(),
        role: "assistant",
        content: `Error: ${error}`,
        timestamp: Date.now(),
      }]);
      cleanupListeners();
    }
  };

  const resetChat = () => {
    setHasInteracted(false);
    setChatMessages([]);
    setSearchResults([]);
    setMessageInput("");
  };

  const getHostname = (url: string) => {
    try {
      return new URL(url).hostname;
    } catch {
      return "Unknown Source";
    }
  };

  return (
    <div className="min-h-screen w-full bg-background text-foreground overflow-hidden flex flex-col font-sans selection:bg-primary/20">
      {/* Background Ambience */}
      <div className="fixed inset-0 z-0 pointer-events-none overflow-hidden">
        <motion.div 
          animate={{ 
            scale: [1, 1.2, 1],
            x: [0, 50, 0],
            y: [0, 30, 0],
          }}
          transition={{ 
            duration: 20, 
            repeat: Infinity,
            ease: "easeInOut" 
          }}
          className="absolute top-[-20%] left-[-10%] w-[70%] h-[70%] rounded-full bg-primary/10 blur-[120px] mix-blend-multiply dark:mix-blend-screen" 
        />
        <motion.div 
          animate={{ 
            scale: [1, 1.1, 1],
            x: [0, -30, 0],
            y: [0, 50, 0],
          }}
          transition={{ 
            duration: 25, 
            repeat: Infinity,
            ease: "easeInOut",
            delay: 2
          }}
          className="absolute bottom-[-20%] right-[-10%] w-[60%] h-[60%] rounded-full bg-blue-500/10 blur-[120px] mix-blend-multiply dark:mix-blend-screen" 
        />
        <motion.div 
          animate={{ 
            scale: [1, 1.3, 1],
            x: [0, 40, 0],
            y: [0, -40, 0],
          }}
          transition={{ 
            duration: 30, 
            repeat: Infinity,
            ease: "easeInOut",
            delay: 5
          }}
          className="absolute top-[40%] left-[30%] w-[50%] h-[50%] rounded-full bg-purple-500/10 blur-[120px] mix-blend-multiply dark:mix-blend-screen" 
        />
      </div>

      {/* Header */}
      <header className="fixed top-0 w-full z-50 px-6 py-4 flex justify-between items-center pointer-events-none">
        {/* Left Side: Back Button */}
        <div className="pointer-events-auto min-w-[40px]">
          <AnimatePresence mode="wait">
            {hasInteracted && (
              <motion.div
                key="back-button"
                initial={{ opacity: 0, x: -20 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: -20 }}
                transition={{ duration: 0.2 }}
              >
                <Button 
                  variant="ghost" 
                  size="icon"
                  className="rounded-full bg-muted/50 hover:bg-muted/80 w-10 h-10 backdrop-blur-sm shadow-sm"
                  onClick={resetChat}
                >
                  <ArrowLeft className="w-5 h-5" />
                </Button>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
        
        {/* Center: Persistent Search Bar (only when interacted) */}
        <div className="flex-1 max-w-xl mx-4 hidden md:block pointer-events-auto">
          <AnimatePresence>
            {hasInteracted && (
               <motion.form 
                ref={headerSearchFormRef}
                initial={{ y: -50, opacity: 0 }}
                animate={{ y: 0, opacity: 1 }}
                exit={{ y: -50, opacity: 0 }}
                transition={{ duration: 0.5, ease: [0.32, 0.72, 0, 1] }}
                onSubmit={handleSubmit} 
                className="relative group w-full"
              >
                <div className="relative">
                  <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-muted-foreground group-focus-within:text-primary transition-colors" />
                  <Input 
                    value={messageInput}
                    onChange={handleInput}
                    onKeyDown={handleKeyDown}
                    className="h-10 pl-9 pr-20 rounded-full bg-muted/50 border-transparent hover:bg-muted focus:bg-background focus:border-primary/20 transition-all text-sm backdrop-blur-md shadow-sm focus-visible:ring-0 focus-visible:ring-offset-0 focus-visible:outline-none w-full"
                    placeholder="Search..."
                  />
                  <Button 
                    type="submit"
                    size="sm"
                    className="absolute right-1 top-1/2 -translate-y-1/2 rounded-full px-4 h-8"
                  >
                    Search
                  </Button>
                </div>

                {/* Header Suggestions Dropdown */}
                <AnimatePresence>
                  {suggestions.length > 0 && (
                    <motion.div
                      initial={{ opacity: 0, y: -10 }}
                      animate={{ opacity: 1, y: 0 }}
                      exit={{ opacity: 0, y: -10 }}
                      className="absolute top-full left-0 right-0 mt-2 p-2 bg-muted/50 backdrop-blur-md border border-white/10 rounded-2xl shadow-sm overflow-hidden z-50"
                    >
                      {suggestions.map((s, i) => (
                        <div
                          key={i}
                          onClick={() => {
                            setMessageInput(s);
                            setSuggestions([]);
                          }}
                          className={cn(
                            "px-4 py-3 rounded-xl cursor-pointer transition-colors flex items-center gap-3",
                            i === activeSuggestionIndex ? "bg-primary/10" : "hover:bg-muted/50"
                          )}
                        >
                          <Search className="w-4 h-4 text-muted-foreground" />
                          <span>{s}</span>
                        </div>
                      ))}
                    </motion.div>
                  )}
                </AnimatePresence>
              </motion.form>
            )}
          </AnimatePresence>
        </div>
        
        {/* Right Side: Settings & Theme (Always Visible) */}
        <div className="flex items-center gap-2 pointer-events-auto">
          {/* Theme Toggle */}
          <Button 
            variant="ghost" 
            size="icon" 
            onClick={() => setTheme(prev => prev === "dark" ? "light" : "dark")}
            className="rounded-full bg-muted/50 hover:bg-muted w-10 h-10 backdrop-blur-sm shadow-sm transition-all border border-transparent hover:border-border"
          >
            <AnimatePresence mode="wait">
              {theme === "dark" ? (
                <motion.div
                  key="moon"
                  initial={{ opacity: 0, rotate: -90 }}
                  animate={{ opacity: 1, rotate: 0 }}
                  exit={{ opacity: 0, rotate: 90 }}
                  transition={{ duration: 0.2 }}
                >
                  <Moon className="w-5 h-5" />
                </motion.div>
              ) : (
                <motion.div
                  key="sun"
                  initial={{ opacity: 0, rotate: 90 }}
                  animate={{ opacity: 1, rotate: 0 }}
                  exit={{ opacity: 0, rotate: -90 }}
                  transition={{ duration: 0.2 }}
                >
                  <Sun className="w-5 h-5" />
                </motion.div>
              )}
            </AnimatePresence>
          </Button>

          <Button 
            variant="ghost" 
            size="icon" 
            onClick={() => setShowSettings(true)}
            className="rounded-full bg-muted/50 hover:bg-muted w-10 h-10 backdrop-blur-sm shadow-sm transition-all border border-transparent hover:border-border"
          >
            <Settings className="w-5 h-5" />
          </Button>
        </div>
      </header>

      {/* Main Content */}
      <main className="relative z-10 flex-1 flex flex-col w-full max-w-7xl mx-auto px-4 pt-24 pb-10">
        <AnimatePresence mode="wait">
          {showWelcome ? (
            <motion.div
              key="welcome"
              initial={{ opacity: 0, y: 16 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 16 }}
              transition={{ duration: 0.35, ease: [0.32, 0.72, 0, 1] }}
              className="w-full flex-1 flex items-center justify-center"
            >
              <div className="w-full max-w-2xl">
                <Card className="border-white/10 bg-background/60 backdrop-blur-2xl shadow-2xl">
                  <CardContent className="p-8">
                    <div className="flex items-start justify-between gap-4 mb-8">
                      <div className="space-y-2">
                        <h1 className="text-2xl md:text-3xl font-semibold tracking-tight">Welcome to Drift</h1>
                        <p className="text-sm text-muted-foreground">
                          {welcomeStep === 1
                            ? "配置你的 API，然后开始搜索与阅读。"
                            : welcomeStep === 2
                              ? "可选：导入 Cookie，便于在内置浏览器中保持登录态。"
                              : "完成配置，开始使用。"}
                        </p>
                      </div>
                      <div className="flex items-center gap-2 text-xs text-muted-foreground">
                        <span className={cn("px-2 py-1 rounded-full border border-white/10", welcomeStep === 1 ? "bg-primary/10 text-foreground" : "bg-muted/30")}>1</span>
                        <span className="opacity-60">/</span>
                        <span className={cn("px-2 py-1 rounded-full border border-white/10", welcomeStep === 2 ? "bg-primary/10 text-foreground" : "bg-muted/30")}>2</span>
                        <span className="opacity-60">/</span>
                        <span className={cn("px-2 py-1 rounded-full border border-white/10", welcomeStep === 3 ? "bg-primary/10 text-foreground" : "bg-muted/30")}>3</span>
                      </div>
                    </div>

                    {welcomeError && (
                      <div className="mb-6 rounded-2xl border border-white/10 bg-muted/30 px-4 py-3 text-sm text-foreground/90">
                        {welcomeError}
                      </div>
                    )}

                    <AnimatePresence mode="wait">
                      {welcomeStep === 1 && (
                        <motion.div
                          key="step1"
                          initial={{ opacity: 0, x: 20 }}
                          animate={{ opacity: 1, x: 0 }}
                          exit={{ opacity: 0, x: -20 }}
                          transition={{ duration: 0.3 }}
                          className="space-y-4"
                        >
                          <div className="space-y-2">
                            <label className="text-sm font-medium">API Base URL</label>
                            <Input
                              value={config.apiBase}
                              onChange={(e) => setConfig({ ...config, apiBase: e.target.value })}
                              placeholder="https://api.openai.com/v1"
                            />
                          </div>
                          <div className="space-y-2">
                            <label className="text-sm font-medium">API Key</label>
                            <Input
                              type="password"
                              value={config.apiKey}
                              onChange={(e) => setConfig({ ...config, apiKey: e.target.value })}
                              placeholder="sk-..."
                            />
                          </div>
                          <div className="space-y-2">
                            <label className="text-sm font-medium">Model</label>
                            <Input
                              value={config.model}
                              onChange={(e) => setConfig({ ...config, model: e.target.value })}
                              placeholder="gpt-4o-mini / gpt-3.5-turbo"
                            />
                          </div>
                          <div className="flex items-center justify-between gap-3 pt-2">
                            <Button
                              variant="ghost"
                              className="rounded-xl"
                              onClick={() => setShowSettings(true)}
                            >
                              Advanced Settings
                            </Button>
                            <Button
                              className="rounded-xl"
                              disabled={welcomeBusy || !config.apiKey.trim()}
                              onClick={async () => {
                                setWelcomeBusy(true);
                                setWelcomeError(null);
                                try {
                                  await invoke("save_config", { config });
                                  await loadConfig();
                                  setWelcomeStep(2);
                                } catch (e) {
                                  setWelcomeError(String(e));
                                } finally {
                                  setWelcomeBusy(false);
                                }
                              }}
                            >
                              Continue
                            </Button>
                          </div>
                        </motion.div>
                      )}

                      {welcomeStep === 2 && (
                        <motion.div
                          key="step2"
                          initial={{ opacity: 0, x: 20 }}
                          animate={{ opacity: 1, x: 0 }}
                          exit={{ opacity: 0, x: -20 }}
                          transition={{ duration: 0.3 }}
                          className="space-y-4"
                        >
                          <div className="rounded-2xl border border-white/10 bg-muted/20 px-4 py-3 text-sm text-muted-foreground">
                            支持普通导入（填写 Domain 和 Cookie）或批量导入（直接粘贴 JSON 数组或 Netscape 格式文本，无需填写 Domain）。
                          </div>
                          <div className={cn("space-y-2 transition-opacity duration-200", (cookieImportValue.trim().startsWith('[') || (cookieImportValue.includes('\t') && cookieImportValue.split('\n').length > 0)) ? "opacity-40 pointer-events-none" : "")}>
                            <label className="text-sm font-medium">Domain</label>
                            <Input
                              value={cookieImportDomain}
                              onChange={(e) => setCookieImportDomain(e.target.value)}
                              placeholder="example.com (批量导入时自动忽略)"
                            />
                          </div>
                          <div className="space-y-2">
                            <label className="text-sm font-medium">Cookie</label>
                            <textarea
                              value={cookieImportValue}
                              onChange={(e) => setCookieImportValue(e.target.value)}
                              placeholder="name=value; ... 或者粘贴 EditThisCookie 导出的 JSON / Netscape 格式"
                              className="w-full min-h-[120px] rounded-2xl border border-white/10 bg-background/50 px-3 py-2 text-sm outline-none focus-visible:ring-0 focus-visible:ring-offset-0 focus-visible:outline-none backdrop-blur-sm transition-all duration-200"
                            />
                          </div>
                          {cookieImports.length > 0 && (
                            <div className="flex flex-wrap gap-2 pt-2">
                              {cookieImports.slice(0, 6).map((c) => (
                                <span key={c.domain} className="text-xs px-3 py-1 rounded-full bg-muted/30 border border-white/10">
                                  {c.domain}
                                </span>
                              ))}
                            </div>
                          )}
                          <div className="flex items-center justify-between gap-3 pt-2">
                            <Button
                              variant="ghost"
                              className="rounded-xl"
                              onClick={() => setWelcomeStep(3)}
                            >
                              Skip
                            </Button>
                            <div className="flex items-center gap-2">
                              <Button
                                variant="outline"
                                className="rounded-xl"
                                disabled={welcomeBusy || !cookieImportValue.trim()}
                                onClick={async () => {
                                  setWelcomeBusy(true);
                                  setWelcomeError(null);
                                  try {
                                    const raw = cookieImportValue.trim();
                                    const isBatch = raw.startsWith('[') || (raw.includes('\t') && raw.split('\n').length > 0);
                                    
                                    if (isBatch) {
                                      const count = await invoke("import_cookies_from_text", { text: raw }) as number;
                                      // 显示成功信息 (通过 error 状态临时显示)
                                      setWelcomeError(`成功批量导入 ${count} 个域名的 Cookie！`);
                                      setCookieImportDomain("");
                                      setCookieImportValue("");
                                    } else {
                                      if (!cookieImportDomain.trim()) throw new Error("请输入域名");
                                      await invoke("save_cookie_import", { domain: cookieImportDomain.trim(), cookie: raw });
                                      setCookieImportDomain("");
                                      setCookieImportValue("");
                                    }
                                    
                                    const imports = await invoke("load_cookie_imports") as CookieImport[];
                                    setCookieImports(imports);
                                  } catch (e) {
                                    setWelcomeError(String(e));
                                  } finally {
                                    setWelcomeBusy(false);
                                  }
                                }}
                              >
                                Import
                              </Button>
                              <Button
                                className="rounded-xl"
                                onClick={() => setWelcomeStep(3)}
                              >
                                Continue
                              </Button>
                            </div>
                          </div>
                        </motion.div>
                      )}

                      {welcomeStep === 3 && (
                        <motion.div
                          key="step3"
                          initial={{ opacity: 0, x: 20 }}
                          animate={{ opacity: 1, x: 0 }}
                          exit={{ opacity: 0, x: -20 }}
                          transition={{ duration: 0.3 }}
                          className="space-y-6"
                        >
                          <div className="rounded-2xl border border-white/10 bg-muted/20 px-4 py-4 text-sm text-muted-foreground">
                            你可以随时在右上角 Settings 里修改 API、导入 Cookie 或抹除所有记忆。
                          </div>
                          <div className="flex items-center justify-between gap-3">
                            <Button variant="ghost" className="rounded-xl" onClick={() => setWelcomeStep(2)}>Back</Button>
                            <Button
                              className="rounded-xl"
                              onClick={() => {
                                setShowWelcome(false);
                                setWelcomeError(null);
                                setWelcomeBusy(false);
                              }}
                            >
                              Start
                            </Button>
                          </div>
                        </motion.div>
                      )}
                    </AnimatePresence>
                  </CardContent>
                </Card>
              </div>
            </motion.div>
          ) : !hasInteracted ? (
            /* Hero Search Section */
            <motion.div 
              key="hero"
              initial={{ opacity: 0, scale: 0.95 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.95, filter: "blur(10px)" }}
              transition={{ duration: 0.4, ease: [0.32, 0.72, 0, 1] }}
              className="flex flex-col items-center justify-center w-full min-h-[60vh] px-4"
            >
              <div className="w-full max-w-2xl flex flex-col items-center gap-6">
                <motion.div 
                  initial={{ opacity: 0, y: 20 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ delay: 0.1 }}
                  className="min-h-[120px] flex items-center justify-center px-4"
                >
                  <AnimatePresence mode="wait">
                    <motion.h1 
                      key={currentQuoteIndex}
                      initial={{ opacity: 0, y: 20, filter: "blur(10px)" }}
                      animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
                      exit={{ opacity: 0, y: -20, filter: "blur(10px)" }}
                      transition={{ duration: 0.8, ease: "easeInOut" }}
                      className={cn(
                        "font-bold text-center py-2 transition-colors duration-500 whitespace-nowrap overflow-hidden text-ellipsis max-w-full block",
                        QUOTES[currentQuoteIndex].length > 40 ? "text-xl md:text-3xl" : 
                        QUOTES[currentQuoteIndex].length > 20 ? "text-2xl md:text-4xl" : "text-3xl md:text-5xl",
                        "text-foreground"
                      )}
                    >
                      {QUOTES[currentQuoteIndex]}
                    </motion.h1>
                  </AnimatePresence>
                </motion.div>

                <div className="relative w-full group">
                  {/* Breathing Background Glow */}
                  <motion.div 
                    className="absolute inset-0 bg-gradient-to-r from-primary/50 via-blue-500/30 to-primary/50 rounded-2xl blur-2xl"
                    animate={{ opacity: [0.4, 0.8, 0.4], scale: [0.98, 1.02, 0.98] }}
                    transition={{ duration: 3, repeat: Infinity, ease: "easeInOut" }}
                    whileHover={{ opacity: 1, scale: 1.05, transition: { duration: 0.3 } }}
                  />
                  
                  <form ref={heroSearchFormRef} onSubmit={handleSubmit} className="relative">
                    <div className="relative flex items-center">
                      <Search className="absolute left-4 w-5 h-5 text-muted-foreground" />
                      <Input 
                        value={messageInput}
                        onChange={handleInput}
                        onKeyDown={handleKeyDown}
                        placeholder="Search anything or enter URL..."
                        className="h-14 pl-12 pr-4 rounded-2xl text-lg shadow-lg border-white/10 bg-background/80 hover:bg-background/90 focus:bg-background transition-all relative z-10 focus-visible:ring-0 focus-visible:ring-offset-0 focus-visible:outline-none"
                      />
                      <div className="absolute right-2 z-20">
                        <Button 
                          size="sm" 
                          className={cn(
                            "rounded-xl transition-all duration-300",
                            messageInput.trim() ? "opacity-100 translate-x-0" : "opacity-0 translate-x-4 pointer-events-none"
                          )}
                        >
                          <ArrowRight className="w-4 h-4" />
                        </Button>
                      </div>
                    </div>

                    {/* Suggestions Dropdown */}
                    <AnimatePresence>
                      {suggestions.length > 0 && (
                        <motion.div
                          initial={{ opacity: 0, y: -10 }}
                          animate={{ opacity: 1, y: 0 }}
                          exit={{ opacity: 0, y: -10 }}
                          className="absolute top-full left-0 right-0 mt-2 p-2 bg-muted/50 backdrop-blur-md border border-white/10 rounded-2xl shadow-sm overflow-hidden z-50"
                        >
                          {suggestions.map((s, i) => (
                            <div
                              key={i}
                              onClick={() => {
                                setMessageInput(s);
                                setSuggestions([]);
                              }}
                              className={cn(
                                "px-4 py-3 rounded-xl cursor-pointer transition-colors flex items-center gap-3",
                                i === activeSuggestionIndex ? "bg-primary/10" : "hover:bg-muted/50"
                              )}
                            >
                              <Search className="w-4 h-4 text-muted-foreground" />
                              <span>{s}</span>
                            </div>
                          ))}
                        </motion.div>
                      )}
                    </AnimatePresence>
                  </form>
                </div>
              </div>
            </motion.div>
          ) : (
            /* Result View */
            <motion.div 
              key="results"
              initial={{ opacity: 0, y: 20 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 20 }}
              transition={{ duration: 0.5, ease: [0.32, 0.72, 0, 1] }}
              className="w-full h-full flex flex-col gap-6 pb-10"
            >
              {/* Title Section */}
              <div className="flex items-center gap-3">
                <h1 className="text-3xl md:text-4xl font-bold text-foreground leading-tight">
                  {userQuery}
                </h1>
              </div>

              <div className="flex flex-col lg:flex-row gap-8">
                {/* LEFT COLUMN: AI Answer */}
                <div className="flex-1 min-w-0 space-y-4">
                  <div className="flex items-center gap-2 text-sm font-semibold text-muted-foreground uppercase tracking-wider mb-4">
                    <AlignLeft className="w-4 h-4" />
                    Answer
                  </div>
                  
                  <Card className="border-0 bg-transparent shadow-none">
                    <CardContent className="p-0 prose prose-lg dark:prose-invert max-w-none text-foreground/90 leading-relaxed prose-headings:text-foreground prose-headings:font-semibold prose-h1:text-3xl prose-h1:tracking-tight prose-h1:mt-0 prose-h2:text-2xl prose-h2:tracking-tight prose-h3:text-xl prose-h4:text-lg prose-strong:text-foreground prose-strong:font-semibold prose-a:!text-foreground dark:prose-a:!text-foreground prose-a:font-medium prose-a:underline prose-a:decoration-foreground/30 hover:prose-a:decoration-foreground prose-a:underline-offset-4 prose-th:text-foreground prose-td:text-foreground prose-tr:border-white/10 prose-table:bg-transparent">
                      {isLoading && !aiResponse ? (
                        <div className="flex flex-col gap-4">
                          <div className="flex items-center gap-2 text-muted-foreground">
                            <Sparkles className="w-4 h-4 animate-pulse" />
                            <span>Thinking...</span>
                          </div>
                          <div className="space-y-2">
                             <div className="h-4 w-3/4 bg-muted animate-pulse rounded" />
                             <div className="h-4 w-full bg-muted animate-pulse rounded" />
                             <div className="h-4 w-5/6 bg-muted animate-pulse rounded" />
                          </div>
                        </div>
                      ) : (
                        <div 
                          ref={contentRef}
                          dangerouslySetInnerHTML={{ 
                            __html: marked.parse(
                              unwrapMarkdownCodeFence(removeCommandLines(aiResponse)) + 
                              (isStreaming ? ' <span class="animate-pulse font-bold text-primary inline-block w-2 h-5 align-middle bg-primary ml-1"></span>' : '')
                            ) as string 
                          }} 
                        />
                      )}
                    </CardContent>
                  </Card>
                </div>

                {/* RIGHT COLUMN: Sources */}
                <div className="lg:w-[350px] shrink-0 space-y-4">
                  {searchResults.length > 0 && (
                    <>
                      <div className="flex items-center gap-2 text-sm font-semibold text-muted-foreground uppercase tracking-wider mb-4">
                        <Library className="w-4 h-4" />
                        Sources
                      </div>
                      <div className="relative">
                        <div className="flex flex-col gap-3 max-h-[600px] overflow-y-auto pr-2 pb-6 custom-scrollbar [mask-image:linear-gradient(to_bottom,black_0%,black_92%,transparent_100%)] [-webkit-mask-image:linear-gradient(to_bottom,black_0%,black_92%,transparent_100%)]">
                          {searchResults.map((result, idx) => (
                            <Card 
                              key={idx} 
                              className="group shrink-0 hover:bg-accent/50 transition-all duration-300 cursor-pointer border-white/10 overflow-hidden hover:scale-[1.02] active:scale-[0.98]"
                              onClick={() => invoke("create_webview", { url: result.url })}
                            >
                              <CardContent className="p-4 flex flex-col gap-2">
                                <h4 className="font-medium text-sm line-clamp-2 group-hover:text-primary transition-colors leading-snug">
                                  {result.title}
                                </h4>
                                {result.snippet && (
                                  <p className="text-xs text-muted-foreground line-clamp-2">
                                    {result.snippet}
                                  </p>
                                )}
                                <div className="flex items-center gap-2 text-[10px] text-muted-foreground mt-1">
                                  <div className="w-4 h-4 rounded-full bg-muted flex items-center justify-center shrink-0 overflow-hidden">
                                    <img 
                                      src={`https://www.google.com/s2/favicons?domain=${getHostname(result.url)}`} 
                                      alt="icon"
                                      className="w-full h-full object-cover opacity-70"
                                      onError={(e) => {
                                        (e.target as HTMLImageElement).style.display = 'none';
                                      }}
                                    />
                                  </div>
                                  <span className="truncate max-w-[200px]">{getHostname(result.url)}</span>
                                </div>
                              </CardContent>
                            </Card>
                          ))}
                        </div>
                      </div>
                    </>
                  )}
                </div>
              </div>

            </motion.div>
          )}
        </AnimatePresence>
      </main>

      {/* Settings Modal */}
      <AnimatePresence>
        {showSettings && (
          <motion.div 
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 z-[100] flex items-center justify-center bg-black/50 backdrop-blur-sm p-4"
          >
            <motion.div
              initial={{ scale: 0.95, opacity: 0, y: 20 }}
              animate={{ scale: 1, opacity: 1, y: 0 }}
              exit={{ scale: 0.95, opacity: 0, y: 20 }}
              transition={{ type: "spring", damping: 25, stiffness: 300 }}
              className="w-full max-w-md"
            >
              <Card className="w-full bg-background border-white/10 shadow-2xl">
                <CardContent className="p-6">
                  <div className="flex justify-between items-center mb-6">
                    <h2 className="text-xl font-semibold">Settings</h2>
                    <Button variant="ghost" size="sm" onClick={() => setShowSettings(false)}>Close</Button>
                  </div>
                  <div className="space-y-4">
                    <div className="space-y-2">
                      <label className="text-sm font-medium">API Base URL</label>
                      <Input 
                        value={config.apiBase} 
                        onChange={(e) => setConfig({...config, apiBase: e.target.value})}
                        placeholder="https://api.openai.com/v1"
                      />
                    </div>

                    <div className="space-y-2">
                      <label className="text-sm font-medium">API Key</label>
                      <Input 
                        type="password" 
                        value={config.apiKey} 
                        onChange={(e) => setConfig({...config, apiKey: e.target.value})}
                        placeholder="sk-..."
                      />
                    </div>

                    <div className="space-y-2">
                      <label className="text-sm font-medium">Model</label>
                      <Input 
                        value={config.model} 
                        onChange={(e) => setConfig({...config, model: e.target.value})}
                        placeholder="gpt-3.5-turbo"
                      />
                    </div>

                    <Button 
                      className="w-full mt-4" 
                      onClick={async () => {
                        await invoke("save_config", { config });
                        setShowSettings(false);
                        await loadConfig();
                      }}
                    >
                      Save Changes
                    </Button>

                    <div className="pt-2 overflow-hidden">
                      <AnimatePresence mode="wait">
                        {!wipeConfirm ? (
                          <motion.div
                            key="wipe-btn"
                            initial={{ opacity: 0, y: 10 }}
                            animate={{ opacity: 1, y: 0 }}
                            exit={{ opacity: 0, y: -10 }}
                            transition={{ duration: 0.2 }}
                          >
                            <Button
                              className="w-full bg-destructive text-destructive-foreground hover:bg-destructive/90"
                              disabled={wipeBusy}
                              onClick={() => setWipeConfirm(true)}
                            >
                              抹除所有记忆
                            </Button>
                          </motion.div>
                        ) : (
                          <motion.div
                            key="wipe-confirm"
                            initial={{ opacity: 0, y: 10 }}
                            animate={{ opacity: 1, y: 0 }}
                            exit={{ opacity: 0, y: -10 }}
                            transition={{ duration: 0.2 }}
                            className="grid grid-cols-2 gap-3"
                          >
                            <Button
                              variant="outline"
                              className="w-full"
                              disabled={wipeBusy}
                              onClick={() => setWipeConfirm(false)}
                            >
                              取消
                            </Button>
                            <Button
                              className="w-full bg-destructive text-destructive-foreground hover:bg-destructive/90"
                              disabled={wipeBusy}
                              onClick={async () => {
                                setWipeBusy(true);
                                try {
                                  await invoke("wipe_all_memory");
                                  setWipeConfirm(false);
                                  setShowSettings(false);
                                  setChatMessages([]);
                                  setSearchResults([]);
                                  setMessageInput("");
                                  setHasInteracted(false);
                                  await loadConfig();
                                  setShowWelcome(true);
                                  setWelcomeStep(1);
                                } finally {
                                  setWipeBusy(false);
                                }
                              }}
                            >
                              确认抹除
                            </Button>
                          </motion.div>
                        )}
                      </AnimatePresence>
                    </div>
                  </div>
                </CardContent>
              </Card>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default App;
