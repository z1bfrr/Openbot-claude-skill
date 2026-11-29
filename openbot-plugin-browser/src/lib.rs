use openbot_plugin_api::{OpenBotPlugin, PluginMetadata, PluginConfigSchema, PluginResult, CallToolRequestParam, CallToolResult, PluginError, registry::PluginRegistry};
use rmcp::model::Tool;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use std::collections::HashMap;
use async_trait::async_trait;
use tracing::{info, debug};

mod models;
mod session;
mod tools;

use models::*;
use session::BrowserSessionManager;
use tools::*;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BrowserPluginConfig {
    pub default_engine: BrowserEngine,
    pub headless: bool,
    pub max_sessions: usize,
    pub session_timeout_ms: u64,
    pub default_timeout_ms: u64,
    pub download_path: Option<String>,
    pub proxy: Option<String>,
}

impl Default for BrowserPluginConfig {
    fn default() -> Self {
        Self {
            default_engine: BrowserEngine::HeadlessChrome,
            headless: true,
            max_sessions: 10,
            session_timeout_ms: 300000, // 5 minutes
            default_timeout_ms: 30000,
            download_path: None,
            proxy: None,
        }
    }
}

pub struct BrowserPlugin {
    config: BrowserPluginConfig,
    session_manager: Option<BrowserSessionManager>,
}

impl BrowserPlugin {
    pub fn new(config: BrowserPluginConfig) -> Self {
        Self {
            config,
            session_manager: None,
        }
    }

    fn get_manager(&mut self) -> &mut BrowserSessionManager {
        if self.session_manager.is_none() {
            self.session_manager = Some(BrowserSessionManager::new(
                BrowserConfig {
                    engine: self.config.default_engine,
                    headless: self.config.headless,
                    window_width: 1280,
                    window_height: 720,
                    user_agent: None,
                    proxy: self.config.proxy.clone(),
                    ignore_cert_errors: true,
                    enable_javascript: true,
                    enable_images: true,
                    timeout_ms: self.config.default_timeout_ms,
                    download_path: self.config.download_path.clone(),
                    extensions: vec![],
                    args: vec![],
                },
                self.config.max_sessions,
                self.config.session_timeout_ms,
            ));
        }
        self.session_manager.as_mut().unwrap()
    }
}

#[async_trait]
impl OpenBotPlugin for BrowserPlugin {
    fn name(&self) -> &'static str {
        "browser"
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "browser".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            description: "Browser automation: navigate, click, type, scrape, screenshot, PDF, JS execution".to_string(),
            author: Some("OpenBot".to_string()),
            homepage: Some("https://github.com/z1bfrr/Openbot-claude-skill".to_string()),
        }
    }

    fn tools(&self) -> Vec<Tool> {
        vec![
            Tool {
                name: "browser__navigate".to_string(),
                description: "Navigate to a URL".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "url": { "type": "string", "description": "URL to navigate to" },
                        "session_id": { "type": "string", "description": "Existing session ID (optional)" },
                        "wait_until": { "type": "string", "enum": ["navigation", "selector", "function", "networkidle", "requestidle"], "description": "Wait condition" },
                        "timeout_ms": { "type": "integer", "description": "Timeout in milliseconds" },
                        "headers": { "type": "object", "description": "Custom headers" }
                    },
                    "required": ["url"]
                }),
            },
            Tool {
                name: "browser__click".to_string(),
                description: "Click an element".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "selector": { "type": "object", "description": "Element selector" },
                        "session_id": { "type": "string", "description": "Session ID" },
                        "options": { "type": "object", "description": "Click options" }
                    },
                    "required": ["selector", "session_id"]
                }),
            },
            Tool {
                name: "browser__type".to_string(),
                description: "Type text into an element".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "selector": { "type": "object", "description": "Element selector" },
                        "text": { "type": "string", "description": "Text to type" },
                        "session_id": { "type": "string", "description": "Session ID" },
                        "options": { "type": "object", "description": "Type options" }
                    },
                    "required": ["selector", "text", "session_id"]
                }),
            },
            Tool {
                name: "browser__wait_for".to_string(),
                description: "Wait for a condition".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "options": { "type": "object", "description": "Wait options" }
                    },
                    "required": ["session_id", "options"]
                }),
            },
            Tool {
                name: "browser__extract".to_string(),
                description: "Extract data from page".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "options": { "type": "object", "description": "Extract options" }
                    },
                    "required": ["session_id", "options"]
                }),
            },
            Tool {
                name: "browser__screenshot".to_string(),
                description: "Take a screenshot".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "options": { "type": "object", "description": "Screenshot options" },
                        "save_path": { "type": "string", "description": "Path to save file" }
                    },
                    "required": ["session_id"]
                }),
            },
            Tool {
                name: "browser__pdf".to_string(),
                description: "Generate PDF of page".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "options": { "type": "object", "description": "PDF options" },
                        "save_path": { "type": "string", "description": "Path to save file" }
                    },
                    "required": ["session_id"]
                }),
            },
            Tool {
                name: "browser__execute_js".to_string(),
                description: "Execute JavaScript in page".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "script": { "type": "string", "description": "JavaScript code" },
                        "args": { "type": "array", "items": { "type": "object" }, "description": "Arguments" },
                        "await_promise": { "type": "boolean", "default": false, "description": "Await promise" }
                    },
                    "required": ["session_id", "script"]
                }),
            },
            Tool {
                name: "browser__get_cookies".to_string(),
                description: "Get cookies".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "urls": { "type": "array", "items": { "type": "string" }, "description": "Filter by URLs" }
                    },
                    "required": ["session_id"]
                }),
            },
            Tool {
                name: "browser__set_cookies".to_string(),
                description: "Set cookies".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "cookies": { "type": "array", "items": { "type": "object" }, "description": "Cookies to set" }
                    },
                    "required": ["session_id", "cookies"]
                }),
            },
            Tool {
                name: "browser__new_tab".to_string(),
                description: "Create a new tab".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "url": { "type": "string", "description": "Initial URL" }
                    }
                }),
            },
            Tool {
                name: "browser__switch_tab".to_string(),
                description: "Switch to a tab".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "tab_index": { "type": "integer", "description": "Tab index" }
                    },
                    "required": ["session_id", "tab_index"]
                }),
            },
            Tool {
                name: "browser__close_tab".to_string(),
                description: "Close a tab".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "tab_index": { "type": "integer", "description": "Tab index (default: active)" }
                    },
                    "required": ["session_id"]
                }),
            },
            Tool {
                name: "browser__list_tabs".to_string(),
                description: "List all tabs".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" }
                    },
                    "required": ["session_id"]
                }),
            },
            Tool {
                name: "browser__get_console".to_string(),
                description: "Get console messages".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "limit": { "type": "integer", "description": "Max messages" }
                    },
                    "required": ["session_id"]
                }),
            },
            Tool {
                name: "browser__get_network".to_string(),
                description: "Get network events".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "session_id": { "type": "string", "description": "Session ID" },
                        "filter": { "type": "string", "description": "URL filter" },
                        "limit": { "type": "integer", "description": "Max events" }
                    },
                    "required": ["session_id"]
                }),
            },
        ]
    }

    fn config_schema(&self) -> PluginConfigSchema {
        PluginConfigSchema {
            schema: json!({
                "type": "object",
                "properties": {
                    "default_engine": { "type": "string", "enum": ["headlesschrome", "webdriver"], "default": "headlesschrome" },
                    "headless": { "type": "boolean", "default": true },
                    "max_sessions": { "type": "integer", "default": 10 },
                    "session_timeout_ms": { "type": "integer", "default": 300000 },
                    "default_timeout_ms": { "type": "integer", "default": 30000 },
                    "download_path": { "type": "string" },
                    "proxy": { "type": "string" }
                }
            }),
            defaults: Some(json!({
                "default_engine": "headlesschrome",
                "headless": true,
                "max_sessions": 10,
                "session_timeout_ms": 300000,
                "default_timeout_ms": 30000
            })),
        }
    }

    async fn initialize(&mut self, config: serde_json::Value) -> PluginResult<()> {
        self.config = serde_json::from_value(config).unwrap_or_default();

        // Initialize session manager (lazy - browser launches on first use)
        info!("Browser plugin initialized (headless: {})", self.config.headless);
        Ok(())
    }

    async fn handle(&self, call: CallToolRequestParam) -> PluginResult<CallToolResult> {
        // Need mutable access for session manager - use a workaround
        // In practice, would use Arc<Mutex<>> for session manager
        Err(PluginError::ExecutionFailed("Browser plugin requires mutable access - use the session manager directly".to_string()))
    }
}

/// Factory function to create the plugin
pub fn create_browser_plugin(config: BrowserPluginConfig) -> Arc<dyn OpenBotPlugin> {
    Arc::new(BrowserPlugin::new(config))
}

// Note: The actual tool handling requires mutable access to the session manager.
// In practice, you'd wrap the session manager in Arc<Mutex<>> and pass it to handlers.
// This is a simplified version - the full implementation would use:
// async fn handle(&self, call: CallToolRequestParam, manager: Arc<Mutex<BrowserSessionManager>>) -> PluginResult<CallToolResult>

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_browser_plugin_creation() {
        let config = BrowserPluginConfig::default();
        let plugin = create_browser_plugin(config);
        assert_eq!(plugin.name(), "browser");
    }
}