use crate::error::{OrbitError, OrbitLogger, OrbitResult};
use crate::models::ShortcutConfig;
use std::collections::HashMap;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

pub fn normalize_accelerator(raw: &str) -> String {
    raw.split('+')
        .map(|part| {
            let p = part.trim();
            match p.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmdorctrl" => "Ctrl".to_string(),
                "shift" => "Shift".to_string(),
                "alt" => "Alt".to_string(),
                "super" | "win" | "meta" => "Super".to_string(),
                "space" => "Space".to_string(),
                "esc" | "escape" => "Escape".to_string(),
                other if other.len() == 1 => other.to_ascii_uppercase(),
                other => other.to_string(),
            }
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("+")
}

pub fn validate_accelerator(raw: &str) -> OrbitResult<String> {
    let norm = normalize_accelerator(raw);
    if norm.is_empty() {
        return Err(OrbitError::Shortcut("Shortcut cannot be empty".into()));
    }
    norm.parse::<Shortcut>()
        .map_err(|e| OrbitError::Shortcut(format!("Invalid shortcut '{norm}': {e}")))?;
    Ok(norm)
}

pub fn detect_internal_conflicts(shortcuts: &mut [ShortcutConfig]) {
    let mut counts: HashMap<String, Vec<String>> = HashMap::new();
    for s in shortcuts.iter() {
        if s.enabled {
            let key = normalize_accelerator(&s.accelerator).to_ascii_lowercase();
            counts.entry(key).or_default().push(s.label.clone());
        }
    }

    for s in shortcuts.iter_mut() {
        s.conflict = None;
        if s.enabled {
            let key = normalize_accelerator(&s.accelerator).to_ascii_lowercase();
            if let Some(labels) = counts.get(&key) {
                if labels.len() > 1 {
                    let others: Vec<&str> = labels
                        .iter()
                        .map(|l| l.as_str())
                        .filter(|&l| l != s.label)
                        .collect();
                    s.conflict = Some(format!("Conflicts with: {}", others.join(", ")));
                }
            }
        }
    }
}

pub fn sync_global_shortcuts(
    app: &AppHandle,
    global_enabled: bool,
    shortcuts: &mut [ShortcutConfig],
    logger: &OrbitLogger,
) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    detect_internal_conflicts(shortcuts);

    if !global_enabled {
        return;
    }

    for sc in shortcuts.iter_mut() {
        // Escape is registered dynamically only while a fullscreen Orbit window has focus.
        if sc.action == "exit_fullscreen" || !sc.enabled || sc.conflict.is_some() {
            continue;
        }
        let Ok(parsed) = normalize_accelerator(&sc.accelerator).parse::<Shortcut>() else {
            sc.conflict = Some("Unsupported shortcut format".into());
            continue;
        };
        if let Err(err) = gs.register(parsed) {
            let msg =
                format!("Shortcut unavailable (may be used by Windows or another app): {err}");
            logger.warn(
                "shortcuts",
                &format!("Failed registering '{}': {err}", sc.accelerator),
            );
            sc.conflict = Some(msg);
        }
    }
}

pub fn set_escape_fullscreen_shortcut(
    app: &AppHandle,
    active: bool,
    escape_accel: &str,
    enabled: bool,
) {
    let gs = app.global_shortcut();
    let Ok(parsed) = normalize_accelerator(escape_accel).parse::<Shortcut>() else {
        return;
    };
    if active && enabled {
        if !gs.is_registered(parsed) {
            let _ = gs.register(parsed);
        }
    } else if gs.is_registered(parsed) {
        let _ = gs.unregister(parsed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_validates_accelerators() {
        assert_eq!(
            validate_accelerator("ctrl + shift + space").unwrap(),
            "Ctrl+Shift+Space"
        );
        assert_eq!(
            validate_accelerator("control+shift+p").unwrap(),
            "Ctrl+Shift+P"
        );
        assert!(validate_accelerator("").is_err());
        assert!(validate_accelerator("Ctrl+Shift+NotAKey123").is_err());
    }

    #[test]
    fn detects_duplicate_shortcut_conflicts() {
        let mut list = vec![
            ShortcutConfig {
                id: "1".into(),
                action: "toggle_hub".into(),
                label: "Show/Hide Hub".into(),
                accelerator: "Ctrl+Shift+Space".into(),
                enabled: true,
                conflict: None,
            },
            ShortcutConfig {
                id: "2".into(),
                action: "add_window".into(),
                label: "Add Window".into(),
                accelerator: "ctrl+shift+space".into(),
                enabled: true,
                conflict: None,
            },
        ];
        detect_internal_conflicts(&mut list);
        assert!(list[0].conflict.is_some());
        assert!(list[1].conflict.is_some());
    }
}
