use crate::models::*;
use crate::engine::WorkflowEngine;
use openbot_plugin_api::{PluginError, PluginResult, CallToolResult};
use rmcp::model::Content;
use serde_json::json;
use std::sync::Arc;
use tracing::{info, debug};

/// Tool: Run a workflow
pub async fn run_workflow(
    args: RunWorkflowArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    let execution = engine.run_workflow(args).await?;

    Ok(CallToolResult {
        content: vec![Content::text(format!(
            "▶️ Workflow started:\n  Execution ID: {}\n  Workflow: {}\n  Status: {:?}",
            execution.id, execution.workflow_name, execution.status
        ))],
        is_error: Some(false),
    })
}

/// Tool: Schedule a workflow
pub async fn schedule_workflow(
    args: ScheduleWorkflowArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    engine.schedule_workflow(&args.workflow_id, &args.cron, args.timezone.as_deref()).await?;

    Ok(CallToolResult {
        content: vec![Content::text(format!(
            "⏰ Workflow scheduled:\n  Workflow ID: {}\n  Cron: {}\n  Timezone: {}\n  Enabled: {}",
            args.workflow_id, args.cron, args.timezone.unwrap_or("UTC".to_string()), args.enabled
        ))],
        is_error: Some(false),
    })
}

/// Tool: Cancel a workflow execution
pub async fn cancel_workflow(
    args: CancelWorkflowArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    engine.cancel_execution(&args.execution_id, args.reason).await?;

    Ok(CallToolResult {
        content: vec![Content::text(format!("⏹️ Workflow execution cancelled: {}", args.execution_id))],
        is_error: Some(false),
    })
}

/// Tool: Get workflow execution status
pub async fn get_workflow_status(
    args: GetWorkflowStatusArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    // Get from running executions first
    let running = engine.running_executions.read().await;
    if let Some(exec) = running.get(&args.execution_id) {
        return Ok(CallToolResult {
            content: vec![Content::text(format!(
                "📊 Workflow Status (running):\n{}",
                serde_json::to_string_pretty(exec).unwrap()
            ))],
            is_error: Some(false),
        });
    }
    drop(running);

    // Query database
    let row = sqlx::query("SELECT * FROM workflow_executions WHERE id = ?")
        .bind(&args.execution_id)
        .fetch_optional(&engine.pool).await
        .map_err(|e| PluginError::ExecutionFailed(format!("Query failed: {}", e)))?;

    let execution = row.ok_or_else(|| PluginError::ExecutionFailed("Execution not found".to_string()))?;

    let exec = WorkflowExecution {
        id: execution.get("id"),
        workflow_id: execution.get("workflow_id"),
        workflow_name: execution.get("workflow_name"),
        status: match execution.get::<String, _>("status").as_str() {
            "pending" => ExecutionStatus::Pending,
            "running" => ExecutionStatus::Running,
            "completed" => ExecutionStatus::Completed,
            "failed" => ExecutionStatus::Failed,
            "cancelled" => ExecutionStatus::Cancelled,
            "skipped" => ExecutionStatus::Skipped,
            _ => ExecutionStatus::Pending,
        },
        started_at: execution.get("started_at"),
        completed_at: execution.get("completed_at"),
        trigger: serde_json::from_str(&execution.get::<String, _>("trigger")).unwrap_or(ExecutionTrigger::Manual),
        variables: serde_json::from_str(&execution.get::<String, _>("variables")).unwrap_or_default(),
        task_executions: vec![],
        error: execution.get("error"),
    };

    Ok(CallToolResult {
        content: vec![Content::text(format!("📊 Workflow Status:\n{}", serde_json::to_string_pretty(&exec).unwrap()))],
        is_error: Some(false),
    })
}

/// Tool: List workflow executions
pub async fn list_workflows(
    args: ListWorkflowsArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    let executions = engine.list_executions(args.status, args.limit, args.offset).await?;

    let output = if executions.is_empty() {
        "📭 No workflow executions found".to_string()
    } else {
        format!("📋 Workflow Executions ({}):\n{}", executions.len(),
            executions.iter().map(|e| {
                format!("  {} | {} | {:?} | {} | {}",
                    &e.id[..8], e.workflow_name, e.status, e.started_at.format("%Y-%m-%d %H:%M:%S"),
                    e.completed_at.map(|c| c.format("%H:%M:%S").to_string()).unwrap_or_else(|| "running".to_string())
                )
            }).collect::<Vec<_>>().join("\n"))
    };

    Ok(CallToolResult {
        content: vec![Content::text(output)],
        is_error: Some(false),
    })
}

/// Tool: Get workflow logs
pub async fn get_workflow_logs(
    args: GetWorkflowLogsArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    let mut query = "SELECT * FROM task_executions WHERE workflow_execution_id = ?".to_string();
    let mut args_vec = vec![args.execution_id.clone()];

    if let Some(task_id) = args.task_id {
        query.push_str(" AND task_id = ?");
        args_vec.push(task_id);
    }

    query.push_str(" ORDER BY started_at DESC");

    if let Some(limit) = args.limit {
        query.push_str(" LIMIT ?");
        args_vec.push(limit.to_string());
    }

    let mut q = sqlx::query(&query);
    for arg in args_vec {
        q = q.bind(arg);
    }

    let rows = q.fetch_all(&engine.pool).await
        .map_err(|e| PluginError::ExecutionFailed(format!("Query failed: {}", e)))?;

    let logs: Vec<String> = rows.into_iter().map(|row| {
        let task_id: String = row.get("task_id");
        let status: String = row.get("status");
        let started: Option<chrono::DateTime<Utc>> = row.get("started_at");
        let completed: Option<chrono::DateTime<Utc>> = row.get("completed_at");
        let error: Option<String> = row.get("error");
        let retry_count: i64 = row.get("retry_count");

        format!(
            "  [{}] {} | {} | retries: {} | {}",
            status.to_uppercase(),
            task_id,
            started.map(|s| s.format("%H:%M:%S").to_string()).unwrap_or("-".to_string()),
            retry_count,
            error.unwrap_or_default()
        )
    }).collect();

    let output = if logs.is_empty() {
        "📭 No task executions found".to_string()
    } else {
        format!("📋 Task Logs:\n{}", logs.join("\n"))
    };

    Ok(CallToolResult {
        content: vec![Content::text(output)],
        is_error: Some(false),
    })
}

/// Tool: Retry failed tasks
pub async fn retry_failed(
    args: RetryFailedArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    engine.retry_failed(&args.execution_id, args.task_ids).await?;

    Ok(CallToolResult {
        content: vec![Content::text(format!("🔄 Retrying failed tasks for execution: {}", args.execution_id))],
        is_error: Some(false),
    })
}

/// Tool: Create a workflow
pub async fn create_workflow(
    args: CreateWorkflowArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    let workflow = engine.create_workflow(args).await?;

    Ok(CallToolResult {
        content: vec![Content::text(format!(
            "✅ Workflow created:\n  ID: {}\n  Name: {}\n  Tasks: {}",
            workflow.id, workflow.name, workflow.tasks.len()
        ))],
        is_error: Some(false),
    })
}

/// Tool: Update a workflow
pub async fn update_workflow(
    args: UpdateWorkflowArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    // Get existing workflow
    let mut workflow = engine.get_workflow(&args.workflow_id).await?;

    if let Some(name) = args.name {
        workflow.name = name;
    }
    if let Some(description) = args.description {
        workflow.description = description;
    }
    if let Some(tasks) = args.tasks {
        workflow.tasks = tasks;
    }
    if let Some(variables) = args.variables {
        workflow.variables = variables;
    }
    if let Some(schedule) = args.schedule {
        workflow.schedule = Some(schedule);
    }

    workflow.validate()?;
    workflow.updated_at = Utc::now();

    // Update in database
    let workflow_json = serde_json::to_value(&workflow)
        .map_err(|e| PluginError::ExecutionFailed(format!("Serialization failed: {}", e)))?;

    sqlx::query(
        "UPDATE workflows SET name = ?, description = ?, version = ?, definition = ?, updated_at = ? WHERE id = ?"
    )
    .bind(&workflow.name)
    .bind(&workflow.description)
    .bind(&workflow.version)
    .bind(&workflow_json)
    .bind(workflow.updated_at)
    .bind(&workflow.id)
    .execute(&engine.pool).await
    .map_err(|e| PluginError::ExecutionFailed(format!("Update failed: {}", e)))?;

    // Reschedule if needed
    if let Some(schedule) = &workflow.schedule {
        if schedule.enabled {
            engine.schedule_workflow(&workflow.id, &schedule.cron, schedule.timezone.as_deref()).await?;
        }
    }

    Ok(CallToolResult {
        content: vec![Content::text(format!("✅ Workflow updated: {}", workflow.id))],
        is_error: Some(false),
    })
}

/// Tool: Delete a workflow
pub async fn delete_workflow(
    args: DeleteWorkflowArgs,
    engine: &WorkflowEngine,
) -> PluginResult<CallToolResult> {
    sqlx::query("DELETE FROM workflows WHERE id = ?")
        .bind(&args.workflow_id)
        .execute(&engine.pool).await
        .map_err(|e| PluginError::ExecutionFailed(format!("Delete failed: {}", e)))?;

    Ok(CallToolResult {
        content: vec![Content::text(format!("🗑️ Workflow deleted: {}", args.workflow_id))],
        is_error: Some(false),
    })
}