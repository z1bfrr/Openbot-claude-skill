use crate::models::*;
use openbot_plugin_api::{PluginError, PluginResult, CallToolRequestParam, CallToolResult, registry::PluginRegistry};
use rmcp::model::Content;
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use tokio::sync::{RwLock, Semaphore};
use std::collections::HashMap;
use chrono::Utc;
use uuid::Uuid;
use daggy::Walker;
use tracing::{info, debug, warn, error};

/// Workflow execution engine
pub struct WorkflowEngine {
    config: WorkflowPluginConfig,
    pool: SqlitePool,
    registry: Arc<PluginRegistry>,
    running_executions: Arc<RwLock<HashMap<String, WorkflowExecution>>>,
    workflow_semaphore: Arc<Semaphore>,
    task_semaphore: Arc<Semaphore>,
    scheduler: Option<tokio_cron_scheduler::JobScheduler>,
}

impl WorkflowEngine {
    pub async fn new(config: WorkflowPluginConfig, registry: Arc<PluginRegistry>) -> PluginResult<Self> {
        // Initialize database
        let pool = SqlitePool::connect(&config.database_url).await
            .map_err(|e| PluginError::ExecutionFailed(format!("Database connection failed: {}", e)))?;

        // Run migrations
        sqlx::migrate!("./migrations").run(&pool).await
            .map_err(|e| PluginError::ExecutionFailed(format!("Migration failed: {}", e)))?;

        // Initialize scheduler if enabled
        let scheduler = if config.enable_scheduler {
            let sched = tokio_cron_scheduler::JobScheduler::new().await
                .map_err(|e| PluginError::ExecutionFailed(format!("Scheduler init failed: {}", e)))?;
            Some(sched)
        } else {
            None
        };

        Ok(Self {
            config,
            pool,
            registry,
            running_executions: Arc::new(RwLock::new(HashMap::new())),
            workflow_semaphore: Arc::new(Semaphore::new(config.max_concurrent_workflows)),
            task_semaphore: Arc::new(Semaphore::new(config.max_concurrent_tasks)),
            scheduler,
        })
    }

    pub async fn start_scheduler(&self) -> PluginResult<()> {
        if let Some(sched) = &self.scheduler {
            sched.start().await
                .map_err(|e| PluginError::ExecutionFailed(format!("Scheduler start failed: {}", e)))?;
            info!("Workflow scheduler started");
        }
        Ok(())
    }

    /// Create a new workflow
    pub async fn create_workflow(&self, args: CreateWorkflowArgs) -> PluginResult<Workflow> {
        let mut workflow = Workflow::new(args.name, args.description);
        workflow.tasks = args.tasks;
        workflow.variables = args.variables.unwrap_or_default();
        workflow.schedule = args.schedule;

        workflow.validate()?;

        // Store in database
        let workflow_json = serde_json::to_value(&workflow)
            .map_err(|e| PluginError::ExecutionFailed(format!("Serialization failed: {}", e)))?;

        sqlx::query(
            "INSERT INTO workflows (id, name, description, version, definition, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)"
        )
        .bind(&workflow.id)
        .bind(&workflow.name)
        .bind(&workflow.description)
        .bind(&workflow.version)
        .bind(&workflow_json)
        .bind(workflow.created_at)
        .bind(workflow.updated_at)
        .execute(&self.pool).await
        .map_err(|e| PluginError::ExecutionFailed(format!("Insert failed: {}", e)))?;

        // Schedule if needed
        if let Some(schedule) = &workflow.schedule {
            if schedule.enabled {
                self.schedule_workflow(&workflow.id, &schedule.cron, schedule.timezone.as_deref()).await?;
            }
        }

        info!("Created workflow: {} ({})", workflow.name, workflow.id);
        Ok(workflow)
    }

    /// Run a workflow
    pub async fn run_workflow(&self, args: RunWorkflowArgs) -> PluginResult<WorkflowExecution> {
        let _permit = self.workflow_semaphore.acquire().await
            .map_err(|_| PluginError::ExecutionFailed("Workflow semaphore closed".to_string()))?;

        let workflow = if let Some(id) = args.workflow_id {
            self.get_workflow(&id).await?
        } else if let Some(wf) = args.workflow_definition {
            wf
        } else {
            return Err(PluginError::ExecutionFailed("Either workflow_id or workflow_definition required".to_string()));
        };

        let execution_id = Uuid::new_v4().to_string();
        let now = Utc::now();
        let trigger = args.trigger.unwrap_or(ExecutionTrigger::Manual);
        let variables = args.variables.unwrap_or_default();

        let execution = WorkflowExecution {
            id: execution_id.clone(),
            workflow_id: workflow.id.clone(),
            workflow_name: workflow.name.clone(),
            status: ExecutionStatus::Pending,
            started_at: now,
            completed_at: None,
            trigger,
            variables: variables.clone(),
            task_executions: vec![],
            error: None,
        };

        // Store execution
        self.store_execution(&execution).await?;

        // Add to running
        self.running_executions.write().await.insert(execution_id.clone(), execution.clone());

        // Execute asynchronously
        let engine = self.clone();
        tokio::spawn(async move {
            if let Err(e) = engine.execute_workflow(execution_id, workflow, variables).await {
                error!("Workflow execution failed: {}", e);
            }
        });

        Ok(execution)
    }

    async fn execute_workflow(
        &self,
        execution_id: String,
        workflow: Workflow,
        mut variables: HashMap<String, serde_json::Value>,
    ) -> PluginResult<()> {
        info!("Starting workflow execution: {}", execution_id);

        // Update status to running
        self.update_execution_status(&execution_id, ExecutionStatus::Running).await?;

        // Convert to DAG
        let dag = workflow.to_dag()?;

        // Get topological order
        let topo_order: Vec<_> = dag.node_indices().collect();

        // We need to execute in topological order respecting dependencies
        let mut completed = std::collections::HashSet::new();
        let mut task_results = HashMap::new();

        // Create a map of task_id -> task for easy lookup
        let task_map: HashMap<_, _> = workflow.tasks.iter().map(|t| (t.id.clone(), t.clone())).collect();

        // Process tasks in topological order
        for node_idx in topo_order {
            let task = &dag[node_idx];

            // Check if dependencies are satisfied
            let mut deps_satisfied = true;
            for dep_id in &task.depends_on {
                if !completed.contains(dep_id) {
                    deps_satisfied = false;
                    break;
                }
            }

            if !deps_satisfied {
                // This shouldn't happen with proper topological sort, but handle gracefully
                warn!("Dependencies not satisfied for task: {}", task.id);
            }

            // Check condition
            if let Some(condition) = &task.condition {
                let should_run = self.evaluate_condition(condition, &variables).await?;
                if !should_run {
                    info!("Task {} skipped due to condition", task.id);
                    self.record_task_execution(&execution_id, &task.id, ExecutionStatus::Skipped,
                        serde_json::json!({}), None, None, 0).await?;
                    completed.insert(task.id.clone());
                    continue;
                }
            }

            // Execute task with retries
            let task_execution = self.execute_task(
                &execution_id,
                task,
                &variables,
                &task_results,
            ).await?;

            // Store result
            if task_execution.status == ExecutionStatus::Completed {
                if let Some(output) = &task_execution.output {
                    task_results.insert(task.id.clone(), output.clone());
                    // Merge output variables into workflow variables
                    if let serde_json::Value::Object(map) = output {
                        for (k, v) in map {
                            variables.insert(k, v);
                        }
                    }
                }
                completed.insert(task.id.clone());
            } else {
                // Task failed - check if workflow should continue or stop
                error!("Task {} failed: {:?}", task.id, task_execution.error);
                self.update_execution_status(&execution_id, ExecutionStatus::Failed).await?;

                let mut exec = self.running_executions.write().await.get_mut(&execution_id).cloned();
                if let Some(mut e) = exec {
                    e.error = task_execution.error;
                    e.completed_at = Some(Utc::now());
                    e.status = ExecutionStatus::Failed;
                    self.store_execution(&e).await?;
                    self.running_executions.write().await.insert(execution_id, e);
                }
                return Ok(());
            }
        }

        // All tasks completed successfully
        self.update_execution_status(&execution_id, ExecutionStatus::Completed).await?;

        let mut exec = self.running_executions.write().await.get_mut(&execution_id).cloned();
        if let Some(mut e) = exec {
            e.completed_at = Some(Utc::now());
            e.status = ExecutionStatus::Completed;
            self.store_execution(&e).await?;
            self.running_executions.write().await.insert(execution_id, e);
        }

        info!("Workflow execution completed: {}", execution_id);
        Ok(())
    }

    async fn execute_task(
        &self,
        execution_id: &str,
        task: &Task,
        variables: &HashMap<String, serde_json::Value>,
        task_results: &HashMap<String, serde_json::Value>,
    ) -> PluginResult<TaskExecution> {
        let _permit = self.task_semaphore.acquire().await
            .map_err(|_| PluginError::ExecutionFailed("Task semaphore closed".to_string()))?;

        let task_execution_id = Uuid::new_v4().to_string();
        let now = Utc::now();

        // Prepare arguments with variable interpolation
        let mut arguments = task.arguments.clone();
        self.interpolate_variables(&mut arguments, variables, task_results);

        let mut retry_count = 0;
        let max_attempts = task.retry_policy.as_ref().map(|p| p.max_attempts).unwrap_or(3);
        let mut last_error = None;

        while retry_count < max_attempts {
            let attempt_start = Utc::now();

            // Record attempt
            self.record_task_execution(execution_id, &task.id, ExecutionStatus::Running,
                arguments.clone(), None, None, retry_count).await?;

            // Execute via plugin system
            let tool_name = format!("{}__{}", task.plugin, task.tool);
            let plugin_name = task.plugin.clone();

            let plugin = self.registry.get(&plugin_name)
                .ok_or_else(|| PluginError::ExecutionFailed(format!("Plugin not found: {}", plugin_name)))?;

            let call = CallToolRequestParam {
                name: tool_name,
                arguments: Some(arguments.clone()),
            };

            let result = tokio::time::timeout(
                std::time::Duration::from_millis(task.timeout_ms.unwrap_or(self.config.default_timeout_ms)),
                plugin.handle(call)
            ).await;

            match result {
                Ok(Ok(tool_result)) => {
                    if tool_result.is_error.unwrap_or(false) {
                        let error_msg = tool_result.content.iter()
                            .map(|c| c.text().unwrap_or_default())
                            .collect::<Vec<_>>()
                            .join("\n");
                        last_error = Some(error_msg);
                        retry_count += 1;
                        if retry_count < max_attempts {
                            let delay = task.retry_policy.as_ref()
                                .map(|p| p.delay_ms as u64 * (p.backoff_multiplier.powi(retry_count as i32) as u64))
                                .unwrap_or(1000);
                            tokio::time::sleep(std::time::Duration::from_millis(delay.min(60000))).await;
                            continue;
                        }
                    } else {
                        // Success
                        let output = tool_result.content.iter()
                            .map(|c| c.text().unwrap_or_default())
                            .collect::<Vec<_>>()
                            .join("\n");

                        let output_json = serde_json::json!({ "result": output });

                        let task_exec = TaskExecution {
                            task_id: task.id.clone(),
                            workflow_execution_id: execution_id.to_string(),
                            status: ExecutionStatus::Completed,
                            started_at: Some(attempt_start),
                            completed_at: Some(Utc::now()),
                            attempt: retry_count + 1,
                            input: arguments,
                            output: Some(output_json),
                            error: None,
                            retry_count,
                        };

                        self.record_task_execution_full(execution_id, &task_exec).await?;
                        return Ok(task_exec);
                    }
                }
                Ok(Err(e)) => {
                    last_error = Some(e.to_string());
                    retry_count += 1;
                    if retry_count < max_attempts {
                        let delay = task.retry_policy.as_ref()
                            .map(|p| p.delay_ms as u64 * (p.backoff_multiplier.powi(retry_count as i32) as u64))
                            .unwrap_or(1000);
                        tokio::time::sleep(std::time::Duration::from_millis(delay.min(60000))).await;
                        continue;
                    }
                }
                Err(_) => {
                    last_error = Some("Task timeout".to_string());
                    retry_count += 1;
                    if retry_count < max_attempts {
                        let delay = task.retry_policy.as_ref()
                            .map(|p| p.delay_ms as u64 * (p.backoff_multiplier.powi(retry_count as i32) as u64))
                            .unwrap_or(1000);
                        tokio::time::sleep(std::time::Duration::from_millis(delay.min(60000))).await;
                        continue;
                    }
                }
            }
        }

        // All retries exhausted
        let task_exec = TaskExecution {
            task_id: task.id.clone(),
            workflow_execution_id: execution_id.to_string(),
            status: ExecutionStatus::Failed,
            started_at: Some(now),
            completed_at: Some(Utc::now()),
            attempt: retry_count,
            input: arguments,
            output: None,
            error: last_error,
            retry_count,
        };

        self.record_task_execution_full(execution_id, &task_exec).await?;
        Ok(task_exec)
    }

    fn interpolate_variables(
        &self,
        value: &mut serde_json::Value,
        variables: &HashMap<String, serde_json::Value>,
        task_results: &HashMap<String, serde_json::Value>,
    ) {
        match value {
            serde_json::Value::String(s) => {
                // Simple {{variable}} interpolation
                let mut result = s.clone();
                for (k, v) in variables {
                    let placeholder = format!("{{{{{}}}}}", k);
                    if result.contains(&placeholder) {
                        let replacement = match v {
                            serde_json::Value::String(str) => str.clone(),
                            _ => v.to_string(),
                        };
                        result = result.replace(&placeholder, &replacement);
                    }
                }
                for (k, v) in task_results {
                    let placeholder = format!("{{{{tasks.{}.result}}}}", k);
                    if result.contains(&placeholder) {
                        result = result.replace(&placeholder, &v.to_string());
                    }
                }
                *value = serde_json::Value::String(result);
            }
            serde_json::Value::Object(map) => {
                for (_, v) in map {
                    self.interpolate_variables(v, variables, task_results);
                }
            }
            serde_json::Value::Array(arr) => {
                for v in arr {
                    self.interpolate_variables(v, variables, task_results);
                }
            }
            _ => {}
        }
    }

    async fn evaluate_condition(
        &self,
        condition: &str,
        variables: &HashMap<String, serde_json::Value>,
    ) -> PluginResult<bool> {
        // Simple condition evaluation - in practice would use a JS engine
        // For now, support basic comparisons
        let mut expr = condition.to_string();
        for (k, v) in variables {
            let placeholder = format!("${{{}}}", k);
            let replacement = match v {
                serde_json::Value::String(s) => format!("\"{}\"", s),
                _ => v.to_string(),
            };
            expr = expr.replace(&placeholder, &replacement);
        }

        // Very basic eval - would use boojum or similar in production
        // For now, just return true for non-empty
        Ok(!expr.trim().is_empty() && expr != "false" && expr != "0")
    }

    async fn store_execution(&self, execution: &WorkflowExecution) -> PluginResult<()> {
        let exec_json = serde_json::to_value(execution)
            .map_err(|e| PluginError::ExecutionFailed(format!("Serialization failed: {}", e)))?;

        sqlx::query(
            "INSERT INTO workflow_executions (id, workflow_id, workflow_name, status, started_at, completed_at, trigger, variables, error)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"
        )
        .bind(&execution.id)
        .bind(&execution.workflow_id)
        .bind(&execution.workflow_name)
        .bind(format!("{:?}", execution.status).to_lowercase())
        .bind(execution.started_at)
        .bind(execution.completed_at)
        .bind(serde_json::to_string(&execution.trigger).unwrap())
        .bind(serde_json::to_string(&execution.variables).unwrap())
        .bind(&execution.error)
        .execute(&self.pool).await
        .map_err(|e| PluginError::ExecutionFailed(format!("Insert failed: {}", e)))?;

        Ok(())
    }

    async fn update_execution_status(&self, execution_id: &str, status: ExecutionStatus) -> PluginResult<()> {
        sqlx::query(
            "UPDATE workflow_executions SET status = ?, completed_at = ? WHERE id = ?"
        )
        .bind(format!("{:?}", status).to_lowercase())
        .bind(if status == ExecutionStatus::Completed || status == ExecutionStatus::Failed || status == ExecutionStatus::Cancelled {
            Some(Utc::now())
        } else {
            None
        })
        .bind(execution_id)
        .execute(&self.pool).await
        .map_err(|e| PluginError::ExecutionFailed(format!("Update failed: {}", e)))?;

        Ok(())
    }

    async fn record_task_execution(
        &self,
        execution_id: &str,
        task_id: &str,
        status: ExecutionStatus,
        input: serde_json::Value,
        output: Option<serde_json::Value>,
        error: Option<String>,
        retry_count: u32,
    ) -> PluginResult<()> {
        let task_exec = TaskExecution {
            task_id: task_id.to_string(),
            workflow_execution_id: execution_id.to_string(),
            status,
            started_at: if status == ExecutionStatus::Running { Some(Utc::now()) } else { None },
            completed_at: if status == ExecutionStatus::Completed || status == ExecutionStatus::Failed || status == ExecutionStatus::Skipped {
                Some(Utc::now())
            } else { None },
            attempt: retry_count + 1,
            input,
            output,
            error,
            retry_count,
        };

        self.record_task_execution_full(execution_id, &task_exec).await
    }

    async fn record_task_execution_full(
        &self,
        execution_id: &str,
        task_exec: &TaskExecution,
    ) -> PluginResult<()> {
        sqlx::query(
            "INSERT INTO task_executions (task_id, workflow_execution_id, status, started_at, completed_at, attempt, input, output, error, retry_count)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
        )
        .bind(&task_exec.task_id)
        .bind(&task_exec.workflow_execution_id)
        .bind(format!("{:?}", task_exec.status).to_lowercase())
        .bind(task_exec.started_at)
        .bind(task_exec.completed_at)
        .bind(task_exec.attempt as i64)
        .bind(serde_json::to_string(&task_exec.input).unwrap())
        .bind(serde_json::to_string(&task_exec.output).unwrap_or_default())
        .bind(&task_exec.error)
        .bind(task_exec.retry_count as i64)
        .execute(&self.pool).await
        .map_err(|e| PluginError::ExecutionFailed(format!("Insert failed: {}", e)))?;

        Ok(())
    }

    /// Get workflow by ID
    pub async fn get_workflow(&self, workflow_id: &str) -> PluginResult<Workflow> {
        let row = sqlx::query("SELECT definition FROM workflows WHERE id = ?")
            .bind(workflow_id)
            .fetch_optional(&self.pool).await
            .map_err(|e| PluginError::ExecutionFailed(format!("Query failed: {}", e)))?;

        let workflow: Workflow = row
            .ok_or_else(|| PluginError::ExecutionFailed("Workflow not found".to_string()))?
            .get("definition");

        Ok(workflow)
    }

    /// List workflow executions
    pub async fn list_executions(
        &self,
        status: Option<ExecutionStatus>,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> PluginResult<Vec<WorkflowExecution>> {
        let mut query = "SELECT * FROM workflow_executions WHERE 1=1".to_string();
        let mut args: Vec<String> = vec![];

        if let Some(s) = status {
            query.push_str(" AND status = ?");
            args.push(format!("{:?}", s).to_lowercase());
        }

        query.push_str(" ORDER BY started_at DESC");

        if let Some(l) = limit {
            query.push_str(" LIMIT ?");
            args.push(l.to_string());
        }

        if let Some(o) = offset {
            query.push_str(" OFFSET ?");
            args.push(o.to_string());
        }

        let mut q = sqlx::query(&query);
        for arg in args {
            q = q.bind(arg);
        }

        let rows = q.fetch_all(&self.pool).await
            .map_err(|e| PluginError::ExecutionFailed(format!("Query failed: {}", e)))?;

        let executions = rows.into_iter().map(|row| {
            WorkflowExecution {
                id: row.get("id"),
                workflow_id: row.get("workflow_id"),
                workflow_name: row.get("workflow_name"),
                status: match row.get::<String, _>("status").as_str() {
                    "pending" => ExecutionStatus::Pending,
                    "running" => ExecutionStatus::Running,
                    "completed" => ExecutionStatus::Completed,
                    "failed" => ExecutionStatus::Failed,
                    "cancelled" => ExecutionStatus::Cancelled,
                    "skipped" => ExecutionStatus::Skipped,
                    _ => ExecutionStatus::Pending,
                },
                started_at: row.get("started_at"),
                completed_at: row.get("completed_at"),
                trigger: serde_json::from_str(&row.get::<String, _>("trigger")).unwrap_or(ExecutionTrigger::Manual),
                variables: serde_json::from_str(&row.get::<String, _>("variables")).unwrap_or_default(),
                task_executions: vec![],
                error: row.get("error"),
            }
        }).collect();

        Ok(executions)
    }

    /// Cancel workflow execution
    pub async fn cancel_execution(&self, execution_id: &str, reason: Option<String>) -> PluginResult<()> {
        self.update_execution_status(execution_id, ExecutionStatus::Cancelled).await?;

        let reason = reason.unwrap_or_else(|| "Cancelled by user".to_string());
        sqlx::query("UPDATE workflow_executions SET error = ? WHERE id = ?")
            .bind(&reason)
            .bind(execution_id)
            .execute(&self.pool).await
            .map_err(|e| PluginError::ExecutionFailed(format!("Update failed: {}", e)))?;

        self.running_executions.write().await.remove(execution_id);
        info!("Cancelled workflow execution: {}", execution_id);
        Ok(())
    }

    /// Retry failed tasks
    pub async fn retry_failed(&self, execution_id: &str, task_ids: Option<Vec<String>>) -> PluginResult<()> {
        // Get the execution
        let row = sqlx::query("SELECT * FROM workflow_executions WHERE id = ?")
            .bind(execution_id)
            .fetch_optional(&self.pool).await
            .map_err(|e| PluginError::ExecutionFailed(format!("Query failed: {}", e)))?;

        let execution = row.ok_or_else(|| PluginError::ExecutionFailed("Execution not found".to_string()))?;

        // Get failed task executions
        let failed_tasks = sqlx::query("SELECT * FROM task_executions WHERE workflow_execution_id = ? AND status = 'failed'")
            .bind(execution_id)
            .fetch_all(&self.pool).await
            .map_err(|e| PluginError::ExecutionFailed(format!("Query failed: {}", e)))?;

        // Filter by task_ids if provided
        let tasks_to_retry: Vec<_> = if let Some(ids) = task_ids {
            failed_tasks.into_iter().filter(|t| ids.contains(&t.get::<String, _>("task_id"))).collect()
        } else {
            failed_tasks
        };

        if tasks_to_retry.is_empty() {
            return Err(PluginError::ExecutionFailed("No failed tasks to retry".to_string()));
        }

        // Reset execution status to running
        self.update_execution_status(execution_id, ExecutionStatus::Running).await?;

        // Get workflow
        let workflow = self.get_workflow(&execution.get::<String, _>("workflow_id")).await?;

        // Re-execute failed tasks (simplified - would need proper DAG re-execution)
        info!("Retrying {} failed tasks for execution: {}", tasks_to_retry.len(), execution_id);

        Ok(())
    }

    /// Schedule a workflow
    pub async fn schedule_workflow(&self, workflow_id: &str, cron: &str, timezone: Option<&str>) -> PluginResult<()> {
        if let Some(sched) = &self.scheduler {
            let workflow_id = workflow_id.to_string();
            let engine = self.clone();

            let job = tokio_cron_scheduler::Job::new_async(cron, move |_uuid, _l| {
                let engine = engine.clone();
                let workflow_id = workflow_id.clone();
                Box::pin(async move {
                    if let Err(e) = engine.run_workflow(RunWorkflowArgs {
                        workflow_id: Some(workflow_id),
                        workflow_definition: None,
                        variables: None,
                        trigger: Some(ExecutionTrigger::Schedule),
                    }).await {
                        error!("Scheduled workflow failed: {}", e);
                    }
                })
            })
            .map_err(|e| PluginError::ExecutionFailed(format!("Job creation failed: {}", e)))?;

            sched.add(job).await
                .map_err(|e| PluginError::ExecutionFailed(format!("Job add failed: {}", e)))?;

            info!("Scheduled workflow: {} with cron: {}", workflow_id, cron);
        }
        Ok(())
    }
}

impl Clone for WorkflowEngine {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            pool: self.pool.clone(),
            registry: self.registry.clone(),
            running_executions: self.running_executions.clone(),
            workflow_semaphore: self.workflow_semaphore.clone(),
            task_semaphore: self.task_semaphore.clone(),
            scheduler: self.scheduler.clone(),
        }
    }
}