-- Workflow plugin database schema

-- Workflows table
CREATE TABLE IF NOT EXISTS workflows (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT,
    version TEXT NOT NULL,
    definition TEXT NOT NULL, -- JSON serialized Workflow
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Workflow executions table
CREATE TABLE IF NOT EXISTS workflow_executions (
    id TEXT PRIMARY KEY,
    workflow_id TEXT NOT NULL,
    workflow_name TEXT NOT NULL,
    status TEXT NOT NULL, -- pending, running, completed, failed, cancelled, skipped
    started_at TEXT NOT NULL,
    completed_at TEXT,
    trigger TEXT NOT NULL, -- JSON serialized ExecutionTrigger
    variables TEXT NOT NULL, -- JSON serialized HashMap
    error TEXT,
    FOREIGN KEY (workflow_id) REFERENCES workflows(id)
);

-- Task executions table
CREATE TABLE IF NOT EXISTS task_executions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id TEXT NOT NULL,
    workflow_execution_id TEXT NOT NULL,
    status TEXT NOT NULL, -- pending, running, completed, failed, cancelled, skipped
    started_at TEXT,
    completed_at TEXT,
    attempt INTEGER NOT NULL,
    input TEXT NOT NULL, -- JSON serialized arguments
    output TEXT, -- JSON serialized output
    error TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY (workflow_execution_id) REFERENCES workflow_executions(id)
);

-- Indexes for performance
CREATE INDEX IF NOT EXISTS idx_workflow_executions_workflow_id ON workflow_executions(workflow_id);
CREATE INDEX IF NOT EXISTS idx_workflow_executions_status ON workflow_executions(status);
CREATE INDEX IF NOT EXISTS idx_workflow_executions_started_at ON workflow_executions(started_at);
CREATE INDEX IF NOT EXISTS idx_task_executions_workflow_execution_id ON task_executions(workflow_execution_id);
CREATE INDEX IF NOT EXISTS idx_task_executions_task_id ON task_executions(task_id);
CREATE INDEX IF NOT EXISTS idx_task_executions_status ON task_executions(status);