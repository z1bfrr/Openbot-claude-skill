use openbot_plugin_api::{PluginError, PluginRegistry};
use rmcp::{
    model::{ServerCapabilities, ServerInfo},
    service::ServiceExt,
    transport::stdio,
    RoleServer,
};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, error};

use crate::config::OpenBotConfig;

pub struct OpenBotServer {
    config: OpenBotConfig,
    registry: Arc<PluginRegistry>,
}

impl OpenBotServer {
    pub fn new(config: OpenBotConfig, registry: Arc<PluginRegistry>) -> Self {
        Self { config, registry }
    }

    pub async fn run_stdio(self) -> anyhow::Result<()> {
        info!("Starting OpenBot MCP server (stdio transport)");

        let service = self.clone().serve(stdio()).await?;
        info!("MCP server running, waiting for connections...");

        // Wait for shutdown signal
        tokio::signal::ctrl_c().await?;
        info!("Shutdown signal received");

        service.cancel().await?;
        Ok(())
    }

    pub async fn run_http(self, addr: std::net::SocketAddr) -> anyhow::Result<()> {
        use rmcp::transport::streamable_http::StreamableHttpServer;
        use axum::Router;

        info!("Starting OpenBot MCP server (HTTP transport) on {}", addr);

        let router = Router::new()
            .nest("/mcp", StreamableHttpServer::new(self.clone()).router());

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, router).await?;

        Ok(())
    }
}

impl Clone for OpenBotServer {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            registry: self.registry.clone(),
        }
    }
}

impl RoleServer for OpenBotServer {
    fn info(&self) -> ServerInfo {
        ServerInfo {
            name: "openbot".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            description: Some("OpenBot - Multi-purpose automation platform".to_string()),
        }
    }

    fn capabilities(&self) -> ServerCapabilities {
        ServerCapabilities {
            tools: Some(rmcp::model::ToolsCapability {
                list_changed: Some(true),
            }),
            resources: None,
            prompts: None,
            logging: Some(rmcp::model::LoggingCapability {}),
            ..Default::default()
        }
    }

    async fn list_tools(
        &self,
        _request: rmcp::model::PaginatedRequestParam,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::Error> {
        let tools = self.registry.all_tools();
        Ok(rmcp::model::ListToolsResult {
            tools,
            next_cursor: None,
        })
    }

    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParam,
    ) -> Result<rmcp::model::CallToolResult, rmcp::Error> {
        // Parse plugin name from tool name (format: "plugin_name__tool_name")
        let tool_name = &request.name;
        let plugin_name = tool_name
            .split("__")
            .next()
            .unwrap_or("unknown");

        let plugin = self.registry.get(plugin_name)
            .ok_or_else(|| rmcp::Error::internal_error(
                format!("Plugin not found: {}", plugin_name),
                None,
            ))?;

        match plugin.handle(request).await {
            Ok(result) => Ok(result),
            Err(e) => {
                error!("Plugin {} error: {}", plugin_name, e);
                Err(rmcp::Error::internal_error(e.to_string(), None))
            }
        }
    }
}