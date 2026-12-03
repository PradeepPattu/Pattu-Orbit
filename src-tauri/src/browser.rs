use crate::error::{OrbitError, OrbitResult};
use crate::models::{FloatingWindowState, FullscreenMode};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, Window};
use url::Url;

pub const CHROME_HEADER_HEIGHT: f64 = 74.0;
pub const CHROME_FOOTER_HEIGHT: f64 = 24.0;
pub const FULLSCREEN_EXIT_BAR_HEIGHT: f64 = 32.0;

pub fn validate_http_url(raw: &str) -> OrbitResult<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(OrbitError::InvalidUrl("URL cannot be empty".into()));
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else if trimmed.starts_with("localhost")
        || trimmed.starts_with("127.0.0.1")
        || trimmed.contains('.')
    {
        format!("https://{trimmed}")
    } else {
        return Err(OrbitError::InvalidUrl(
            "Enter a valid http:// or https:// website URL".into(),
        ));
    };

    let parsed = Url::parse(&candidate)
        .map_err(|e| OrbitError::InvalidUrl(format!("Malformed URL: {e}")))?;

    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(OrbitError::InvalidUrl(format!(
                "Protocol '{other}' is blocked. Only http:// and https:// are permitted."
            )))
        }
    }

    if parsed.host_str().is_none() {
        return Err(OrbitError::InvalidUrl("URL is missing a host".into()));
    }

    Ok(parsed)
}

pub fn is_youtube_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = url.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    matches!(
        host.as_str(),
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "youtu.be"
            | "www.youtube-nocookie.com"
    )
}

pub fn extract_youtube_video_id(raw: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    if !is_youtube_url(raw) {
        return None;
    }
    if host == "youtu.be" {
        let seg = url.path_segments()?.find(|s| !s.is_empty())?;
        return is_valid_yt_id(seg).then(|| seg.to_string());
    }
    if let Some((_, v)) = url.query_pairs().find(|(k, _)| k == "v") {
        if is_valid_yt_id(&v) {
            return Some(v.into_owned());
        }
    }
    let segs: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    if segs.len() >= 2 && matches!(segs[0], "embed" | "shorts" | "live" | "v") {
        if is_valid_yt_id(segs[1]) {
            return Some(segs[1].to_string());
        }
    }
    None
}

fn is_valid_yt_id(id: &str) -> bool {
    (6..=20).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn resolve_target_url(raw: &str, youtube_embed_mode: bool) -> OrbitResult<(Url, bool, bool)> {
    let parsed = validate_http_url(raw)?;
    let is_yt = is_youtube_url(parsed.as_str());
    if is_yt {
        if let Some(vid) = extract_youtube_video_id(parsed.as_str()) {
            let final_str = if youtube_embed_mode {
                format!("https://www.youtube.com/embed/{vid}?autoplay=0&rel=0&modestbranding=1")
            } else {
                format!("https://www.youtube.com/watch?v={vid}")
            };
            let resolved = Url::parse(&final_str).unwrap_or(parsed);
            return Ok((resolved, true, youtube_embed_mode));
        }
    }
    Ok((parsed, is_yt, false))
}

pub fn browser_label(window_id: &str) -> String {
    format!("orbit-browser-{window_id}")
}

pub fn chrome_label(window_id: &str) -> String {
    format!("orbit-chrome-{window_id}")
}

pub fn os_window_label(window_id: &str) -> String {
    format!("orbit-win-{window_id}")
}

pub fn browser_bounds_for_window(
    width: f64,
    height: f64,
    fullscreen_mode: &FullscreenMode,
) -> (f64, f64, f64, f64) {
    match fullscreen_mode {
        FullscreenMode::Content | FullscreenMode::Window => {
            let h = (height - FULLSCREEN_EXIT_BAR_HEIGHT).max(120.0);
            (0.0, FULLSCREEN_EXIT_BAR_HEIGHT, width.max(200.0), h)
        }
        FullscreenMode::None => {
            let h = (height - CHROME_HEADER_HEIGHT - CHROME_FOOTER_HEIGHT).max(100.0);
            (0.0, CHROME_HEADER_HEIGHT, width.max(200.0), h)
        }
    }
}

pub fn attach_browser_child_webview(
    app: &AppHandle,
    parent: &Window,
    win_state: &FloatingWindowState,
) -> OrbitResult<()> {
    let raw_url = win_state.url.as_deref().unwrap_or("https://example.com");
    let embed_mode = win_state
        .browser
        .as_ref()
        .map(|b| b.youtube_embed_mode)
        .unwrap_or(false);
    let (resolved, _, _) = resolve_target_url(raw_url, embed_mode)?;

    let label = browser_label(&win_state.id);
    if app.get_webview(&label).is_some() {
        return Ok(());
    }

    let (bx, by, bw, bh) = browser_bounds_for_window(
        win_state.width as f64,
        win_state.height as f64,
        &win_state.fullscreen_mode,
    );

    let win_id = win_state.id.clone();
    let app_for_nav = app.clone();
    let win_id_load = win_state.id.clone();

    let builder = tauri::webview::WebviewBuilder::new(label, WebviewUrl::External(resolved))
        .on_navigation(move |nav_url| {
            // Security boundary: allow only http/https/about inside external browser views.
            matches!(nav_url.scheme(), "http" | "https" | "about")
        })
        .on_page_load(move |_webview, payload| {
            let loading = matches!(payload.event(), tauri::webview::PageLoadEvent::Started);
            let url_str = payload.url().to_string();
            let error_message = if !loading && url_str.starts_with("chrome-error://") {
                Some("This website failed to load or restricted embedded display. Use Open External Browser to view it.".to_string())
            } else {
                None
            };
            let _ = app_for_nav.emit(
                "orbit://browser-navigated",
                serde_json::json!({
                    "id": win_id_load,
                    "url": url_str,
                    "loading": loading,
                    "error_message": error_message,
                }),
            );
        });

    parent
        .add_child(
            builder,
            LogicalPosition::new(bx, by),
            LogicalSize::new(bw, bh),
        )
        .map_err(|e| {
            OrbitError::Browser(format!("WebView2 child creation failed for {win_id}: {e}"))
        })?;

    Ok(())
}

pub fn sync_child_webview_bounds(
    app: &AppHandle,
    window_id: &str,
    logical_width: f64,
    logical_height: f64,
    fullscreen_mode: &FullscreenMode,
) {
    if let Some(chrome) = app.get_webview(&chrome_label(window_id)) {
        let _ = chrome.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = chrome.set_size(LogicalSize::new(
            logical_width.max(200.0),
            logical_height.max(160.0),
        ));
    }
    if let Some(browser) = app.get_webview(&browser_label(window_id)) {
        let (bx, by, bw, bh) =
            browser_bounds_for_window(logical_width, logical_height, fullscreen_mode);
        let _ = browser.set_position(LogicalPosition::new(bx, by));
        let _ = browser.set_size(LogicalSize::new(bw, bh));
    }
}

pub fn set_browser_child_visible(app: &AppHandle, window_id: &str, visible: bool) {
    if let Some(browser) = app.get_webview(&browser_label(window_id)) {
        if visible {
            let _ = browser.show();
        } else {
            let _ = browser.hide();
        }
    }
}

pub fn suspend_browser_child(app: &AppHandle, window_id: &str) -> bool {
    if let Some(browser) = app.get_webview(&browser_label(window_id)) {
        let _ = browser.eval(
            "document.querySelectorAll('video,audio').forEach(function(m){try{m.pause();}catch(e){}});",
        );
        let _ = browser.hide();
        return true;
    }
    false
}

pub fn resume_browser_child(app: &AppHandle, window_id: &str) -> bool {
    if let Some(browser) = app.get_webview(&browser_label(window_id)) {
        let _ = browser.show();
        return true;
    }
    false
}

pub fn navigate_browser_child(app: &AppHandle, window_id: &str, url: &Url) -> OrbitResult<()> {
    let label = browser_label(window_id);
    if let Some(browser) = app.get_webview(&label) {
        browser
            .navigate(url.clone())
            .map_err(|e| OrbitError::Browser(format!("Navigation failed: {e}")))?;
        Ok(())
    } else {
        Err(OrbitError::Browser(
            "Embedded browser view is not attached to this window".into(),
        ))
    }
}

pub fn browser_history_action(app: &AppHandle, window_id: &str, action: &str) -> OrbitResult<()> {
    let label = browser_label(window_id);
    let browser = app
        .get_webview(&label)
        .ok_or_else(|| OrbitError::Browser("Browser view not active".into()))?;
    let script = match action {
        "back" => "window.history.back();",
        "forward" => "window.history.forward();",
        "refresh" => "window.location.reload();",
        _ => return Err(OrbitError::Validation("Unknown browser action".into())),
    };
    browser
        .eval(script)
        .map_err(|e| OrbitError::Browser(format!("Browser command failed: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_http_and_blocks_dangerous_schemes() {
        assert!(validate_http_url("https://example.com").is_ok());
        assert!(validate_http_url("example.com/docs").is_ok());
        assert!(validate_http_url("javascript:alert(1)").is_err());
        assert!(validate_http_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_http_url("data:text/html,hi").is_err());
        assert!(validate_http_url("").is_err());
    }

    #[test]
    fn extracts_youtube_ids_from_all_url_shapes() {
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/dQw4w9WgXcQ?t=12").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/shorts/abcdefghijk").as_deref(),
            Some("abcdefghijk")
        );
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/live/1234567890a").as_deref(),
            Some("1234567890a")
        );
        assert_eq!(
            extract_youtube_video_id("https://example.com/watch?v=123456"),
            None
        );
    }

    #[test]
    fn resolves_youtube_watch_and_embed_modes() {
        let (watch_url, is_yt, embed) =
            resolve_target_url("https://youtu.be/dQw4w9WgXcQ", false).unwrap();
        assert!(is_yt);
        assert!(!embed);
        assert_eq!(
            watch_url.as_str(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );

        let (embed_url, is_yt2, embed2) =
            resolve_target_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ", true).unwrap();
        assert!(is_yt2);
        assert!(embed2);
        assert!(embed_url
            .as_str()
            .starts_with("https://www.youtube.com/embed/dQw4w9WgXcQ"));
    }
}
