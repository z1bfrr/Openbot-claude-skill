use openbot_plugin_api::{OpenBotPlugin, PluginMetadata, PluginConfigSchema, PluginResult, CallToolRequestParam, CallToolResult, PluginError, registry::PluginRegistry};
use rmcp::model::Tool;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use async_trait::async_trait;
use tracing::{info, debug};

mod tools;
use tools::*;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CodePluginConfig {
    pub workspace_path: Option<String>,
    pub default_package: Option<String>,
}

impl Default for CodePluginConfig {
    fn default() -> Self {
        Self {
            workspace_path: None,
            default_package: None,
        }
    }
}

pub struct CodePlugin {
    config: CodePluginConfig,
    workspace_path: PathBuf,
}

impl CodePlugin {
    pub fn new(config: CodePluginConfig, workspace_path: PathBuf) -> Self {
        Self { config, workspace_path }
    }

    fn resolve_workspace(&self) -> PathBuf {
        self.config.workspace_path
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.workspace_path.clone())
    }
}

#[async_trait]
impl OpenBotPlugin for CodePlugin {
    fn name(&self) -> &'static str {
        "code"
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "code".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            description: "Code automation: cargo, git, lint, test, format".to_string(),
            author: Some("OpenBot".to_string()),
            homepage: Some("https://github.com/z1bfrr/Openbot-claude-skill".to_string()),
        }
    }

    fn tools(&self) -> Vec<Tool> {
        vec![
            Tool {
                name: "code__cargo_check".to_string(),
                description: "Run cargo check on workspace or package".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "package": { "type": "string", "description": "Specific package to check" },
                        "workspace": { "type": "boolean", "default": true, "description": "Check entire workspace" },
                        "all_targets": { "type": "boolean", "default": false, "description": "Check all targets" }
                    }
                }),
            },
            Tool {
                name: "code__cargo_test".to_string(),
                description: "Run cargo test".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "package": { "type": "string", "description": "Specific package to test" },
                        "test": { "type": "string", "description": "Specific test to run" },
                        "workspace": { "type": "boolean", "default": true },
                        "no_run": { "type": "boolean", "default": false },
                        "lib": { "type": "boolean", "default": false },
                        "bins": { "type": "boolean", "default": false },
                        "examples": { "type": "boolean", "default": false }
                    }
                }),
            },
            Tool {
                name: "code__cargo_fmt".to_string(),
                description: "Run cargo fmt (check or format)".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "check": { "type": "boolean", "default": true, "description": "Only check formatting" },
                        "package": { "type": "string", "description": "Specific package to format" }
                    }
                }),
            },
            Tool {
                name: "code__cargo_clippy".to_string(),
                description: "Run cargo clippy with warnings as errors".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "package": { "type": "string" },
                        "workspace": { "type": "boolean", "default": true },
                        "deny_warnings": { "type": "boolean", "default": true }
                    }
                }),
            },
            Tool {
                name: "code__lint_all".to_string(),
                description: "Run full lint suite: fmt + clippy + check".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "package": { "type": "string" }
                    }
                }),
            },
            Tool {
                name: "code__git_status".to_string(),
                description: "Show git status".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Path to repo (default: workspace)" }
                    }
                }),
            },
            Tool {
                name: "code__git_diff".to_string(),
                description: "Show git diff".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "file": { "type": "string", "description": "Specific file to diff" },
                        "staged": { "type": "boolean", "default": false, "description": "Show staged changes" }
                    }
                }),
            },
            Tool {
                name: "code__git_commit".to_string(),
                description: "Create a git commit".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "message": { "type": "string", "description": "Commit message" },
                        "add_all": { "type": "boolean", "default": true },
                        "signoff": { "type": "boolean", "default": false }
                    },
                    "required": ["message"]
                }),
            },
        ]
    }

    fn config_schema(&self) -> PluginConfigSchema {
        PluginConfigSchema {
            schema: json!({
                "type": "object",
                "properties": {
                    "workspace_path": { "type": "string", "description": "Path to workspace root" },
                    "default_package": { "type": "string", "description": "Default package for commands" }
                }
            }),
            defaults: Some(json!({
                "workspace_path": ".",
                "default_package": null
            })),
        }
    }

    async fn initialize(&mut self, config: serde_json::Value) -> PluginResult<()> {
        self.config = serde_json::from_value(config).unwrap_or_default();
        info!("Code plugin initialized with workspace: {}", self.resolve_workspace().display());
        Ok(())
    }

    async fn handle(&self, call: CallToolRequestParam) -> PluginResult<CallToolResult> {
        let workspace = self.resolve_workspace();
        debug!("Code plugin handling: {} with workspace: {}", call.name, workspace.display());

        match call.name.as_str() {
            "code__cargo_check" => {
                let args: CargoCheckArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                cargo_check(args, &workspace).await
            }
            "code__cargo_test" => {
                let args: CargoTestArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                cargo_test(args, &workspace).await
            }
            "code__cargo_fmt" => {
                let args: CargoFmtArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                cargo_fmt(args, &workspace).await
            }
            "code__cargo_clippy" => {
                let args: CargoClippyArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                cargo_clippy(args, &workspace).await
            }
            "code__lint_all" => {
                let args: LintAllArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                lint_all(args, &workspace).await
            }
            "code__git_status" => {
                let args: GitStatusArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                git_status(args, &workspace).await
            }
            "code__git_diff" => {
                let args: GitDiffArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                git_diff(args, &workspace).await
            }
            "code__git_commit" => {
                let args: GitCommitArgs = serde_json::from_value(call.arguments.unwrap_or_default())
                    .map_err(|e| PluginError::InvalidArguments(e.to_string()))?;
                git_commit(args, &workspace).await
            }
            _ => Err(PluginError::ToolNotFound(call.name)),
        }
    }
}

/// Factory function to create the plugin
pub fn create_code_plugin(workspace_path: PathBuf) -> Arc<dyn OpenBotPlugin> {
    Arc::new(CodePlugin::new(CodePluginConfig::default(), workspace_path))
}