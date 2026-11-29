# OpenBot MCP Server

Multi-purpose automation platform for Claude Code, built in Rust with a plugin architecture.

## Features

- **Plugin-based architecture** - Extend with trading, code automation, browser automation, workflows
- **MCP (Model Context Protocol) native** - Works with Claude Code, Claude Desktop, and any MCP client
- **Rust performance** - Fast, safe, concurrent
- **Code Automation Plugin (v1)** - Cargo, Git, linting, testing built-in
- **Browser Automation Plugin (v1)** - Navigate, click, scrape, screenshot, PDF, JS execution
- **Workflow/DAG Plugin (v1)** - Pipeline orchestration, scheduling, retries, monitoring

## Quick Start

### Prerequisites

- Rust 1.75+ (`rustup install stable`)
- Git
- Cargo project to work with

### Build

```bash
cd openbot-mcp
cargo build --release
```

### Run (stdio transport - for Claude Code)

```bash
# From your project directory
/path/to/openbot-mcp/target/release/openbot
```

### Run (HTTP transport - for Claude Desktop/web)

```bash
./target/release/openbot --transport http --port 3000
```

## Claude Code Integration

Add to your Claude Code MCP settings (`~/.claude/mcp_settings.json`):

```json
{
  "mcpServers": {
    "openbot": {
      "command": "/full/path/to/openbot-mcp/target/release/openbot",
      "args": [],
      "cwd": "/path/to/your/project"
    }
  }
}
```

Or for HTTP:

```json
{
  "mcpServers": {
    "openbot": {
      "url": "http://localhost:3000/mcp"
    }
  }
}
```

## Available Tools

All tools are namespaced as `plugin__tool`:

### Code Plugin (`code__*`)

| Tool | Description |
|------|-------------|
| `code__cargo_check` | Run `cargo check` on workspace/package |
| `code__cargo_test` | Run `cargo test` with filters |
| `code__cargo_fmt` | Format or check formatting |
| `code__cargo_clippy` | Run clippy with warnings as errors |
| `code__lint_all` | Full lint suite (fmt + clippy + check) |
| `code__git_status` | Show git status |
| `code__git_diff` | Show git diff (staged/unstaged) |
| `code__git_commit` | Create a commit with message |

### Browser Plugin (`browser__*`)

| Tool | Description |
|------|-------------|
| `browser__navigate` | Navigate to a URL |
| `browser__click` | Click an element |
| `browser__type` | Type text into an element |
| `browser__wait_for` | Wait for a condition |
| `browser__extract` | Extract data from page |
| `browser__screenshot` | Take a screenshot |
| `browser__pdf` | Generate PDF of page |
| `browser__execute_js` | Execute JavaScript in page |
| `browser__get_cookies` | Get cookies |
| `browser__set_cookies` | Set cookies |
| `browser__new_tab` | Create a new tab |
| `browser__switch_tab` | Switch to a tab |
| `browser__close_tab` | Close a tab |
| `browser__list_tabs` | List all tabs |
| `browser__get_console` | Get console messages |
| `browser__get_network` | Get network events |

### Workflow Plugin (`workflow__*`)

| Tool | Description |
|------|-------------|
| `workflow__run` | Run a workflow |
| `workflow__schedule` | Schedule a workflow with cron |
| `workflow__cancel` | Cancel a running workflow |
| `workflow__status` | Get workflow execution status |
| `workflow__list` | List workflow executions |
| `workflow__logs` | Get workflow execution logs |
| `workflow__retry_failed` | Retry failed tasks in a workflow |
| `workflow__create` | Create a new workflow |
| `workflow__update` | Update an existing workflow |
| `workflow__delete` | Delete a workflow |

## Configuration

Create `openbot.toml` in your project root or `~/.config/openbot/config.toml`:

```toml
[server]
port = 3000
transport = "stdio"  # or "http"

[plugins.code]
enabled = true
workspace_path = "."

[plugins.browser]
enabled = true
headless = true
max_sessions = 10
session_timeout_ms = 300000
default_timeout_ms = 30000
# download_path = "./downloads"
# proxy = "http://proxy:8080"

[plugins.workflow]
enabled = true
max_concurrent_workflows = 4
max_concurrent_tasks = 10
default_timeout_ms = 300000
database_url = "sqlite:workflows.db"
enable_scheduler = true
history_retention_days = 30
```

Environment variables (prefix `OPENBOT_`):
- `OPENBOT_SERVER__PORT=3000`
- `OPENBOT_SERVER__TRANSPORT="http"`
- `OPENBOT_PLUGINS__CODE__ENABLED=true`
- `OPENBOT_PLUGINS__BROWSER__ENABLED=true`
- `OPENBOT_PLUGINS__BROWSER__HEADLESS=true`
- `OPENBOT_PLUGINS__WORKFLOW__ENABLED=true`
- `OPENBOT_PLUGINS__WORKFLOW__DATABASE_URL="sqlite:workflows.db"`

## Plugin Development

Create a new plugin:

```rust
use openbot_plugin_api::{OpenBotPlugin, PluginMetadata, PluginConfigSchema, PluginResult};
use rmcp::model::{Tool, CallToolRequestParam, CallToolResult};
use async_trait::async_trait;

pub struct MyPlugin { /* ... */ }

#[async_trait]
impl OpenBotPlugin for MyPlugin {
    fn name(&self) -> &'static str { "myplugin" }
    fn metadata(&self) -> PluginMetadata { /* ... */ }
    fn tools(&self) -> Vec<Tool> { /* ... */ }
    async fn handle(&self, call: CallToolRequestParam) -> PluginResult<CallToolResult> { /* ... */ }
}
```

Register in `openbot-mcp/src/main.rs`:
```rust
let my_plugin = create_my_plugin(workspace_path.clone());
registry.register(my_plugin.clone(), config.get_plugin_config("myplugin"));
my_plugin.initialize(config.get_plugin_config("myplugin")).await?;
```

## Architecture

```
openbot-mcp/
├── openbot-core/              # Core: config, server, plugin registry
├── openbot-plugin-api/        # Plugin trait + types (shared)
├── openbot-plugin-code/       # Code automation plugin
├── openbot-plugin-browser/    # Browser automation plugin
├── openbot-plugin-workflow/   # Workflow/DAG plugin
└── openbot-mcp/               # Main binary
```

## Roadmap

- [x] Core MCP server + plugin system
- [x] Code automation plugin (cargo, git, lint)
- [x] Browser automation plugin (headless_chrome)
- [x] Workflow plugin (DAG executor, scheduler)
- [ ] Trading plugin (exchange connectors, strategies)
- [ ] MCP app widgets (rich UI for trading dashboards)
- [ ] MCPB packaging for easy distribution

## License

MIT