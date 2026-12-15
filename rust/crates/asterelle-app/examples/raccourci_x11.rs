//! Preuve sur un vrai serveur X : le raccourci de capture est pris au système et reçu
//! quand Ctrl+Alt+N est pressé hors d’Asterelle.
//!
//! `xvfb-run -a cargo run -p asterelle-app --example raccourci_x11`

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    use asterelle_core::shortcut;
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt;
    use x11rb::protocol::xtest::ConnectionExt as _;

    let acc = shortcut::parse(shortcut::DEFAULT).map_err(anyhow::Error::msg)?.expect("raccourci par défaut");
    let hotkey = asterelle_app::hotkey::hotkey_for(&acc);
    // Ctrl+Alt+N tapé par un autre client X (XTest), comme depuis une autre application.
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let mapping = conn.get_keyboard_mapping(conn.setup().min_keycode, conn.setup().max_keycode - conn.setup().min_keycode + 1)?.reply()?;
    let per = mapping.keysyms_per_keycode as usize;
    let code = |sym: u32| -> anyhow::Result<u8> {
        let i = mapping.keysyms.iter().position(|s| *s == sym).ok_or_else(|| anyhow::anyhow!("touche {sym:#x} absente"))?;
        Ok(conn.setup().min_keycode + (i / per) as u8)
    };
    let keys = [code(0xffe3)?, code(0xffe9)?, code(u32::from(b'n'))?]; // Control_L, Alt_L, n
    let press = || -> anyhow::Result<()> {
        for k in keys {
            conn.xtest_fake_input(2, k, 0, root, 0, 0, 0)?; // KeyPress
        }
        for k in keys.iter().rev() {
            conn.xtest_fake_input(3, *k, 0, root, 0, 0, 0)?; // KeyRelease
        }
        conn.flush()?;
        Ok(())
    };
    let wait = |limit: Duration| -> Option<Duration> {
        let start = Instant::now();
        while start.elapsed() < limit {
            if let Ok(event) = GlobalHotKeyEvent::receiver().recv_timeout(Duration::from_millis(50))
                && event.id() == hotkey.id()
                && event.state() == HotKeyState::Pressed
            {
                return Some(start.elapsed());
            }
        }
        None
    };

    // Témoin : sans enregistrement, la même frappe n’arrive pas.
    let manager = GlobalHotKeyManager::new()?;
    press()?;
    let before = wait(Duration::from_millis(800)).is_some();

    manager.register(hotkey)?;
    // Un second enregistrement du même raccourci est refusé, comme dans la 0.8.3 (« déjà utilisé »).
    let other = GlobalHotKeyManager::new()?;
    let refused = other.register(hotkey).is_err();
    std::thread::sleep(Duration::from_millis(200));
    press()?;
    let after = wait(Duration::from_secs(5));
    println!(
        "{{\"raccourci\":\"{}\",\"sans_enregistrement\":{before},\"recu\":{},\"doublon_refuse\":{refused},\"ms\":{}}}",
        acc.label(),
        after.is_some(),
        after.map_or(0, |d| d.as_millis())
    );
    anyhow::ensure!(!before, "la frappe ne devait rien déclencher sans enregistrement");
    anyhow::ensure!(after.is_some(), "Ctrl+Alt+N n’a pas été reçu");
    anyhow::ensure!(refused, "le doublon aurait dû être refusé");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("Exemple réservé à X11 (Linux)");
}
