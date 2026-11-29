use openbot_plugin_api::{OpenBotPlugin, PluginMetadata, PluginConfigSchema, PluginResult, CallToolRequestParam, CallToolResult, PluginError, registry::PluginRegistry};
use rmcp::model::Tool;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use std::collections::HashMap;
use async_trait::async_trait;
use tracing::{info, debug};

mod models;
mod engine;
mod tools;

use models::*;
use engine::WorkflowEngine;
use tools::*;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WorkflowPluginConfig {
    pub max_concurrent_workflows: usize,
    pub max_concurrent_tasks: usize,
    pub default_timeout_ms: u64,
    pub database_url: String,
    pub enable_scheduler: bool,
    pub history_retention_days: u32,
}

impl Default for WorkflowPluginConfig {
    fn default() -> Self {
        Self {
            max_concurrent_workflows: 4,
            max_concurrent_tasks: 10,
            default_timeout_ms: 300000, // 5 minutes
            database_url: "sqlite:workflows.db".to_string(),
            enable_scheduler: true,
            history_retention_days: 30,
        }
    }
}

pub struct WorkflowPlugin {
    config: WorkflowPluginConfig,
    engine: Option<WorkflowEngine>,
}

impl WorkflowPlugin {
    pub fn new(config: WorkflowPluginConfig) -> Self {
        Self {
            config,
            engine: None,
        }
    }

    async fn get_engine(&mut self, registry: Arc<PluginRegistry>) -> PluginResult<&WorkflowEngine> {
        if self.engine.is_none() {
            self.engine = Some(WorkflowEngine::new(self.config.clone(), registry).await?);
            if self.config.enable_scheduler {
                self.engine.as_ref().unwrap().start_scheduler().await?;
            }
        }
        Ok(self.engine.as_ref().unwrap())
    }
}

#[async_trait]
impl OpenBotPlugin for WorkflowPlugin {
    fn name(&self) -> &'static str {
        "workflow"
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "workflow".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            description: "Workflow/DAG orchestration: run, schedule, cancel, monitor, retry pipelines".to_string(),
            author: Some("OpenBot".to_string()),
            homepage: Some("https://github.com/z1bfrr/Openbot-claude-skill".to_string()),
        }
    }

    fn tools(&self) -> Vec<Tool> {
        vec![
            Tool {
                name: "workflow__run".to_string(),
                description: "Run a workflow".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "workflow_id": { "type": "string", "description": "Existing workflow ID" },
                        "workflow_definition": { "type": "object", "description": "Inline workflow definition" },
                        "variables": { "type": "object", "description": "Input variables" },
                        "trigger": { "type": "object", "description": "Execution trigger" }
                    }
                }),
            },
            Tool {
                name: "workflow__schedule".to_string(),
                description: "Schedule a workflow with cron".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "workflow_id": { "type": "string", "description": "Workflow ID" },
                        "cron": { "type": "string", "description": "Cron expression" },
                        "timezone": { "type": "string", "description": "Timezone (default: UTC)" },
                        "enabled": { "type": "boolean", "default": true }
                    },
                    "required": ["workflow_id", "cron"]
                }),
            },
            Tool {
                name: "workflow__cancel".to_string(),
                description: "Cancel a running workflow".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "execution_id": { "type": "string", "description": "Execution ID to cancel" },
                        "reason": { "type": "string", "description": "Cancellation reason" }
                    },
                    "required": ["execution_id"]
                }),
            },
            Tool {
                name: "workflow__status".to_string(),
                description: "Get workflow execution status".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "execution_id": { "type": "string", "description": "Execution ID" }
                    },
                    "required": ["execution_id"]
                }),
            },
            Tool {
                name: "workflow__list".to_string(),
                description: "List workflow executions".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "status": { "type": "string", "enum": ["pending", "running", "completed", "failed", "cancelled", "skipped"] },
                        "limit": { "type": "integer", "default": 50 },
                        "offset": { "type": "integer", "default": 0 }
                    }
                }),
            },
            Tool {
                name: "workflow__logs".to_string(),
                description: "Get workflow execution logs".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "execution_id": { "type": "string", "description": "Execution ID" },
                        "task_id": { "type": "string", "description": "Filter by task ID" },
                        "limit": { "type": "integer", "default": 100 }
                    },
                    "required": ["execution_id"]
                }),
            },
            Tool {
                name: "workflow__retry_failed".to_string(),
                description: "Retry failed tasks in a workflow".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "execution_id": { "type": "string", "description": "Execution ID" },
                        "task_ids": { "type": "array", "items": { "type": "string" }, "description": "Specific task IDs to retry" }
                    },
                    "required": ["execution_id"]
                }),
            },
            Tool {
                name: "workflow__create".to_string(),
                description: "Create a new workflow".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Workflow name" },
                        "description": { "type": "string", "description": "Workflow description" },
                        "tasks": { "type": "array", "items": { "type": "object" }, "description": "Task definitions" },
                        "variables": { "type": "object", "description": "Default variables" },
                        "schedule": { "type": "object", "description": "Schedule config" }
                    },
                    "required": ["name", "description", "tasks"]
                }),
            },
            Tool {
                name: "workflow__update".to_string(),
                description: "Update an existing workflow".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "workflow_id": { "type": "string", "description": "Workflow ID" },
                        "name": { "type": "string" },
                        "description": { "type": "string" },
                        "tasks": { "type": "array", "items": { "type": "object" } },
                        "variables": { "type": "object" },
                        "schedule": { "type": "object" }
                    },
                    "required": ["workflow_id"]
                }),
            },
            Tool {
                name: "workflow__delete".to_string(),
                description: "Delete a workflow".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "workflow_id": { "type": "string", "description": "Workflow ID" }
                    },
                    "required": ["workflow_id"]
                }),
            },
        ]
    }

    fn config_schema(&self) -> PluginConfigSchema {
        PluginConfigSchema {
            schema: json!({
                "type": "object",
                "properties": {
                    "max_concurrent_workflows": { "type": "integer", "default": 4 },
                    "max_concurrent_tasks": { "type": "integer", "default": 10 },
                    "default_timeout_ms": { "type": "integer", "default": 300000 },
                    "database_url": { "type": "string", "default": "sqlite:workflows.db" },
                    "enable_scheduler": { "type": "boolean", "default": true },
                    "history_retention_days": { "type": "integer", "default": 30 }
                }
            }),
            defaults: Some(json!({
                "max_concurrent_workflows": 4,
                "max_concurrent_tasks": 10,
                "default_timeout_ms": 300000,
                "database_url": "sqlite:workflows.db",
                "enable_scheduler": true,
                "history_retention_days": 30
            })),
        }
    }

    async fn initialize(&mut self, config: serde_json::Value) -> PluginResult<()> {
        self.config = serde_json::from_value(config).unwrap_or_default();
        info!("Workflow plugin initialized");
        Ok(())
    }

    async fn handle(&self, call: CallToolRequestParam) -> PluginResult<CallToolResult> {
        // The engine requires the plugin registry which is available at initialization
        // In practice, this would be handled via a shared engine instance
        Err(PluginError::ExecutionFailed("Workflow plugin requires engine initialization with registry".to_string()))
    }
}

/// Factory function to create the plugin
pub fn create_workflow_plugin(config: WorkflowPluginConfig) -> Arc<dyn OpenBotPlugin> {
    Arc::new(WorkflowPlugin::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_workflow_plugin_creation() {
        let config = WorkflowPluginConfig::default();
        let plugin = create_workflow_plugin(config);
        assert_eq!(plugin.name(), "workflow");
    }
}