use crate::models::*;
use openbot_plugin_api::{PluginError, PluginResult};
use headless_chrome::{Browser, LaunchOptions, Tab, protocol::cdp::Page::CaptureScreenshotFormatOption};
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::time::Duration;
use chrono::Utc;
use base64::{Engine as _, engine::general_purpose};
use uuid::Uuid;
use tracing::{info, debug, warn, error};

/// Browser session manager using headless_chrome
pub struct BrowserSessionManager {
    browser: Option<Browser>,
    sessions: Arc<Mutex<HashMap<String, BrowserSession>>>,
    config: BrowserConfig,
    max_sessions: usize,
    session_timeout: Duration,
}

impl BrowserSessionManager {
    pub fn new(config: BrowserConfig, max_sessions: usize, session_timeout_ms: u64) -> Self {
        Self {
            browser: None,
            sessions: Arc::new(Mutex::new(HashMap::new())),
            config,
            max_sessions,
            session_timeout: Duration::from_millis(session_timeout_ms),
        }
    }

    /// Initialize the browser instance
    pub async fn initialize(&mut self) -> PluginResult<()> {
        let mut launch_options = LaunchOptions::default_builder()
            .headless(self.config.headless)
            .window_size(Some((self.config.window_width, self.config.window_height)))
            .ignore_certificate_errors(self.config.ignore_cert_errors)
            .enable_gpu(false)
            .build()
            .map_err(|e| PluginError::ExecutionFailed(format!("Failed to build launch options: {}", e)))?;

        if let Some(proxy) = &self.config.proxy {
            launch_options = launch_options.clone();
            // Proxy would be set via args
        }

        for arg in &self.config.args {
            // Additional args would be added here
        }

        let browser = Browser::new(launch_options)
            .map_err(|e| PluginError::ExecutionFailed(format!("Failed to launch browser: {}", e)))?;

        self.browser = Some(browser);
        info!("Browser initialized (headless: {})", self.config.headless);
        Ok(())
    }

    /// Create a new browser session
    pub fn create_session(&self, initial_url: Option<String>) -> PluginResult<(String, Arc<Tab>)> {
        let browser = self.browser.as_ref()
            .ok_or_else(|| PluginError::ExecutionFailed("Browser not initialized".to_string()))?;

        // Check session limit
        let session_count = self.sessions.lock().unwrap().len();
        if session_count >= self.max_sessions {
            return Err(PluginError::ExecutionFailed(format!(
                "Max sessions ({}) reached", self.max_sessions
            )));
        }

        let tab = browser.new_tab()
            .map_err(|e| PluginError::ExecutionFailed(format!("Failed to create tab: {}", e)))?;

        let session_id = Uuid::new_v4().to_string();
        let now = Utc::now();

        let session = BrowserSession {
            id: session_id.clone(),
            engine: self.config.engine,
            created_at: now,
            last_activity: now,
            current_url: initial_url.clone(),
            cookies: vec![],
            local_storage: HashMap::new(),
            tabs: vec![TabInfo {
                id: session_id.clone(),
                url: initial_url.clone().unwrap_or_else(|| "about:blank".to_string()),
                title: "New Tab".to_string(),
                favicon: None,
                is_active: true,
            }],
            active_tab: 0,
        };

        self.sessions.lock().unwrap().insert(session_id.clone(), session);
        info!("Created browser session: {}", session_id);

        if let Some(url) = initial_url {
            tab.navigate_to(&url)
                .map_err(|e| PluginError::ExecutionFailed(format!("Failed to navigate: {}", e)))?;
            tab.wait_until_navigated()
                .map_err(|e| PluginError::ExecutionFailed(format!("Navigation timeout: {}", e)))?;
        }

        Ok((session_id, tab))
    }

    /// Get a session and its tab
    pub fn get_session(&self, session_id: &str) -> PluginResult<(BrowserSession, Arc<Tab>)> {
        let mut sessions = self.sessions.lock().unwrap();
        let session = sessions.get_mut(session_id)
            .ok_or_else(|| PluginError::ExecutionFailed(format!("Session not found: {}", session_id)))?;

        // Check timeout
        let now = Utc::now();
        let elapsed = now.signed_duration_since(session.last_activity);
        if elapsed.num_milliseconds() > self.session_timeout.as_millis() as i64 {
            sessions.remove(session_id);
            return Err(PluginError::ExecutionFailed("Session expired".to_string()));
        }

        session.last_activity = now;

        let browser = self.browser.as_ref()
            .ok_or_else(|| PluginError::ExecutionFailed("Browser not initialized".to_string()))?;

        // Get the active tab
        let tab_id = &session.tabs[session.active_tab].id;
        let tab = browser.get_tab(tab_id)
            .ok_or_else(|| PluginError::ExecutionFailed(format!("Tab not found: {}", tab_id)))?;

        Ok((session.clone(), tab))
    }

    /// Update session after operation
    pub fn update_session(&self, session_id: &str, mut session: BrowserSession) -> PluginResult<()> {
        let mut sessions = self.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(session_id) {
            s.last_activity = Utc::now();
            s.current_url = session.current_url;
            s.cookies = session.cookies;
            s.local_storage = session.local_storage;
            s.tabs = session.tabs;
            s.active_tab = session.active_tab;
            Ok(())
        } else {
            Err(PluginError::ExecutionFailed("Session not found".to_string()))
        }
    }

    /// Close a session
    pub fn close_session(&self, session_id: &str) -> PluginResult<()> {
        let mut sessions = self.sessions.lock().unwrap();
        if let Some(session) = sessions.remove(session_id) {
            let browser = self.browser.as_ref()
                .ok_or_else(|| PluginError::ExecutionFailed("Browser not initialized".to_string()))?;

            for tab_info in session.tabs {
                if let Some(tab) = browser.get_tab(&tab_info.id) {
                    let _ = tab.close(false);
                }
            }
            info!("Closed browser session: {}", session_id);
            Ok(())
        } else {
            Err(PluginError::ExecutionFailed("Session not found".to_string()))
        }
    }

    /// List all sessions
    pub fn list_sessions(&self) -> Vec<BrowserSession> {
        self.sessions.lock().unwrap().values().cloned().collect()
    }

    /// Cleanup expired sessions
    pub fn cleanup_expired(&self) {
        let mut sessions = self.sessions.lock().unwrap();
        let now = Utc::now();
        let expired: Vec<String> = sessions.iter()
            .filter(|(_, s)| {
                let elapsed = now.signed_duration_since(s.last_activity);
                elapsed.num_milliseconds() > self.session_timeout.as_millis() as i64
            })
            .map(|(id, _)| id.clone())
            .collect();

        for id in expired {
            if let Some(session) = sessions.remove(&id) {
                let browser = self.browser.as_ref();
                if let Some(b) = browser {
                    for tab_info in session.tabs {
                        if let Some(tab) = b.get_tab(&tab_info.id) {
                            let _ = tab.close(false);
                        }
                    }
                }
                debug!("Cleaned up expired session: {}", id);
            }
        }
    }
}

/// Convert headless_chrome element to ElementInfo
pub fn element_to_info(element: &headless_chrome::Element) -> PluginResult<ElementInfo> {
    let tag_name = element.get_tag_name()
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to get tag name: {}", e)))?;

    let text = element.get_inner_text().ok();
    let html = element.get_outer_html().ok();

    let attributes = element.get_attributes()
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to get attributes: {}", e)))?
        .unwrap_or_default()
        .into_iter()
        .collect();

    let bounding_box = element.get_box_model().ok().and_then(|bm| {
        bm.border.map(|b| BoundingBox {
            x: b[0].x,
            y: b[0].y,
            width: b[1].x - b[0].x,
            height: b[3].y - b[0].y,
        })
    });

    let is_visible = element.is_visible().unwrap_or(false);
    let is_enabled = !element.get_attribute("disabled").unwrap_or(None).is_some();

    Ok(ElementInfo {
        selector: Selector::Css("".to_string()), // Would need to compute actual selector
        tag_name,
        text,
        html,
        attributes,
        bounding_box,
        is_visible,
        is_enabled,
    })
}

/// Convert Selector to headless_chrome selector string
pub fn selector_to_string(selector: &Selector) -> String {
    match selector {
        Selector::Css(s) => s.clone(),
        Selector::XPath(s) => format!("xpath:{}", s),
        Selector::Text(s) => format!("text:{}", s),
        Selector::Id(s) => format!("#{}", s),
        Selector::Class(s) => format!(".{}", s),
        Selector::Name(s) => format!("[name='{}']", s),
        Selector::Tag(s) => s.clone(),
    }
}