use openbot_plugin_api::{PluginError, PluginResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};

/// Browser engine type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserEngine {
    HeadlessChrome,
    WebDriver,
}

/// Browser session configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserConfig {
    pub engine: BrowserEngine,
    pub headless: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub user_agent: Option<String>,
    pub proxy: Option<String>,
    pub ignore_cert_errors: bool,
    pub enable_javascript: bool,
    pub enable_images: bool,
    pub timeout_ms: u64,
    pub download_path: Option<String>,
    pub extensions: Vec<String>,
    pub args: Vec<String>,
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            engine: BrowserEngine::HeadlessChrome,
            headless: true,
            window_width: 1280,
            window_height: 720,
            user_agent: None,
            proxy: None,
            ignore_cert_errors: true,
            enable_javascript: true,
            enable_images: true,
            timeout_ms: 30000,
            download_path: None,
            extensions: vec![],
            args: vec![],
        }
    }
}

/// Browser session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserSession {
    pub id: String,
    pub engine: BrowserEngine,
    pub created_at: DateTime<Utc>,
    pub last_activity: DateTime<Utc>,
    pub current_url: Option<String>,
    pub cookies: Vec<Cookie>,
    pub local_storage: HashMap<String, String>,
    pub tabs: Vec<TabInfo>,
    pub active_tab: usize,
}

/// Tab information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabInfo {
    pub id: String,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub is_active: bool,
}

/// Cookie representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub expires: Option<DateTime<Utc>>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
}

/// Navigation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavigationResult {
    pub success: bool,
    pub url: String,
    pub title: String,
    pub status_code: Option<u16>,
    pub load_time_ms: u64,
    pub error: Option<String>,
}

/// Element selector
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum Selector {
    Css(String),
    XPath(String),
    Text(String),
    Id(String),
    Class(String),
    Name(String),
    Tag(String),
}

/// Element info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementInfo {
    pub selector: Selector,
    pub tag_name: String,
    pub text: Option<String>,
    pub html: Option<String>,
    pub attributes: HashMap<String, String>,
    pub bounding_box: Option<BoundingBox>,
    pub is_visible: bool,
    pub is_enabled: bool,
}

/// Bounding box
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Click options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClickOptions {
    pub button: MouseButton,
    pub click_count: u32,
    pub delay_ms: u64,
    pub position: Option<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Type options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeOptions {
    pub delay_ms: u64,
    pub clear_first: bool,
}

/// Wait options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaitOptions {
    pub timeout_ms: u64,
    pub condition: WaitCondition,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum WaitCondition {
    Navigation,
    Selector(Selector),
    Function(String), // JavaScript function that returns boolean
    RequestIdle,
    NetworkIdle,
}

/// Extract options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractOptions {
    pub selector: Selector,
    pub attribute: Option<String>, // If None, extracts text content
    pub multiple: bool,
    pub regex: Option<String>,
    pub transform: Option<String>, // JavaScript transform function
}

/// Screenshot options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotOptions {
    pub format: ImageFormat,
    pub quality: Option<u8>, // For JPEG
    pub full_page: bool,
    pub clip: Option<BoundingBox>,
    pub omit_background: bool,
    pub encoding: ScreenshotEncoding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    Png,
    Jpeg,
    WebP,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenshotEncoding {
    Base64,
    Binary,
    File,
}

/// PDF options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfOptions {
    pub format: Option<PaperFormat>,
    pub width: Option<String>,
    pub height: Option<String>,
    pub margin: Option<Margin>,
    pub print_background: bool,
    pub scale: f64,
    pub page_ranges: Option<String>,
    pub encoding: PdfEncoding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperFormat {
    Letter,
    Legal,
    Tabloid,
    Ledger,
    A0,
    A1,
    A2,
    A3,
    A4,
    A5,
    A6,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Margin {
    pub top: String,
    pub right: String,
    pub bottom: String,
    pub left: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PdfEncoding {
    Base64,
    Binary,
    File,
}

/// Console message
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsoleMessage {
    pub level: ConsoleLevel,
    pub text: String,
    pub timestamp: DateTime<Utc>,
    pub location: Option<SourceLocation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConsoleLevel {
    Log,
    Debug,
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLocation {
    pub url: String,
    pub line_number: u32,
    pub column_number: u32,
}

/// Network request/response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkEvent {
    pub request_id: String,
    pub url: String,
    pub method: String,
    pub headers: HashMap<String, String>,
    pub post_data: Option<String>,
    pub response: Option<NetworkResponse>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
    pub mime_type: String,
}

/// Plugin configuration
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct BrowserPluginConfig {
    pub default_engine: BrowserEngine,
    pub headless: bool,
    pub max_sessions: usize,
    pub session_timeout_ms: u64,
    pub default_timeout_ms: u64,
    pub download_path: Option<String>,
    pub proxy: Option<String>,
}

/// Tool argument structures
#[derive(Debug, Deserialize)]
pub struct NavigateArgs {
    pub url: String,
    pub session_id: Option<String>,
    pub wait_until: Option<WaitCondition>,
    pub timeout_ms: Option<u64>,
    pub headers: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
pub struct ClickArgs {
    pub selector: Selector,
    pub session_id: Option<String>,
    pub options: Option<ClickOptions>,
}

#[derive(Debug, Deserialize)]
pub struct TypeArgs {
    pub selector: Selector,
    pub text: String,
    pub session_id: Option<String>,
    pub options: Option<TypeOptions>,
}

#[derive(Debug, Deserialize)]
pub struct WaitForArgs {
    pub session_id: Option<String>,
    pub options: WaitOptions,
}

#[derive(Debug, Deserialize)]
pub struct ExtractArgs {
    pub session_id: Option<String>,
    pub options: ExtractOptions,
}

#[derive(Debug, Deserialize)]
pub struct ScreenshotArgs {
    pub session_id: Option<String>,
    pub options: Option<ScreenshotOptions>,
    pub save_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PdfArgs {
    pub session_id: Option<String>,
    pub options: Option<PdfOptions>,
    pub save_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ExecuteJsArgs {
    pub session_id: Option<String>,
    pub script: String,
    pub args: Option<Vec<serde_json::Value>>,
    pub await_promise: bool,
}

#[derive(Debug, Deserialize)]
pub struct GetCookiesArgs {
    pub session_id: Option<String>,
    pub urls: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct SetCookiesArgs {
    pub session_id: Option<String>,
    pub cookies: Vec<Cookie>,
}

#[derive(Debug, Deserialize)]
pub struct NewTabArgs {
    pub session_id: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SwitchTabArgs {
    pub session_id: Option<String>,
    pub tab_index: usize,
}

#[derive(Debug, Deserialize)]
pub struct CloseTabArgs {
    pub session_id: Option<String>,
    pub tab_index: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct ListTabsArgs {
    pub session_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GetConsoleArgs {
    pub session_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct GetNetworkArgs {
    pub session_id: Option<String>,
    pub filter: Option<String>,
    pub limit: Option<usize>,
}