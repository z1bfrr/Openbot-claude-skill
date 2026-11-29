use async_trait::async_trait;
use rmcp::model::{Tool, CallToolRequestParam, CallToolResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// Error types for plugin operations
#[derive(Debug, Error)]
pub enum PluginError {
    #[error("Tool not found: {0}")]
    ToolNotFound(String),
    #[error("Invalid arguments: {0}")]
    InvalidArguments(String),
    #[error("Execution failed: {0}")]
    ExecutionFailed(String),
    #[error("Configuration error: {0}")]
    ConfigError(String),
}

/// Result type for plugin operations
pub type PluginResult<T> = Result<T, PluginError>;

/// Metadata about a plugin
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetadata {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: Option<String>,
    pub homepage: Option<String>,
}

/// Configuration schema for a plugin (JSON Schema)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfigSchema {
    pub schema: Value,
    pub defaults: Option<Value>,
}

/// Trait that all OpenBot plugins must implement
#[async_trait]
pub trait OpenBotPlugin: Send + Sync + 'static {
    /// Unique plugin name (used for namespacing tools)
    fn name(&self) -> &'static str;

    /// Plugin metadata
    fn metadata(&self) -> PluginMetadata;

    /// List of tools this plugin provides
    fn tools(&self) -> Vec<Tool>;

    /// JSON Schema for plugin configuration
    fn config_schema(&self) -> PluginConfigSchema {
        PluginConfigSchema {
            schema: serde_json::json!({ "type": "object", "properties": {} }),
            defaults: None,
        }
    }

    /// Initialize plugin with configuration
    async fn initialize(&mut self, config: Value) -> PluginResult<()> {
        let _ = config;
        Ok(())
    }

    /// Handle a tool call
    async fn handle(&self, call: CallToolRequestParam) -> PluginResult<CallToolResult>;

    /// Shutdown plugin gracefully
    async fn shutdown(&mut self) -> PluginResult<()> {
        Ok(())
    }
}

/// Registry for managing plugins
pub mod registry {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use parking_lot::RwLock;

    pub struct PluginRegistry {
        plugins: RwLock<HashMap<String, Arc<dyn OpenBotPlugin>>>,
        configs: RwLock<HashMap<String, Value>>,
    }

    impl PluginRegistry {
        pub fn new() -> Self {
            Self {
                plugins: RwLock::new(HashMap::new()),
                configs: RwLock::new(HashMap::new()),
            }
        }

        pub fn register(&self, plugin: Arc<dyn OpenBotPlugin>, config: Value) {
            let name = plugin.name().to_string();
            self.plugins.write().insert(name.clone(), plugin);
            self.configs.write().insert(name, config);
        }

        pub fn get(&self, name: &str) -> Option<Arc<dyn OpenBotPlugin>> {
            self.plugins.read().get(name).cloned()
        }

        pub fn all_plugins(&self) -> Vec<Arc<dyn OpenBotPlugin>> {
            self.plugins.read().values().cloned().collect()
        }

        pub fn all_tools(&self) -> Vec<Tool> {
            self.plugins
                .read()
                .values()
                .flat_map(|p| p.tools())
                .collect()
        }

        pub fn get_config(&self, name: &str) -> Option<Value> {
            self.configs.read().get(name).cloned()
        }
    }

    impl Default for PluginRegistry {
        fn default() -> Self {
            Self::new()
        }
    }
}