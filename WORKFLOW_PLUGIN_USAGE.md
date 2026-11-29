# Workflow/DAG Plugin Usage Guide

## Overview

The OpenBot Workflow Plugin provides DAG-based workflow orchestration with scheduling, retries, monitoring, and persistent execution history. Built on `daggy` for DAG management and `tokio-cron-scheduler` for cron-based scheduling.

## Quick Start

### 1. Configuration

```toml
[plugins.workflow]
enabled = true
max_concurrent_workflows = 4
max_concurrent_tasks = 10
default_timeout_ms = 300000
database_url = "sqlite:workflows.db"
enable_scheduler = true
history_retention_days = 30
```

### 2. Run OpenBot

```bash
cd openbot-mcp
cargo build --release
./target/release/openbot
```

## Core Concepts

### Workflow
A directed acyclic graph (DAG) of tasks with dependencies.

### Task
A single unit of work that calls a plugin tool.

### Execution
A single run of a workflow with specific inputs.

## Available Tools

All tools are prefixed with `workflow__` and accessible via MCP.

### Create a Workflow
```json
{
  "name": "workflow__create",
  "arguments": {
    "name": "daily-backup",
    "description": "Backup database and upload to S3",
    "tasks": [
      {
        "id": "dump-db",
        "name": "Dump Database",
        "plugin": "code",
        "tool": "cargo_test",
        "arguments": { "package": "myapp", "test": "db_dump" },
        "depends_on": [],
        "retry_policy": { "max_attempts": 3, "delay_ms": 5000 }
      },
      {
        "id": "compress",
        "name": "Compress Dump",
        "plugin": "code",
        "tool": "cargo_test",
        "arguments": { "package": "myapp", "test": "compress" },
        "depends_on": ["dump-db"]
      },
      {
        "id": "upload",
        "name": "Upload to S3",
        "plugin": "code",
        "tool": "cargo_test",
        "arguments": { "package": "myapp", "test": "s3_upload" },
        "depends_on": ["compress"]
      }
    ],
    "variables": { "backup_path": "/tmp/backups" },
    "schedule": { "cron": "0 2 * * *", "timezone": "UTC", "enabled": true }
  }
}
```

### Run a Workflow
```json
{
  "name": "workflow__run",
  "arguments": {
    "workflow_id": "uuid-from-create",
    "variables": { "environment": "production" },
    "trigger": { "type": "manual" }
  }
}
```

Or run an inline workflow:
```json
{
  "name": "workflow__run",
  "arguments": {
    "workflow_definition": {
      "id": "inline-1",
      "name": "Quick Test",
      "description": "Run tests",
      "version": "1.0",
      "tasks": [
        { "id": "test", "name": "Run Tests", "plugin": "code", "tool": "cargo_test", "arguments": {} }
      ],
      "variables": {},
      "created_at": "2024-01-01T00:00:00Z",
      "updated_at": "2024-01-01T00:00:00Z"
    }
  }
}
```

### Schedule a Workflow
```json
{
  "name": "workflow__schedule",
  "arguments": {
    "workflow_id": "uuid-here",
    "cron": "0 */6 * * *",
    "timezone": "America/New_York",
    "enabled": true
  }
}
```

### Get Execution Status
```json
{
  "name": "workflow__status",
  "arguments": { "execution_id": "uuid-here" }
}
```

### List Executions
```json
{
  "name": "workflow__list",
  "arguments": { "status": "running", "limit": 20 }
}
```

### Get Logs
```json
{
  "name": "workflow__logs",
  "arguments": { "execution_id": "uuid-here", "task_id": "dump-db", "limit": 50 }
}
```

### Retry Failed Tasks
```json
{
  "name": "workflow__retry_failed",
  "arguments": {
    "execution_id": "uuid-here",
    "task_ids": ["dump-db"]
  }
}
```

### Cancel Execution
```json
{
  "name": "workflow__cancel",
  "arguments": {
    "execution_id": "uuid-here",
    "reason": "Manual cancellation"
  }
}
```

### Update Workflow
```json
{
  "name": "workflow__update",
  "arguments": {
    "workflow_id": "uuid-here",
    "tasks": [
      { "id": "new-task", "name": "New Step", "plugin": "code", "tool": "cargo_check", "arguments": {}, "depends_on": ["upload"] }
    ]
  }
}
```

### Delete Workflow
```json
{
  "name": "workflow__delete",
  "arguments": { "workflow_id": "uuid-here" }
}
```

## Task Definition Schema

```json
{
  "id": "unique-task-id",
  "name": "Human readable name",
  "plugin": "code|browser|trading|workflow",
  "tool": "tool_name",
  "arguments": { "key": "value" },
  "depends_on": ["task-id-1", "task-id-2"],
  "retry_policy": {
    "max_attempts": 3,
    "delay_ms": 1000,
    "backoff_multiplier": 2.0,
    "max_delay_ms": 60000,
    "retry_on": ["timeout", "network"]
  },
  "timeout_ms": 300000,
  "condition": "$.variables.environment == 'production'",
  "variables": { "local_var": "value" }
}
```

## Variable Interpolation

Variables can be referenced in task arguments using `{{variable_name}}`:

```json
{
  "arguments": {
    "message": "Deploying {{environment}} version {{version}}",
    "path": "{{variables.backup_path}}/{{tasks.dump-db.output.filename}}"
  }
}
```

### Variable Sources (priority order)
1. Task-local variables
2. Workflow variables
3. Execution input variables
4. Previous task outputs (via `{{tasks.task-id.output.field}}`)

## Retry Policy

| Field | Description | Default |
|-------|-------------|---------|
| `max_attempts` | Maximum retry attempts | 3 |
| `delay_ms` | Initial delay between retries | 1000 |
| `backoff_multiplier` | Exponential backoff factor | 2.0 |
| `max_delay_ms` | Maximum delay cap | 60000 |
| `retry_on` | Error patterns to retry | ["timeout", "network", "rate_limit"] |

## Conditional Execution

Tasks can have a `condition` field (JavaScript-like expression):

```json
{
  "condition": "$.variables.deploy_to_staging == true"
}
```

Supported operators: `==`, `!=`, `>`, `<`, `>=`, `<=`, `&&`, `||`, `!`

## Scheduling

Cron expressions use standard format with optional seconds:
```
* * * * * *  (seconds optional)
┬ ┬ ┬ ┬ ┬ ┬
│ │ │ │ └── Day of week (0-7) (Sun=0 or 7)
│ │ │ └──── Month (1-12)
│ │ └────── Day of month (1-31)
│ └──────── Hour (0-23)
└────────── Minute (0-59)
```

Examples:
- `"0 2 * * *"` - Daily at 2:00 AM
- `"0 */6 * * *"` - Every 6 hours
- `"0 0 * * 0"` - Weekly on Sunday
- `"0 0 1 * *"` - Monthly on 1st

Timezone support: `"America/New_York"`, `"Europe/London"`, `"UTC"`, etc.

## Complete Example: CI/CD Pipeline

```json
{
  "name": "workflow__create",
  "arguments": {
    "name": "ci-cd-pipeline",
    "description": "Build, test, and deploy application",
    "tasks": [
      {
        "id": "checkout",
        "name": "Checkout Code",
        "plugin": "code",
        "tool": "git_status",
        "arguments": {}
      },
      {
        "id": "build",
        "name": "Build Application",
        "plugin": "code",
        "tool": "cargo_check",
        "arguments": { "workspace": true, "all_targets": true },
        "depends_on": ["checkout"],
        "retry_policy": { "max_attempts": 2 }
      },
      {
        "id": "test",
        "name": "Run Tests",
        "plugin": "code",
        "tool": "cargo_test",
        "arguments": { "workspace": true },
        "depends_on": ["build"],
        "timeout_ms": 600000
      },
      {
        "id": "lint",
        "name": "Lint Code",
        "plugin": "code",
        "tool": "cargo_clippy",
        "arguments": { "workspace": true, "deny_warnings": true },
        "depends_on": ["build"]
      },
      {
        "id": "fmt",
        "name": "Check Formatting",
        "plugin": "code",
        "tool": "cargo_fmt",
        "arguments": { "check": true },
        "depends_on": ["build"]
      },
      {
        "id": "docker-build",
        "name": "Build Docker Image",
        "plugin": "code",
        "tool": "cargo_test",
        "arguments": { "test": "docker_build" },
        "depends_on": ["test", "lint", "fmt"],
        "condition": "$.variables.deploy == true"
      },
      {
        "id": "deploy",
        "name": "Deploy to Kubernetes",
        "plugin": "code",
        "tool": "cargo_test",
        "arguments": { "test": "k8s_deploy" },
        "depends_on": ["docker-build"],
        "retry_policy": { "max_attempts": 3, "delay_ms": 10000 }
      }
    ],
    "variables": {
      "deploy": false,
      "environment": "staging"
    },
    "schedule": {
      "cron": "0 */4 * * *",
      "timezone": "UTC",
      "enabled": true
    }
  }
}
```

## Monitoring & Observability

### Execution Statuses
- `pending` - Queued, not started
- `running` - Currently executing
- `completed` - All tasks succeeded
- `failed` - At least one task failed
- `cancelled` - Manually stopped
- `skipped` - Conditionally skipped

### Database Schema
- `workflows` - Workflow definitions
- `workflow_executions` - Execution records
- `task_executions` - Individual task runs

### Query Examples
```sql
-- Recent failed executions
SELECT * FROM workflow_executions WHERE status = 'failed' ORDER BY started_at DESC LIMIT 10;

-- Average execution time
SELECT workflow_name, AVG(julianday(completed_at) - julianday(started_at)) * 86400 as avg_seconds
FROM workflow_executions 
WHERE status = 'completed' 
GROUP BY workflow_name;

-- Task failure rates
SELECT task_id, 
       COUNT(*) as total,
       SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END) as failures
FROM task_executions 
GROUP BY task_id;
```

## Concurrency Control

- `max_concurrent_workflows` - Max workflows running simultaneously (default: 4)
- `max_concurrent_tasks` - Max tasks across all workflows (default: 10)
- Semaphores prevent resource exhaustion

## Error Handling

- Task failures stop workflow by default
- Use `retry_policy` for automatic retries
- `workflow__retry_failed` for manual recovery
- Execution logs stored in SQLite for debugging

## Tags

#openbot #workflow #dag #orchestration #scheduling #cron #pipeline #ci-cd #automation