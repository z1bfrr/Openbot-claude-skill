use config::{Config, File, FileFormat};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerConfig {
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_transport")]
    pub transport: TransportType,
    #[serde(default)]
    pub host: Option<String>,
}

fn default_port() -> u16 {
    3000
}

fn default_transport() -> TransportType {
    TransportType::Stdio
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TransportType {
    Stdio,
    Http,
    WebSocket,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PluginConfig {
    pub enabled: bool,
    #[serde(flatten)]
    pub settings: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OpenBotConfig {
    pub server: ServerConfig,
    #[serde(default)]
    pub plugins: HashMap<String, PluginConfig>,
    #[serde(default)]
    pub workspace_path: Option<PathBuf>,
}

impl Default for OpenBotConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            plugins: HashMap::new(),
            workspace_path: None,
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: default_port(),
            transport: default_transport(),
            host: None,
        }
    }
}

impl OpenBotConfig {
    pub fn load() -> anyhow::Result<Self> {
        let mut builder = Config::builder();

        // Try to load from standard locations
        let config_paths = [
            "./openbot.toml",
            "./config/openbot.toml",
            "~/.config/openbot/config.toml",
            "/etc/openbot/config.toml",
        ];

        for path in config_paths {
            let expanded = shellexpand::tilde(path).to_string();
            if std::path::Path::new(&expanded).exists() {
                builder = builder.add_source(File::new(&expanded, FileFormat::Toml));
                break;
            }
        }

        // Environment variable overrides
        builder = builder.add_source(config::Environment::with_prefix("OPENBOT").separator("_"));

        Ok(builder.build()?.try_deserialize()?)
    }

    pub fn get_plugin_config(&self, plugin_name: &str) -> serde_json::Value {
        self.plugins
            .get(plugin_name)
            .map(|p| serde_json::to_value(&p.settings).unwrap_or_default())
            .unwrap_or_default()
    }
}