//! The editor and the OS registration path must agree on aliases and conflicts.
use global_hotkey::{
    hotkey::{HotKey, Modifiers},
    GlobalHotKeyManager,
};

pub fn parse(value: &str) -> Option<HotKey> {
    let normalized = value
        .split('+')
        .map(str::trim)
        .map(|s| {
            if s.eq_ignore_ascii_case("win") {
                "Super"
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join("+");
    let key: HotKey = normalized.parse().ok()?;
    let function = key
        .key
        .to_string()
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=if cfg!(target_os = "macos") { 20 } else { 24 }).contains(&n));
    (function
        || key
            .mods
            .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER))
    .then_some(key)
}

pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && (a.eq_ignore_ascii_case(b) || parse(a).is_some_and(|k| Some(k) == parse(b)))
}

pub fn names(mods: Modifiers, mac: bool) -> Vec<&'static str> {
    let mut parts = vec![];
    for (flag, label) in [
        (Modifiers::CONTROL, "Ctrl"),
        (Modifiers::ALT, if mac { "Option" } else { "Alt" }),
        (Modifiers::SHIFT, "Shift"),
        (Modifiers::SUPER, if mac { "Cmd" } else { "Win" }),
    ] {
        if mods.contains(flag) {
            parts.push(label);
        }
    }
    parts
}

pub fn caption(value: &str, mac: bool) -> String {
    let Some(k) = parse(value) else {
        return value.to_owned();
    };
    let code = k.key.to_string();
    let key = code
        .strip_prefix("Key")
        .or_else(|| code.strip_prefix("Digit"))
        .or_else(|| code.strip_prefix("Arrow"))
        .unwrap_or(&code);
    let mut parts = names(k.mods, mac);
    parts.push(key);
    parts.join("+")
}

type Binding = (HotKey, &'static str);

// Acquire new keys before retiring old ones. Changing a single binding must
// neither recreate the tray nor lose the working binding on a conflict.
pub(crate) fn rebind(
    manager: Option<&GlobalHotKeyManager>,
    bindings: &mut Vec<Binding>,
    toggle: &str,
    shot: &str,
) -> Result<(), String> {
    let mut next = vec![];
    for (value, action) in [(toggle, "toggle"), (shot, "shot")] {
        if value.trim().is_empty() {
            continue;
        }
        let key = parse(value).ok_or_else(|| value.to_owned())?;
        if next.iter().any(|(k, _)| *k == key) {
            return Err(value.to_owned());
        }
        next.push((key, action));
    }
    if let Some(manager) = manager {
        let mut added = vec![];
        for &(key, _) in &next {
            if bindings.iter().any(|(k, _)| *k == key) {
                continue;
            }
            if manager.register(key).is_err() {
                for k in added {
                    let _ = manager.unregister(k);
                }
                return Err(caption(&key.to_string(), cfg!(target_os = "macos")));
            }
            added.push(key);
        }
        for &(old, _) in bindings.iter() {
            if !next.iter().any(|(k, _)| *k == old) {
                let _ = manager.unregister(old);
            }
        }
    } else if !next.is_empty() {
        return Err(toggle.to_owned());
    }
    *bindings = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_aliases_match_the_registration_and_platform_captions() {
        assert!(same("control+alt+KeyB", "Option+Ctrl+B"));
        assert!(same("Command+B", "Cmd+b"));
        assert!(!same("", ""));
        assert_eq!(caption("command+B", true), "Cmd+B");
        assert_eq!(caption("Super+Alt+Digit7", false), "Alt+Win+7");
        assert_eq!(caption("Ctrl+Alt+S", true), "Ctrl+Option+S");
        assert_eq!(caption("F8", true), "F8");
        for key in ["A", "Shift+A", "Ctrl", "Shift+7", "Ctrl+Alt", "F25"] {
            assert!(parse(key).is_none());
        }
    }

    #[test]
    fn invalid_rebind_does_not_drop_current_keys() {
        let old = vec![(parse("Ctrl+Alt+B").unwrap(), "toggle")];
        let mut keys = old.clone();
        for (a, b) in [("Alt+S", "S"), ("Ctrl+B", "Control+KeyB"), ("Ctrl+A", "")] {
            assert!(rebind(None, &mut keys, a, b).is_err());
            assert_eq!(keys, old);
        }
    }
}
