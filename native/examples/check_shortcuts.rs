//! Opt-in registration check. Run on a desktop with the test combinations free.
#[path = "../src/shortcuts.rs"]
mod shortcuts;
use global_hotkey::GlobalHotKeyManager;
fn main() {
    use shortcuts::*;
    let manager = GlobalHotKeyManager::new().unwrap();
    let mut keys = vec![];
    let mac = cfg!(target_os = "macos");
    let a = if mac {
        "Cmd+Option+Shift+J"
    } else {
        "Ctrl+Alt+Shift+J"
    };
    let b = "Ctrl+Alt+Shift+K";
    assert!(same(b, "Shift+Option+Control+KeyK"));
    assert_eq!(
        caption(a, mac),
        if mac {
            "Option+Shift+Cmd+J"
        } else {
            "Ctrl+Alt+Shift+J"
        }
    );
    rebind(Some(&manager), &mut keys, a, b).unwrap();
    assert_eq!(keys.len(), 2);
    rebind(Some(&manager), &mut keys, b, a).unwrap();
    assert_eq!(keys[1].0, parse(a).unwrap());
    assert_eq!(keys[0].0, parse(b).unwrap());
    let before = keys.clone();
    assert!(rebind(Some(&manager), &mut keys, b, "Shift+Option+Control+KeyK").is_err());
    assert_eq!(keys, before);
    rebind(Some(&manager), &mut keys, "", "").unwrap();
    assert!(keys.is_empty());
    for value in [a, b] {
        let key = parse(value).unwrap();
        manager.register(key).unwrap();
        manager.unregister(key).unwrap();
    }
    println!("OK register swap duplicate preservation clear and re-register");
}
