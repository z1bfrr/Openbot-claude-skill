use clap::Parser;
use openbot_core::{OpenBotConfig, OpenBotServer, PluginRegistry};
use openbot_plugin_code::create_code_plugin;
use openbot_plugin_browser::create_browser_plugin;
use openbot_plugin_browser::models::BrowserPluginConfig;
use openbot_plugin_workflow::create_workflow_plugin;
use openbot_plugin_workflow::models::WorkflowPluginConfig;
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "openbot", version, about = "OpenBot - Multi-purpose automation platform")]
struct Args {
    /// Transport type: stdio, http
    #[arg(long, default_value = "stdio")]
    transport: String,

    /// Port for HTTP transport
    #[arg(long, default_value = "3000")]
    port: u16,

    /// Host for HTTP transport
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Workspace path (default: current directory)
    #[arg(long)]
    workspace: Option<PathBuf>,

    /// Config file path
    #[arg(long, short)]
    config: Option<PathBuf>,

    /// Enable debug logging
    #[arg(long, short)]
    debug: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    // Initialize tracing
    let filter = if args.debug {
        "debug,openbot=trace,rmcp=trace"
    } else {
        "info,openbot=debug"
    };
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(filter))
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .init();

    // Load config
    let config = if let Some(config_path) = args.config {
        OpenBotConfig::load_from_file(config_path)?
    } else {
        OpenBotConfig::load()?
    };

    // Determine workspace path
    let workspace_path = args.workspace
        .or(config.workspace_path.clone())
        .unwrap_or_else(|| std::env::current_dir().unwrap());

    // Create plugin registry
    let registry = Arc::new(PluginRegistry::new());

    // Register code plugin
    let code_plugin = create_code_plugin(workspace_path.clone());
    let code_config = config.get_plugin_config("code");
    registry.register(code_plugin.clone(), code_config);
    code_plugin.initialize(config.get_plugin_config("code")).await?;

    // Register browser plugin
    let browser_config = config.get_plugin_config("browser");
    let browser_plugin = create_browser_plugin(BrowserPluginConfig::default());
    registry.register(browser_plugin.clone(), browser_config);
    browser_plugin.initialize(config.get_plugin_config("browser")).await?;

    // Register workflow plugin
    let workflow_config = config.get_plugin_config("workflow");
    let workflow_plugin = create_workflow_plugin(WorkflowPluginConfig::default());
    registry.register(workflow_plugin.clone(), workflow_config);
    workflow_plugin.initialize(config.get_plugin_config("workflow")).await?;

    // Create and run server
    let server = OpenBotServer::new(config, registry);

    match args.transport.as_str() {
        "stdio" => {
            server.run_stdio().await?;
        }
        "http" => {
            let addr = format!("{}:{}", args.host, args.port).parse()?;
            server.run_http(addr).await?;
        }
        _ => {
            anyhow::bail!("Unknown transport: {}. Use 'stdio' or 'http'", args.transport);
        }
    }

    Ok(())
}

// Add helper method to OpenBotConfig
impl OpenBotConfig {
    fn load_from_file(path: PathBuf) -> anyhow::Result<Self> {
        use config::{Config, File, FileFormat};
        let builder = Config::builder()
            .add_source(File::new(path.to_str().unwrap(), FileFormat::Toml))
            .add_source(config::Environment::with_prefix("OPENBOT").separator("_"));
        Ok(builder.build()?.try_deserialize()?)
    }
}