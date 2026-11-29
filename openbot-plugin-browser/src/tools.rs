use crate::models::*;
use crate::session::{BrowserSessionManager, element_to_info, selector_to_string};
use openbot_plugin_api::{PluginError, PluginResult, CallToolResult};
use rmcp::model::Content;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use base64::{Engine as _, engine::general_purpose};
use chrono::Utc;
use tracing::{info, debug, warn};

/// Tool: Navigate to URL
pub async fn navigate(
    args: NavigateArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        manager.create_session(Some(args.url.clone()))?
    };

    let start = std::time::Instant::now();
    let wait_condition = args.wait_until.unwrap_or(WaitCondition::Navigation);
    let timeout = Duration::from_millis(args.timeout_ms.unwrap_or(30000));

    tab.navigate_to(&args.url)
        .map_err(|e| PluginError::ExecutionFailed(format!("Navigation failed: {}", e)))?;

    match wait_condition {
        WaitCondition::Navigation => {
            tab.wait_until_navigated_with_timeout(timeout)
                .map_err(|e| PluginError::ExecutionFailed(format!("Navigation timeout: {}", e)))?;
        }
        WaitCondition::NetworkIdle => {
            tab.wait_for_network_idle(timeout)
                .map_err(|e| PluginError::ExecutionFailed(format!("Network idle timeout: {}", e)))?;
        }
        WaitCondition::Selector(selector) => {
            let sel_str = selector_to_string(&selector);
            tab.wait_for_element(&sel_str)
                .map_err(|e| PluginError::ExecutionFailed(format!("Element wait timeout: {}", e)))?;
        }
        WaitCondition::Function(js) => {
            tab.wait_for_function(&js, vec![], timeout)
                .map_err(|e| PluginError::ExecutionFailed(format!("Function wait timeout: {}", e)))?;
        }
        _ => {}
    }

    let load_time = start.elapsed().as_millis() as u64;
    let url = tab.get_url().unwrap_or(args.url.clone());
    let title = tab.get_title().unwrap_or_default();

    let mut session = manager.get_session(&session_id)?.0;
    session.current_url = Some(url.clone());

    manager.update_session(&session_id, session)?;

    let result = NavigationResult {
        success: true,
        url: url.clone(),
        title: title.clone(),
        status_code: None,
        load_time_ms: load_time,
        error: None,
    };

    Ok(CallToolResult {
        content: vec![Content::text(format!(
            "🌐 Navigated to: {}\nTitle: {}\nLoad time: {}ms",
            url, title, load_time
        ))],
        is_error: Some(false),
    })
}

/// Tool: Click element
pub async fn click(
    args: ClickArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let selector_str = selector_to_string(&args.selector);
    let options = args.options.unwrap_or_default();

    let element = tab.wait_for_element(&selector_str)
        .map_err(|e| PluginError::ExecutionFailed(format!("Element not found: {}", e)))?;

    // Scroll into view if needed
    element.scroll_into_view()
        .map_err(|e| PluginError::ExecutionFailed(format!("Scroll failed: {}", e)))?;

    // Click with options
    if options.delay_ms > 0 {
        tokio::time::sleep(Duration::from_millis(options.delay_ms)).await;
    }

    match options.button {
        MouseButton::Left => {
            element.click()
                .map_err(|e| PluginError::ExecutionFailed(format!("Click failed: {}", e)))?;
        }
        MouseButton::Right => {
            element.right_click()
                .map_err(|e| PluginError::ExecutionFailed(format!("Right click failed: {}", e)))?;
        }
        MouseButton::Middle => {
            // Middle click not directly supported, use JS
            tab.evaluate(r#"element => element.dispatchEvent(new MouseEvent('mousedown', {button: 1}))"#, false)
                .map_err(|e| PluginError::ExecutionFailed(format!("Middle click failed: {}", e)))?;
        }
    }

    // Multiple clicks
    for _ in 1..options.click_count {
        tokio::time::sleep(Duration::from_millis(100)).await;
        element.click()
            .map_err(|e| PluginError::ExecutionFailed(format!("Click failed: {}", e)))?;
    }

    Ok(CallToolResult {
        content: vec![Content::text(format!("👆 Clicked: {}", selector_str))],
        is_error: Some(false),
    })
}

/// Tool: Type text
pub async fn type_text(
    args: TypeArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let selector_str = selector_to_string(&args.selector);
    let options = args.options.unwrap_or_default();

    let element = tab.wait_for_element(&selector_str)
        .map_err(|e| PluginError::ExecutionFailed(format!("Element not found: {}", e)))?;

    if options.clear_first {
        element.click()
            .map_err(|e| PluginError::ExecutionFailed(format!("Focus failed: {}", e)))?;
        // Select all and delete
        tab.evaluate("element => { element.select(); document.execCommand('delete'); }", false)
            .map_err(|e| PluginError::ExecutionFailed(format!("Clear failed: {}", e)))?;
    }

    element.type_str(&args.text)
        .map_err(|e| PluginError::ExecutionFailed(format!("Type failed: {}", e)))?;

    if options.delay_ms > 0 {
        tokio::time::sleep(Duration::from_millis(options.delay_ms)).await;
    }

    Ok(CallToolResult {
        content: vec![Content::text(format!("⌨️ Typed {} chars into: {}", args.text.len(), selector_str))],
        is_error: Some(false),
    })
}

/// Tool: Wait for condition
pub async fn wait_for(
    args: WaitForArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let timeout = Duration::from_millis(args.options.timeout_ms);

    match &args.options.condition {
        WaitCondition::Navigation => {
            tab.wait_until_navigated_with_timeout(timeout)
                .map_err(|e| PluginError::ExecutionFailed(format!("Navigation timeout: {}", e)))?;
        }
        WaitCondition::Selector(selector) => {
            let sel_str = selector_to_string(selector);
            tab.wait_for_element(&sel_str)
                .map_err(|e| PluginError::ExecutionFailed(format!("Element wait timeout: {}", e)))?;
        }
        WaitCondition::Function(js) => {
            tab.wait_for_function(js, vec![], timeout)
                .map_err(|e| PluginError::ExecutionFailed(format!("Function wait timeout: {}", e)))?;
        }
        WaitCondition::NetworkIdle => {
            tab.wait_for_network_idle(timeout)
                .map_err(|e| PluginError::ExecutionFailed(format!("Network idle timeout: {}", e)))?;
        }
        WaitCondition::RequestIdle => {
            tokio::time::sleep(timeout).await;
        }
    }

    Ok(CallToolResult {
        content: vec![Content::text("⏳ Wait completed".to_string())],
        is_error: Some(false),
    })
}

/// Tool: Extract data
pub async fn extract(
    args: ExtractArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let selector_str = selector_to_string(&args.options.selector);
    let multiple = args.options.multiple;

    let result = if multiple {
        let elements = tab.find_elements(&selector_str)
            .map_err(|e| PluginError::ExecutionFailed(format!("Find elements failed: {}", e)))?;

        let mut values = Vec::new();
        for el in elements {
            let value = if let Some(attr) = &args.options.attribute {
                el.get_attribute(attr)
                    .map_err(|e| PluginError::ExecutionFailed(format!("Get attribute failed: {}", e)))?
                    .unwrap_or_default()
            } else {
                el.get_inner_text()
                    .map_err(|e| PluginError::ExecutionFailed(format!("Get text failed: {}", e)))?
                    .unwrap_or_default()
            };

            // Apply regex if provided
            let value = if let Some(regex_str) = &args.options.regex {
                let regex = regex::Regex::new(regex_str)
                    .map_err(|e| PluginError::ExecutionFailed(format!("Invalid regex: {}", e)))?;
                regex.captures(&value)
                    .and_then(|c| c.get(1).or_else(|| c.get(0)))
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default()
            } else {
                value
            };

            values.push(value);
        }
        json!(values)
    } else {
        let element = tab.wait_for_element(&selector_str)
            .map_err(|e| PluginError::ExecutionFailed(format!("Element not found: {}", e)))?;

        let value = if let Some(attr) = &args.options.attribute {
            element.get_attribute(attr)
                .map_err(|e| PluginError::ExecutionFailed(format!("Get attribute failed: {}", e)))?
                .unwrap_or_default()
        } else {
            element.get_inner_text()
                .map_err(|e| PluginError::ExecutionFailed(format!("Get text failed: {}", e)))?
                .unwrap_or_default()
        };

        // Apply regex if provided
        let value = if let Some(regex_str) = &args.options.regex {
            let regex = regex::Regex::new(regex_str)
                .map_err(|e| PluginError::ExecutionFailed(format!("Invalid regex: {}", e)))?;
            regex.captures(&value)
                .and_then(|c| c.get(1).or_else(|| c.get(0)))
                .map(|m| m.as_str().to_string())
                .unwrap_or_default()
        } else {
            value
        };

        json!(value)
    };

    // Apply transform if provided
    let final_result = if let Some(transform) = &args.options.transform {
        // Would execute JS transform function
        json!({ "raw": result, "transform": transform })
    } else {
        result
    };

    Ok(CallToolResult {
        content: vec![Content::text(format!("📥 Extracted:\n{}", serde_json::to_string_pretty(&final_result).unwrap()))],
        is_error: Some(false),
    })
}

/// Tool: Take screenshot
pub async fn screenshot(
    args: ScreenshotArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let options = args.options.unwrap_or_default();
    let format = match options.format {
        ImageFormat::Png => CaptureScreenshotFormatOption::Png,
        ImageFormat::Jpeg => CaptureScreenshotFormatOption::Jpeg(options.quality.unwrap_or(80)),
        ImageFormat::WebP => CaptureScreenshotFormatOption::WebP(options.quality.unwrap_or(80)),
    };

    let screenshot_data = if options.full_page {
        tab.capture_screenshot(format, None, options.omit_background)
            .map_err(|e| PluginError::ExecutionFailed(format!("Screenshot failed: {}", e)))?
    } else if let Some(clip) = options.clip {
        tab.capture_screenshot(format, Some((
            clip.x, clip.y, clip.width, clip.height
        )), options.omit_background)
            .map_err(|e| PluginError::ExecutionFailed(format!("Screenshot failed: {}", e)))?
    } else {
        tab.capture_screenshot(format, None, options.omit_background)
            .map_err(|e| PluginError::ExecutionFailed(format!("Screenshot failed: {}", e)))?
    };

    let output = match options.encoding {
        ScreenshotEncoding::Base64 => {
            let b64 = general_purpose::STANDARD.encode(&screenshot_data);
            if let Some(path) = args.save_path {
                tokio::fs::write(&path, &screenshot_data).await
                    .map_err(|e| PluginError::ExecutionFailed(format!("Save failed: {}", e)))?;
                format!("📸 Screenshot saved to {} ({} bytes, base64: {} chars)", path, screenshot_data.len(), b64.len())
            } else {
                format!("📸 Screenshot ({} bytes, base64):\n{}", screenshot_data.len(), b64)
            }
        }
        ScreenshotEncoding::Binary => {
            if let Some(path) = args.save_path {
                tokio::fs::write(&path, &screenshot_data).await
                    .map_err(|e| PluginError::ExecutionFailed(format!("Save failed: {}", e)))?;
                format!("📸 Screenshot saved to {} ({} bytes)", path, screenshot_data.len())
            } else {
                format!("📸 Screenshot ({} bytes, binary data)", screenshot_data.len())
            }
        }
        ScreenshotEncoding::File => {
            let path = args.save_path.unwrap_or_else(|| {
                format!("/tmp/screenshot_{}.png", Utc::now().timestamp_millis())
            });
            tokio::fs::write(&path, &screenshot_data).await
                .map_err(|e| PluginError::ExecutionFailed(format!("Save failed: {}", e)))?;
            format!("📸 Screenshot saved to {} ({} bytes)", path, screenshot_data.len())
        }
    };

    Ok(CallToolResult {
        content: vec![Content::text(output)],
        is_error: Some(false),
    })
}

/// Tool: Generate PDF
pub async fn pdf(
    args: PdfArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let options = args.options.unwrap_or_default();

    let pdf_options = headless_chrome::protocol::cdp::Page::PrintToPdfOption {
        landscape: None,
        display_header_footer: None,
        print_background: Some(options.print_background),
        scale: Some(options.scale),
        paper_width: options.format.as_ref().and_then(|f| paper_width(f)),
        paper_height: options.format.as_ref().and_then(|f| paper_height(f)),
        margin_top: options.margin.as_ref().map(|m| m.top.parse().unwrap_or(0.4)),
        margin_bottom: options.margin.as_ref().map(|m| m.bottom.parse().unwrap_or(0.4)),
        margin_left: options.margin.as_ref().map(|m| m.left.parse().unwrap_or(0.4)),
        margin_right: options.margin.as_ref().map(|m| m.right.parse().unwrap_or(0.4)),
        page_ranges: options.page_ranges,
        prefer_css_page_size: None,
        generate_tagged_pdf: None,
        generate_document_outline: None,
    };

    let pdf_data = tab.print_to_pdf(Some(pdf_options))
        .map_err(|e| PluginError::ExecutionFailed(format!("PDF generation failed: {}", e)))?;

    let output = match options.encoding {
        PdfEncoding::Base64 => {
            let b64 = general_purpose::STANDARD.encode(&pdf_data);
            if let Some(path) = args.save_path {
                tokio::fs::write(&path, &pdf_data).await
                    .map_err(|e| PluginError::ExecutionFailed(format!("Save failed: {}", e)))?;
                format!("📄 PDF saved to {} ({} bytes, base64: {} chars)", path, pdf_data.len(), b64.len())
            } else {
                format!("📄 PDF ({} bytes, base64):\n{}", pdf_data.len(), b64)
            }
        }
        PdfEncoding::Binary => {
            if let Some(path) = args.save_path {
                tokio::fs::write(&path, &pdf_data).await
                    .map_err(|e| PluginError::ExecutionFailed(format!("Save failed: {}", e)))?;
                format!("📄 PDF saved to {} ({} bytes)", path, pdf_data.len())
            } else {
                format!("📄 PDF ({} bytes, binary data)", pdf_data.len())
            }
        }
        PdfEncoding::File => {
            let path = args.save_path.unwrap_or_else(|| {
                format!("/tmp/page_{}.pdf", Utc::now().timestamp_millis())
            });
            tokio::fs::write(&path, &pdf_data).await
                .map_err(|e| PluginError::ExecutionFailed(format!("Save failed: {}", e)))?;
            format!("📄 PDF saved to {} ({} bytes)", path, pdf_data.len())
        }
    };

    Ok(CallToolResult {
        content: vec![Content::text(output)],
        is_error: Some(false),
    })
}

fn paper_width(format: &PaperFormat) -> Option<f64> {
    match format {
        PaperFormat::Letter => Some(8.5),
        PaperFormat::Legal => Some(8.5),
        PaperFormat::Tabloid => Some(11.0),
        PaperFormat::Ledger => Some(17.0),
        PaperFormat::A0 => Some(33.1),
        PaperFormat::A1 => Some(23.4),
        PaperFormat::A2 => Some(16.5),
        PaperFormat::A3 => Some(11.7),
        PaperFormat::A4 => Some(8.27),
        PaperFormat::A5 => Some(5.83),
        PaperFormat::A6 => Some(4.13),
    }
}

fn paper_height(format: &PaperFormat) -> Option<f64> {
    match format {
        PaperFormat::Letter => Some(11.0),
        PaperFormat::Legal => Some(14.0),
        PaperFormat::Tabloid => Some(17.0),
        PaperFormat::Ledger => Some(11.0),
        PaperFormat::A0 => Some(46.8),
        PaperFormat::A1 => Some(33.1),
        PaperFormat::A2 => Some(23.4),
        PaperFormat::A3 => Some(16.5),
        PaperFormat::A4 => Some(11.69),
        PaperFormat::A5 => Some(8.27),
        PaperFormat::A6 => Some(5.83),
    }
}

/// Tool: Execute JavaScript
pub async fn execute_js(
    args: ExecuteJsArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let result = if args.await_promise {
        tab.evaluate_async(&args.script, args.args.unwrap_or_default())
            .map_err(|e| PluginError::ExecutionFailed(format!("JS execution failed: {}", e)))?
    } else {
        tab.evaluate(&args.script, false)
            .map_err(|e| PluginError::ExecutionFailed(format!("JS execution failed: {}", e)))?
    };

    let value = serde_json::to_value(result).unwrap_or(json!(null));

    Ok(CallToolResult {
        content: vec![Content::text(format!("⚡ JS Result:\n{}", serde_json::to_string_pretty(&value).unwrap()))],
        is_error: Some(false),
    })
}

/// Tool: Get cookies
pub async fn get_cookies(
    args: GetCookiesArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let cookies = tab.get_cookies()
        .map_err(|e| PluginError::ExecutionFailed(format!("Get cookies failed: {}", e)))?;

    let cookie_list: Vec<Cookie> = cookies.into_iter().map(|c| Cookie {
        name: c.name,
        value: c.value,
        domain: c.domain,
        path: c.path,
        expires: c.expires.map(|t| chrono::DateTime::from_timestamp(t as i64, 0).unwrap_or_else(Utc::now)),
        secure: c.secure,
        http_only: c.http_only,
        same_site: c.same_site,
    }).collect();

    let filtered = if let Some(urls) = args.urls {
        cookie_list.into_iter().filter(|c| {
            urls.iter().any(|u| u.contains(&c.domain))
        }).collect()
    } else {
        cookie_list
    };

    Ok(CallToolResult {
        content: vec![Content::text(format!("🍪 Cookies:\n{}", serde_json::to_string_pretty(&filtered).unwrap()))],
        is_error: Some(false),
    })
}

/// Tool: Set cookies
pub async fn set_cookies(
    args: SetCookiesArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    for cookie in args.cookies {
        let hc_cookie = headless_chrome::protocol::cdp::Network::CookieParam {
            name: cookie.name,
            value: cookie.value,
            domain: Some(cookie.domain),
            path: Some(cookie.path),
            expires: cookie.expires.map(|d| d.timestamp() as f64),
            secure: Some(cookie.secure),
            http_only: Some(cookie.http_only),
            same_site: cookie.same_site.map(|s| match s.as_str() {
                "Strict" => headless_chrome::protocol::cdp::Network::CookieSameSite::Strict,
                "Lax" => headless_chrome::protocol::cdp::Network::CookieSameSite::Lax,
                "None" => headless_chrome::protocol::cdp::Network::CookieSameSite::None,
                _ => headless_chrome::protocol::cdp::Network::CookieSameSite::Lax,
            }),
            priority: None,
            same_party: None,
            source_scheme: None,
            source_port: None,
        };
        tab.set_cookie(hc_cookie)
            .map_err(|e| PluginError::ExecutionFailed(format!("Set cookie failed: {}", e)))?;
    }

    Ok(CallToolResult {
        content: vec![Content::text("🍪 Cookies set successfully".to_string())],
        is_error: Some(false),
    })
}

/// Tool: New tab
pub async fn new_tab(
    args: NewTabArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        let (id, tab) = manager.create_session(args.url.clone())?;
        return Ok(CallToolResult {
            content: vec![Content::text(format!("🆕 New session created: {}", id))],
            is_error: Some(false),
        });
    };

    let browser = manager.browser.as_ref()
        .ok_or_else(|| PluginError::ExecutionFailed("Browser not initialized".to_string()))?;

    let new_tab = browser.new_tab()
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to create tab: {}", e)))?;

    let tab_id = new_tab.get_target_id().to_string();
    let url = args.url.unwrap_or_else(|| "about:blank".to_string());

    if url != "about:blank" {
        new_tab.navigate_to(&url)
            .map_err(|e| PluginError::ExecutionFailed(format!("Navigation failed: {}", e)))?;
        new_tab.wait_until_navigated()
            .map_err(|e| PluginError::ExecutionFailed(format!("Navigation timeout: {}", e)))?;
    }

    let mut session = manager.get_session(&session_id)?.0;
    session.tabs.push(TabInfo {
        id: tab_id.clone(),
        url: url.clone(),
        title: new_tab.get_title().unwrap_or_default(),
        favicon: None,
        is_active: false,
    });
    session.active_tab = session.tabs.len() - 1;

    manager.update_session(&session_id, session)?;

    Ok(CallToolResult {
        content: vec![Content::text(format!("🆕 New tab created: {} ({})", tab_id, url))],
        is_error: Some(false),
    })
}

/// Tool: Switch tab
pub async fn switch_tab(
    args: SwitchTabArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, mut session) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    if args.tab_index >= session.tabs.len() {
        return Err(PluginError::ExecutionFailed(format!("Tab index {} out of bounds", args.tab_index)));
    }

    session.active_tab = args.tab_index;
    session.tabs.iter_mut().enumerate().for_each(|(i, t)| t.is_active = i == args.tab_index);

    manager.update_session(&session_id, session)?;

    Ok(CallToolResult {
        content: vec![Content::text(format!("🔄 Switched to tab {}", args.tab_index))],
        is_error: Some(false),
    })
}

/// Tool: Close tab
pub async fn close_tab(
    args: CloseTabArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, mut session) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let tab_index = args.tab_index.unwrap_or(session.active_tab);

    if tab_index >= session.tabs.len() {
        return Err(PluginError::ExecutionFailed(format!("Tab index {} out of bounds", tab_index)));
    }

    let browser = manager.browser.as_ref()
        .ok_or_else(|| PluginError::ExecutionFailed("Browser not initialized".to_string()))?;

    let tab_id = &session.tabs[tab_index].id;
    if let Some(tab) = browser.get_tab(tab_id) {
        tab.close(false).ok();
    }

    session.tabs.remove(tab_index);

    if session.active_tab >= session.tabs.len() && !session.tabs.is_empty() {
        session.active_tab = session.tabs.len() - 1;
    }
    session.tabs.iter_mut().enumerate().for_each(|(i, t)| t.is_active = i == session.active_tab);

    if session.tabs.is_empty() {
        manager.close_session(&session_id)?;
        return Ok(CallToolResult {
            content: vec![Content::text("🗑️ Last tab closed, session ended".to_string())],
            is_error: Some(false),
        });
    }

    manager.update_session(&session_id, session)?;

    Ok(CallToolResult {
        content: vec![Content::text(format!("🗑️ Closed tab {}", tab_index))],
        is_error: Some(false),
    })
}

/// Tool: List tabs
pub async fn list_tabs(
    args: ListTabsArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let session = if let Some(id) = args.session_id {
        manager.get_session(&id)?.0
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    let tabs_info: Vec<String> = session.tabs.iter().enumerate().map(|(i, t)| {
        format!("  {} [{}] {} - {}",
            if i == session.active_tab { "▶" } else { " " },
            i, t.url, t.title)
    }).collect();

    Ok(CallToolResult {
        content: vec![Content::text(format!("📑 Tabs ({}):\n{}", session.tabs.len(), tabs_info.join("\n")))],
        is_error: Some(false),
    })
}

/// Tool: Get console messages
pub async fn get_console(
    args: GetConsoleArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    // Console messages would be captured via event listeners
    // For now, return placeholder
    Ok(CallToolResult {
        content: vec![Content::text("📋 Console: (event listener needed for full capture)".to_string())],
        is_error: Some(false),
    })
}

/// Tool: Get network events
pub async fn get_network(
    args: GetNetworkArgs,
    manager: &BrowserSessionManager,
) -> PluginResult<CallToolResult> {
    let (session_id, tab) = if let Some(id) = args.session_id {
        manager.get_session(&id)?
    } else {
        return Err(PluginError::ExecutionFailed("No session_id provided".to_string()));
    };

    // Network events would be captured via event listeners
    Ok(CallToolResult {
        content: vec![Content::text("🌐 Network: (event listener needed for full capture)".to_string())],
        is_error: Some(false),
    })
}