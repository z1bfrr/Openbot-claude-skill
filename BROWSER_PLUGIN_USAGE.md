# Browser Plugin Usage Guide

## Overview

The OpenBot Browser Plugin provides comprehensive browser automation capabilities using headless Chrome via the `headless_chrome` crate. It supports navigation, interaction, data extraction, screenshots, PDF generation, and JavaScript execution.

## Quick Start

### 1. Configuration

```toml
[plugins.browser]
enabled = true
headless = true
max_sessions = 10
session_timeout_ms = 300000
default_timeout_ms = 30000
# download_path = "./downloads"
# proxy = "http://proxy:8080"
```

### 2. Run OpenBot

```bash
cd openbot-mcp
cargo build --release
./target/release/openbot
```

## Available Tools

All tools are prefixed with `browser__` and accessible via MCP.

### Create a Session & Navigate
```json
{
  "name": "browser__navigate",
  "arguments": {
    "url": "https://example.com",
    "wait_until": "networkidle",
    "timeout_ms": 30000
  }
}
```
Returns a `session_id` for subsequent operations.

### Click Element
```json
{
  "name": "browser__click",
  "arguments": {
    "session_id": "uuid-here",
    "selector": { "type": "css", "value": "button.submit" },
    "options": { "button": "left", "click_count": 1, "delay_ms": 100 }
  }
}
```

### Type Text
```json
{
  "name": "browser__type",
  "arguments": {
    "session_id": "uuid-here",
    "selector": { "type": "css", "value": "input[name='email']" },
    "text": "user@example.com",
    "options": { "clear_first": true, "delay_ms": 50 }
  }
}
```

### Wait for Condition
```json
{
  "name": "browser__wait_for",
  "arguments": {
    "session_id": "uuid-here",
    "options": {
      "timeout_ms": 10000,
      "condition": { "type": "selector", "value": { "type": "css", "value": ".results" } }
    }
  }
}
```

### Extract Data
```json
{
  "name": "browser__extract",
  "arguments": {
    "session_id": "uuid-here",
    "options": {
      "selector": { "type": "css", "value": ".product" },
      "attribute": "textContent",
      "multiple": true,
      "regex": "Price: \\$(\\d+\\.\\d+)"
    }
  }
}
```

### Screenshot
```json
{
  "name": "browser__screenshot",
  "arguments": {
    "session_id": "uuid-here",
    "options": {
      "format": "png",
      "full_page": true,
      "encoding": "base64"
    },
    "save_path": "./screenshot.png"
  }
}
```

### Generate PDF
```json
{
  "name": "browser__pdf",
  "arguments": {
    "session_id": "uuid-here",
    "options": {
      "format": "a4",
      "print_background": true,
      "encoding": "file"
    },
    "save_path": "./page.pdf"
  }
}
```

### Execute JavaScript
```json
{
  "name": "browser__execute_js",
  "arguments": {
    "session_id": "uuid-here",
    "script": "return document.title",
    "await_promise": false
  }
}
```

### Cookie Management
```json
{
  "name": "browser__get_cookies",
  "arguments": { "session_id": "uuid-here" }
}

{
  "name": "browser__set_cookies",
  "arguments": {
    "session_id": "uuid-here",
    "cookies": [
      { "name": "session", "value": "abc123", "domain": "example.com", "path": "/", "secure": true, "http_only": true }
    ]
  }
}
```

### Tab Management
```json
{
  "name": "browser__new_tab",
  "arguments": { "session_id": "uuid-here", "url": "https://example.com" }
}

{
  "name": "browser__switch_tab",
  "arguments": { "session_id": "uuid-here", "tab_index": 1 }
}

{
  "name": "browser__list_tabs",
  "arguments": { "session_id": "uuid-here" }
}
```

## Selector Types

| Type | Example | Description |
|------|---------|-------------|
| `css` | `"button.submit"` | CSS selector |
| `xpath` | `"//button[@class='submit']"` | XPath expression |
| `text` | `"Click me"` | Text content match |
| `id` | `"submit-btn"` | Element ID |
| `class` | `"submit"` | CSS class |
| `name` | `"email"` | Name attribute |
| `tag` | `"button"` | Tag name |

## Wait Conditions

| Condition | Description |
|-----------|-------------|
| `navigation` | Wait for navigation to complete |
| `selector` | Wait for element to appear |
| `function` | Wait for JS function to return true |
| `networkidle` | Wait for network to be idle |
| `requestidle` | Wait for specified time |

## Screenshot Options

| Option | Description |
|--------|-------------|
| `format` | `png`, `jpeg`, `webp` |
| `quality` | JPEG/WebP quality (1-100) |
| `full_page` | Capture full scrollable page |
| `clip` | Capture specific region |
| `omit_background` | Transparent background |
| `encoding` | `base64`, `binary`, `file` |

## PDF Options

| Option | Description |
|--------|-------------|
| `format` | Paper format: `letter`, `a4`, `a3`, etc. |
| `width`/`height` | Custom dimensions |
| `margin` | Page margins |
| `print_background` | Include background graphics |
| `scale` | Page scale factor |
| `page_ranges` | Pages to print (e.g., "1-3") |
| `encoding` | `base64`, `binary`, `file` |

## Complete Example: Scrape Product Data

```json
// 1. Navigate to page
{
  "name": "browser__navigate",
  "arguments": { "url": "https://shop.example.com/products", "wait_until": "networkidle" }
}

// 2. Wait for products to load
{
  "name": "browser__wait_for",
  "arguments": {
    "session_id": "session-uuid",
    "options": { "condition": { "type": "selector", "value": { "type": "css", "value": ".product-card" } } }
  }
}

// 3. Extract product data
{
  "name": "browser__extract",
  "arguments": {
    "session_id": "session-uuid",
    "options": {
      "selector": { "type": "css", "value": ".product-card" },
      "multiple": true,
      "attribute": "outerHTML"
    }
  }
}

// 4. Take screenshot
{
  "name": "browser__screenshot",
  "arguments": {
    "session_id": "session-uuid",
    "options": { "full_page": true, "format": "png" },
    "save_path": "./products.png"
  }
}
```

## Complete Example: Form Automation

```json
// 1. Navigate to login page
{
  "name": "browser__navigate",
  "arguments": { "url": "https://app.example.com/login" }
}

// 2. Fill credentials
{
  "name": "browser__type",
  "arguments": {
    "session_id": "session-uuid",
    "selector": { "type": "css", "value": "input[name='username']" },
    "text": "myuser",
    "options": { "clear_first": true }
  }
}

{
  "name": "browser__type",
  "arguments": {
    "session_id": "session-uuid",
    "selector": { "type": "css", "value": "input[name='password']" },
    "text": "mypassword",
    "options": { "clear_first": true }
  }
}

// 3. Click login
{
  "name": "browser__click",
  "arguments": {
    "session_id": "session-uuid",
    "selector": { "type": "css", "value": "button[type='submit']" }
  }
}

// 4. Wait for dashboard
{
  "name": "browser__wait_for",
  "arguments": {
    "session_id": "session-uuid",
    "options": { "condition": { "type": "selector", "value": { "type": "css", "value": ".dashboard" } } }
  }
}

// 5. Get cookies for session persistence
{
  "name": "browser__get_cookies",
  "arguments": { "session_id": "session-uuid" }
}
```

## Session Management

- Sessions automatically expire after `session_timeout_ms` (default 5 minutes) of inactivity
- Use `session_id` from `navigate` for all subsequent operations
- Close tabs with `close_tab` - closing the last tab ends the session
- Maximum concurrent sessions: `max_sessions` (default 10)

## Headless vs Headful Mode

- **Headless (default)**: No visible UI, faster, lower resource usage
- **Headful**: Set `headless = false` in config for debugging

## Proxy Support

```toml
[plugins.browser]
proxy = "http://username:password@proxy.example.com:8080"
```

## Security Notes

- Sessions are isolated - cookies/storage don't persist across sessions unless explicitly managed
- Use `set_cookies` to restore authenticated sessions
- File downloads go to `download_path` if configured
- JavaScript execution has full page access - be careful with untrusted scripts

## Tags

#openbot #browser #automation #headless-chrome #scraping #screenshot #pdf #testing