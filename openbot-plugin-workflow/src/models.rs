use openbot_plugin_api::{PluginError, PluginResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use uuid::Uuid;
use daggy::{Dag, Walker};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Task definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub name: String,
    pub plugin: String,
    pub tool: String,
    pub arguments: serde_json::Value,
    pub depends_on: Vec<String>,
    pub retry_policy: Option<RetryPolicy>,
    pub timeout_ms: Option<u64>,
    pub condition: Option<String>, // JavaScript expression for conditional execution
    pub variables: HashMap<String, serde_json::Value>,
}

impl Task {
    pub fn new(id: String, name: String, plugin: String, tool: String, arguments: serde_json::Value) -> Self {
        Self {
            id,
            name,
            plugin,
            tool,
            arguments,
            depends_on: vec![],
            retry_policy: None,
            timeout_ms: None,
            condition: None,
            variables: HashMap::new(),
        }
    }
}

/// Retry policy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub delay_ms: u64,
    pub backoff_multiplier: f64,
    pub max_delay_ms: u64,
    pub retry_on: Vec<String>, // Error patterns to retry on
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            delay_ms: 1000,
            backoff_multiplier: 2.0,
            max_delay_ms: 60000,
            retry_on: vec!["timeout", "network", "rate_limit"],
        }
    }
}

/// Workflow/DAG definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub tasks: Vec<Task>,
    pub variables: HashMap<String, serde_json::Value>,
    pub schedule: Option<ScheduleConfig>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Workflow {
    pub fn new(name: String, description: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            description,
            version: "1.0.0".to_string(),
            tasks: vec![],
            variables: HashMap::new(),
            schedule: None,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn add_task(&mut self, task: Task) {
        self.tasks.push(task);
        self.updated_at = Utc::now();
    }

    pub fn validate(&self) -> PluginResult<()> {
        // Check for duplicate task IDs
        let mut seen = std::collections::HashSet::new();
        for task in &self.tasks {
            if !seen.insert(&task.id) {
                return Err(PluginError::ExecutionFailed(format!("Duplicate task ID: {}", task.id)));
            }
        }

        // Check dependencies exist
        let task_ids: std::collections::HashSet<_> = self.tasks.iter().map(|t| &t.id).collect();
        for task in &self.tasks {
            for dep in &task.depends_on {
                if !task_ids.contains(dep) {
                    return Err(PluginError::ExecutionFailed(format!(
                        "Task {} depends on non-existent task: {}",
                        task.id, dep
                    )));
                }
            }
        }

        // Check for cycles (would need DAG validation)
        Ok(())
    }

    pub fn to_dag(&self) -> PluginResult<Dag<Task, ()>> {
        let mut dag = Dag::new();
        let mut node_indices = HashMap::new();

        // Add nodes
        for task in &self.tasks {
            let idx = dag.add_node(task.clone());
            node_indices.insert(task.id.clone(), idx);
        }

        // Add edges
        for task in &self.tasks {
            let from = node_indices[&task.id];
            for dep in &task.depends_on {
                let to = node_indices[dep];
                dag.add_edge(to, from, ()).map_err(|e| {
                    PluginError::ExecutionFailed(format!("Failed to add edge: {:?}", e))
                })?;
            }
        }

        Ok(dag)
    }
}

/// Schedule configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleConfig {
    pub cron: String,
    pub timezone: Option<String>,
    pub enabled: bool,
    pub max_catchup: u32,
}

/// Execution status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
    Skipped,
}

/// Task execution record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskExecution {
    pub task_id: String,
    pub workflow_execution_id: String,
    pub status: ExecutionStatus,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub attempt: u32,
    pub input: serde_json::Value,
    pub output: Option<serde_json::Value>,
    pub error: Option<String>,
    pub retry_count: u32,
}

/// Workflow execution record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowExecution {
    pub id: String,
    pub workflow_id: String,
    pub workflow_name: String,
    pub status: ExecutionStatus,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub trigger: ExecutionTrigger,
    pub variables: HashMap<String, serde_json::Value>,
    pub task_executions: Vec<TaskExecution>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum ExecutionTrigger {
    Manual,
    Schedule,
    Webhook { payload: serde_json::Value },
    Api { caller: String },
}

/// Plugin configuration
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct WorkflowPluginConfig {
    pub max_concurrent_workflows: usize,
    pub max_concurrent_tasks: usize,
    pub default_timeout_ms: u64,
    pub database_url: String,
    pub enable_scheduler: bool,
    pub history_retention_days: u32,
}

/// Tool argument structures
#[derive(Debug, Deserialize)]
pub struct RunWorkflowArgs {
    pub workflow_id: Option<String>,
    pub workflow_definition: Option<Workflow>,
    pub variables: Option<HashMap<String, serde_json::Value>>,
    pub trigger: Option<ExecutionTrigger>,
}

#[derive(Debug, Deserialize)]
pub struct ScheduleWorkflowArgs {
    pub workflow_id: String,
    pub cron: String,
    pub timezone: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct CancelWorkflowArgs {
    pub execution_id: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GetWorkflowStatusArgs {
    pub execution_id: String,
}

#[derive(Debug, Deserialize)]
pub struct ListWorkflowsArgs {
    pub status: Option<ExecutionStatus>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct GetWorkflowLogsArgs {
    pub execution_id: String,
    pub task_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct RetryFailedArgs {
    pub execution_id: String,
    pub task_ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateWorkflowArgs {
    pub name: String,
    pub description: String,
    pub tasks: Vec<Task>,
    pub variables: Option<HashMap<String, serde_json::Value>>,
    pub schedule: Option<ScheduleConfig>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateWorkflowArgs {
    pub workflow_id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub tasks: Option<Vec<Task>>,
    pub variables: Option<HashMap<String, serde_json::Value>>,
    pub schedule: Option<ScheduleConfig>,
}

#[derive(Debug, Deserialize)]
pub struct DeleteWorkflowArgs {
    pub workflow_id: String,
}