use std::str::FromStr;

use tauri_plugin_global_shortcut::{Modifiers, Shortcut};

/// Turn a shortcut such as `Alt+Space` into the canonical form the registrar stores.
/// A shortcut with no modifier is rejected so a bare letter cannot swallow typing.
pub fn normalize(input: &str) -> Result<String, String> {
    let shortcut = Shortcut::from_str(input.trim()).map_err(|err| err.to_string())?;
    if shortcut.mods.is_empty() {
        #[cfg(target_os = "macos")]
        let hint = "Use Command, Option, Control, or Shift together with another key.";
        #[cfg(not(target_os = "macos"))]
        let hint = "Use Ctrl, Alt, Shift, or the Windows key together with another key.";
        return Err(hint.into());
    }
    Ok(shortcut.to_string())
}

pub fn pretty(input: &str) -> String {
    let Ok(shortcut) = Shortcut::from_str(input.trim()) else {
        return input.trim().to_string();
    };
    let mut parts = Vec::new();
    if shortcut.mods.contains(Modifiers::CONTROL) {
        parts.push("Ctrl");
    }
    if shortcut.mods.contains(Modifiers::ALT) {
        parts.push(if cfg!(target_os = "macos") {
            "Option"
        } else {
            "Alt"
        });
    }
    if shortcut.mods.contains(Modifiers::SHIFT) {
        parts.push("Shift");
    }
    if shortcut.mods.contains(Modifiers::SUPER) || shortcut.mods.contains(Modifiers::META) {
        parts.push(if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Win"
        });
    }
    let key = shortcut.key.to_string();
    let key = key.strip_prefix("Key").unwrap_or(&key).to_string();
    parts.push(key.as_str());
    parts.join("+")
}

/// Reject two actions that resolve to the same keys before the OS is asked.
pub fn distinct(labeled: &[(&str, &str)]) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::with_capacity(labeled.len());
    for (index, (label, accel)) in labeled.iter().enumerate() {
        let canonical = normalize(accel).map_err(|err| format!("{label}: {err}"))?;
        for (other_label, other) in labeled.iter().take(index) {
            let other_canonical = normalize(other).unwrap_or_default();
            if other_canonical == canonical {
                return Err(format!(
                    "{label} and {other_label} both use {}. Pick a different shortcut for one of them.",
                    pretty(&canonical)
                ));
            }
        }
        out.push(((*label).to_string(), canonical));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_space_and_ctrl_shift_v_normalize() {
        assert_eq!(
            normalize("Alt+Space").unwrap(),
            normalize("alt+space").unwrap()
        );
        assert!(normalize("Ctrl+Shift+V").is_ok());
        assert!(normalize("V").is_err());
        assert!(pretty("Ctrl+Shift+V").contains("Ctrl"));
        assert!(pretty("Alt+Space").contains("Space") || pretty("Alt+Space").contains("space"));
    }

    #[test]
    fn duplicate_shortcuts_are_reported() {
        let err = distinct(&[
            ("Launcher", "Alt+Space"),
            ("Clipboard", "Alt+Space"),
            ("Screenshot", "Ctrl+Shift+S"),
        ])
        .unwrap_err();
        assert!(err.contains("Launcher"));
        assert!(err.contains("Clipboard"));
        assert!(distinct(&[
            ("Launcher", "Alt+Space"),
            ("Clipboard", "Ctrl+Shift+V"),
            ("Screenshot", "Ctrl+Shift+S"),
            ("OCR", "Ctrl+Shift+T"),
        ])
        .is_ok());
        assert!(distinct(&[
            ("Launcher", "Option+Space"),
            ("Clipboard", "Cmd+Shift+V"),
            ("Screenshot", "Cmd+Shift+S"),
            ("OCR", "Command+Shift+T"),
        ])
        .is_ok());
        assert_eq!(
            normalize("Cmd+Shift+V").unwrap(),
            normalize("Command+Shift+V").unwrap()
        );
    }
}
