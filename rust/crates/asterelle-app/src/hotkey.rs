//! Raccourci global de capture (Ctrl+Alt+N par défaut), comme `bindShortcut` de la 0.8.3 :
//! même hors d’Asterelle, il ramène la fenêtre au premier plan et ouvre la capture rapide.
//!
//! Le raccourci vient de `settings.json` (`shortcut`), au format `CommandOrControl+Alt+N`.

use asterelle_core::shortcut::{self, Accelerator};
use futures::StreamExt;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui::{App, Global, WindowHandle};

use crate::Shell;

/// Raccourci système de l’accélérateur ; `CommandOrControl` vaut Cmd sous macOS, Ctrl ailleurs.
pub fn hotkey_for(acc: &Accelerator) -> HotKey {
    let mut mods = Modifiers::empty();
    if acc.control || acc.command_or_control && !cfg!(target_os = "macos") {
        mods |= Modifiers::CONTROL;
    }
    if acc.command_or_control && cfg!(target_os = "macos") {
        mods |= Modifiers::META;
    }
    if acc.alt {
        mods |= Modifiers::ALT;
    }
    if acc.shift {
        mods |= Modifiers::SHIFT;
    }
    let code = if acc.key.is_ascii_digit() { format!("Digit{}", acc.key) } else { format!("Key{}", acc.key) };
    HotKey::new(Some(mods), code.parse::<Code>().expect("lettre ou chiffre validé par shortcut::parse"))
}

/// Garde le raccourci enregistré tant que l’application tourne.
pub struct GlobalCapture {
    _manager: GlobalHotKeyManager,
    pub label: String,
}

impl Global for GlobalCapture {}

/// Enregistre le raccourci auprès du système. `Ok(None)` : raccourci désactivé dans les réglages.
/// L’erreur est un message à montrer tel quel.
pub fn register(setting: &str, window: WindowHandle<Shell>, cx: &mut App) -> Result<Option<String>, String> {
    let Some(acc) = shortcut::parse(setting).map_err(|e| format!("Raccourci de capture ignoré. {e}"))? else { return Ok(None) };
    let label = acc.label();
    let hotkey = hotkey_for(&acc);
    let manager = GlobalHotKeyManager::new().map_err(|e| format!("Raccourci {label} indisponible : {e}"))?;
    manager.register(hotkey).map_err(|e| match e {
        global_hotkey::Error::AlreadyRegistered(_) | global_hotkey::Error::FailedToRegister(_) => {
            format!("Le raccourci {label} est déjà utilisé par une autre application")
        }
        other => format!("Raccourci {label} indisponible : {other}"),
    })?;
    let (tx, mut rx) = futures::channel::mpsc::unbounded();
    let id = hotkey.id();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.id() == id && event.state() == HotKeyState::Pressed {
            let _ = tx.unbounded_send(());
        }
    }));
    cx.spawn(async move |cx| {
        while rx.next().await.is_some() {
            if window.update(cx, |shell, window, cx| shell.global_capture(window, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
    cx.set_global(GlobalCapture { _manager: manager, label: label.clone() });
    Ok(Some(label))
}

impl Shell {
    /// Le raccourci global a été pressé : fenêtre au premier plan, capture rapide ouverte.
    pub fn global_capture(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) {
        window.activate_window();
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let capturing = self.form.as_ref().is_some_and(|f| matches!(f.read(cx).kind, crate::forms::Kind::Capture));
        if !capturing {
            self.open_form(crate::forms::Kind::Capture, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcut_is_ctrl_alt_n() {
        let acc = shortcut::parse(shortcut::DEFAULT).unwrap().unwrap();
        let hotkey = hotkey_for(&acc);
        assert_eq!(hotkey.key, Code::KeyN);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(hotkey.mods, Modifiers::CONTROL | Modifiers::ALT);
        let digit = hotkey_for(&shortcut::parse("Control+Shift+7").unwrap().unwrap());
        assert_eq!((digit.key, digit.mods), (Code::Digit7, Modifiers::CONTROL | Modifiers::SHIFT));
    }
}
