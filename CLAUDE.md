# OpenBot MCP Server - Claude Skill

This is a Model Context Protocol (MCP) server that provides automation capabilities to Claude Code and other MCP clients through a plugin architecture.

## Quick Start

```bash
# Build the server
cargo build --release

# Run with stdio transport (for Claude Code)
./target/release/openbot

# Run with HTTP transport (for Claude Desktop)
./target/release/openbot --transport http --port 3000
```

## Claude Code Integration

Add to your MCP settings (`~/.claude/mcp_settings.json`):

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

For HTTP transport:
```json
{
  "mcpServers": {
    "openbot": {
      "url": "http://localhost:3000/mcp"
    }
  }
}
```

## Available Plugins & Tools

### Code Plugin (`code__*`)
- `code__cargo_check` - Run cargo check
- `code__cargo_test` - Run cargo test with filters
- `code__cargo_fmt` - Format or check formatting
- `code__cargo_clippy` - Run clippy
- `code__lint_all` - Full lint suite (fmt + clippy + check)
- `code__git_status` - Show git status
- `code__git_diff` - Show git diff
- `code__git_commit` - Create a commit

### Browser Plugin (`browser__*`)
- `browser__navigate` - Navigate to URL
- `browser__click` - Click element
- `browser__type` - Type text
- `browser__wait_for` - Wait for condition
- `browser__extract` - Extract data from page
- `browser__screenshot` - Take screenshot
- `browser__pdf` - Generate PDF
- `browser__execute_js` - Execute JavaScript
- `browser__get_cookies` / `browser__set_cookies` - Cookie management
- `browser__new_tab` / `browser__switch_tab` / `browser__close_tab` / `browser__list_tabs` - Tab management
- `browser__get_console` - Get console messages
- `browser__get_network` - Get network events

### Workflow Plugin (`workflow__*`)
- `workflow__run` - Run a workflow
- `workflow__schedule` - Schedule with cron
- `workflow__cancel` - Cancel running workflow
- `workflow__status` - Get execution status
- `workflow__list` - List executions
- `workflow__logs` - Get execution logs
- `workflow__retry_failed` - Retry failed tasks
- `workflow__create` / `workflow__update` / `workflow__delete` - Workflow management

## Configuration

Create `openbot.toml` in project root or `~/.config/openbot/config.toml`:

```toml
[server]
port = 3000
transport = "stdio"

[plugins.code]
enabled = true
workspace_path = "."

[plugins.browser]
enabled = true
headless = true
max_sessions = 10

[plugins.workflow]
enabled = true
database_url = "sqlite:workflows.db"
enable_scheduler = true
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

## Plugin Development

Create a new plugin by implementing `OpenBotPlugin` trait:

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

## Requirements

- Rust 1.75+
- For browser plugin: Chrome/Chromium installed

## License

MIT