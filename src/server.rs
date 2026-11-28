use std::sync::Arc;

use rmcp::{
    ErrorData as McpError, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Content, ServerCapabilities, ServerInfo},
    schemars, tool, tool_handler, tool_router,
};

use crate::cdp::{self, LiveConnection};
use crate::commands;
use crate::config::BrowserConfig;

// -- Tool parameter structs --

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct NavigateParams {
    #[schemars(description = "The URL to navigate to")]
    pub url: String,
    #[schemars(description = "Navigate this specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever navigates its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct EvaluateJsParams {
    #[schemars(description = "JavaScript expression to evaluate in the page context")]
    pub expression: String,
    #[schemars(description = "Run this in a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ClickParams {
    #[schemars(description = "CSS selector of the element to click")]
    pub selector: String,
    #[schemars(description = "Click within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct TypeTextParams {
    #[schemars(description = "CSS selector of the element to type into")]
    pub selector: String,
    #[schemars(description = "The text to type")]
    pub text: String,
    #[schemars(description = "Clear the field before typing (select all + delete). Default: false")]
    pub clear: Option<bool>,
    #[schemars(description = "Type within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WaitForParams {
    #[schemars(description = "CSS selector to wait for")]
    pub selector: String,
    #[schemars(description = "Maximum time to wait in milliseconds (default: 5000)")]
    pub timeout_ms: Option<u64>,
    #[schemars(description = "Wait within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ScrollParams {
    #[schemars(description = "Pixels to scroll horizontally (positive = right)")]
    pub x: Option<f64>,
    #[schemars(description = "Pixels to scroll vertically (positive = down)")]
    pub y: Option<f64>,
    #[schemars(description = "Scroll within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WheelParams {
    #[schemars(description = "Notches to turn the mouse wheel: positive turns the page down, negative turns it up. Each notch is one real wheel event of 100 pixels.")]
    pub notches: i32,
    #[schemars(description = "Where the pointer rests while the wheel turns, in pixels from the window's left edge; the middle of the window when x and y are not both given")]
    pub x: Option<f64>,
    #[schemars(description = "Where the pointer rests while the wheel turns, in pixels from the window's top edge; the middle of the window when x and y are not both given")]
    pub y: Option<f64>,
    #[schemars(description = "Turn the wheel in a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SelectOptionParams {
    #[schemars(description = "CSS selector of the <select> element")]
    pub selector: String,
    #[schemars(description = "The value attribute of the option to select")]
    pub value: String,
    #[schemars(description = "Select within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SwitchTabParams {
    #[schemars(description = "The target ID of the tab to switch to (from list_tabs)")]
    pub target_id: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct NewTabParams {
    #[schemars(description = "URL to open in the new tab (default: about:blank)")]
    pub url: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct CloseTabParams {
    #[schemars(description = "The target ID of the tab to close (from list_tabs)")]
    pub target_id: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct InspectParams {
    #[schemars(description = "CSS selector to inspect (default: body)")]
    pub selector: Option<String>,
    #[schemars(description = "Maximum depth to traverse (default: 4)")]
    pub max_depth: Option<u32>,
    #[schemars(description = "Inspect within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PointInspectParams {
    #[schemars(description = "X coordinate (pixels from left)")]
    pub x: f64,
    #[schemars(description = "Y coordinate (pixels from top)")]
    pub y: f64,
    #[schemars(description = "Inspect within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct QueryElementsParams {
    #[schemars(description = "CSS selector to find matching elements")]
    pub selector: String,
    #[schemars(description = "Query within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ClickTextParams {
    #[schemars(description = "The text to search for in element content (case-insensitive substring match)")]
    pub text: String,
    #[schemars(description = "HTML tag to limit search to (e.g. \"button\", \"a\"). Default: \"*\" (all elements)")]
    pub tag: Option<String>,
    #[schemars(description = "Click within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ClickLinkParams {
    #[schemars(description = "The text to search for in interactive elements (case-insensitive substring match)")]
    pub text: String,
    #[schemars(description = "Which match to click if multiple elements share the same text (0-based). Default: 0 (first match)")]
    pub index: Option<usize>,
    #[schemars(description = "Click within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct HoverParams {
    #[schemars(description = "CSS selector of the element to hover over")]
    pub selector: String,
    #[schemars(description = "Hover within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PressKeyParams {
    #[schemars(description = "Key to press (e.g. \"Enter\", \"Tab\", \"Escape\", \"ArrowDown\", \"Backspace\", \"Space\")")]
    pub key: String,
    #[schemars(description = "Press within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GetAttributeParams {
    #[schemars(description = "CSS selector of the element")]
    pub selector: String,
    #[schemars(description = "Attribute name to read (e.g. \"href\", \"src\", \"data-id\", \"value\")")]
    pub attribute: String,
    #[schemars(description = "Read within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ReadTextParams {
    #[schemars(description = "CSS selector to read text from")]
    pub selector: String,
    #[schemars(description = "Read within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct FillFormParams {
    #[schemars(description = "CSS selector of the form or container element")]
    pub selector: String,
    #[schemars(description = "JSON object mapping field names/selectors to values, e.g. {\"#email\": \"test@example.com\", \"#name\": \"John\"}")]
    pub fields: std::collections::HashMap<String, String>,
    #[schemars(description = "Fill within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WaitForNavigationParams {
    #[schemars(description = "Maximum time to wait in milliseconds (default: 10000)")]
    pub timeout_ms: Option<u64>,
    #[schemars(description = "Wait within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GetCookiesParams {
    #[schemars(description = "Optional URL filter — only return cookies for this domain. If omitted, returns cookies for the current page.")]
    pub url: Option<String>,
    #[schemars(description = "Read within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WaitForTextParams {
    #[schemars(description = "Text to wait for (case-insensitive substring match)")]
    pub text: String,
    #[schemars(description = "CSS selector of the container element to search within (default: body)")]
    pub selector: Option<String>,
    #[schemars(description = "Maximum time to wait in milliseconds (default: 5000)")]
    pub timeout_ms: Option<u64>,
    #[schemars(description = "Wait within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SetCookieParams {
    #[schemars(description = "Cookie name")]
    pub name: String,
    #[schemars(description = "Cookie value")]
    pub value: String,
    #[schemars(description = "URL to associate the cookie with (used to infer domain/path if not provided)")]
    pub url: Option<String>,
    #[schemars(description = "Cookie domain (e.g. \".example.com\")")]
    pub domain: Option<String>,
    #[schemars(description = "Cookie path (default: \"/\")")]
    pub path: Option<String>,
    #[schemars(description = "Set within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct UploadFileParams {
    #[schemars(description = "CSS selector of the <input type=\"file\"> element")]
    pub selector: String,
    #[schemars(description = "Absolute path to the file to upload")]
    pub file_path: String,
    #[schemars(description = "A piece of the URL of the frame whose document holds the input (e.g. \"payments.google.com\"), when the input lives inside an iframe rather than the page's own document. Without it the page's own document is searched.")]
    pub frame: Option<String>,
    #[schemars(description = "Upload within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct TypeTextAtParams {
    #[schemars(description = "X coordinate, in CSS pixels of the viewport, of the field to type into (inside an iframe or not)")]
    pub x: f64,
    #[schemars(description = "Y coordinate, in CSS pixels of the viewport, of that field")]
    pub y: f64,
    #[schemars(description = "The text to type")]
    pub text: String,
    #[schemars(description = "Type within a specific tab (target_id from list_tabs/new_tab) instead of the default tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DropFileParams {
    #[schemars(description = "Absolute path to the file to drop")]
    pub file_path: String,
    #[schemars(description = "X coordinate, in CSS pixels of the viewport, of the drop zone (inside an iframe or not)")]
    pub x: f64,
    #[schemars(description = "Y coordinate, in CSS pixels of the viewport, of the drop zone")]
    pub y: f64,
    #[schemars(description = "Drop within a specific tab (target_id from list_tabs/new_tab) instead of the default tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ReadFrameTextParams {
    #[schemars(description = "A piece of the URL of the iframe whose text to read (e.g. \"payments.google.com\")")]
    pub frame: String,
    #[schemars(description = "Read within a specific tab (target_id from list_tabs/new_tab) instead of the default tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct UploadFileViaChooserParams {
    #[schemars(description = "Absolute path to the file to upload")]
    pub file_path: String,
    #[schemars(description = "X coordinate, in CSS pixels of the viewport, of the control that opens the file picker (a Browse button, inside an iframe or not)")]
    pub x: f64,
    #[schemars(description = "Y coordinate, in CSS pixels of the viewport, of that control")]
    pub y: f64,
    #[schemars(description = "How long to wait for the picker to open after the click, in milliseconds (default 10000)")]
    pub timeout_ms: Option<u64>,
    #[schemars(description = "Upload within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct HandleDialogParams {
    #[schemars(description = "true to accept (OK/Yes), false to dismiss (Cancel/No)")]
    pub accept: bool,
    #[schemars(description = "Text to enter for prompt dialogs")]
    pub prompt_text: Option<String>,
    #[schemars(description = "Handle the dialog within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct KeyboardChordParams {
    #[schemars(description = "Key chord to press, e.g. \"Ctrl+A\", \"Ctrl+Shift+T\", \"Alt+F4\". Modifier names: Ctrl, Alt, Shift, Meta.")]
    pub chord: String,
    #[schemars(description = "Press within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DoubleClickParams {
    #[schemars(description = "CSS selector of the element to double-click")]
    pub selector: String,
    #[schemars(description = "Double-click within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DragParams {
    #[schemars(description = "CSS selector of the element to drag from (preferred over from_x/from_y)")]
    pub from_selector: Option<String>,
    #[schemars(description = "CSS selector of the element to drag to (preferred over to_x/to_y)")]
    pub to_selector: Option<String>,
    #[schemars(description = "X coordinate to start drag (used when from_selector not provided)")]
    pub from_x: Option<f64>,
    #[schemars(description = "Y coordinate to start drag (used when from_selector not provided)")]
    pub from_y: Option<f64>,
    #[schemars(description = "X coordinate to drag to (used when to_selector not provided)")]
    pub to_x: Option<f64>,
    #[schemars(description = "Y coordinate to drag to (used when to_selector not provided)")]
    pub to_y: Option<f64>,
    #[schemars(description = "Number of intermediate steps for smooth drag (default: 10)")]
    pub steps: Option<u32>,
    #[schemars(description = "Drag within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SetViewportParams {
    #[schemars(description = "Viewport width in pixels")]
    pub width: u32,
    #[schemars(description = "Viewport height in pixels")]
    pub height: u32,
    #[schemars(description = "Set within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GetConsoleMessagesParams {
    #[schemars(description = "Filter by level: \"log\", \"info\", \"warn\", \"error\", \"debug\". Omit for all.")]
    pub level: Option<String>,
    #[schemars(description = "Clear the console log buffer after reading (default: false)")]
    pub clear: Option<bool>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ListNetworkRequestsParams {
    #[schemars(description = "Filter by URL substring (case-insensitive). Omit for all.")]
    pub url_filter: Option<String>,
    #[schemars(description = "Clear the network log buffer after reading (default: false)")]
    pub clear: Option<bool>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DownloadFileParams {
    #[schemars(description = "URL of the file to download")]
    pub url: String,
    #[schemars(description = "Absolute local path to save the file to")]
    pub save_path: String,
    #[schemars(description = "Forward cookies from a specific tab (target_id from list_tabs/new_tab) instead of the default tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ElementScreenshotParams {
    #[schemars(description = "CSS selector of the element to screenshot")]
    pub selector: String,
    #[schemars(description = "Screenshot within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SavePdfParams {
    #[schemars(description = "Absolute local path to save the PDF file")]
    pub save_path: String,
    #[schemars(description = "Save within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ReadFormParams {
    #[schemars(description = "CSS selector for the form or container (default: entire page)")]
    pub selector: Option<String>,
    #[schemars(description = "Read within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ClearStorageParams {
    #[schemars(description = "Storage types to clear (comma-separated): cookies, local_storage, session_storage, indexeddb, cache_storage, all. Default: all")]
    pub storage_types: Option<String>,
    #[schemars(description = "Also clear browser HTTP cache. Default: true")]
    pub clear_cache: Option<bool>,
    #[schemars(description = "Clear within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExtensionEvalParams {
    #[schemars(description = "Action: 'list' to show running extensions, 'eval' to run JS in an extension's service worker")]
    pub action: String,
    #[schemars(description = "Filter extensions by name or URL (substring match, case-insensitive). Used by both 'list' and 'eval'.")]
    pub query: Option<String>,
    #[schemars(description = "JavaScript to evaluate in the extension's service worker context. Required for 'eval' action. Runs with userGesture=true so chrome.sidePanel.open() etc. work.")]
    pub expression: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ToggleParams {
    #[schemars(description = "Label text, nearby text, or name/id of the checkbox or radio button to toggle (case-insensitive substring match)")]
    pub label: String,
    #[schemars(description = "Force a specific state: true = checked, false = unchecked. Omit to toggle.")]
    pub checked: Option<bool>,
    #[schemars(description = "Toggle within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct InspectStylesParams {
    #[schemars(description = "CSS selector of the element to inspect")]
    pub selector: String,
    #[schemars(description = "Specific CSS properties to inspect (e.g. [\"font-size\", \"color\", \"padding\"]). Omit for common layout/typography properties.")]
    pub properties: Option<Vec<String>>,
    #[schemars(description = "Inspect within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct EmulateDeviceParams {
    #[schemars(description = "Device preset: 'iPhone 14', 'iPhone 14 Pro', 'Pixel 7', 'iPad Air', 'Galaxy S21', or 'reset' to clear emulation")]
    pub device: Option<String>,
    #[schemars(description = "Custom viewport width (used when device preset is not specified)")]
    pub width: Option<u32>,
    #[schemars(description = "Custom viewport height")]
    pub height: Option<u32>,
    #[schemars(description = "Custom user agent string")]
    pub user_agent: Option<String>,
    #[schemars(description = "Enable touch events. Default: true for mobile presets")]
    pub touch: Option<bool>,
    #[schemars(description = "Device scale factor. Default: from preset or 1")]
    pub device_scale_factor: Option<f64>,
    #[schemars(description = "Emulate within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ChainParams {
    #[schemars(description = "Array of actions to execute sequentially with natural delays between them. Each action is an object with an \"action\" field and the parameters for that action.\n\nSupported actions and their parameters:\n- click: { selector } — click by CSS selector\n- click_text: { text, tag? } — click by visible text\n- click_link: { text, index? } — click interactive element by text\n- type_text: { selector, text, clear? } — type into a field\n- press_key: { key } — press a key (Enter, Tab, Escape, etc.)\n- keyboard_chord: { chord } — key combo (Ctrl+A, Ctrl+Shift+T, etc.)\n- select_option: { selector, value } — select dropdown option\n- scroll: { x?, y? } — scroll by pixels\n- wheel: { notches, x?, y? } — turn the mouse wheel by whole notches (real wheel events, 100 px each, positive is down)\n- wait_for: { selector, timeout_ms? } — wait for element to appear\n- wait_for_text: { text, selector?, timeout_ms? } — wait for text to appear\n- navigate: { url } — navigate to URL\n- evaluate_js: { expression } — run JavaScript\n- toggle: { label, checked? } — toggle checkbox/radio by label text\n\nExample: [{\"action\":\"click_text\",\"text\":\"Email\"},{\"action\":\"type_text\",\"selector\":\"#email\",\"text\":\"hi@example.com\"},{\"action\":\"press_key\",\"key\":\"Tab\"},{\"action\":\"type_text\",\"selector\":\"#password\",\"text\":\"secret\"},{\"action\":\"click_text\",\"text\":\"Sign in\"}]")]
    pub steps: Vec<serde_json::Value>,
    #[schemars(description = "Base delay between steps in milliseconds. Each step sleeps for this duration ±100ms (randomized). Default: 1000")]
    pub delay_ms: Option<u64>,
    #[schemars(description = "Run this chain within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ScreenshotParams {
    #[schemars(description = "Screenshot a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ReadPageParams {
    #[schemars(description = "Read a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GetUrlParams {
    #[schemars(description = "Read a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct NavHistoryParams {
    #[schemars(description = "Navigate history within a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct AccessibilitySnapshotParams {
    #[schemars(description = "Snapshot a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GetPageMetricsParams {
    #[schemars(description = "Read metrics from a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DiscoverWebmcpToolsParams {
    #[schemars(description = "Check a specific tab (target_id from list_tabs/new_tab) instead of the default tab. Pass this for concurrent multi-agent use so each agent only ever touches its own tab.")]
    pub target_id: Option<String>,
}

// -- Shared JS helpers --

/// Build JS that finds the first visible, in-viewport element matching a selector.
/// Returns JS that resolves to `{ x, y }` or `null`.
fn js_find_visible_element(selector: &str) -> String {
    format!(
        r#"(async () => {{
            const els = document.querySelectorAll({sel});
            if (!els.length) return null;
            const vw = window.innerWidth;
            const vh = window.innerHeight;
            for (const el of els) {{
                const r = el.getBoundingClientRect();
                if (r.width === 0 || r.height === 0) continue;
                el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                const rect = el.getBoundingClientRect();
                const cx = rect.x + rect.width / 2;
                const cy = rect.y + rect.height / 2;
                if (cx < 0 || cy < 0 || cx > vw || cy > vh) continue;
                // Verify this element (or a child/parent) is actually at these coordinates
                const hit = document.elementFromPoint(cx, cy);
                if (hit && (el.contains(hit) || hit.contains(el) || hit === el)) {{
                    return {{ x: cx, y: cy }};
                }}
            }}
            return null;
        }})()"#,
        sel = serde_json::to_string(selector).unwrap()
    )
}

/// Build JS that finds the first visible element matching selector and focuses it.
/// Optionally selects all text (for clearing). Returns JS that resolves to `true` or `false`.
fn js_focus_visible_element(selector: &str, should_clear: bool) -> String {
    format!(
        r#"(async () => {{
            const els = document.querySelectorAll({sel});
            for (const el of els) {{
                const r = el.getBoundingClientRect();
                if (r.width === 0 || r.height === 0) continue;
                el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                el.focus();
                if ({clear}) el.select();
                return true;
            }}
            return false;
        }})()"#,
        sel = serde_json::to_string(selector).unwrap(),
        clear = should_clear
    )
}

// -- Event buffer data --

#[derive(Debug, Clone)]
pub struct ConsoleEntry {
    pub level: String,
    pub text: String,
    #[allow(dead_code)] // stored for future sorting/filtering
    pub timestamp: f64,
}

#[derive(Debug, Clone)]
pub struct NetworkEntry {
    pub request_id: String,
    pub url: String,
    pub method: String,
    pub status: Option<u16>,
    #[allow(dead_code)] // stored for future sorting/filtering
    pub timestamp: f64,
}

#[derive(Debug, Clone)]
pub struct PendingDialog {
    pub dialog_type: String,
    pub message: String,
    #[allow(dead_code)] // stored for prompt dialog forwarding
    pub default_prompt: String,
}

// -- Chord parsing --

/// Parse "Ctrl+Shift+A" → (modifiers_bitmask, key_string).
/// Modifiers: Alt=1, Ctrl=2, Meta=4, Shift=8.
fn parse_chord(chord: &str) -> (u32, String) {
    let parts: Vec<&str> = chord.split('+').collect();
    let mut modifiers = 0u32;
    let mut key_part = String::new();

    for part in &parts {
        match part.trim().to_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= 2,
            "alt" => modifiers |= 1,
            "meta" | "cmd" | "super" | "win" => modifiers |= 4,
            "shift" => modifiers |= 8,
            _ => key_part = part.trim().to_owned(),
        }
    }

    // Single letter: lowercase normally, uppercase if Shift
    let key = if key_part.len() == 1 && key_part.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
        if modifiers & 8 != 0 { key_part.to_uppercase() } else { key_part.to_lowercase() }
    } else {
        // Named key like "Enter", "F5" — capitalize first letter
        let mut chars = key_part.chars();
        match chars.next() {
            None => key_part,
            Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        }
    };

    (modifiers, key)
}

/// An HTTP client for the DevTools /json endpoint, bounded by a timeout. A browser
/// mid-restore accepts the TCP connection but can be slow to answer — without a
/// timeout the request hangs forever (reqwest has no default). With one, a wedged
/// endpoint surfaces as an Err that the caller flows into reconnect.
fn devtools_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

// -- Device emulation presets --

/// Returns (width, height, device_scale_factor, mobile, user_agent) for known device presets.
fn device_preset(name: &str) -> Option<(u32, u32, f64, bool, &'static str)> {
    match name.to_lowercase().replace(' ', "").as_str() {
        "iphone14" => Some((390, 844, 3.0, true,
            "Mozilla/5.0 (iPhone; CPU iPhone OS 16_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.0 Mobile/15E148 Safari/604.1")),
        "iphone14pro" | "iphone14promax" => Some((393, 852, 3.0, true,
            "Mozilla/5.0 (iPhone; CPU iPhone OS 16_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.0 Mobile/15E148 Safari/604.1")),
        "pixel7" => Some((412, 915, 2.625, true,
            "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/116.0.0.0 Mobile Safari/537.36")),
        "ipadair" | "ipad" => Some((820, 1180, 2.0, true,
            "Mozilla/5.0 (iPad; CPU OS 16_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.0 Mobile/15E148 Safari/604.1")),
        "galaxys21" | "samsungs21" => Some((360, 800, 3.0, true,
            "Mozilla/5.0 (Linux; Android 12; SM-G991B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/116.0.0.0 Mobile Safari/537.36")),
        _ => None,
    }
}

// -- Accessibility tree rendering --

fn render_ax_tree(nodes: &[serde_json::Value]) -> String {
    use std::collections::HashMap;

    let mut by_id: HashMap<&str, &serde_json::Value> = HashMap::new();
    for node in nodes {
        if let Some(id) = node.get("nodeId").and_then(|v| v.as_str()) {
            by_id.insert(id, node);
        }
    }

    // Root = no parentId, or parent not in the map
    let mut root_ids: Vec<&str> = Vec::new();
    for node in nodes {
        let id = match node.get("nodeId").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => continue,
        };
        let has_parent_in_tree = node
            .get("parentId")
            .and_then(|v| v.as_str())
            .map(|p| by_id.contains_key(p))
            .unwrap_or(false);
        if !has_parent_in_tree {
            root_ids.push(id);
        }
    }

    let mut output = String::new();
    for root_id in &root_ids {
        ax_walk(root_id, &by_id, 0, &mut output);
    }
    output
}

fn ax_walk(
    node_id: &str,
    by_id: &std::collections::HashMap<&str, &serde_json::Value>,
    depth: usize,
    output: &mut String,
) {
    let node = match by_id.get(node_id) {
        Some(n) => n,
        None => return,
    };

    let role = node
        .get("role")
        .and_then(|r| r.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    let ignored = node.get("ignored").and_then(|v| v.as_bool()).unwrap_or(false);
    let skip = ignored || role == "none" || role == "ignored";

    if !skip {
        let name = node
            .get("name")
            .and_then(|n| n.get("value"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty());

        let indent = "  ".repeat(depth);
        if let Some(n) = name {
            output.push_str(&format!("{indent}[{role}] \"{n}\"\n"));
        } else {
            output.push_str(&format!("{indent}[{role}]\n"));
        }
    }

    let next_depth = if skip { depth } else { depth + 1 };

    if let Some(children) = node.get("childIds").and_then(|v| v.as_array()) {
        for child_id in children {
            if let Some(id) = child_id.as_str() {
                ax_walk(id, by_id, next_depth, output);
            }
        }
    }
}

// -- MCP Server --

#[derive(Debug, Clone)]
pub struct CausewayServer {
    live: Arc<LiveConnection>,
    port: u16,
    browser_config: Arc<BrowserConfig>,
    /// The target ID of the tab we consider "ours". try_reconnect returns here.
    sticky_target: Arc<tokio::sync::Mutex<Option<String>>>,
    console_log: Arc<tokio::sync::Mutex<Vec<ConsoleEntry>>>,
    network_log: Arc<tokio::sync::Mutex<Vec<NetworkEntry>>>,
    pending_dialog: Arc<tokio::sync::Mutex<Option<PendingDialog>>>,
    /// URL + title snapshot taken before click/submit actions, for navigation detection.
    /// Keyed by target_id so concurrent agents acting on different tabs never
    /// read back a sibling's snapshot.
    pre_nav_snapshot: Arc<tokio::sync::Mutex<std::collections::HashMap<String, (String, String)>>>,
    /// Guard so only one try_reconnect runs at a time — concurrent failures share the result.
    reconnect_guard: Arc<tokio::sync::Mutex<()>>,
    /// First navigate opens a new tab so concurrent sessions don't fight over tabs.
    first_navigate: Arc<std::sync::atomic::AtomicBool>,
    /// Locked-in browserContextId (profile). Set on first sticky connect, used to
    /// filter list_tabs and create new tabs in the same profile.
    sticky_browser_context_id: Arc<tokio::sync::Mutex<Option<String>>>,
    tool_router: ToolRouter<Self>,
}

/// The backend node id of the first <input type="file"> in a node described whole (DOM.describeNode
/// with pierce): its children, its shadow roots and the documents of the frames inside it are all walked.
fn first_file_input_backend_node_id(node: &serde_json::Value) -> Option<i64> {
    let is_input = node.get("nodeName").and_then(|n| n.as_str()) == Some("INPUT");
    if is_input {
        let attributes: Vec<&str> = node.get("attributes").and_then(|a| a.as_array()).into_iter().flatten()
            .filter_map(|a| a.as_str()).collect();
        let is_file = attributes.chunks(2).any(|pair| pair.len() == 2 && pair[0].eq_ignore_ascii_case("type") && pair[1].eq_ignore_ascii_case("file"));
        if is_file {
            return node.get("backendNodeId").and_then(|n| n.as_i64());
        }
    }
    let inside = ["children", "shadowRoots"].iter()
        .filter_map(|key| node.get(*key).and_then(|v| v.as_array()))
        .flatten()
        .chain(node.get("contentDocument").into_iter())
        .chain(node.get("templateContent").into_iter());
    for child in inside {
        if let Some(found) = first_file_input_backend_node_id(child) {
            return Some(found);
        }
    }
    None
}

/// Every non-blank text node inside a node described whole, in document order: children, shadow roots
/// and the documents of frames inside it are all walked; script and style text is left out.
fn collect_text_nodes(node: &serde_json::Value, lines: &mut Vec<String>) {
    let name = node.get("nodeName").and_then(|n| n.as_str()).unwrap_or("");
    if name == "SCRIPT" || name == "STYLE" || name == "NOSCRIPT" {
        return;
    }
    if node.get("nodeType").and_then(|t| t.as_i64()) == Some(3) {
        let text = node.get("nodeValue").and_then(|v| v.as_str()).unwrap_or("").trim();
        if !text.is_empty() {
            lines.push(text.to_owned());
        }
        return;
    }
    let inside = ["children", "shadowRoots"].iter()
        .filter_map(|key| node.get(*key).and_then(|v| v.as_array()))
        .flatten()
        .chain(node.get("contentDocument").into_iter());
    for child in inside {
        collect_text_nodes(child, lines);
    }
}

#[tool_router]
impl CausewayServer {
    pub fn new(live: Arc<LiveConnection>, port: u16, browser_config: BrowserConfig) -> Self {
        Self {
            live,
            port,
            browser_config: Arc::new(browser_config),
            sticky_target: Arc::new(tokio::sync::Mutex::new(None)),
            reconnect_guard: Arc::new(tokio::sync::Mutex::new(())),
            console_log: Arc::new(tokio::sync::Mutex::new(Vec::new())),
            network_log: Arc::new(tokio::sync::Mutex::new(Vec::new())),
            pending_dialog: Arc::new(tokio::sync::Mutex::new(None)),
            pre_nav_snapshot: Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
            first_navigate: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            sticky_browser_context_id: Arc::new(tokio::sync::Mutex::new(None)),
            tool_router: Self::tool_router(),
        }
    }

    /// Look up the browserContextId of a given target. Returns None if not found.
    async fn target_browser_context_id(&self, target_id: &str) -> Option<String> {
        let result = self.exec_browser_reconnect("Target.getTargets", serde_json::json!({})).await.ok()?;
        let targets = result.get("targetInfos")?.as_array()?;
        for t in targets {
            if t.get("targetId").and_then(|v| v.as_str()) == Some(target_id) {
                return t.get("browserContextId").and_then(|v| v.as_str()).map(|s| s.to_owned());
            }
        }
        None
    }

    /// Capture the browserContextId of the current sticky target if we don't have one yet.
    async fn ensure_sticky_context(&self) {
        let mut guard = self.sticky_browser_context_id.lock().await;
        if guard.is_some() { return; }
        let sticky = self.sticky_target.lock().await.clone();
        let target_id = match sticky {
            Some(t) => t,
            None => return,
        };
        if let Some(ctx_id) = self.target_browser_context_id(&target_id).await {
            tracing::info!("Locked Causeway to browserContextId (profile): {ctx_id}");
            *guard = Some(ctx_id);
        }
    }

    #[tool(description = "Navigate the browser to a URL. Returns the page title after loading.")]
    async fn navigate(
        &self,
        Parameters(NavigateParams { url, target_id }): Parameters<NavigateParams>,
    ) -> Result<CallToolResult, McpError> {
        // An explicit target_id names the caller's own tab directly — never touch
        // the shared sticky default, so concurrent agents can't steal each other's tab.
        let effective_target: Option<String> = if let Some(tid) = target_id {
            self.first_navigate.store(false, std::sync::atomic::Ordering::Relaxed);
            self.execute_reconnect(Some(tid.as_str()), commands::navigate(&url))
                .await
                .map_err(|e| McpError::internal_error(format!("Navigate failed: {e}"), None))?;
            Some(tid)
        } else if self.first_navigate.swap(false, std::sync::atomic::Ordering::Relaxed) {
            // First navigate of this session: open a new tab so we don't hijack another session's tab.
            let mut opened: Option<String> = None;
            // Ensure browser is running (lazy init triggers reconnect if needed)
            if self.live.get().await.is_none() {
                self.try_reconnect().await.map_err(|msg| McpError::internal_error(msg, None))?;
            }
            // Lock onto our profile (browserContextId) before creating the tab
            let result = self.create_target_in_locked_profile(&url).await;
            if let Ok(res) = result {
                if let Some(new_target_id) = res.get("targetId").and_then(|v| v.as_str()) {
                    let tid = new_target_id.to_owned();
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    if self.attach_to_target(&tid).await.is_ok() {
                        *self.sticky_target.lock().await = Some(tid.clone());
                        opened = Some(tid);
                        // Fall through to the wait-for-load + title logic below
                    }
                }
            }
            // If new tab failed for any reason, fall through to normal navigate
            opened
        } else {
            // Normal navigate: default/sticky tab
            self.execute_reconnect(None, commands::navigate(&url))
                .await
                .map_err(|e| McpError::internal_error(format!("Navigate failed: {e}"), None))?;
            None
        };
        let target = effective_target.as_deref();

        // Wait for the page to fully load (readyState = 'complete'). 8s cap.
        let _ = self.execute_reconnect(target, commands::evaluate(
            "new Promise(resolve => {
                if (document.readyState === 'complete') { resolve(); return; }
                window.addEventListener('load', () => resolve(), { once: true });
                setTimeout(resolve, 8000);
            })",
        ))
        .await;

        let title_result = self.execute_reconnect(target, commands::evaluate("document.title"))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to get title: {e}"), None))?;

        let title = title_result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("(unknown)");

        let url_result = self.execute_reconnect(target, commands::evaluate("window.location.href"))
            .await
            .ok();

        let current_url = url_result
            .as_ref()
            .and_then(|r| r.get("result"))
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or(&url);

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Navigated to: {current_url}\nTitle: {title}"
        ))]))
    }

    #[tool(description = "Take a screenshot of the current page. Returns the image as base64 WebP (smaller than PNG).")]
    async fn screenshot(
        &self,
        Parameters(ScreenshotParams { target_id }): Parameters<ScreenshotParams>,
    ) -> Result<CallToolResult, McpError> {
        let target_id = target_id.as_deref();
        // Cascade down quality until under 5MB base64 (~3.75MB decoded)
        const MAX_BASE64: usize = 5_000_000;
        const MAX_DIM: f64 = 2000.0;
        let qualities: &[u8] = &[80, 50, 30, 15];

        // Get viewport dimensions + devicePixelRatio (actual image pixels = logical × DPR)
        let dims_result = self.execute_reconnect(target_id, commands::evaluate(
            "JSON.stringify({ w: window.innerWidth, h: window.innerHeight, dpr: window.devicePixelRatio })"
        )).await.ok();
        let (vw, vh, dpr) = dims_result
            .as_ref()
            .and_then(|r| r.get("result")?.get("value")?.as_str())
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .map(|v| (
                v.get("w").and_then(|n| n.as_f64()).unwrap_or(1280.0),
                v.get("h").and_then(|n| n.as_f64()).unwrap_or(800.0),
                v.get("dpr").and_then(|n| n.as_f64()).unwrap_or(1.0),
            ))
            .unwrap_or((1280.0, 800.0, 1.0));

        // Actual output pixels = logical × DPR. Scale down if that exceeds 2000.
        let max_output_dim = vw.max(vh) * dpr;
        let scale = if max_output_dim > MAX_DIM { MAX_DIM / max_output_dim } else { 1.0 };

        let mut final_data = String::new();
        let mut used_quality = 80u8;
        for &q in qualities {
            let params = if scale < 1.0 {
                serde_json::json!({
                    "format": "webp",
                    "quality": q,
                    "clip": { "x": 0, "y": 0, "width": vw, "height": vh, "scale": scale },
                })
            } else {
                serde_json::json!({ "format": "webp", "quality": q })
            };

            let result = self.exec_with_reconnect(target_id, "Page.captureScreenshot", params)
                .await
                .map_err(|e| McpError::internal_error(format!("Screenshot failed: {e}"), None))?;

            let data = result
                .get("data")
                .and_then(|d| d.as_str())
                .ok_or_else(|| McpError::internal_error("No screenshot data returned".to_owned(), None))?;

            final_data = data.to_owned();
            used_quality = q;
            if final_data.len() <= MAX_BASE64 {
                break;
            }
            tracing::info!("Screenshot {:.1}MB at quality {q}, retrying lower", final_data.len() as f64 / 1_000_000.0);
        }

        let size_kb = final_data.len() / 1024;

        if final_data.len() > MAX_BASE64 {
            return Ok(CallToolResult::success(vec![Content::text(format!(
                "Screenshot too large even at lowest quality ({size_kb}KB base64). Use accessibility_snapshot or read_page instead."
            ))]));
        }

        let scale_note = if scale < 1.0 {
            format!(" @{:.0}% ({}×{})", scale * 100.0, (vw * dpr * scale) as u32, (vh * dpr * scale) as u32)
        } else {
            String::new()
        };

        Ok(CallToolResult::success(vec![
            Content::image(final_data, "image/webp"),
            Content::text(format!("{size_kb}KB (q{used_quality}){scale_note}")),
        ]))
    }

    #[tool(description = "Read the text content of the current page. Returns the visible text.")]
    async fn read_page(
        &self,
        Parameters(ReadPageParams { target_id }): Parameters<ReadPageParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate("document.body.innerText"))
            .await
            .map_err(|e| McpError::internal_error(format!("Read page failed: {e}"), None))?;

        let text = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("(empty page)");

        // Truncate if extremely long to avoid overwhelming context
        let truncated = if text.len() > 10000 {
            format!("{}...\n\n[Truncated — {} total characters]", &text[..10000], text.len())
        } else {
            text.to_owned()
        };

        Ok(CallToolResult::success(vec![Content::text(truncated)]))
    }

    #[tool(description = "Read text content from a specific element by CSS selector. More focused than read_page — avoids overwhelming output on complex pages.")]
    async fn read_text(
        &self,
        Parameters(ReadTextParams { selector, target_id }): Parameters<ReadTextParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = format!(
            r#"(() => {{
                const el = document.querySelector({sel});
                if (!el) return null;
                return el.innerText.trim();
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap()
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Read text failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"));

        match value {
            Some(v) if !v.is_null() => {
                let text = v.as_str().unwrap_or("(non-text content)");
                let truncated = if text.len() > 10000 {
                    format!("{}...\n\n[Truncated — {} total characters]", &text[..10000], text.len())
                } else {
                    text.to_owned()
                };
                Ok(CallToolResult::success(vec![Content::text(truncated)]))
            }
            _ => Err(McpError::invalid_params(
                format!("Element not found: {selector}"),
                None,
            )),
        }
    }

    #[tool(description = "Get browser cookies, optionally filtered by URL. Uses CDP Network.getCookies for full cookie details including httpOnly and secure cookies not visible to JavaScript.")]
    async fn get_cookies(
        &self,
        Parameters(GetCookiesParams { url, target_id }): Parameters<GetCookiesParams>,
    ) -> Result<CallToolResult, McpError> {
        let params = match &url {
            Some(u) => serde_json::json!({ "urls": [u] }),
            None => serde_json::json!({}),
        };

        let result = self.exec_with_reconnect(target_id.as_deref(), "Network.getCookies", params)
            .await
            .map_err(|e| McpError::internal_error(format!("Get cookies failed: {e}"), None))?;

        let cookies = result
            .get("cookies")
            .and_then(|c| c.as_array());

        match cookies {
            Some(arr) => {
                let summary: Vec<String> = arr.iter().map(|c| {
                    let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                    let domain = c.get("domain").and_then(|v| v.as_str()).unwrap_or("?");
                    let value_preview = c.get("value")
                        .and_then(|v| v.as_str())
                        .map(|v| if v.len() > 40 { format!("{}...", &v[..40]) } else { v.to_owned() })
                        .unwrap_or_default();
                    let secure = c.get("secure").and_then(|v| v.as_bool()).unwrap_or(false);
                    let http_only = c.get("httpOnly").and_then(|v| v.as_bool()).unwrap_or(false);
                    let flags = format!("{}{}",
                        if secure { "Secure " } else { "" },
                        if http_only { "HttpOnly" } else { "" }
                    );
                    format!("{name} ({domain}) = {value_preview} [{flags}]")
                }).collect();

                Ok(CallToolResult::success(vec![Content::text(format!(
                    "{} cookies:\n{}",
                    arr.len(),
                    summary.join("\n")
                ))]))
            }
            None => Ok(CallToolResult::success(vec![Content::text(
                "No cookies found".to_owned()
            )])),
        }
    }

    #[tool(description = "Set a browser cookie. Use url to infer domain/path, or provide domain/path explicitly.")]
    async fn set_cookie(
        &self,
        Parameters(SetCookieParams { name, value, url, domain, path, target_id }): Parameters<SetCookieParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self.execute_reconnect(target_id.as_deref(), commands::set_cookie(
            &name,
            &value,
            url.as_deref(),
            domain.as_deref(),
            path.as_deref(),
        ))
        .await
        .map_err(|e| McpError::internal_error(format!("Set cookie failed: {e}"), None))?;

        let success = result.get("success").and_then(|v| v.as_bool()).unwrap_or(false);
        if success {
            Ok(CallToolResult::success(vec![Content::text(format!("Set cookie: {name}"))]))
        } else {
            Err(McpError::internal_error(
                format!("Cookie '{name}' was not set — check domain/url is valid for the current page"),
                None,
            ))
        }
    }

    #[tool(description = "Wait until specific text appears on the page. Polls the container element every 200ms. Case-insensitive substring match.")]
    async fn wait_for_text(
        &self,
        Parameters(WaitForTextParams { text, selector, timeout_ms, target_id }): Parameters<WaitForTextParams>,
    ) -> Result<CallToolResult, McpError> {
        let timeout = timeout_ms.unwrap_or(5000);
        let interval = 200u64;
        let max_attempts = timeout / interval;
        let container = selector.as_deref().unwrap_or("body");
        let needle = text.to_lowercase();

        for _ in 0..max_attempts {
            let js = format!(
                r#"(() => {{
                    const el = document.querySelector({sel});
                    return el ? el.innerText.toLowerCase().includes({needle}) : false;
                }})()"#,
                sel = serde_json::to_string(container).unwrap(),
                needle = serde_json::to_string(&needle).unwrap(),
            );

            let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
                .await
                .map_err(|e| McpError::internal_error(format!("Text check failed: {e}"), None))?;

            let found = result
                .get("result")
                .and_then(|r| r.get("value"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if found {
                return Ok(CallToolResult::success(vec![Content::text(format!(
                    "Text found: \"{text}\""
                ))]));
            }

            tokio::time::sleep(std::time::Duration::from_millis(interval)).await;
        }

        Err(McpError::internal_error(
            format!("Text \"{text}\" not found within {timeout}ms"),
            None,
        ))
    }

    #[tool(description = "Set files on a <input type=\"file\"> element via CDP — bypasses the OS file picker entirely, no dialog opens. Provide the absolute path to the file. When the input lives inside an iframe (a payments or identity frame, say), name the frame by a piece of its URL and the input is found in that frame's own document.")]
    async fn upload_file(
        &self,
        Parameters(UploadFileParams { selector, file_path, frame, target_id }): Parameters<UploadFileParams>,
    ) -> Result<CallToolResult, McpError> {
        // Verify the file exists before attempting to set it.
        let path = std::path::Path::new(&file_path);
        if !path.exists() {
            return Err(McpError::invalid_params(
                format!("File not found: {file_path}"),
                None,
            ));
        }

        let filename = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&file_path);

        if let Some(url_piece) = frame.as_deref() {
            // The input is in a frame's document. Scripts in the page cannot reach a frame of another
            // origin, but the DOM agent can: find the iframe by its URL, step into its document, find
            // the input there, and set the file on it by its node id.
            let root = self.execute_reconnect(target_id.as_deref(), commands::get_document_root())
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to read the page's document: {e}"), None))?
                .get("root").and_then(|r| r.get("nodeId")).and_then(|n| n.as_i64())
                .ok_or_else(|| McpError::internal_error("The page's document has no node id".to_owned(), None))?;
            let iframe_selector = format!("iframe[src*={}]", serde_json::to_string(url_piece).unwrap());
            let iframe = self.execute_reconnect(target_id.as_deref(), commands::query_selector_in(root, &iframe_selector))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to look for the frame: {e}"), None))?
                .get("nodeId").and_then(|n| n.as_i64()).filter(|n| *n != 0)
                .ok_or_else(|| McpError::invalid_params(
                    format!("No frame whose URL contains \"{url_piece}\" is in the page"),
                    None,
                ))?;
            let described = self.execute_reconnect(target_id.as_deref(), commands::describe_node_with_its_document(iframe))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to describe the frame: {e}"), None))?;
            let document_backend_id = described
                .get("node").and_then(|n| n.get("contentDocument")).and_then(|d| d.get("backendNodeId")).and_then(|n| n.as_i64())
                .ok_or_else(|| McpError::internal_error(
                    format!("The frame whose URL contains \"{url_piece}\" has no document the DOM agent can see (an out-of-process frame)"),
                    None,
                ))?;
            let frame_document = self.execute_reconnect(target_id.as_deref(), commands::push_backend_nodes(&[document_backend_id]))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to address the frame's document: {e}"), None))?
                .get("nodeIds").and_then(|ids| ids.as_array()).and_then(|ids| ids.first()).and_then(|n| n.as_i64())
                .ok_or_else(|| McpError::internal_error("The frame's document was given no node id".to_owned(), None))?;
            let found = self.execute_reconnect(target_id.as_deref(), commands::query_selector_in(frame_document, &selector))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to find element in the frame: {e}"), None))?;
            let node_id = found.get("nodeId").and_then(|v| v.as_i64()).filter(|n| *n != 0);
            if let Some(node_id) = node_id {
                self.execute_reconnect(target_id.as_deref(), commands::set_file_input_files_by_node(node_id, &[file_path.clone()]))
                    .await
                    .map_err(|e| McpError::internal_error(format!("Failed to set file: {e}"), None))?;
                return Ok(CallToolResult::success(vec![Content::text(format!(
                    "Uploaded '{filename}' to '{selector}' in the frame whose URL contains \"{url_piece}\""
                ))]));
            }
            // A selector query stops at shadow roots and at frames inside the frame. The frame described
            // whole, shadow roots and nested documents included, still holds its first file input.
            let whole = self.execute_reconnect(target_id.as_deref(), commands::describe_node_whole(iframe))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to describe the frame whole: {e}"), None))?;
            let backend_node_id = whole
                .get("node")
                .and_then(first_file_input_backend_node_id)
                .ok_or_else(|| McpError::invalid_params(
                    format!("No file input anywhere in the frame whose URL contains \"{url_piece}\" (its shadow roots and nested frames included); '{selector}' found nothing either"),
                    None,
                ))?;
            self.execute_reconnect(target_id.as_deref(), commands::set_file_input_files_by_backend_node(backend_node_id, &[file_path.clone()]))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to set file: {e}"), None))?;
            return Ok(CallToolResult::success(vec![Content::text(format!(
                "Uploaded '{filename}' to the first file input inside the frame whose URL contains \"{url_piece}\" (in a shadow root or nested frame; '{selector}' itself found nothing)"
            ))]));
        }

        // Get a remote object reference to the input element (not returnByValue — we need objectId).
        let js = format!(
            "document.querySelector({sel})",
            sel = serde_json::to_string(&selector).unwrap()
        );
        let ref_result = self.execute_reconnect(target_id.as_deref(), commands::evaluate_ref(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to find element: {e}"), None))?;

        let object_id = ref_result
            .get("result")
            .and_then(|r| r.get("objectId"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| McpError::invalid_params(
                format!("Element not found: {selector}"),
                None,
            ))?
            .to_owned();

        // Set the file directly via objectId — no OS picker, no dialog, completely silent.
        self.execute_reconnect(target_id.as_deref(), commands::set_file_input_files(&object_id, &[file_path.clone()]))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to set file: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Uploaded '{filename}' to '{selector}'"
        ))]))
    }

    #[tool(description = "Click a field at its coordinates and type text into it, for fields inside an iframe of another origin that no selector can reach. The click gives the field focus; the text is inserted as a paste would be. Select the field's existing text first (keyboard_chord Ctrl+A after a click) if it must be replaced.")]
    async fn type_text_at(
        &self,
        Parameters(TypeTextAtParams { x, y, text, target_id }): Parameters<TypeTextAtParams>,
    ) -> Result<CallToolResult, McpError> {
        self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to click the field at ({x}, {y}): {e}"), None))?;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        self.execute_reconnect(target_id.as_deref(), commands::insert_text(&text))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to type into the field at ({x}, {y}): {e}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(format!(
            "Typed {} characters into the field at ({x}, {y})", text.chars().count()
        ))]))
    }

    #[tool(description = "Drop a file onto a drop zone, as dragging it in from the desktop would: the drag enters, hovers and drops at the coordinates, carrying the real file. For drop zones that take files without a visible input, inside an iframe or not. No OS dialog opens.")]
    async fn drop_file(
        &self,
        Parameters(DropFileParams { file_path, x, y, target_id }): Parameters<DropFileParams>,
    ) -> Result<CallToolResult, McpError> {
        let path = std::path::Path::new(&file_path);
        if !path.exists() {
            return Err(McpError::invalid_params(format!("File not found: {file_path}"), None));
        }
        let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or(&file_path).to_owned();
        self.execute_seq_reconnect(target_id.as_deref(), commands::drop_files(x, y, &[file_path.clone()]))
            .await
            .map_err(|e| McpError::internal_error(format!("Drop failed: {e}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(format!(
            "Dropped '{filename}' at ({x}, {y})"
        ))]))
    }

    #[tool(description = "Read the text of an iframe of another origin (a payments or identity frame, say), which page scripts and read_page cannot reach: the frame is found by a piece of its URL and its document is read whole by the DOM agent, shadow roots included. Returns the frame's text nodes in document order, one per line.")]
    async fn read_frame_text(
        &self,
        Parameters(ReadFrameTextParams { frame, target_id }): Parameters<ReadFrameTextParams>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.execute_reconnect(target_id.as_deref(), commands::get_document_root())
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to read the page's document: {e}"), None))?
            .get("root").and_then(|r| r.get("nodeId")).and_then(|n| n.as_i64())
            .ok_or_else(|| McpError::internal_error("The page's document has no node id".to_owned(), None))?;
        let iframe_selector = format!("iframe[src*={}]", serde_json::to_string(&frame).unwrap());
        let iframe = self.execute_reconnect(target_id.as_deref(), commands::query_selector_in(root, &iframe_selector))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to look for the frame: {e}"), None))?
            .get("nodeId").and_then(|n| n.as_i64()).filter(|n| *n != 0)
            .ok_or_else(|| McpError::invalid_params(format!("No frame whose URL contains \"{frame}\" is in the page"), None))?;
        let whole = self.execute_reconnect(target_id.as_deref(), commands::describe_node_whole(iframe))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to describe the frame whole: {e}"), None))?;
        let mut lines: Vec<String> = Vec::new();
        if let Some(node) = whole.get("node") {
            collect_text_nodes(node, &mut lines);
        }
        if lines.is_empty() {
            return Ok(CallToolResult::success(vec![Content::text(format!(
                "The frame whose URL contains \"{frame}\" has no text the DOM agent can see (an out-of-process frame, or still loading)"
            ))]));
        }
        Ok(CallToolResult::success(vec![Content::text(lines.join("\n"))]))
    }

    #[tool(description = "Upload a file through the page's own file picker: the browser's file chooser is intercepted, the control that opens it (a Browse button, inside an iframe or not) is clicked at its coordinates, and the file is handed to the input the browser names. No OS dialog opens. For an input that exists only after the click, or that lives in a frame of another origin.")]
    async fn upload_file_via_chooser(
        &self,
        Parameters(UploadFileViaChooserParams { file_path, x, y, timeout_ms, target_id }): Parameters<UploadFileViaChooserParams>,
    ) -> Result<CallToolResult, McpError> {
        let path = std::path::Path::new(&file_path);
        if !path.exists() {
            return Err(McpError::invalid_params(format!("File not found: {file_path}"), None));
        }
        let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or(&file_path).to_owned();

        self.execute_reconnect(target_id.as_deref(), commands::intercept_file_chooser(true))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to intercept the file chooser: {e}"), None))?;

        // Listen before clicking, on this tab's own session, so the picker's announcement is not missed
        // and a sibling tab's picker is not mistaken for ours.
        let (mut receiver, my_session_id) = {
            let conn = self.live.get().await.ok_or(McpError::internal_error("Not connected", None))?;
            let receiver = cdp::subscribe_events(&conn);
            let session_id = self.session_for(target_id.as_deref()).await.ok().map(|(_, sid)| sid);
            (receiver, session_id)
        };

        self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to click the control at ({x}, {y}): {e}"), None))?;

        let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(timeout_ms.unwrap_or(10_000));
        let mut opened: Option<serde_json::Value> = None;
        while opened.is_none() {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() { break; }
            match tokio::time::timeout(remaining, receiver.recv()).await {
                Ok(Ok(event)) if event.method == "Page.fileChooserOpened" && event.session_id.as_deref() == my_session_id.as_deref() => {
                    opened = Some(event.params);
                }
                Ok(Ok(_)) => {}
                Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => continue,
                Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => break,
                Err(_) => break,
            }
        }
        // The interception is lifted whether or not a picker opened, so the page is left as it was found.
        self.execute_reconnect(target_id.as_deref(), commands::intercept_file_chooser(false)).await.ok();

        let params = opened.ok_or_else(|| McpError::internal_error(
            format!("No file chooser opened within the wait after clicking ({x}, {y}); nothing was uploaded"),
            None,
        ))?;
        let backend_node_id = params.get("backendNodeId").and_then(|n| n.as_i64()).ok_or_else(|| McpError::internal_error(
            "The page opened its file picker without a file input (the File System Access API); the browser offers no way to hand that picker a file".to_owned(),
            None,
        ))?;
        self.execute_reconnect(target_id.as_deref(), commands::set_file_input_files_by_backend_node(backend_node_id, &[file_path.clone()]))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to set file: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Uploaded '{filename}' through the file picker opened by the control at ({x}, {y})"
        ))]))
    }

    #[tool(description = "Execute JavaScript in the page context and return the result.")]
    async fn evaluate_js(
        &self,
        Parameters(EvaluateJsParams { expression, target_id }): Parameters<EvaluateJsParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&expression))
            .await
            .map_err(|e| McpError::internal_error(format!("JS evaluation failed: {e}"), None))?;

        // Check for exceptions. On SPA navigation teardown, retry once after a short delay.
        if let Some(exception) = result.get("exceptionDetails") {
            let msg = exception
                .get("exception")
                .and_then(|e| e.get("description"))
                .and_then(|d| d.as_str())
                .unwrap_or("Unknown JS error");

            if msg.contains("global scope") || msg.contains("Cannot read properties of undefined") {
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                let retry = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&expression))
                    .await
                    .map_err(|e| McpError::internal_error(format!("JS evaluation failed: {e}"), None))?;
                if retry.get("exceptionDetails").is_none() {
                    let value = retry
                        .get("result")
                        .and_then(|r| r.get("value"))
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                    let output = if value.is_string() {
                        value.as_str().unwrap().to_owned()
                    } else {
                        serde_json::to_string_pretty(&value).unwrap_or_else(|_| format!("{value:?}"))
                    };
                    return Ok(CallToolResult::success(vec![Content::text(output)]));
                }
            }

            return Ok(CallToolResult::success(vec![Content::text(format!(
                "JS Error: {msg}"
            ))]));
        }

        let value = result
            .get("result")
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        let output = if value.is_string() {
            value.as_str().unwrap().to_owned()
        } else {
            serde_json::to_string_pretty(&value).unwrap_or_else(|_| format!("{value:?}"))
        };

        Ok(CallToolResult::success(vec![Content::text(output)]))
    }

    #[tool(description = "Click an element on the page by CSS selector.")]
    async fn click(
        &self,
        Parameters(ClickParams { selector, target_id }): Parameters<ClickParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = js_find_visible_element(&selector);

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to find element: {e}"), None))?;

        let coords = result
            .get("result")
            .and_then(|r| r.get("value"))
            .ok_or_else(|| {
                McpError::invalid_params(format!("No visible, in-viewport element found for: {selector}"), None)
            })?;

        if coords.is_null() {
            return Err(McpError::invalid_params(
                format!("No visible, in-viewport element found for: {selector}"),
                None,
            ));
        }

        let x = coords.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let y = coords.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);

        self.snapshot_pre_nav(target_id.as_deref()).await;
        self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y))
            .await
            .map_err(|e| McpError::internal_error(format!("Click failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Clicked '{selector}' at ({x:.0}, {y:.0})"
        ))]))
    }

    #[tool(description = "Click an element by its visible text content. More reliable than CSS selectors on dynamic UIs. Finds the first visible, in-viewport element whose text, value, or aria-label contains the search string. Works on buttons, links, inputs (including submit buttons by their value), and any element with text.")]
    async fn click_text(
        &self,
        Parameters(ClickTextParams { text, tag, target_id }): Parameters<ClickTextParams>,
    ) -> Result<CallToolResult, McpError> {
        let tag_filter = tag.as_deref().unwrap_or("*");

        let js = format!(
            r#"(async () => {{
                const searchText = {text}.toLowerCase();
                const els = document.querySelectorAll({tag});
                const vw = window.innerWidth;
                const vh = window.innerHeight;
                const candidates = [];
                for (const el of els) {{
                    const elText = (el.textContent || '').trim().toLowerCase();
                    const elValue = (el.value || el.getAttribute('aria-label') || '').trim().toLowerCase();
                    if (!elText.includes(searchText) && !elValue.includes(searchText)) continue;
                    const r = el.getBoundingClientRect();
                    if (r.width === 0 || r.height === 0) continue;
                    const matchLen = elText.includes(searchText) ? elText.length : elValue.length;
                    candidates.push({{ el, len: matchLen }});
                }}
                candidates.sort((a, b) => a.len - b.len);
                for (const {{ el }} of candidates) {{
                    el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                    const rect = el.getBoundingClientRect();
                    const cx = rect.x + rect.width / 2;
                    const cy = rect.y + rect.height / 2;
                    if (cx >= 0 && cy >= 0 && cx <= vw && cy <= vh) {{
                        return {{ x: cx, y: cy, matched: el.textContent.trim().substring(0, 80) }};
                    }}
                }}
                return null;
            }})()"#,
            text = serde_json::to_string(&text).unwrap(),
            tag = serde_json::to_string(tag_filter).unwrap()
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to find element: {e}"), None))?;

        let coords = result
            .get("result")
            .and_then(|r| r.get("value"))
            .ok_or_else(|| {
                McpError::invalid_params(
                    format!("No visible element found containing text: \"{text}\""),
                    None,
                )
            })?;

        if coords.is_null() {
            return Err(McpError::invalid_params(
                format!("No visible element found containing text: \"{text}\""),
                None,
            ));
        }

        let x = coords.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let y = coords.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let matched = coords
            .get("matched")
            .and_then(|v| v.as_str())
            .unwrap_or("(unknown)");

        self.snapshot_pre_nav(target_id.as_deref()).await;
        self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y))
            .await
            .map_err(|e| McpError::internal_error(format!("Click failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Clicked element with text \"{matched}\" at ({x:.0}, {y:.0})"
        ))]))
    }

    #[tool(description = "Click an interactive element (link, button, input) by its visible text. Only matches clickable elements. Use index to disambiguate when multiple elements share the same text.")]
    async fn click_link(
        &self,
        Parameters(ClickLinkParams { text, index, target_id }): Parameters<ClickLinkParams>,
    ) -> Result<CallToolResult, McpError> {
        let idx = index.unwrap_or(0);

        let js = format!(
            r#"(async () => {{
                const searchText = {text}.toLowerCase();
                const selector = 'a, button, input, select, textarea, [role="button"], [role="link"], [onclick], [tabindex]';
                const els = document.querySelectorAll(selector);
                const vw = window.innerWidth;
                const vh = window.innerHeight;
                const matches = [];
                for (const el of els) {{
                    const elText = (el.textContent || el.value || el.getAttribute('aria-label') || '').trim().toLowerCase();
                    if (!elText.includes(searchText)) continue;
                    const r = el.getBoundingClientRect();
                    if (r.width === 0 || r.height === 0) continue;
                    matches.push({{ el, len: elText.length }});
                }}
                matches.sort((a, b) => a.len - b.len);
                if ({idx} >= matches.length) return {{ error: 'Index ' + {idx} + ' out of range, found ' + matches.length + ' matches' }};
                const chosen = matches[{idx}];
                chosen.el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                const rect = chosen.el.getBoundingClientRect();
                const cx = rect.x + rect.width / 2;
                const cy = rect.y + rect.height / 2;
                if (cx >= 0 && cy >= 0 && cx <= vw && cy <= vh) {{
                    return {{ x: cx, y: cy, matched: (chosen.el.textContent || chosen.el.value || '').trim().substring(0, 80), total: matches.length }};
                }}
                return null;
            }})()"#,
            text = serde_json::to_string(&text).unwrap(),
            idx = idx,
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to find element: {e}"), None))?;

        let coords = result
            .get("result")
            .and_then(|r| r.get("value"))
            .ok_or_else(|| {
                McpError::invalid_params(
                    format!("No interactive element found containing text: \"{text}\""),
                    None,
                )
            })?;

        if coords.is_null() {
            return Err(McpError::invalid_params(
                format!("No interactive element found containing text: \"{text}\""),
                None,
            ));
        }

        if let Some(err) = coords.get("error").and_then(|v| v.as_str()) {
            return Err(McpError::invalid_params(err.to_owned(), None));
        }

        let x = coords.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let y = coords.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let matched = coords
            .get("matched")
            .and_then(|v| v.as_str())
            .unwrap_or("(unknown)");
        let total = coords.get("total").and_then(|v| v.as_u64()).unwrap_or(1);

        self.snapshot_pre_nav(target_id.as_deref()).await;
        self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y))
            .await
            .map_err(|e| McpError::internal_error(format!("Click failed: {e}"), None))?;

        let mut msg = format!("Clicked \"{matched}\" at ({x:.0}, {y:.0})");
        if total > 1 {
            msg.push_str(&format!(" (match {}/{total})", idx + 1));
        }
        Ok(CallToolResult::success(vec![Content::text(msg)]))
    }

    #[tool(description = "Type text into an element on the page. Focuses the element first, then types character by character.")]
    async fn type_text(
        &self,
        Parameters(TypeTextParams { selector, text, clear, target_id }): Parameters<TypeTextParams>,
    ) -> Result<CallToolResult, McpError> {
        let should_clear = clear.unwrap_or(false);
        let js = js_focus_visible_element(&selector, should_clear);

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to focus element: {e}"), None))?;

        let focused = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if !focused {
            return Err(McpError::invalid_params(
                format!("Element not found or not focusable: {selector}"),
                None,
            ));
        }

        // Type each character (replaces selected text if clear was used)
        self.execute_seq_reconnect(target_id.as_deref(), commands::type_text(&text))
            .await
            .map_err(|e| McpError::internal_error(format!("Type failed: {e}"), None))?;

        let action = if should_clear { "Cleared and typed" } else { "Typed" };
        Ok(CallToolResult::success(vec![Content::text(format!(
            "{action} {len} characters into '{selector}'",
            len = text.len()
        ))]))
    }

    #[tool(description = "Read all form fields on the page or within a container. Returns each field's tag, type, name, id, label, value, placeholder, and whether it's required/disabled. Great for understanding a form before filling it.")]
    async fn read_form(
        &self,
        Parameters(ReadFormParams { selector, target_id }): Parameters<ReadFormParams>,
    ) -> Result<CallToolResult, McpError> {
        let sel = selector.as_deref().unwrap_or("body");
        let js = format!(
            r#"(() => {{
                const container = document.querySelector({sel});
                if (!container) return {{ error: "Container not found" }};
                const fields = container.querySelectorAll('input, select, textarea, [contenteditable="true"]');
                const results = [];
                for (const el of fields) {{
                    if (el.type === 'hidden' && !el.name) continue;
                    const label = el.labels?.[0]?.textContent?.trim()
                        || el.getAttribute('aria-label')
                        || el.closest('label')?.textContent?.trim()
                        || '';
                    const entry = {{
                        tag: el.tagName.toLowerCase(),
                        type: el.type || null,
                        name: el.name || null,
                        id: el.id || null,
                        label: label || null,
                        value: el.tagName === 'SELECT'
                            ? el.options[el.selectedIndex]?.text || el.value
                            : el.isContentEditable
                                ? el.textContent
                                : el.value || null,
                        placeholder: el.placeholder || null,
                        required: el.required || false,
                        disabled: el.disabled || false,
                    }};
                    if (el.tagName === 'SELECT') {{
                        entry.options = Array.from(el.options).map(o => ({{ value: o.value, text: o.text, selected: o.selected }}));
                    }}
                    if (el.type === 'checkbox' || el.type === 'radio') {{
                        entry.checked = el.checked;
                    }}
                    results.push(entry);
                }}
                return {{ count: results.length, fields: results }};
            }})()"#,
            sel = serde_json::to_string(sel).unwrap()
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Read form failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"));

        if let Some(v) = value {
            if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
                return Err(McpError::invalid_params(err.to_owned(), None));
            }
            Ok(CallToolResult::success(vec![Content::text(
                serde_json::to_string_pretty(v).unwrap_or_else(|_| format!("{v}"))
            )]))
        } else {
            Ok(CallToolResult::success(vec![Content::text("No form data returned")]))
        }
    }

    #[tool(description = "Fill multiple form fields at once. Takes a JSON object mapping CSS selectors to values. Each field is focused, cleared, and typed into.")]
    async fn fill_form(
        &self,
        Parameters(FillFormParams { selector, fields, target_id }): Parameters<FillFormParams>,
    ) -> Result<CallToolResult, McpError> {
        let fields_json = serde_json::to_string(&fields).unwrap();
        let js = format!(
            r#"(async () => {{
                const container = document.querySelector({sel});
                if (!container) return {{ error: "Container not found" }};
                const fields = {fields};
                const results = [];
                for (const [fieldSel, value] of Object.entries(fields)) {{
                    const el = container.querySelector(fieldSel) || document.querySelector(fieldSel);
                    if (!el) {{
                        results.push({{ field: fieldSel, status: "not_found" }});
                        continue;
                    }}
                    el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
                    el.focus();
                    el.select();
                    results.push({{ field: fieldSel, status: "focused" }});
                }}
                return {{ ok: true, count: results.length, results: results }};
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap(),
            fields = fields_json
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Fill form failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"));

        if let Some(v) = value {
            if v.get("error").is_some() {
                return Err(McpError::invalid_params(
                    format!("Container not found: {selector}"),
                    None,
                ));
            }
        }

        // Now type into each field sequentially
        let mut filled = Vec::new();
        for (field_sel, field_value) in &fields {
            // Focus the field
            let focus_js = format!(
                r#"(() => {{
                    const container = document.querySelector({sel});
                    const el = container ? (container.querySelector({field}) || document.querySelector({field})) : document.querySelector({field});
                    if (!el) return false;
                    el.focus();
                    el.select();
                    return true;
                }})()"#,
                sel = serde_json::to_string(&selector).unwrap(),
                field = serde_json::to_string(field_sel).unwrap()
            );

            let focus_result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&focus_js))
                .await
                .map_err(|e| McpError::internal_error(format!("Focus failed: {e}"), None))?;

            let focused = focus_result
                .get("result")
                .and_then(|r| r.get("value"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if focused {
                self.execute_seq_reconnect(target_id.as_deref(), commands::type_text(field_value))
                    .await
                    .map_err(|e| McpError::internal_error(format!("Type failed: {e}"), None))?;
                filled.push(format!("{field_sel}: \"{field_value}\""));
            } else {
                filled.push(format!("{field_sel}: NOT FOUND"));
            }
        }

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Filled {} fields:\n{}",
            filled.len(),
            filled.join("\n")
        ))]))
    }

    #[tool(description = "Wait for an element matching a CSS selector to appear in the DOM.")]
    async fn wait_for(
        &self,
        Parameters(WaitForParams {
            selector,
            timeout_ms,
            target_id,
        }): Parameters<WaitForParams>,
    ) -> Result<CallToolResult, McpError> {
        let timeout = timeout_ms.unwrap_or(5000);
        let interval = 200u64;
        let max_attempts = timeout / interval;

        for _ in 0..max_attempts {
            let js = format!(
                "document.querySelector({sel}) !== null",
                sel = serde_json::to_string(&selector).unwrap()
            );

            let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
                .await
                .map_err(|e| McpError::internal_error(format!("Wait check failed: {e}"), None))?;

            let found = result
                .get("result")
                .and_then(|r| r.get("value"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if found {
                return Ok(CallToolResult::success(vec![Content::text(format!(
                    "Element '{selector}' found"
                ))]));
            }

            tokio::time::sleep(std::time::Duration::from_millis(interval)).await;
        }

        Err(McpError::internal_error(
            format!("Timeout waiting for '{selector}' after {timeout}ms"),
            None,
        ))
    }

    #[tool(description = "Scroll the page by a given number of pixels.")]
    async fn scroll(
        &self,
        Parameters(ScrollParams { x, y, target_id }): Parameters<ScrollParams>,
    ) -> Result<CallToolResult, McpError> {
        let scroll_x = x.unwrap_or(0.0);
        let scroll_y = y.unwrap_or(0.0);

        self.execute_reconnect(target_id.as_deref(), commands::scroll(scroll_x, scroll_y))
            .await
            .map_err(|e| McpError::internal_error(format!("Scroll failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Scrolled by ({scroll_x:.0}, {scroll_y:.0})"
        ))]))
    }

    #[tool(description = "Turn the mouse wheel by whole notches, the way a hand on a wheel mouse scrolls. The pointer moves to one point in the page (the middle of the window unless x and y are given), then each notch is a real mouse-wheel event of 100 pixels, with the 40 to 110 ms gap a turning wheel leaves between notches. Positive notches turn the page down, negative turn it up. The page receives genuine wheel input, where scroll moves it by script.")]
    async fn wheel(
        &self,
        Parameters(WheelParams { notches, x, y, target_id }): Parameters<WheelParams>,
    ) -> Result<CallToolResult, McpError> {
        let (point_x, point_y) = self.turn_the_wheel(target_id.as_deref(), notches, x, y)
            .await
            .map_err(|e| McpError::internal_error(format!("Wheel failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Turned the wheel {notches} notches at ({point_x:.0}, {point_y:.0})"
        ))]))
    }

    #[tool(description = "Hover over an element by CSS selector. Useful for revealing dropdown menus, tooltips, or hover states.")]
    async fn hover(
        &self,
        Parameters(HoverParams { selector, target_id }): Parameters<HoverParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = js_find_visible_element(&selector);

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to find element: {e}"), None))?;

        let coords = result
            .get("result")
            .and_then(|r| r.get("value"));

        match coords {
            Some(v) if !v.is_null() => {
                let x = v.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let y = v.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);

                self.execute_reconnect(target_id.as_deref(), commands::hover(x, y))
                    .await
                    .map_err(|e| McpError::internal_error(format!("Hover failed: {e}"), None))?;

                Ok(CallToolResult::success(vec![Content::text(format!(
                    "Hovered over '{selector}' at ({x:.0}, {y:.0})"
                ))]))
            }
            _ => Err(McpError::invalid_params(
                format!("No visible, in-viewport element found for: {selector}"),
                None,
            )),
        }
    }

    #[tool(description = "Press a keyboard key (Enter, Tab, Escape, ArrowDown, Backspace, Space, etc.). Useful for form submission, navigation, and closing dialogs.")]
    async fn press_key(
        &self,
        Parameters(PressKeyParams { key, target_id }): Parameters<PressKeyParams>,
    ) -> Result<CallToolResult, McpError> {
        self.execute_seq_reconnect(target_id.as_deref(), commands::press_key(&key))
            .await
            .map_err(|e| McpError::internal_error(format!("Key press failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Pressed key: {key}"
        ))]))
    }

    #[tool(description = "Read an attribute value from the first matching element. Useful for getting href, src, data-* attributes, or form values.")]
    async fn get_attribute(
        &self,
        Parameters(GetAttributeParams { selector, attribute, target_id }): Parameters<GetAttributeParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = format!(
            r#"(() => {{
                const el = document.querySelector({sel});
                if (!el) return null;
                return el.getAttribute({attr});
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap(),
            attr = serde_json::to_string(&attribute).unwrap()
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to get attribute: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"));

        match value {
            Some(v) if !v.is_null() => {
                let attr_value = v.as_str().unwrap_or("(non-string value)");
                Ok(CallToolResult::success(vec![Content::text(format!(
                    "{attribute}=\"{attr_value}\""
                ))]))
            }
            _ => Err(McpError::invalid_params(
                format!("Element '{selector}' not found or attribute '{attribute}' not present"),
                None,
            )),
        }
    }

    #[tool(description = "Get the current page URL and title without navigating.")]
    async fn get_url(
        &self,
        Parameters(GetUrlParams { target_id }): Parameters<GetUrlParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self.execute_reconnect(
            target_id.as_deref(),
            commands::evaluate("JSON.stringify({ url: window.location.href, title: document.title })"),
        )
        .await
        .map_err(|e| McpError::internal_error(format!("Get URL failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("{}");

        let parsed: serde_json::Value = serde_json::from_str(value).unwrap_or_default();
        let url = parsed.get("url").and_then(|v| v.as_str()).unwrap_or("(unknown)");
        let title = parsed.get("title").and_then(|v| v.as_str()).unwrap_or("(unknown)");

        Ok(CallToolResult::success(vec![Content::text(format!(
            "URL: {url}\nTitle: {title}"
        ))]))
    }

    #[tool(description = "Wait for a page navigation to complete (e.g. after clicking a link). Detects both full page loads (via CDP events) and SPA navigations (via History API interception). Returns immediately on detection rather than waiting for timeout.")]
    async fn wait_for_navigation(
        &self,
        Parameters(WaitForNavigationParams { timeout_ms, target_id }): Parameters<WaitForNavigationParams>,
    ) -> Result<CallToolResult, McpError> {
        let timeout = timeout_ms.unwrap_or(10000);

        // Read pre-click URL + title snapshot (set by click/click_text/submit_form),
        // keyed by this call's own tab so a sibling agent's click never leaks in.
        let resolved_target = self.resolve_target_id(target_id.as_deref()).await;
        let (orig_url, orig_title) = match &resolved_target {
            Some(tid) => self.pre_nav_snapshot.lock().await.get(tid).cloned().unwrap_or_default(),
            None => Default::default(),
        };

        // Inject SPA interceptors: patch pushState/replaceState, listen for popstate/hashchange
        let setup_js = r#"(() => {
            window.__causeway_nav = null;
            const origPush = history.pushState;
            const origReplace = history.replaceState;
            function done(type) {
                window.__causeway_nav = { type, url: location.href };
                history.pushState = origPush;
                history.replaceState = origReplace;
                window.removeEventListener('popstate', onNav);
                window.removeEventListener('hashchange', onNav);
            }
            history.pushState = function(...a) { origPush.apply(this, a); done('pushState'); };
            history.replaceState = function(...a) { origReplace.apply(this, a); done('replaceState'); };
            const onNav = (e) => done(e.type);
            window.addEventListener('popstate', onNav);
            window.addEventListener('hashchange', onNav);
        })()"#;
        self.execute_reconnect(target_id.as_deref(), commands::evaluate(setup_js)).await.ok();

        // Subscribe to CDP events for full navigations. The connection is shared
        // across every attached tab, so resolve which session is ours and filter
        // to it — otherwise a sibling agent's frame/load events on another tab
        // would be mistaken for this call's own navigation.
        let (mut receiver, my_session_id) = {
            let conn = self.live.get().await.ok_or(McpError::internal_error("Not connected", None))?;
            let receiver = cdp::subscribe_events(&conn);
            let session_id = self.session_for(target_id.as_deref()).await.ok().map(|(_, sid)| sid);
            (receiver, session_id)
        };

        let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(timeout);
        let mut frame_navigated = false;

        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() { break; }

            // Wait for CDP events in 200ms windows, then poll JS + URL snapshot
            let wait = std::cmp::min(remaining, std::time::Duration::from_millis(200));
            match tokio::time::timeout(wait, receiver.recv()).await {
                Ok(Ok(event)) if event.session_id.as_deref() == my_session_id.as_deref() => match event.method.as_str() {
                    "Page.navigatedWithinDocument" => {
                        let url = event.params.get("url")
                            .and_then(|v| v.as_str())
                            .unwrap_or("(unknown)");
                        return Ok(CallToolResult::success(vec![Content::text(format!(
                            "SPA navigation: {url}"
                        ))]));
                    }
                    "Page.frameNavigated" => {
                        let is_main = event.params
                            .get("frame")
                            .and_then(|f| f.get("parentId"))
                            .is_none();
                        if is_main { frame_navigated = true; }
                    }
                    "Page.loadEventFired" if frame_navigated => {
                        let title = self.execute_reconnect(target_id.as_deref(), commands::evaluate("document.title"))
                            .await.ok()
                            .and_then(|r| r.get("result")?.get("value")?.as_str().map(|s| s.to_owned()))
                            .unwrap_or_else(|| "(unknown)".to_owned());
                        return Ok(CallToolResult::success(vec![Content::text(format!(
                            "Page loaded: {title}"
                        ))]));
                    }
                    _ => {}
                },
                Ok(Ok(_)) => {} // event from a different tab's session — not ours, ignore
                Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => continue,
                Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => {
                    // Connection dropped — likely a full navigation destroyed context.
                    // Wait briefly for the new page to settle, then check URL.
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    let title = self.execute_reconnect(target_id.as_deref(), commands::evaluate("document.title"))
                        .await.ok()
                        .and_then(|r| r.get("result")?.get("value")?.as_str().map(|s| s.to_owned()))
                        .unwrap_or_else(|| "(unknown)".to_owned());
                    return Ok(CallToolResult::success(vec![Content::text(format!(
                        "Page loaded: {title}"
                    ))]));
                }
                Err(_) => {
                    // 200ms window expired — poll JS SPA interceptors + URL change
                    let poll_js = r#"JSON.stringify({
                        nav: window.__causeway_nav,
                        url: location.href,
                        title: document.title
                    })"#;
                    if let Ok(result) = self.execute_reconnect(target_id.as_deref(), commands::evaluate(poll_js)).await {
                        let raw = result.get("result")
                            .and_then(|r| r.get("value"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("{}");
                        if let Ok(poll) = serde_json::from_str::<serde_json::Value>(raw) {
                            // Check SPA interceptor
                            if let Some(nav) = poll.get("nav").filter(|v| !v.is_null()) {
                                let nav_type = nav.get("type").and_then(|v| v.as_str()).unwrap_or("spa");
                                let url = nav.get("url").and_then(|v| v.as_str()).unwrap_or("(unknown)");
                                return Ok(CallToolResult::success(vec![Content::text(format!(
                                    "SPA navigation ({nav_type}): {url}"
                                ))]));
                            }
                            // Check URL/title change (catches frameworks that bypass History API)
                            let cur_url = poll.get("url").and_then(|v| v.as_str()).unwrap_or("");
                            let cur_title = poll.get("title").and_then(|v| v.as_str()).unwrap_or("");
                            if cur_url != orig_url || cur_title != orig_title {
                                return Ok(CallToolResult::success(vec![Content::text(format!(
                                    "Page changed: {cur_title}"
                                ))]));
                            }
                        }
                    }
                }
            }
        }

        // Clean up interceptors
        self.execute_reconnect(target_id.as_deref(), commands::evaluate(
            "delete window.__causeway_nav"
        )).await.ok();

        // Fallback: if we saw frameNavigated but missed loadEventFired
        if frame_navigated {
            let title = self.execute_reconnect(target_id.as_deref(), commands::evaluate("document.title"))
                .await.ok()
                .and_then(|r| r.get("result")?.get("value")?.as_str().map(|s| s.to_owned()))
                .unwrap_or_else(|| "(unknown)".to_owned());
            return Ok(CallToolResult::success(vec![Content::text(format!(
                "Page loaded: {title}"
            ))]));
        }

        // Soft timeout — don't error, just inform
        let title = self.execute_reconnect(target_id.as_deref(), commands::evaluate("document.title"))
            .await.ok()
            .and_then(|r| r.get("result")?.get("value")?.as_str().map(|s| s.to_owned()))
            .unwrap_or_else(|| "(unknown)".to_owned());
        Ok(CallToolResult::success(vec![Content::text(format!(
            "No navigation detected within {timeout}ms (current page: {title})"
        ))]))
    }

    #[tool(description = "Navigate back in browser history.")]
    async fn back(
        &self,
        Parameters(NavHistoryParams { target_id }): Parameters<NavHistoryParams>,
    ) -> Result<CallToolResult, McpError> {
        self.nav_history_step(-1, target_id.as_deref()).await
    }

    #[tool(description = "Navigate forward in browser history.")]
    async fn forward(
        &self,
        Parameters(NavHistoryParams { target_id }): Parameters<NavHistoryParams>,
    ) -> Result<CallToolResult, McpError> {
        self.nav_history_step(1, target_id.as_deref()).await
    }

    /// Navigate back (delta = -1) or forward (delta = +1) using CDP history API.
    /// Page.navigateToHistoryEntry returns after navigation commits — no sleep needed.
    async fn nav_history_step(&self, delta: i64, target_id: Option<&str>) -> Result<CallToolResult, McpError> {
        let history = self.execute_reconnect(target_id, commands::get_navigation_history())
            .await
            .map_err(|e| McpError::internal_error(format!("History fetch failed: {e}"), None))?;

        let current_index = history.get("currentIndex").and_then(|v| v.as_i64()).unwrap_or(0);
        let entries = history
            .get("entries")
            .and_then(|v| v.as_array())
            .ok_or_else(|| McpError::internal_error("No navigation history".to_owned(), None))?;

        let target_index = current_index + delta;
        if target_index < 0 || target_index >= entries.len() as i64 {
            let dir = if delta < 0 { "beginning" } else { "end" };
            return Ok(CallToolResult::success(vec![Content::text(format!(
                "Already at the {dir} of history"
            ))]));
        }

        let entry_id = entries[target_index as usize]
            .get("id")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| McpError::internal_error("Invalid history entry".to_owned(), None))?;

        // navigateToHistoryEntry returns after navigation commits — then wait for load.
        self.execute_reconnect(target_id, commands::navigate_to_history_entry(entry_id))
            .await
            .map_err(|e| McpError::internal_error(format!("Navigation failed: {e}"), None))?;

        let _ = self.execute_reconnect(target_id, commands::evaluate(
            "new Promise(resolve => {
                if (document.readyState === 'complete') { resolve(); return; }
                window.addEventListener('load', () => resolve(), { once: true });
                setTimeout(resolve, 8000);
            })",
        ))
        .await;

        let dir = if delta < 0 { "back" } else { "forward" };
        Ok(CallToolResult::success(vec![Content::text(format!(
            "Navigated {dir}"
        ))]))
    }

    #[tool(description = "Select an option in a <select> dropdown by its value attribute.")]
    async fn select_option(
        &self,
        Parameters(SelectOptionParams { selector, value, target_id }): Parameters<SelectOptionParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = format!(
            r#"(() => {{
                const el = document.querySelector({sel});
                if (!el) return "not_found";
                el.value = {val};
                el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                return "ok";
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap(),
            val = serde_json::to_string(&value).unwrap()
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Select failed: {e}"), None))?;

        let status = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");

        if status == "not_found" {
            return Err(McpError::invalid_params(
                format!("Select element not found: {selector}"),
                None,
            ));
        }

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Selected value '{value}' in '{selector}'"
        ))]))
    }

    #[tool(description = "Toggle a checkbox or radio button by its label text, name, or nearby text. Works via JavaScript — no mouse simulation — so it handles hidden inputs, custom styled controls, and Material Design components that ignore click events. Use this instead of click/click_text when targeting checkboxes or radio buttons.")]
    async fn toggle(
        &self,
        Parameters(ToggleParams { label, checked, target_id }): Parameters<ToggleParams>,
    ) -> Result<CallToolResult, McpError> {
        let force_state = match checked {
            Some(true) => "true",
            Some(false) => "false",
            None => "null",
        };

        let js = format!(
            r#"(() => {{
                const search = {label}.toLowerCase();
                const force = {force};

                // Strategy 1: find input by label[for] text match
                for (const lbl of document.querySelectorAll('label')) {{
                    if (!lbl.textContent.trim().toLowerCase().includes(search)) continue;
                    const forId = lbl.getAttribute('for');
                    const input = forId ? document.getElementById(forId)
                        : lbl.querySelector('input[type="checkbox"], input[type="radio"]');
                    if (input) {{
                        if (force !== null) input.checked = force;
                        else input.checked = !input.checked;
                        input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                        input.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        return {{ found: true, label: lbl.textContent.trim().substring(0, 80), checked: input.checked, method: 'label' }};
                    }}
                }}

                // Strategy 2: find input whose name/id/value contains search text
                for (const input of document.querySelectorAll('input[type="checkbox"], input[type="radio"]')) {{
                    const haystack = [input.name, input.id, input.value,
                        input.getAttribute('aria-label') || ''].join(' ').toLowerCase();
                    if (!haystack.includes(search)) continue;
                    if (force !== null) input.checked = force;
                    else input.checked = !input.checked;
                    input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    input.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    return {{ found: true, label: input.name || input.id || input.value, checked: input.checked, method: 'input-attr' }};
                }}

                // Strategy 3: find any element with role=checkbox or role=radio
                for (const el of document.querySelectorAll('[role="checkbox"], [role="radio"], [role="switch"]')) {{
                    const elText = (el.textContent || el.getAttribute('aria-label') || '').trim().toLowerCase();
                    if (!elText.includes(search)) continue;
                    const isChecked = el.getAttribute('aria-checked') === 'true';
                    const newState = force !== null ? force : !isChecked;
                    el.setAttribute('aria-checked', String(newState));
                    el.click();
                    return {{ found: true, label: elText.substring(0, 80), checked: newState, method: 'aria-role' }};
                }}

                // Strategy 4: walk text nodes and find nearest input
                const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
                while (walker.nextNode()) {{
                    if (!walker.currentNode.textContent.trim().toLowerCase().includes(search)) continue;
                    const parent = walker.currentNode.parentElement;
                    if (!parent) continue;
                    const container = parent.closest('label, div, li, span, td, fieldset');
                    if (!container) continue;
                    const input = container.querySelector('input[type="checkbox"], input[type="radio"]');
                    if (input) {{
                        if (force !== null) input.checked = force;
                        else input.checked = !input.checked;
                        input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                        input.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        return {{ found: true, label: walker.currentNode.textContent.trim().substring(0, 80), checked: input.checked, method: 'nearby-text' }};
                    }}
                }}

                return {{ found: false }};
            }})()"#,
            label = serde_json::to_string(&label).unwrap(),
            force = force_state,
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Toggle failed: {e}"), None))?;

        let val = result
            .get("result")
            .and_then(|r| r.get("value"))
            .ok_or_else(|| McpError::internal_error("No result from toggle".to_owned(), None))?;

        let found = val.get("found").and_then(|v| v.as_bool()).unwrap_or(false);
        if !found {
            return Err(McpError::invalid_params(
                format!("No checkbox or radio button found matching: \"{label}\""),
                None,
            ));
        }

        let matched_label = val.get("label").and_then(|v| v.as_str()).unwrap_or("(unknown)");
        let is_checked = val.get("checked").and_then(|v| v.as_bool()).unwrap_or(false);
        let method = val.get("method").and_then(|v| v.as_str()).unwrap_or("unknown");
        let state = if is_checked { "checked" } else { "unchecked" };

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Toggled \"{matched_label}\" → {state} (via {method})"
        ))]))
    }

    #[tool(description = "Submit a form element by CSS selector.")]
    async fn submit_form(
        &self,
        Parameters(ClickParams { selector, target_id }): Parameters<ClickParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = format!(
            r#"(() => {{
                const el = document.querySelector({sel});
                if (!el) return "not_found";
                if (el.tagName === 'FORM') {{
                    el.submit();
                }} else {{
                    const form = el.closest('form');
                    if (form) form.submit();
                    else return "no_form";
                }}
                return "ok";
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap()
        );

        self.snapshot_pre_nav(target_id.as_deref()).await;
        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Submit failed: {e}"), None))?;

        let status = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");

        match status {
            "not_found" => Err(McpError::invalid_params(
                format!("Element not found: {selector}"),
                None,
            )),
            "no_form" => Err(McpError::invalid_params(
                format!("No parent form found for: {selector}"),
                None,
            )),
            _ => Ok(CallToolResult::success(vec![Content::text(
                "Form submitted".to_owned(),
            )])),
        }
    }

    #[tool(description = "Discover WebMCP tools declared by the current page via navigator.modelContext. Returns structured tool definitions if the page exposes any.")]
    async fn discover_webmcp_tools(
        &self,
        Parameters(DiscoverWebmcpToolsParams { target_id }): Parameters<DiscoverWebmcpToolsParams>,
    ) -> Result<CallToolResult, McpError> {
        let target_id = target_id.as_deref();
        let js = r#"(() => {
            if (!navigator.modelContext) return { supported: false };
            const tools = navigator.modelContext.tools || [];
            return {
                supported: true,
                tools: tools.map(t => ({
                    name: t.name,
                    description: t.description,
                    inputSchema: t.inputSchema,
                }))
            };
        })()"#;

        let result = self.execute_reconnect(target_id, commands::evaluate(js))
            .await
            .map_err(|e| McpError::internal_error(format!("WebMCP check failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        let supported = value
            .get("supported")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if !supported {
            return Ok(CallToolResult::success(vec![Content::text(
                "This page does not support WebMCP (navigator.modelContext not available)".to_owned(),
            )]));
        }

        let tools = value.get("tools").cloned().unwrap_or(serde_json::json!([]));
        let tool_count = tools.as_array().map(|a| a.len()).unwrap_or(0);

        if tool_count == 0 {
            return Ok(CallToolResult::success(vec![Content::text(
                "WebMCP is available but no tools are registered on this page".to_owned(),
            )]));
        }

        let formatted = serde_json::to_string_pretty(&tools)
            .unwrap_or_else(|_| format!("{tools:?}"));

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Found {tool_count} WebMCP tool(s):\n\n{formatted}"
        ))]))
    }

    #[tool(description = "List or evaluate JavaScript in browser extension service workers. Use action='list' to see running extensions, action='eval' to run JS in an extension's context with userGesture=true (enables chrome.sidePanel.open(), chrome.action.openPopup(), etc).")]
    async fn extension_eval(
        &self,
        Parameters(ExtensionEvalParams { action, query, expression }): Parameters<ExtensionEvalParams>,
    ) -> Result<CallToolResult, McpError> {
        let url = format!("http://127.0.0.1:{}/json", self.port);
        let client = devtools_client();

        let response = match client.get(&url).send().await {
            Ok(r) => r,
            Err(_) => {
                self.try_reconnect().await.map_err(|msg| McpError::internal_error(msg, None))?;
                client.get(&url).send().await
                    .map_err(|e| McpError::internal_error(format!("Failed to list targets: {e}"), None))?
            }
        };

        let targets: Vec<serde_json::Value> = response
            .json()
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to parse targets: {e}"), None))?;

        // Filter to extension targets: service_worker, background_page
        let ext_types = ["service_worker", "background_page"];
        let mut extensions: Vec<&serde_json::Value> = targets.iter()
            .filter(|t| {
                let t_type = t.get("type").and_then(|v| v.as_str()).unwrap_or("");
                ext_types.contains(&t_type)
            })
            .collect();

        // Apply query filter if provided
        if let Some(ref q) = query {
            let q_lower = q.to_lowercase();
            extensions.retain(|t| {
                let title = t.get("title").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                let url = t.get("url").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                title.contains(&q_lower) || url.contains(&q_lower)
            });
        }

        match action.as_str() {
            "list" => {
                if extensions.is_empty() {
                    return Ok(CallToolResult::success(vec![Content::text(
                        "No extension service workers found".to_owned(),
                    )]));
                }
                let mut output = String::new();
                for ext in &extensions {
                    let title = ext.get("title").and_then(|v| v.as_str()).unwrap_or("(untitled)");
                    let url = ext.get("url").and_then(|v| v.as_str()).unwrap_or("?");
                    let t_type = ext.get("type").and_then(|v| v.as_str()).unwrap_or("?");
                    let id = ext.get("id").and_then(|v| v.as_str()).unwrap_or("?");
                    output.push_str(&format!("[{t_type}] {title}\n  id: {id}\n  url: {url}\n\n"));
                }
                Ok(CallToolResult::success(vec![Content::text(output)]))
            }
            "eval" => {
                let js = expression.ok_or_else(|| McpError::invalid_params(
                    "expression is required for eval action", None,
                ))?;

                if extensions.is_empty() {
                    return Err(McpError::invalid_params(
                        format!("No extension found matching query: {}", query.unwrap_or_default()),
                        None,
                    ));
                }
                if extensions.len() > 1 && query.is_none() {
                    let names: Vec<&str> = extensions.iter()
                        .map(|t| t.get("title").and_then(|v| v.as_str()).unwrap_or("?"))
                        .collect();
                    return Err(McpError::invalid_params(
                        format!("Multiple extensions found, use query to disambiguate: {:?}", names),
                        None,
                    ));
                }

                let target = extensions[0];
                let ws_url = target.get("webSocketDebuggerUrl")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| McpError::internal_error(
                        "Extension target has no webSocketDebuggerUrl", None,
                    ))?;

                // Open a separate CDP connection to the extension's service worker
                let ext_conn = cdp::connect(ws_url)
                    .await
                    .map_err(|e| McpError::internal_error(
                        format!("Failed to connect to extension: {e}"), None,
                    ))?;

                // Enable Runtime domain on the extension connection
                cdp::send(&ext_conn, None, "Runtime.enable", serde_json::json!({}))
                    .await
                    .map_err(|e| McpError::internal_error(
                        format!("Failed to enable Runtime on extension: {e}"), None,
                    ))?;

                // Evaluate with userGesture=true so chrome APIs requiring user action work
                let result = cdp::send(&ext_conn, None, "Runtime.evaluate", serde_json::json!({
                    "expression": js,
                    "returnByValue": true,
                    "awaitPromise": true,
                    "userGesture": true,
                }))
                .await
                .map_err(|e| McpError::internal_error(
                    format!("Extension eval failed: {e}"), None,
                ))?;

                // Extract result or error
                let title = target.get("title").and_then(|v| v.as_str()).unwrap_or("extension");
                if let Some(exception) = result.get("exceptionDetails") {
                    let text = exception
                        .get("exception")
                        .and_then(|e| e.get("description").or(e.get("value")))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown error");
                    Ok(CallToolResult::success(vec![Content::text(format!(
                        "JS Error in {title}: {text}"
                    ))]))
                } else {
                    let value = result
                        .get("result")
                        .and_then(|r| r.get("value"))
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                    let formatted = if value.is_string() {
                        value.as_str().unwrap().to_owned()
                    } else {
                        serde_json::to_string_pretty(&value).unwrap_or_else(|_| format!("{value}"))
                    };
                    Ok(CallToolResult::success(vec![Content::text(format!(
                        "[{title}] {formatted}"
                    ))]))
                }

                // ext_conn drops here — separate connection, doesn't affect the main page connection
            }
            _ => Err(McpError::invalid_params(
                format!("Unknown action: {action}. Use 'list' or 'eval'."),
                None,
            )),
        }
    }

    #[tool(description = "Inspect the DOM tree starting from a CSS selector. Returns a compact structural view with tag names, key attributes (id, class, href, type, name, value, role, aria-label), and truncated text content. Essential for understanding page structure without screenshots.")]
    async fn inspect(
        &self,
        Parameters(InspectParams { selector, max_depth, target_id }): Parameters<InspectParams>,
    ) -> Result<CallToolResult, McpError> {
        let sel = selector.as_deref().unwrap_or("body");
        let depth = max_depth.unwrap_or(4);

        let js = format!(
            r#"(() => {{
                const ATTRS = ['id','class','href','src','type','name','value','role','aria-label','placeholder','action','method','for','alt','title'];
                const MAX_TEXT = 80;
                const MAX_CHILDREN = 50;

                function walk(el, depth, maxDepth) {{
                    if (depth > maxDepth) return '  '.repeat(depth) + '...';
                    const tag = el.tagName.toLowerCase();
                    let attrs = '';
                    for (const a of ATTRS) {{
                        const v = el.getAttribute(a);
                        if (v) attrs += ' ' + a + '="' + v.substring(0, 60) + '"';
                    }}
                    const indent = '  '.repeat(depth);
                    let result = indent + '<' + tag + attrs + '>';

                    const children = el.children;
                    const textContent = el.childNodes.length === 1 && el.childNodes[0].nodeType === 3
                        ? el.childNodes[0].textContent.trim() : null;

                    if (textContent && textContent.length > 0) {{
                        const t = textContent.length > MAX_TEXT
                            ? textContent.substring(0, MAX_TEXT) + '...' : textContent;
                        result += t + '</' + tag + '>';
                        return result;
                    }}

                    if (children.length === 0) {{
                        const t = el.textContent.trim();
                        if (t.length > 0) {{
                            const truncated = t.length > MAX_TEXT ? t.substring(0, MAX_TEXT) + '...' : t;
                            result += truncated + '</' + tag + '>';
                        }} else {{
                            result = indent + '<' + tag + attrs + ' />';
                        }}
                        return result;
                    }}

                    result += '\n';
                    const len = Math.min(children.length, MAX_CHILDREN);
                    for (let i = 0; i < len; i++) {{
                        result += walk(children[i], depth + 1, maxDepth) + '\n';
                    }}
                    if (children.length > MAX_CHILDREN) {{
                        result += indent + '  ... +' + (children.length - MAX_CHILDREN) + ' more\n';
                    }}
                    result += indent + '</' + tag + '>';
                    return result;
                }}

                const root = document.querySelector({sel});
                if (!root) return null;
                return walk(root, 0, {depth});
            }})()"#,
            sel = serde_json::to_string(sel).unwrap(),
            depth = depth
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Inspect failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str());

        match value {
            Some(tree) => {
                let truncated = if tree.len() > 15000 {
                    format!("{}...\n\n[Truncated — {} total chars]", &tree[..15000], tree.len())
                } else {
                    tree.to_owned()
                };
                Ok(CallToolResult::success(vec![Content::text(truncated)]))
            }
            None => Err(McpError::invalid_params(
                format!("Element not found: {sel}"),
                None,
            )),
        }
    }

    #[tool(description = "Identify the DOM element at specific x/y coordinates. Returns the element and its parent chain with tag, classes, id, role, and text. Use after a screenshot to discover what's at a specific spot — especially useful for custom/obfuscated UIs where CSS selectors are unknown.")]
    async fn point_inspect(
        &self,
        Parameters(PointInspectParams { x, y, target_id }): Parameters<PointInspectParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = format!(
            r#"(() => {{
                const ATTRS = ['id','class','role','type','name','href','aria-label','data-testid','tabindex','onclick'];
                const el = document.elementFromPoint({x}, {y});
                if (!el) return null;

                function describe(node) {{
                    const tag = node.tagName.toLowerCase();
                    let attrs = {{}};
                    for (const a of ATTRS) {{
                        const v = node.getAttribute(a);
                        if (v && v.length > 0) attrs[a] = v.substring(0, 120);
                    }}
                    const text = (node.textContent || '').trim();
                    const rect = node.getBoundingClientRect();
                    return {{
                        tag,
                        attrs,
                        text: text.substring(0, 100),
                        bounds: {{ x: Math.round(rect.x), y: Math.round(rect.y), w: Math.round(rect.width), h: Math.round(rect.height) }}
                    }};
                }}

                const chain = [];
                let cur = el;
                for (let i = 0; i < 6 && cur && cur !== document.documentElement; i++) {{
                    chain.push(describe(cur));
                    cur = cur.parentElement;
                }}
                return chain;
            }})()"#,
            x = x,
            y = y,
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Point inspect failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"));

        match value {
            Some(serde_json::Value::Null) | None => {
                Ok(CallToolResult::success(vec![Content::text(
                    format!("No element found at ({x}, {y})")
                )]))
            }
            Some(chain) => {
                let formatted = serde_json::to_string_pretty(chain).unwrap_or_else(|_| chain.to_string());
                Ok(CallToolResult::success(vec![Content::text(formatted)]))
            }
        }
    }

    #[tool(description = "Get the declared CSS styles for an element — shows the actual authored values (rem, var(), %, etc.) not just resolved pixels. Resolves CSS variable references to their declared values. Use this instead of getComputedStyle when you need the real design tokens.")]
    async fn inspect_styles(
        &self,
        Parameters(InspectStylesParams { selector, properties, target_id }): Parameters<InspectStylesParams>,
    ) -> Result<CallToolResult, McpError> {
        let default_props = vec![
            "font-size", "font-weight", "font-family", "line-height", "letter-spacing",
            "color", "background-color", "background",
            "padding", "padding-top", "padding-right", "padding-bottom", "padding-left",
            "margin", "margin-top", "margin-right", "margin-bottom", "margin-left",
            "width", "max-width", "min-width", "height", "max-height", "min-height",
            "display", "position", "gap", "border-radius",
            "border", "border-top", "border-bottom", "border-left", "border-right",
            "box-shadow", "text-align", "text-transform", "opacity",
        ];

        let props_json = match &properties {
            Some(p) => serde_json::to_string(p).unwrap(),
            None => serde_json::to_string(&default_props).unwrap(),
        };

        let js = format!(
            r#"(() => {{
                const el = document.querySelector({sel});
                if (!el) return {{ error: "Element not found" }};

                const props = {props};
                const computed = getComputedStyle(el);
                const results = [];

                // Collect all matched CSS rules for this element
                const ruleMap = new Map();
                for (const sheet of document.styleSheets) {{
                    try {{
                        for (const rule of sheet.cssRules || []) {{
                            if (rule.selectorText && el.matches(rule.selectorText)) {{
                                for (const prop of props) {{
                                    const val = rule.style.getPropertyValue(prop);
                                    if (val) ruleMap.set(prop, {{ value: val.trim(), selector: rule.selectorText }});
                                }}
                            }}
                        }}
                    }} catch (e) {{ /* cross-origin sheets */ }}
                }}

                // Also check inline styles
                for (const prop of props) {{
                    const inline = el.style.getPropertyValue(prop);
                    if (inline) ruleMap.set(prop, {{ value: inline.trim(), selector: "inline" }});
                }}

                // Resolve var() references
                function resolveVar(value) {{
                    const varMatch = value.match(/var\(--([^,)]+)/);
                    if (!varMatch) return null;
                    const varName = '--' + varMatch[1].trim();
                    // Walk up the tree to find where the variable is defined
                    let node = el;
                    while (node) {{
                        const val = getComputedStyle(node).getPropertyValue(varName).trim();
                        if (val) return {{ varName, resolved: val }};
                        node = node.parentElement;
                    }}
                    return null;
                }}

                for (const prop of props) {{
                    const rule = ruleMap.get(prop);
                    const computedVal = computed.getPropertyValue(prop).trim();
                    if (!rule && !computedVal) continue;

                    const entry = {{ property: prop, computed: computedVal }};
                    if (rule) {{
                        entry.declared = rule.value;
                        entry.from = rule.selector;
                        const resolved = resolveVar(rule.value);
                        if (resolved) {{
                            entry.variable = resolved.varName;
                            entry.resolvedVar = resolved.resolved;
                        }}
                    }}
                    results.push(entry);
                }}

                // Get element info
                const tag = el.tagName.toLowerCase();
                const cls = el.className ? '.' + el.className.split(/\s+/).join('.') : '';
                const id = el.id ? '#' + el.id : '';

                return {{ element: tag + id + cls, results }};
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap(),
            props = props_json,
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Style inspection failed: {e}"), None))?;

        let val = result
            .get("result")
            .and_then(|r| r.get("value"))
            .ok_or_else(|| McpError::internal_error("No result from style inspection".to_owned(), None))?;

        if let Some(err) = val.get("error").and_then(|v| v.as_str()) {
            return Err(McpError::invalid_params(err.to_owned(), None));
        }

        let element = val.get("element").and_then(|v| v.as_str()).unwrap_or("?");
        let results = val.get("results").and_then(|v| v.as_array());

        let mut output = format!("Styles for: {element}\n\n");

        if let Some(entries) = results {
            for entry in entries {
                let prop = entry.get("property").and_then(|v| v.as_str()).unwrap_or("?");
                let computed = entry.get("computed").and_then(|v| v.as_str()).unwrap_or("");
                let declared = entry.get("declared").and_then(|v| v.as_str());
                let from = entry.get("from").and_then(|v| v.as_str());
                let var_name = entry.get("variable").and_then(|v| v.as_str());
                let resolved = entry.get("resolvedVar").and_then(|v| v.as_str());

                if let Some(decl) = declared {
                    output.push_str(&format!("{prop}: {decl}"));
                    if let (Some(vn), Some(rv)) = (var_name, resolved) {
                        output.push_str(&format!("  →  {vn}: {rv}"));
                    }
                    output.push_str(&format!("  (computed: {computed})"));
                    if let Some(f) = from {
                        output.push_str(&format!("  [{f}]"));
                    }
                } else {
                    output.push_str(&format!("{prop}: {computed}"));
                }
                output.push('\n');
            }
        }

        Ok(CallToolResult::success(vec![Content::text(output)]))
    }

    #[tool(description = "Find all elements matching a CSS selector and return their tag, text content, key attributes, and count. Useful for finding interactive elements, links, buttons, form fields, etc.")]
    async fn query_elements(
        &self,
        Parameters(QueryElementsParams { selector, target_id }): Parameters<QueryElementsParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = format!(
            r#"(() => {{
                const els = document.querySelectorAll({sel});
                const results = [];
                const MAX = 50;
                for (let i = 0; i < Math.min(els.length, MAX); i++) {{
                    const el = els[i];
                    const rect = el.getBoundingClientRect();
                    const entry = {{
                        index: i,
                        tag: el.tagName.toLowerCase(),
                        text: el.textContent.trim().substring(0, 100),
                        id: el.id || undefined,
                        class: el.className || undefined,
                        href: el.getAttribute('href') || undefined,
                        type: el.getAttribute('type') || undefined,
                        name: el.getAttribute('name') || undefined,
                        value: el.value || undefined,
                        visible: rect.width > 0 && rect.height > 0,
                    }};
                    // Remove undefined keys
                    Object.keys(entry).forEach(k => entry[k] === undefined && delete entry[k]);
                    results.push(entry);
                }}
                return {{ total: els.length, shown: Math.min(els.length, MAX), elements: results }};
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap()
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Query failed: {e}"), None))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        let output = serde_json::to_string_pretty(&value)
            .unwrap_or_else(|_| format!("{value:?}"));

        Ok(CallToolResult::success(vec![Content::text(output)]))
    }

    #[tool(description = "List all open browser tabs with their titles, URLs, and target IDs.")]
    async fn list_tabs(&self) -> Result<CallToolResult, McpError> {
        let url = format!("http://127.0.0.1:{}/json", self.port);
        let client = devtools_client();

        let response = match client.get(&url).send().await {
            Ok(r) => r,
            Err(_) => {
                // Browser not running — trigger reconnect (launches browser if needed)
                self.try_reconnect().await.map_err(|msg| McpError::internal_error(msg, None))?;
                client.get(&url).send().await
                    .map_err(|e| McpError::internal_error(format!("Failed to list tabs: {e}"), None))?
            }
        };

        let targets: Vec<serde_json::Value> = response
            .json()
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to parse tabs: {e}"), None))?;

        // Capture our sticky profile if we haven't yet
        self.ensure_sticky_context().await;
        let sticky_ctx = self.sticky_browser_context_id.lock().await.clone();

        // Build targetId → browserContextId map via Target.getTargets (the /json HTTP
        // endpoint doesn't include browserContextId, so we cross-reference here).
        let context_map: std::collections::HashMap<String, String> = {
            let mut map = std::collections::HashMap::new();
            if let Ok(result) = self.exec_with_reconnect(None, "Target.getTargets", serde_json::json!({})).await {
                if let Some(infos) = result.get("targetInfos").and_then(|v| v.as_array()) {
                    for t in infos {
                        if let (Some(tid), Some(ctx)) = (
                            t.get("targetId").and_then(|v| v.as_str()),
                            t.get("browserContextId").and_then(|v| v.as_str()),
                        ) {
                            map.insert(tid.to_owned(), ctx.to_owned());
                        }
                    }
                }
            }
            map
        };

        // Get current page URL to mark the active CDP tab
        let current_url = self.execute_reconnect(None, commands::evaluate("window.location.href"))
            .await
            .ok()
            .and_then(|r| r.get("result")?.get("value")?.as_str().map(|s| s.to_owned()));

        let mut output = String::new();
        let mut filtered = 0usize;
        for target in &targets {
            if target.get("type").and_then(|t| t.as_str()) != Some("page") { continue; }
            let id = target.get("id").and_then(|v| v.as_str()).unwrap_or("?");

            // Filter by sticky browserContextId if set
            if let Some(ref want_ctx) = sticky_ctx {
                if let Some(tab_ctx) = context_map.get(id) {
                    if tab_ctx != want_ctx {
                        filtered += 1;
                        continue;
                    }
                }
            }

            let title = target.get("title").and_then(|v| v.as_str()).unwrap_or("(untitled)");
            let tab_url = target.get("url").and_then(|v| v.as_str()).unwrap_or("?");
            let active = current_url.as_deref() == Some(tab_url);
            let marker = if active { " *" } else { "" };
            output.push_str(&format!("[{id}]{marker} {title}\n  {tab_url}\n\n"));
        }

        if output.is_empty() {
            output = "No open tabs found in this profile".to_owned();
        } else if filtered > 0 {
            output.push_str(&format!("\n({filtered} tab(s) in other profiles hidden)"));
        }

        Ok(CallToolResult::success(vec![Content::text(output)]))
    }

    /// Resolve an explicit or default target_id to the concrete tab it names,
    /// without attaching a session. Used where callers need the tab's identity
    /// itself (e.g. as a key), not a connection to act through.
    async fn resolve_target_id(&self, target_id: Option<&str>) -> Option<String> {
        match target_id {
            Some(t) => Some(t.to_owned()),
            None => self.sticky_target.lock().await.clone(),
        }
    }

    /// Resolve the connection + flat session to act on for a call. An explicit
    /// target_id claims that tab's session directly — independent of whatever
    /// any other concurrent caller is doing — so concurrent agents never fight
    /// over a single "current tab". Omitting it falls back to the sticky
    /// default (today's single-agent behavior).
    async fn session_for(&self, target_id: Option<&str>) -> Result<(Arc<cdp::CdpConnection>, String), cdp::CdpError> {
        let conn = self.live.get().await.ok_or(cdp::CdpError::SendFailed)?;
        let wanted = match target_id {
            Some(t) => t.to_owned(),
            None => self.sticky_target.lock().await.clone().ok_or(cdp::CdpError::SendFailed)?,
        };
        let session_id = cdp::attach_session(&conn, &wanted).await?;
        Ok((conn, session_id))
    }

    /// Execute a CDP command, retrying once with reconnect on connection failure.
    async fn exec_with_reconnect(&self, target_id: Option<&str>, method: &str, params: serde_json::Value) -> Result<serde_json::Value, cdp::CdpError> {
        // Lazy init: if no connection/session yet, reconnect first (launches browser if needed)
        let result = match self.session_for(target_id).await {
            Ok((conn, session_id)) => cdp::send(&conn, Some(&session_id), method, params.clone()).await,
            Err(e) => Err(e),
        };
        match result {
            Ok(val) => Ok(val),
            Err(cdp::CdpError::SendFailed) | Err(cdp::CdpError::ResponseDropped) | Err(cdp::CdpError::Timeout) => {
                self.try_reconnect().await.map_err(|msg| cdp::CdpError::ConnectionFailed(msg))?;
                let (conn, session_id) = self.session_for(target_id).await?;
                cdp::send(&conn, Some(&session_id), method, params).await
            }
            Err(e) => Err(e),
        }
    }

    /// Create a tab in our locked profile, retrying with a freshly re-derived
    /// browserContextId if the cached one has gone stale. CDP hands out a new
    /// browserContextId every time the browser process starts, so a relaunch that
    /// happens between caching it and using it (e.g. the browser died from some
    /// other cause than a connection failure exec_browser_reconnect would catch)
    /// leaves the cache pointing at a context id the live browser has never heard
    /// of — surfaces as a proper CDP error response, not a connection failure, so
    /// exec_browser_reconnect's own retry never fires for it. Force a full
    /// reconnect here instead, which re-derives sticky_target + context from
    /// whatever the browser actually has, then retry once with that fresh value.
    async fn create_target_in_locked_profile(&self, url: &str) -> Result<serde_json::Value, cdp::CdpError> {
        self.ensure_sticky_context().await;
        let ctx = self.sticky_browser_context_id.lock().await.clone();
        let build_params = |ctx: &Option<String>| {
            let mut params = serde_json::json!({ "url": url });
            if let Some(c) = ctx { params["browserContextId"] = serde_json::json!(c); }
            params
        };

        match self.exec_browser_reconnect("Target.createTarget", build_params(&ctx)).await {
            Ok(val) => Ok(val),
            Err(cdp::CdpError::ResponseError { message, .. }) if message.contains("Failed to find browser context") => {
                tracing::info!("Cached browserContextId is stale — forcing reconnect to re-derive it");
                *self.sticky_browser_context_id.lock().await = None;
                self.try_reconnect().await.map_err(cdp::CdpError::ConnectionFailed)?;
                let fresh_ctx = self.sticky_browser_context_id.lock().await.clone();
                self.exec_browser_reconnect("Target.createTarget", build_params(&fresh_ctx)).await
            }
            Err(e) => Err(e),
        }
    }

    /// Execute a browser-level CDP command (Target.getTargets/createTarget/activateTarget/
    /// closeTarget — never scoped to any tab's flat session), retrying once with reconnect
    /// on connection failure. Every tab-management tool routes through this instead of a
    /// bare cdp::send so a dead/relaunched browser self-heals here exactly like every other
    /// tool, rather than failing hard on the first send.
    async fn exec_browser_reconnect(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, cdp::CdpError> {
        let result = match self.live.get().await {
            Some(conn) => cdp::send(&conn, None, method, params.clone()).await,
            None => Err(cdp::CdpError::SendFailed),
        };
        match result {
            Ok(val) => Ok(val),
            Err(cdp::CdpError::SendFailed) | Err(cdp::CdpError::ResponseDropped) | Err(cdp::CdpError::Timeout) => {
                self.try_reconnect().await.map_err(|msg| cdp::CdpError::ConnectionFailed(msg))?;
                let conn = self.live.get().await.ok_or(cdp::CdpError::SendFailed)?;
                cdp::send(&conn, None, method, params).await
            }
            Err(e) => Err(e),
        }
    }

    /// Execute a CDP command (built by commands.rs) with reconnect on failure.
    async fn execute_reconnect(&self, target_id: Option<&str>, command: (&str, serde_json::Value)) -> Result<serde_json::Value, cdp::CdpError> {
        let (method, params) = command;
        self.exec_with_reconnect(target_id, method, params).await
    }

    /// The mouse wheel turned by whole notches at one point in the page: the pointer moves to the point (the middle of
    /// the window unless both x and y are given), then one real wheel event per notch, 40 to 110 ms apart.
    /// Returns the point the wheel turned at.
    async fn turn_the_wheel(&self, target_id: Option<&str>, notches: i32, x: Option<f64>, y: Option<f64>) -> Result<(f64, f64), String> {
        use rand::Rng;
        let (point_x, point_y) = match (x, y) {
            (Some(given_x), Some(given_y)) => (given_x, given_y),
            _ => {
                let answer = self.execute_reconnect(target_id, commands::evaluate("({ x: window.innerWidth / 2, y: window.innerHeight / 2 })"))
                    .await
                    .map_err(|e| format!("reading the middle of the window: {e}"))?;
                let middle = answer.get("result").and_then(|r| r.get("value"))
                    .ok_or_else(|| "the page did not report the size of its window".to_owned())?;
                let middle_x = middle.get("x").and_then(|v| v.as_f64())
                    .ok_or_else(|| "the window's width came back as no number".to_owned())?;
                let middle_y = middle.get("y").and_then(|v| v.as_f64())
                    .ok_or_else(|| "the window's height came back as no number".to_owned())?;
                (middle_x, middle_y)
            }
        };
        self.execute_reconnect(target_id, commands::mouse_event("mouseMoved", point_x, point_y, "none", 0))
            .await
            .map_err(|e| format!("moving the pointer to ({point_x:.0}, {point_y:.0}): {e}"))?;
        let turn = if notches < 0 { -commands::WHEEL_NOTCH_PIXELS } else { commands::WHEEL_NOTCH_PIXELS };
        let total = notches.unsigned_abs();
        for notch in 1..=total {
            if notch > 1 {
                let gap = rand::rng().random_range(40u64..=110);
                tokio::time::sleep(std::time::Duration::from_millis(gap)).await;
            }
            self.execute_reconnect(target_id, commands::wheel_notch(point_x, point_y, turn))
                .await
                .map_err(|e| format!("notch {notch} of {total}: {e}"))?;
        }
        Ok((point_x, point_y))
    }

    /// Execute a CDP command sequence with reconnect on failure.
    async fn execute_seq_reconnect(&self, target_id: Option<&str>, commands: Vec<(&'static str, serde_json::Value)>) -> Result<serde_json::Value, cdp::CdpError> {
        let result = match self.session_for(target_id).await {
            Ok((conn, session_id)) => cdp::execute_sequence(&conn, Some(&session_id), commands.clone()).await,
            Err(e) => Err(e),
        };
        match result {
            Ok(val) => Ok(val),
            Err(cdp::CdpError::SendFailed) | Err(cdp::CdpError::ResponseDropped) | Err(cdp::CdpError::Timeout) => {
                self.try_reconnect().await.map_err(|msg| cdp::CdpError::ConnectionFailed(msg))?;
                let (conn, session_id) = self.session_for(target_id).await?;
                cdp::execute_sequence(&conn, Some(&session_id), commands).await
            }
            Err(e) => Err(e),
        }
    }

    /// Snapshot URL + title before a click action, for wait_for_navigation to compare
    /// against. Keyed by the resolved target_id so concurrent agents' snapshots never
    /// clobber each other.
    async fn snapshot_pre_nav(&self, target_id: Option<&str>) {
        let js = r#"JSON.stringify({ url: location.href, title: document.title })"#;
        if let Ok(result) = self.execute_reconnect(target_id, commands::evaluate(js)).await {
            if let Some(raw) = result.get("result").and_then(|r| r.get("value")).and_then(|v| v.as_str()) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
                    let url = val.get("url").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                    let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                    if let Some(tid) = self.resolve_target_id(target_id).await {
                        self.pre_nav_snapshot.lock().await.insert(tid, (url, title));
                    }
                }
            }
        }
    }

    /// Reconnect the browser-level CDP socket, staying within our locked profile
    /// (browserContextId). Priority: the sticky tab if alive → any tab in our
    /// profile → a fresh tab in our profile. Never hijacks a tab from another
    /// Edge profile. Relaunches the browser if it's dead. Guarded so only one
    /// reconnect runs at a time. Tab-to-tab targeting never calls this — it
    /// only runs when the one persistent connection itself has died.
    async fn try_reconnect(&self) -> Result<(), String> {
        let _guard = self.reconnect_guard.lock().await;

        // Check if another caller already reconnected while we waited for the guard
        if let Some(conn) = self.live.get().await {
            if cdp::send(&conn, None, "Runtime.evaluate", serde_json::json!({"expression": "1"})).await.is_ok() {
                tracing::debug!("Reconnect skipped — connection already restored by another caller");
                return Ok(());
            }
        }

        tracing::info!("Attempting CDP reconnect...");
        let sticky = self.sticky_target.lock().await.clone();
        let mut locked_ctx = self.sticky_browser_context_id.lock().await.clone();

        // Step 1: ensure the browser is reachable. The browser-level endpoint
        // exists independent of tabs — failing to find a *tab* never means
        // the browser is dead (that was the old bug: missing tab → false relaunch).
        let browser_ws = match crate::browser::browser_ws_url(self.port).await {
            Ok(ws) => ws,
            Err(_) => {
                tracing::info!("Browser unreachable, relaunching...");
                crate::browser::launch(&self.browser_config)
                    .await
                    .map_err(|e| format!("Failed to relaunch browser: {e}"))?;
                // A fresh browser process gets a fresh browserContextId — CDP assigns
                // it per-process, not persisted with the on-disk profile. The old one
                // is dead now; clear it too (both the shared field and this fn's local
                // copy) or every Target.createTarget fails with "Failed to find browser
                // context with id ..." forever, since nothing else ever re-derives it.
                *self.sticky_target.lock().await = None;
                *self.sticky_browser_context_id.lock().await = None;
                locked_ctx = None;
                crate::browser::browser_ws_url(self.port)
                    .await
                    .map_err(|e| format!("Browser still unreachable after relaunch: {e}"))?
            }
        };

        // Step 2: open the (single, persistent) browser-level connection and
        // list all page targets with their browserContextId (profile).
        let new_conn = cdp::connect(&browser_ws)
            .await
            .map_err(|e| format!("Browser endpoint connect failed: {e}"))?;
        let targets_result = cdp::send(&new_conn, None, "Target.getTargets", serde_json::json!({}))
            .await
            .map_err(|e| format!("Target.getTargets failed: {e}"))?;
        let page_targets: Vec<(String, Option<String>)> = targets_result
            .get("targetInfos")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter(|t| t.get("type").and_then(|x| x.as_str()) == Some("page"))
                    .filter_map(|t| {
                        let id = t.get("targetId").and_then(|x| x.as_str())?.to_owned();
                        let ctx = t.get("browserContextId").and_then(|x| x.as_str()).map(|s| s.to_owned());
                        Some((id, ctx))
                    })
                    .collect()
            })
            .unwrap_or_default();

        // The browser process can restart while its endpoint stays reachable — an
        // Edge auto-update/restore looks identical to the user but is a fresh
        // process, and CDP mints a new browserContextId per process. The relaunch
        // branch above only clears the stale lock when the browser was unreachable;
        // a reachable restart slips past it, leaving us locked to a context id no
        // live tab carries. Detect that here: a lock that matches zero live tabs
        // while other tabs exist is dead — drop it so we re-derive the real context
        // from what the browser actually has, instead of trying (and failing) to
        // open a tab in a context the new process has never heard of.
        if locked_ctx.is_some()
            && !page_targets.is_empty()
            && !page_targets.iter().any(|(_, ctx)| ctx.as_deref() == locked_ctx.as_deref())
        {
            tracing::info!("Locked browserContextId matches no live tab — browser restarted; re-deriving from live targets");
            locked_ctx = None;
            *self.sticky_browser_context_id.lock().await = None;
        }

        // Step 3: pick a target, never leaving our locked profile.
        let in_locked = |ctx: &Option<String>| -> bool {
            match (&locked_ctx, ctx) {
                (Some(want), Some(have)) => want == have,
                (None, _) => true,        // no lock yet — anything goes
                (Some(_), None) => false, // we have a lock, target has no context — skip
            }
        };

        let mut created_new = false;
        let chosen_id: String = if let Some((id, _)) = sticky
            .as_ref()
            .and_then(|s| page_targets.iter().find(|(id, ctx)| id == s && in_locked(ctx)))
        {
            id.clone()
        } else if let Some((id, _)) = page_targets.iter().find(|(_, ctx)| in_locked(ctx)) {
            tracing::info!("Sticky tab gone — reconnecting to another tab in our profile");
            id.clone()
        } else {
            // No tab in our profile — create one rather than hijacking another profile.
            tracing::info!("No tab in our profile — opening a fresh one");
            let mut params = serde_json::json!({ "url": "about:blank" });
            if let Some(ctx) = &locked_ctx {
                params["browserContextId"] = serde_json::json!(ctx);
            }
            let res = cdp::send(&new_conn, None, "Target.createTarget", params)
                .await
                .map_err(|e| format!("Failed to create tab in our profile: {e}"))?;
            created_new = true;
            res.get("targetId")
                .and_then(|v| v.as_str())
                .map(|s| s.to_owned())
                .ok_or_else(|| "Target.createTarget returned no targetId".to_owned())?
        };

        // Step 4: attach a flat session to the chosen target — this is our
        // default/sticky tab. No separate page WebSocket needed.
        if created_new {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        cdp::attach_session(&new_conn, &chosen_id)
            .await
            .map_err(|e| format!("Attach session failed: {e}"))?;
        self.live.swap(new_conn).await;
        self.resubscribe_events().await;

        // Step 5: update sticky target + capture the profile lock if not set yet.
        *self.sticky_target.lock().await = Some(chosen_id.clone());
        {
            let mut ctx_guard = self.sticky_browser_context_id.lock().await;
            if ctx_guard.is_none() {
                if let Some((_, Some(ctx))) = page_targets.iter().find(|(id, _)| id == &chosen_id) {
                    tracing::info!("Locked Causeway to browserContextId (profile): {ctx}");
                    *ctx_guard = Some(ctx.clone());
                }
            }
        }

        tracing::info!("CDP reconnected to page {chosen_id}");
        Ok(())
    }

    /// Claim a flat session for a specific tab on the existing browser-level
    /// connection. No connection swap, no effect on any other caller's
    /// session — attaching is claiming a tab, not repointing a shared default.
    /// Retries once through reconnect on a dead connection, same as every other call.
    async fn attach_to_target(&self, target_id: &str) -> Result<(), McpError> {
        let result = match self.live.get().await {
            Some(conn) => cdp::attach_session(&conn, target_id).await,
            None => Err(cdp::CdpError::SendFailed),
        };
        match result {
            Ok(_) => Ok(()),
            Err(cdp::CdpError::SendFailed) | Err(cdp::CdpError::ResponseDropped) | Err(cdp::CdpError::Timeout) => {
                self.try_reconnect().await.map_err(|msg| McpError::internal_error(msg, None))?;
                let conn = self.live.get().await.ok_or_else(|| McpError::internal_error("Not connected", None))?;
                cdp::attach_session(&conn, target_id)
                    .await
                    .map_err(|e| McpError::internal_error(format!("Failed to attach to target {target_id}: {e}"), None))?;
                Ok(())
            }
            Err(e) => Err(McpError::internal_error(format!("Failed to attach to target {target_id}: {e}"), None)),
        }
    }

    #[tool(description = "Switch the default tab to a browser tab by its target ID (from list_tabs). Only affects calls that omit target_id — concurrent agents should pass target_id on their own calls instead of calling this.")]
    async fn switch_tab(
        &self,
        Parameters(SwitchTabParams { target_id }): Parameters<SwitchTabParams>,
    ) -> Result<CallToolResult, McpError> {
        // Explicitly chose a tab — no need for first-navigate to open another
        self.first_navigate.store(false, std::sync::atomic::Ordering::Relaxed);
        // Visually activate the tab
        self.exec_browser_reconnect(
            "Target.activateTarget",
            serde_json::json!({ "targetId": target_id }),
        )
        .await
        .map_err(|e| McpError::internal_error(format!("Activate tab failed: {e}"), None))?;

        // Attach a session to the target and pin it as the sticky default.
        self.attach_to_target(&target_id).await?;
        *self.sticky_target.lock().await = Some(target_id.clone());

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Switched default tab to {target_id}"
        ))]))
    }

    #[tool(description = "Open a new browser tab, optionally with a URL. Returns the tab's target_id — capture it and pass it as target_id on every subsequent call for that tab so concurrent agents never collide over the same default tab.")]
    async fn new_tab(
        &self,
        Parameters(NewTabParams { url }): Parameters<NewTabParams>,
    ) -> Result<CallToolResult, McpError> {
        // Already opening a new tab — no need for first-navigate to open another
        self.first_navigate.store(false, std::sync::atomic::Ordering::Relaxed);
        let target_url = url.as_deref().unwrap_or("about:blank");

        let result = self.create_target_in_locked_profile(target_url)
            .await
            .map_err(|e| McpError::internal_error(format!("New tab failed: {e}"), None))?;

        let target_id = result
            .get("targetId")
            .and_then(|v| v.as_str())
            .unwrap_or("(unknown)")
            .to_owned();

        // Give the new tab a moment to register its debug endpoint
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        // Attach a session to the new tab and pin it as the sticky default.
        self.attach_to_target(&target_id).await?;
        *self.sticky_target.lock().await = Some(target_id.clone());

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Opened tab [{target_id}]: {target_url}\nPass target_id=\"{target_id}\" on subsequent calls to keep acting on this tab."
        ))]))
    }

    #[tool(description = "Close a browser tab by its target ID (from list_tabs).")]
    async fn close_tab(
        &self,
        Parameters(CloseTabParams { target_id }): Parameters<CloseTabParams>,
    ) -> Result<CallToolResult, McpError> {
        self.exec_browser_reconnect(
            "Target.closeTarget",
            serde_json::json!({ "targetId": target_id }),
        )
        .await
        .map_err(|e| McpError::internal_error(format!("Close tab failed: {e}"), None))?;
        if let Some(conn) = self.live.get().await {
            cdp::detach_session(&conn, &target_id).await;
        }

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Closed tab {target_id}"
        ))]))
    }

    // ---- Batch 1: New interaction tools ----

    #[tool(description = "Handle a browser dialog (alert, confirm, prompt, or beforeunload). Use this when a dialog is blocking the page.")]
    async fn handle_dialog(
        &self,
        Parameters(HandleDialogParams { accept, prompt_text, target_id }): Parameters<HandleDialogParams>,
    ) -> Result<CallToolResult, McpError> {
        let dialog_info = self.pending_dialog.lock().await.take();

        match self.execute_reconnect(target_id.as_deref(), commands::handle_dialog(accept, prompt_text.as_deref())).await {
            Ok(_) => {
                let action = if accept { "accepted" } else { "dismissed" };
                let detail = dialog_info
                    .map(|d| format!(" ({} dialog: \"{}\")", d.dialog_type, d.message))
                    .unwrap_or_default();
                Ok(CallToolResult::success(vec![Content::text(format!(
                    "Dialog {action}{detail}"
                ))]))
            }
            Err(e) => {
                let hint = if dialog_info.is_none() {
                    " (no dialog event was detected — the dialog may have been auto-dismissed by the browser)"
                } else {
                    ""
                };
                Err(McpError::internal_error(
                    format!("Handle dialog failed: {e}{hint}"),
                    None,
                ))
            }
        }
    }

    #[tool(description = "Press a keyboard shortcut with modifier keys (e.g. \"Ctrl+A\", \"Ctrl+Shift+T\", \"Alt+F4\"). Use modifier names: Ctrl, Alt, Shift, Meta.")]
    async fn keyboard_chord(
        &self,
        Parameters(KeyboardChordParams { chord, target_id }): Parameters<KeyboardChordParams>,
    ) -> Result<CallToolResult, McpError> {
        let (modifiers, key) = parse_chord(&chord);
        self.execute_seq_reconnect(target_id.as_deref(), commands::key_chord(&key, modifiers))
            .await
            .map_err(|e| McpError::internal_error(format!("Keyboard chord failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Pressed chord: {chord}"
        ))]))
    }

    #[tool(description = "Double-click an element by CSS selector. Useful for selecting text or triggering double-click handlers.")]
    async fn double_click(
        &self,
        Parameters(DoubleClickParams { selector, target_id }): Parameters<DoubleClickParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = js_find_visible_element(&selector);
        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to find element: {e}"), None))?;

        let coords = result.get("result").and_then(|r| r.get("value"));
        match coords {
            Some(v) if !v.is_null() => {
                let x = v.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let y = v.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                self.execute_seq_reconnect(target_id.as_deref(), commands::double_click(x, y))
                    .await
                    .map_err(|e| McpError::internal_error(format!("Double-click failed: {e}"), None))?;
                Ok(CallToolResult::success(vec![Content::text(format!(
                    "Double-clicked '{selector}' at ({x:.0}, {y:.0})"
                ))]))
            }
            _ => Err(McpError::invalid_params(
                format!("No visible, in-viewport element found for: {selector}"),
                None,
            )),
        }
    }

    #[tool(description = "Drag from one location to another. Provide CSS selectors (preferred) or explicit x/y coordinates.")]
    async fn drag(
        &self,
        #[allow(clippy::too_many_arguments)]
        Parameters(DragParams { from_selector, to_selector, from_x, from_y, to_x, to_y, steps, target_id }): Parameters<DragParams>,
    ) -> Result<CallToolResult, McpError> {
        // Resolve "from" coordinates
        let (fx, fy) = if let Some(sel) = &from_selector {
            let js = js_find_visible_element(sel);
            let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to find from element: {e}"), None))?;
            let v = result.get("result").and_then(|r| r.get("value"))
                .filter(|v| !v.is_null())
                .ok_or_else(|| McpError::invalid_params(format!("No visible element for from_selector: {sel}"), None))?;
            (
                v.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0),
                v.get("y").and_then(|y| y.as_f64()).unwrap_or(0.0),
            )
        } else {
            (
                from_x.ok_or_else(|| McpError::invalid_params("Provide from_selector or from_x+from_y".to_owned(), None))?,
                from_y.ok_or_else(|| McpError::invalid_params("Provide from_selector or from_x+from_y".to_owned(), None))?,
            )
        };

        // Resolve "to" coordinates
        let (tx, ty) = if let Some(sel) = &to_selector {
            let js = js_find_visible_element(sel);
            let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
                .await
                .map_err(|e| McpError::internal_error(format!("Failed to find to element: {e}"), None))?;
            let v = result.get("result").and_then(|r| r.get("value"))
                .filter(|v| !v.is_null())
                .ok_or_else(|| McpError::invalid_params(format!("No visible element for to_selector: {sel}"), None))?;
            (
                v.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0),
                v.get("y").and_then(|y| y.as_f64()).unwrap_or(0.0),
            )
        } else {
            (
                to_x.ok_or_else(|| McpError::invalid_params("Provide to_selector or to_x+to_y".to_owned(), None))?,
                to_y.ok_or_else(|| McpError::invalid_params("Provide to_selector or to_x+to_y".to_owned(), None))?,
            )
        };

        let drag_steps = steps.unwrap_or(10);
        self.execute_seq_reconnect(target_id.as_deref(), commands::drag(fx, fy, tx, ty, drag_steps))
            .await
            .map_err(|e| McpError::internal_error(format!("Drag failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Dragged from ({fx:.0}, {fy:.0}) to ({tx:.0}, {ty:.0})"
        ))]))
    }

    #[tool(description = "Set the browser viewport size. Useful for testing responsive layouts or ensuring consistent screenshots.")]
    async fn set_viewport(
        &self,
        Parameters(SetViewportParams { width, height, target_id }): Parameters<SetViewportParams>,
    ) -> Result<CallToolResult, McpError> {
        self.execute_reconnect(target_id.as_deref(), commands::set_viewport(width, height))
            .await
            .map_err(|e| McpError::internal_error(format!("Set viewport failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Viewport set to {width}x{height}"
        ))]))
    }

    #[tool(description = "Get a snapshot of the page's accessibility tree. Works on all pages — browsers compute the AX tree from semantic HTML even without explicit ARIA. Returns a compact indented role/name tree, much more token-efficient than screenshots for navigation.")]
    async fn accessibility_snapshot(
        &self,
        Parameters(AccessibilitySnapshotParams { target_id }): Parameters<AccessibilitySnapshotParams>,
    ) -> Result<CallToolResult, McpError> {
        let target_id = target_id.as_deref();
        // Enable Accessibility domain (idempotent)
        let _ = self.execute_reconnect(target_id, commands::enable_accessibility()).await;

        let result = self.execute_reconnect(target_id, commands::get_full_ax_tree())
            .await
            .map_err(|e| McpError::internal_error(format!("Accessibility snapshot failed: {e}"), None))?;

        let nodes = result
            .get("nodes")
            .and_then(|n| n.as_array())
            .ok_or_else(|| McpError::internal_error("No accessibility nodes returned".to_owned(), None))?;

        let tree = render_ax_tree(nodes);
        let truncated = if tree.len() > 15000 {
            format!("{}...\n\n[Truncated — {} total chars]", &tree[..15000], tree.len())
        } else {
            tree
        };

        Ok(CallToolResult::success(vec![Content::text(truncated)]))
    }

    // ---- Batch 2: Event buffering tools ----

    #[tool(description = "Read buffered console messages from the page. Includes console.log, warn, error, etc. Messages accumulate since last navigation or clear.")]
    async fn get_console_messages(
        &self,
        Parameters(GetConsoleMessagesParams { level, clear }): Parameters<GetConsoleMessagesParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut log = self.console_log.lock().await;
        let filtered: Vec<&ConsoleEntry> = log
            .iter()
            .filter(|e| level.as_deref().map(|l| e.level == l).unwrap_or(true))
            .collect();

        if filtered.is_empty() {
            if clear.unwrap_or(false) { log.clear(); }
            return Ok(CallToolResult::success(vec![Content::text(
                "No console messages".to_owned(),
            )]));
        }

        let count = filtered.len();
        let output = filtered
            .iter()
            .map(|e| format!("[{}] {}", e.level.to_uppercase(), e.text))
            .collect::<Vec<_>>()
            .join("\n");

        if clear.unwrap_or(false) { log.clear(); }

        Ok(CallToolResult::success(vec![Content::text(format!(
            "{count} message(s):\n{output}"
        ))]))
    }

    #[tool(description = "List buffered network requests captured since last navigation. Shows method, URL, and HTTP status. Optionally filter by URL substring.")]
    async fn list_network_requests(
        &self,
        Parameters(ListNetworkRequestsParams { url_filter, clear }): Parameters<ListNetworkRequestsParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut log = self.network_log.lock().await;
        let filtered: Vec<&NetworkEntry> = log
            .iter()
            .filter(|e| {
                url_filter
                    .as_deref()
                    .map(|f| e.url.to_lowercase().contains(&f.to_lowercase()))
                    .unwrap_or(true)
            })
            .collect();

        if filtered.is_empty() {
            if clear.unwrap_or(false) { log.clear(); }
            return Ok(CallToolResult::success(vec![Content::text(
                "No network requests captured".to_owned(),
            )]));
        }

        let count = filtered.len();
        let output = filtered
            .iter()
            .map(|e| {
                let status = e.status.map(|s| format!("{s}")).unwrap_or_else(|| "pending".to_owned());
                format!("{} {} [{status}]", e.method, e.url)
            })
            .collect::<Vec<_>>()
            .join("\n");

        if clear.unwrap_or(false) { log.clear(); }

        Ok(CallToolResult::success(vec![Content::text(format!(
            "{count} request(s):\n{output}"
        ))]))
    }

    // ---- File download ----

    #[tool(description = "Download a file from a URL and save it to a local path. Works for images, documents, or any publicly accessible file. Automatically forwards browser cookies for authenticated downloads.")]
    async fn download_file(
        &self,
        Parameters(DownloadFileParams { url, save_path, target_id }): Parameters<DownloadFileParams>,
    ) -> Result<CallToolResult, McpError> {
        // Forward browser cookies for the target URL (enables authenticated downloads)
        let cookie_header = self.exec_with_reconnect(
            target_id.as_deref(),
            "Network.getCookies",
            serde_json::json!({ "urls": [&url] }),
        )
        .await
        .ok()
        .and_then(|r| r.get("cookies")?.as_array().cloned())
        .map(|cookies| {
            cookies
                .iter()
                .filter_map(|c| {
                    let name = c.get("name")?.as_str()?;
                    let value = c.get("value")?.as_str()?;
                    Some(format!("{name}={value}"))
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .filter(|s| !s.is_empty());

        let client = reqwest::Client::new();
        let mut request = client.get(&url);

        if let Some(cookies) = &cookie_header {
            request = request.header("Cookie", cookies);
        }

        let response = request
            .send()
            .await
            .map_err(|e| McpError::internal_error(format!("Download failed: {e}"), None))?;

        let status = response.status();
        if !status.is_success() {
            return Err(McpError::internal_error(
                format!("HTTP {status} downloading {url}"),
                None,
            ));
        }

        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown")
            .to_owned();

        let bytes = response
            .bytes()
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to read response body: {e}"), None))?;

        let size = bytes.len();

        let path = std::path::Path::new(&save_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| McpError::internal_error(format!("Failed to create directory: {e}"), None))?;
        }

        std::fs::write(&save_path, &bytes)
            .map_err(|e| McpError::internal_error(format!("Failed to write file: {e}"), None))?;

        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&save_path);

        let auth_note = if cookie_header.is_some() { " (with browser cookies)" } else { "" };
        Ok(CallToolResult::success(vec![Content::text(format!(
            "Downloaded '{filename}' ({size} bytes, {content_type}){auth_note}\nSaved to: {save_path}"
        ))]))
    }

    // ---- Batch 3: Screenshots, PDF, metrics, storage, device emulation ----

    #[tool(description = "Take a screenshot of a specific element by CSS selector. Returns the cropped image as base64 PNG.")]
    async fn element_screenshot(
        &self,
        Parameters(ElementScreenshotParams { selector, target_id }): Parameters<ElementScreenshotParams>,
    ) -> Result<CallToolResult, McpError> {
        let js = format!(
            r#"(async () => {{
                const el = document.querySelector({sel});
                if (!el) return null;
                el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
                const rect = el.getBoundingClientRect();
                return {{
                    x: rect.x + window.scrollX,
                    y: rect.y + window.scrollY,
                    width: rect.width,
                    height: rect.height,
                    dpr: window.devicePixelRatio,
                }};
            }})()"#,
            sel = serde_json::to_string(&selector).unwrap()
        );

        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js))
            .await
            .map_err(|e| McpError::internal_error(format!("Failed to find element: {e}"), None))?;

        let clip = result
            .get("result")
            .and_then(|r| r.get("value"))
            .filter(|v| !v.is_null())
            .ok_or_else(|| McpError::invalid_params(format!("Element not found: {selector}"), None))?;

        let x = clip.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let y = clip.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let w = clip.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let h = clip.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let dpr = clip.get("dpr").and_then(|v| v.as_f64()).unwrap_or(1.0);

        const MAX_BASE64: usize = 5_000_000;
        const MAX_DIM: f64 = 2000.0;
        let qualities: &[u8] = &[80, 50, 30, 15];
        let mut final_data = String::new();

        let max_output_dim = w.max(h) * dpr;
        let scale = if max_output_dim > MAX_DIM { MAX_DIM / max_output_dim } else { 1.0 };

        for &q in qualities {
            let screenshot_result = self.exec_with_reconnect(
                target_id.as_deref(),
                "Page.captureScreenshot",
                serde_json::json!({
                    "format": "webp",
                    "quality": q,
                    "captureBeyondViewport": true,
                    "clip": { "x": x, "y": y, "width": w, "height": h, "scale": scale },
                }),
            )
            .await
            .map_err(|e| McpError::internal_error(format!("Screenshot failed: {e}"), None))?;

            let data = screenshot_result
                .get("data")
                .and_then(|d| d.as_str())
                .ok_or_else(|| McpError::internal_error("No screenshot data returned".to_owned(), None))?;

            final_data = data.to_owned();
            if final_data.len() <= MAX_BASE64 { break; }
        }

        if final_data.len() > MAX_BASE64 {
            return Ok(CallToolResult::success(vec![Content::text(format!(
                "Element screenshot too large even at lowest quality ({:.1}MB). Try a smaller element or use read_text.",
                final_data.len() as f64 / 1_000_000.0
            ))]));
        }

        Ok(CallToolResult::success(vec![Content::image(
            final_data,
            "image/webp",
        )]))
    }

    #[tool(description = "Save the current page as a PDF file. Renders the full page with print styles applied.")]
    async fn save_pdf(
        &self,
        Parameters(SavePdfParams { save_path, target_id }): Parameters<SavePdfParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self.execute_reconnect(target_id.as_deref(), commands::print_to_pdf())
            .await
            .map_err(|e| McpError::internal_error(format!("PDF generation failed: {e}"), None))?;

        let data = result
            .get("data")
            .and_then(|d| d.as_str())
            .ok_or_else(|| McpError::internal_error("No PDF data returned".to_owned(), None))?;

        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| McpError::internal_error(format!("Failed to decode PDF: {e}"), None))?;

        let size = bytes.len();
        let path = std::path::Path::new(&save_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| McpError::internal_error(format!("Failed to create directory: {e}"), None))?;
        }

        std::fs::write(&save_path, &bytes)
            .map_err(|e| McpError::internal_error(format!("Failed to write PDF: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Saved PDF ({size} bytes) to: {save_path}"
        ))]))
    }

    #[tool(description = "Get browser performance metrics: DOM node count, JS heap size, layout count, and more. Useful for diagnosing performance issues.")]
    async fn get_page_metrics(
        &self,
        Parameters(GetPageMetricsParams { target_id }): Parameters<GetPageMetricsParams>,
    ) -> Result<CallToolResult, McpError> {
        let target_id = target_id.as_deref();
        let _ = self.execute_reconnect(target_id, commands::enable_performance()).await;

        let result = self.execute_reconnect(target_id, commands::get_metrics())
            .await
            .map_err(|e| McpError::internal_error(format!("Get metrics failed: {e}"), None))?;

        let metrics = result
            .get("metrics")
            .and_then(|m| m.as_array())
            .ok_or_else(|| McpError::internal_error("No metrics returned".to_owned(), None))?;

        let output: Vec<String> = metrics
            .iter()
            .filter_map(|m| {
                let name = m.get("name")?.as_str()?;
                let value = m.get("value")?.as_f64()?;
                // Format large integers without decimals, small values with precision
                let formatted = if value == value.floor() && value.abs() < 1e15 {
                    format!("{}", value as i64)
                } else {
                    format!("{value:.2}")
                };
                Some(format!("{name}: {formatted}"))
            })
            .collect();

        Ok(CallToolResult::success(vec![Content::text(format!(
            "{} metrics:\n{}",
            output.len(),
            output.join("\n")
        ))]))
    }

    #[tool(description = "Clear browser cache and/or site storage (cookies, localStorage, sessionStorage, IndexedDB, cache storage). Operates on the current page's origin.")]
    async fn clear_storage(
        &self,
        Parameters(ClearStorageParams { storage_types, clear_cache, target_id }): Parameters<ClearStorageParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut cleared = Vec::new();

        // Get current origin for storage clearing
        let origin_result = self.execute_reconnect(target_id.as_deref(), commands::evaluate("window.location.origin"))
            .await
            .ok();
        let origin = origin_result
            .as_ref()
            .and_then(|r| r.get("result"))
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let types = storage_types.as_deref().unwrap_or("all");

        // Clear via CDP Storage domain
        if !origin.is_empty() {
            let _ = self.execute_reconnect(target_id.as_deref(), commands::clear_data_for_origin(origin, types)).await;
            cleared.push(format!("storage ({types}) for {origin}"));
        }

        // Also clear via JS for good measure (some storage types need both)
        if types == "all" || types.contains("local_storage") {
            let _ = self.execute_reconnect(target_id.as_deref(), commands::evaluate("localStorage.clear()")).await;
        }
        if types == "all" || types.contains("session_storage") {
            let _ = self.execute_reconnect(target_id.as_deref(), commands::evaluate("sessionStorage.clear()")).await;
        }

        // Clear HTTP cache
        if clear_cache.unwrap_or(true) {
            let _ = self.execute_reconnect(target_id.as_deref(), commands::clear_browser_cache()).await;
            cleared.push("browser cache".to_owned());
        }

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Cleared: {}",
            cleared.join(", ")
        ))]))
    }

    #[tool(description = "Emulate a mobile device or custom viewport with user agent, touch events, and device scale factor. Use device presets or specify custom parameters. Use device='reset' to clear emulation.")]
    async fn emulate_device(
        &self,
        Parameters(EmulateDeviceParams { device, width, height, user_agent, touch, device_scale_factor, target_id }): Parameters<EmulateDeviceParams>,
    ) -> Result<CallToolResult, McpError> {
        // Handle reset
        if device.as_deref() == Some("reset") {
            self.execute_reconnect(target_id.as_deref(), commands::clear_device_override())
                .await
                .map_err(|e| McpError::internal_error(format!("Clear emulation failed: {e}"), None))?;
            self.execute_reconnect(target_id.as_deref(), commands::set_user_agent(""))
                .await
                .map_err(|e| McpError::internal_error(format!("Clear user agent failed: {e}"), None))?;
            self.execute_reconnect(target_id.as_deref(), commands::set_touch_emulation(false))
                .await
                .map_err(|e| McpError::internal_error(format!("Clear touch failed: {e}"), None))?;
            return Ok(CallToolResult::success(vec![Content::text(
                "Device emulation cleared — back to desktop mode".to_owned()
            )]));
        }

        // Try device preset
        if let Some(preset_name) = &device {
            if let Some((w, h, scale, mobile, ua)) = device_preset(preset_name) {
                let actual_w = width.unwrap_or(w);
                let actual_h = height.unwrap_or(h);
                let actual_scale = device_scale_factor.unwrap_or(scale);
                let actual_ua = user_agent.as_deref().unwrap_or(ua);
                let actual_touch = touch.unwrap_or(mobile);

                self.execute_reconnect(target_id.as_deref(), commands::emulate_device_metrics(actual_w, actual_h, actual_scale, mobile))
                    .await
                    .map_err(|e| McpError::internal_error(format!("Set device metrics failed: {e}"), None))?;
                self.execute_reconnect(target_id.as_deref(), commands::set_user_agent(actual_ua))
                    .await
                    .map_err(|e| McpError::internal_error(format!("Set user agent failed: {e}"), None))?;
                self.execute_reconnect(target_id.as_deref(), commands::set_touch_emulation(actual_touch))
                    .await
                    .map_err(|e| McpError::internal_error(format!("Set touch failed: {e}"), None))?;

                return Ok(CallToolResult::success(vec![Content::text(format!(
                    "Emulating {preset_name}: {actual_w}x{actual_h} @{actual_scale}x, touch={actual_touch}"
                ))]));
            } else {
                return Err(McpError::invalid_params(
                    format!("Unknown device preset: '{preset_name}'. Available: iPhone 14, iPhone 14 Pro, Pixel 7, iPad Air, Galaxy S21, reset"),
                    None,
                ));
            }
        }

        // Custom device parameters
        let w = width.ok_or_else(|| McpError::invalid_params(
            "Provide 'device' preset name or custom 'width' + 'height'".to_owned(), None
        ))?;
        let h = height.ok_or_else(|| McpError::invalid_params(
            "Provide 'height' with custom width".to_owned(), None
        ))?;
        let scale = device_scale_factor.unwrap_or(1.0);
        let enable_touch = touch.unwrap_or(false);

        self.execute_reconnect(target_id.as_deref(), commands::emulate_device_metrics(w, h, scale, enable_touch))
            .await
            .map_err(|e| McpError::internal_error(format!("Set device metrics failed: {e}"), None))?;

        if let Some(ua) = &user_agent {
            self.execute_reconnect(target_id.as_deref(), commands::set_user_agent(ua))
                .await
                .map_err(|e| McpError::internal_error(format!("Set user agent failed: {e}"), None))?;
        }

        self.execute_reconnect(target_id.as_deref(), commands::set_touch_emulation(enable_touch))
            .await
            .map_err(|e| McpError::internal_error(format!("Set touch failed: {e}"), None))?;

        Ok(CallToolResult::success(vec![Content::text(format!(
            "Custom device: {w}x{h} @{scale}x, touch={enable_touch}"
        ))]))
    }

    #[tool(description = "Batch multiple browser actions into one call with human-like timing. PREFER THIS over calling click/type_text/press_key individually when you have 2+ steps planned — it's faster (one round-trip vs many) and adds natural ~1s delays between steps. Supports: click, click_text, click_link, type_text, press_key, keyboard_chord, select_option, scroll, wheel, wait_for, wait_for_text, navigate, evaluate_js. Each step can override the delay with a 'sleep' field (ms). Stops on first failure and reports which step failed. Example: filling a login form is one chain call, not five separate tool calls.")]
    async fn chain(
        &self,
        Parameters(ChainParams { steps, delay_ms, target_id }): Parameters<ChainParams>,
    ) -> Result<CallToolResult, McpError> {
        use rand::Rng;

        if steps.is_empty() {
            return Err(McpError::invalid_params("No steps provided".to_owned(), None));
        }

        let base_delay = delay_ms.unwrap_or(1000);
        let mut results: Vec<String> = Vec::new();

        for (i, step) in steps.iter().enumerate() {
            let action = step.get("action").and_then(|v| v.as_str()).ok_or_else(|| {
                McpError::invalid_params(format!("Step {}: missing \"action\" field", i + 1), None)
            })?;

            // Sleep between steps (not before the first one)
            if i > 0 {
                let step_delay = step.get("sleep").and_then(|v| v.as_u64()).unwrap_or(base_delay);
                let jitter = rand::rng().random_range(0u64..=200).saturating_sub(100);
                let actual_delay = if rand::rng().random_bool(0.5) {
                    step_delay.saturating_add(jitter)
                } else {
                    step_delay.saturating_sub(jitter)
                };
                tokio::time::sleep(std::time::Duration::from_millis(actual_delay)).await;
            }

            let step_result = match action {
                "click" => {
                    let selector = step.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: click requires \"selector\"", i + 1), None)
                    })?;
                    let js = js_find_visible_element(selector);
                    let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                    let coords = result.get("result").and_then(|r| r.get("value")).filter(|v| !v.is_null())
                        .ok_or_else(|| McpError::invalid_params(format!("Step {}: no element found for: {selector}", i + 1), None))?;
                    let x = coords.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = coords.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    self.snapshot_pre_nav(target_id.as_deref()).await;
                    self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: click failed: {e}", i + 1), None))?;
                    format!("Clicked '{selector}' at ({x:.0}, {y:.0})")
                }
                "click_text" => {
                    let text = step.get("text").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: click_text requires \"text\"", i + 1), None)
                    })?;
                    let tag_filter = step.get("tag").and_then(|v| v.as_str()).unwrap_or("*");
                    let js = format!(
                        r#"(async () => {{
                            const searchText = {text}.toLowerCase();
                            const els = document.querySelectorAll({tag});
                            const vw = window.innerWidth; const vh = window.innerHeight;
                            const candidates = [];
                            for (const el of els) {{
                                const elText = el.textContent.trim().toLowerCase();
                                if (!elText.includes(searchText)) continue;
                                const r = el.getBoundingClientRect();
                                if (r.width === 0 || r.height === 0) continue;
                                candidates.push({{ el, len: elText.length }});
                            }}
                            candidates.sort((a, b) => a.len - b.len);
                            for (const {{ el }} of candidates) {{
                                el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                                const rect = el.getBoundingClientRect();
                                const cx = rect.x + rect.width / 2; const cy = rect.y + rect.height / 2;
                                if (cx >= 0 && cy >= 0 && cx <= vw && cy <= vh) return {{ x: cx, y: cy, matched: el.textContent.trim().substring(0, 80) }};
                            }}
                            return null;
                        }})()"#,
                        text = serde_json::to_string(text).unwrap(),
                        tag = serde_json::to_string(tag_filter).unwrap()
                    );
                    let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                    let coords = result.get("result").and_then(|r| r.get("value")).filter(|v| !v.is_null())
                        .ok_or_else(|| McpError::invalid_params(format!("Step {}: no element with text \"{text}\"", i + 1), None))?;
                    let x = coords.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = coords.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let matched = coords.get("matched").and_then(|v| v.as_str()).unwrap_or(text);
                    self.snapshot_pre_nav(target_id.as_deref()).await;
                    self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: click failed: {e}", i + 1), None))?;
                    format!("Clicked \"{matched}\" at ({x:.0}, {y:.0})")
                }
                "click_link" => {
                    let text = step.get("text").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: click_link requires \"text\"", i + 1), None)
                    })?;
                    let idx = step.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let js = format!(
                        r#"(async () => {{
                            const searchText = {text}.toLowerCase();
                            const selector = 'a, button, input, select, textarea, [role="button"], [role="link"], [onclick], [tabindex]';
                            const els = document.querySelectorAll(selector);
                            const vw = window.innerWidth; const vh = window.innerHeight;
                            const matches = [];
                            for (const el of els) {{
                                const elText = (el.textContent || el.value || el.getAttribute('aria-label') || '').trim().toLowerCase();
                                if (!elText.includes(searchText)) continue;
                                const r = el.getBoundingClientRect();
                                if (r.width === 0 || r.height === 0) continue;
                                matches.push({{ el, len: elText.length }});
                            }}
                            matches.sort((a, b) => a.len - b.len);
                            if ({idx} >= matches.length) return {{ error: 'Index ' + {idx} + ' out of range, found ' + matches.length + ' matches' }};
                            const chosen = matches[{idx}];
                            chosen.el.scrollIntoView({{ block: 'center', behavior: 'instant' }});
                            await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                            const rect = chosen.el.getBoundingClientRect();
                            const cx = rect.x + rect.width / 2; const cy = rect.y + rect.height / 2;
                            if (cx >= 0 && cy >= 0 && cx <= vw && cy <= vh) return {{ x: cx, y: cy, matched: (chosen.el.textContent || chosen.el.value || '').trim().substring(0, 80), total: matches.length }};
                            return null;
                        }})()"#,
                        text = serde_json::to_string(text).unwrap(),
                        idx = idx,
                    );
                    let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                    let coords = result.get("result").and_then(|r| r.get("value")).filter(|v| !v.is_null())
                        .ok_or_else(|| McpError::invalid_params(format!("Step {}: no interactive element with text \"{text}\"", i + 1), None))?;
                    if let Some(err) = coords.get("error").and_then(|v| v.as_str()) {
                        return Err(McpError::invalid_params(format!("Step {}: {err}", i + 1), None));
                    }
                    let x = coords.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = coords.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let matched = coords.get("matched").and_then(|v| v.as_str()).unwrap_or(text);
                    self.snapshot_pre_nav(target_id.as_deref()).await;
                    self.execute_seq_reconnect(target_id.as_deref(), commands::click(x, y)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: click failed: {e}", i + 1), None))?;
                    format!("Clicked \"{matched}\" at ({x:.0}, {y:.0})")
                }
                "type_text" => {
                    let selector = step.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: type_text requires \"selector\"", i + 1), None)
                    })?;
                    let text = step.get("text").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: type_text requires \"text\"", i + 1), None)
                    })?;
                    let should_clear = step.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);
                    let js = js_focus_visible_element(selector, should_clear);
                    let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                    let focused = result.get("result").and_then(|r| r.get("value")).and_then(|v| v.as_bool()).unwrap_or(false);
                    if !focused {
                        return Err(McpError::invalid_params(format!("Step {}: element not focusable: {selector}", i + 1), None));
                    }
                    self.execute_seq_reconnect(target_id.as_deref(), commands::type_text(text)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: type failed: {e}", i + 1), None))?;
                    format!("Typed {} chars into '{selector}'", text.len())
                }
                "press_key" => {
                    let key = step.get("key").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: press_key requires \"key\"", i + 1), None)
                    })?;
                    self.execute_seq_reconnect(target_id.as_deref(), commands::press_key(key)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: key press failed: {e}", i + 1), None))?;
                    format!("Pressed {key}")
                }
                "keyboard_chord" => {
                    let chord = step.get("chord").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: keyboard_chord requires \"chord\"", i + 1), None)
                    })?;
                    let (modifiers, key) = parse_chord(chord);
                    self.execute_seq_reconnect(target_id.as_deref(), commands::key_chord(&key, modifiers)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: chord failed: {e}", i + 1), None))?;
                    format!("Pressed {chord}")
                }
                "select_option" => {
                    let selector = step.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: select_option requires \"selector\"", i + 1), None)
                    })?;
                    let value = step.get("value").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: select_option requires \"value\"", i + 1), None)
                    })?;
                    let js = format!(
                        r#"(() => {{ const el = document.querySelector({sel}); if (!el) return false; el.value = {val}; el.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()"#,
                        sel = serde_json::to_string(selector).unwrap(),
                        val = serde_json::to_string(value).unwrap()
                    );
                    let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                    let ok = result.get("result").and_then(|r| r.get("value")).and_then(|v| v.as_bool()).unwrap_or(false);
                    if !ok {
                        return Err(McpError::invalid_params(format!("Step {}: select element not found: {selector}", i + 1), None));
                    }
                    format!("Selected '{value}' in '{selector}'")
                }
                "scroll" => {
                    let x = step.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = step.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    self.execute_reconnect(target_id.as_deref(), commands::scroll(x, y)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: scroll failed: {e}", i + 1), None))?;
                    format!("Scrolled ({x:.0}, {y:.0})")
                }
                "wheel" => {
                    let notches = step.get("notches").and_then(|v| v.as_i64()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: wheel requires \"notches\"", i + 1), None)
                    })? as i32;
                    let x = step.get("x").and_then(|v| v.as_f64());
                    let y = step.get("y").and_then(|v| v.as_f64());
                    let (point_x, point_y) = self.turn_the_wheel(target_id.as_deref(), notches, x, y).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: wheel failed: {e}", i + 1), None))?;
                    format!("Turned the wheel {notches} notches at ({point_x:.0}, {point_y:.0})")
                }
                "wait_for" => {
                    let selector = step.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: wait_for requires \"selector\"", i + 1), None)
                    })?;
                    let timeout = step.get("timeout_ms").and_then(|v| v.as_u64()).unwrap_or(5000);
                    let interval = 200u64;
                    let max_attempts = timeout / interval;
                    let mut found = false;
                    for _ in 0..max_attempts {
                        let js = format!("document.querySelector({sel}) !== null", sel = serde_json::to_string(selector).unwrap());
                        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                            .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                        if result.get("result").and_then(|r| r.get("value")).and_then(|v| v.as_bool()).unwrap_or(false) {
                            found = true;
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(interval)).await;
                    }
                    if !found {
                        return Err(McpError::internal_error(format!("Step {}: timeout waiting for '{selector}' after {timeout}ms", i + 1), None));
                    }
                    format!("Found '{selector}'")
                }
                "wait_for_text" => {
                    let text = step.get("text").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: wait_for_text requires \"text\"", i + 1), None)
                    })?;
                    let container = step.get("selector").and_then(|v| v.as_str()).unwrap_or("body");
                    let timeout = step.get("timeout_ms").and_then(|v| v.as_u64()).unwrap_or(5000);
                    let interval = 200u64;
                    let max_attempts = timeout / interval;
                    let mut found = false;
                    for _ in 0..max_attempts {
                        let js = format!(
                            "document.querySelector({sel}).innerText.toLowerCase().includes({text})",
                            sel = serde_json::to_string(container).unwrap(),
                            text = serde_json::to_string(&text.to_lowercase()).unwrap()
                        );
                        let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                            .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                        if result.get("result").and_then(|r| r.get("value")).and_then(|v| v.as_bool()).unwrap_or(false) {
                            found = true;
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(interval)).await;
                    }
                    if !found {
                        return Err(McpError::internal_error(format!("Step {}: timeout waiting for text \"{text}\" after {timeout}ms", i + 1), None));
                    }
                    format!("Found text \"{text}\"")
                }
                "navigate" => {
                    let url = step.get("url").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: navigate requires \"url\"", i + 1), None)
                    })?;
                    self.execute_reconnect(target_id.as_deref(), commands::navigate(url)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: navigate failed: {e}", i + 1), None))?;
                    let _ = self.execute_reconnect(target_id.as_deref(), commands::evaluate(
                        "new Promise(resolve => { if (document.readyState === 'complete') { resolve(); return; } window.addEventListener('load', () => resolve(), { once: true }); setTimeout(resolve, 8000); })",
                    )).await;
                    let title = self.execute_reconnect(target_id.as_deref(), commands::evaluate("document.title")).await
                        .ok()
                        .and_then(|r| r.get("result")?.get("value")?.as_str().map(|s| s.to_owned()))
                        .unwrap_or_else(|| "(unknown)".to_owned());
                    format!("Navigated to {url} — {title}")
                }
                "evaluate_js" => {
                    let expression = step.get("expression").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: evaluate_js requires \"expression\"", i + 1), None)
                    })?;
                    let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(expression)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: JS eval failed: {e}", i + 1), None))?;
                    let value = result.get("result").and_then(|r| r.get("value"));
                    let display = value.map(|v| {
                        if let Some(s) = v.as_str() { s.to_owned() } else { v.to_string() }
                    }).unwrap_or_else(|| "undefined".to_owned());
                    let truncated = if display.len() > 200 { format!("{}...", &display[..200]) } else { display };
                    format!("JS: {truncated}")
                }
                "toggle" => {
                    let label = step.get("label").and_then(|v| v.as_str()).ok_or_else(|| {
                        McpError::invalid_params(format!("Step {}: toggle requires \"label\"", i + 1), None)
                    })?;
                    let force_state = match step.get("checked").and_then(|v| v.as_bool()) {
                        Some(true) => "true",
                        Some(false) => "false",
                        None => "null",
                    };
                    let js = format!(
                        r#"(() => {{
                            const search = {label}.toLowerCase();
                            const force = {force};
                            for (const lbl of document.querySelectorAll('label')) {{
                                if (!lbl.textContent.trim().toLowerCase().includes(search)) continue;
                                const forId = lbl.getAttribute('for');
                                const input = forId ? document.getElementById(forId) : lbl.querySelector('input[type="checkbox"], input[type="radio"]');
                                if (input) {{
                                    if (force !== null) input.checked = force; else input.checked = !input.checked;
                                    input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                                    input.dispatchEvent(new Event('change', {{ bubbles: true }}));
                                    return {{ found: true, label: lbl.textContent.trim().substring(0, 80), checked: input.checked }};
                                }}
                            }}
                            for (const input of document.querySelectorAll('input[type="checkbox"], input[type="radio"]')) {{
                                const h = [input.name, input.id, input.value, input.getAttribute('aria-label') || ''].join(' ').toLowerCase();
                                if (!h.includes(search)) continue;
                                if (force !== null) input.checked = force; else input.checked = !input.checked;
                                input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                                input.dispatchEvent(new Event('change', {{ bubbles: true }}));
                                return {{ found: true, label: input.name || input.id || input.value, checked: input.checked }};
                            }}
                            for (const el of document.querySelectorAll('[role="checkbox"], [role="radio"], [role="switch"]')) {{
                                const t = (el.textContent || el.getAttribute('aria-label') || '').trim().toLowerCase();
                                if (!t.includes(search)) continue;
                                const isChecked = el.getAttribute('aria-checked') === 'true';
                                const newState = force !== null ? force : !isChecked;
                                el.setAttribute('aria-checked', String(newState));
                                el.click();
                                return {{ found: true, label: t.substring(0, 80), checked: newState }};
                            }}
                            return {{ found: false }};
                        }})()"#,
                        label = serde_json::to_string(label).unwrap(),
                        force = force_state,
                    );
                    let result = self.execute_reconnect(target_id.as_deref(), commands::evaluate(&js)).await
                        .map_err(|e| McpError::internal_error(format!("Step {}: {e}", i + 1), None))?;
                    let val = result.get("result").and_then(|r| r.get("value")).filter(|v| !v.is_null())
                        .ok_or_else(|| McpError::invalid_params(format!("Step {}: no checkbox/radio found for \"{label}\"", i + 1), None))?;
                    let found = val.get("found").and_then(|v| v.as_bool()).unwrap_or(false);
                    if !found {
                        return Err(McpError::invalid_params(format!("Step {}: no checkbox/radio found for \"{label}\"", i + 1), None));
                    }
                    let matched = val.get("label").and_then(|v| v.as_str()).unwrap_or(label);
                    let state = if val.get("checked").and_then(|v| v.as_bool()).unwrap_or(false) { "checked" } else { "unchecked" };
                    format!("Toggled \"{matched}\" → {state}")
                }
                unknown => {
                    return Err(McpError::invalid_params(
                        format!("Step {}: unknown action \"{unknown}\". Supported: click, click_text, click_link, type_text, press_key, keyboard_chord, select_option, scroll, wheel, wait_for, wait_for_text, navigate, evaluate_js, toggle", i + 1),
                        None,
                    ));
                }
            };

            results.push(format!("{}. {step_result}", i + 1));
        }

        Ok(CallToolResult::success(vec![Content::text(
            format!("Chain complete ({} steps):\n{}", results.len(), results.join("\n"))
        )]))
    }

    // ---- Event subscription (non-tool methods) ----

    /// Subscribe to CDP events from the current connection and spawn a collector task.
    /// Old collector tasks die naturally when their connection's broadcast sender drops.
    pub async fn resubscribe_events(&self) {
        let conn = match self.live.get().await {
            Some(c) => c,
            None => return, // No connection yet — events will be subscribed on first connect
        };
        let receiver = cdp::subscribe_events(&*conn);
        let console_log = self.console_log.clone();
        let network_log = self.network_log.clone();
        let pending_dialog = self.pending_dialog.clone();
        tokio::spawn(Self::run_event_collector(receiver, console_log, network_log, pending_dialog));
    }

    async fn run_event_collector(
        mut receiver: tokio::sync::broadcast::Receiver<cdp::CdpEvent>,
        console_log: Arc<tokio::sync::Mutex<Vec<ConsoleEntry>>>,
        network_log: Arc<tokio::sync::Mutex<Vec<NetworkEntry>>>,
        pending_dialog: Arc<tokio::sync::Mutex<Option<PendingDialog>>>,
    ) {
        loop {
            match receiver.recv().await {
                Ok(event) => {
                    match event.method.as_str() {
                        "Runtime.consoleAPICalled" => {
                            let level = event.params
                                .get("type")
                                .and_then(|v| v.as_str())
                                .unwrap_or("log")
                                .to_owned();
                            let text = event.params
                                .get("args")
                                .and_then(|a| a.as_array())
                                .map(|args| {
                                    args.iter()
                                        .filter_map(|a| {
                                            a.get("value")
                                                .and_then(|v| v.as_str())
                                                .map(|s| s.to_owned())
                                                .or_else(|| {
                                                    a.get("description")
                                                        .and_then(|v| v.as_str())
                                                        .map(|s| s.to_owned())
                                                })
                                                .or_else(|| Some(serde_json::to_string(a).unwrap_or_default()))
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                })
                                .unwrap_or_default();
                            let timestamp = event.params
                                .get("timestamp")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(0.0);
                            console_log.lock().await.push(ConsoleEntry { level, text, timestamp });
                        }
                        "Network.requestWillBeSent" => {
                            let request_id = event.params
                                .get("requestId")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_owned();
                            let url = event.params
                                .get("request")
                                .and_then(|r| r.get("url"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_owned();
                            let method = event.params
                                .get("request")
                                .and_then(|r| r.get("method"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("GET")
                                .to_owned();
                            let timestamp = event.params
                                .get("timestamp")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(0.0);
                            network_log.lock().await.push(NetworkEntry {
                                request_id, url, method, status: None, timestamp,
                            });
                        }
                        "Network.responseReceived" => {
                            let request_id = event.params
                                .get("requestId")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let status = event.params
                                .get("response")
                                .and_then(|r| r.get("status"))
                                .and_then(|v| v.as_u64())
                                .map(|s| s as u16);
                            let mut log = network_log.lock().await;
                            for entry in log.iter_mut().rev() {
                                if entry.request_id == request_id {
                                    entry.status = status;
                                    break;
                                }
                            }
                        }
                        "Page.javascriptDialogOpening" => {
                            let dialog_type = event.params
                                .get("type")
                                .and_then(|v| v.as_str())
                                .unwrap_or("alert")
                                .to_owned();
                            let message = event.params
                                .get("message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_owned();
                            let default_prompt = event.params
                                .get("defaultPrompt")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_owned();
                            *pending_dialog.lock().await = Some(PendingDialog {
                                dialog_type, message, default_prompt,
                            });
                        }
                        "Page.javascriptDialogClosed" => {
                            *pending_dialog.lock().await = None;
                        }
                        _ => {}
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            }
        }
    }
}

#[tool_handler]
impl ServerHandler for CausewayServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Causeway — sovereign browser bridge. \
                 Drives a real Chromium browser via Chrome DevTools Protocol. \
                 Navigate, screenshot, click, type, read pages, execute JS."
                    .into(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}
