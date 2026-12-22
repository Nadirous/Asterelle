//! « Son bref pour les alertes » : une note de 230 ms, sans bibliothèque audio.

/// Joue la note sans bloquer l’interface. Rien ne sort hors de Windows.
pub fn beep(tone: u32) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn Beep(frequency: u32, duration: u32) -> i32;
        }
        // SAFETY : `Beep` ne prend que deux nombres et bloque ce seul fil.
        unsafe { Beep(tone, 230) };
    });
    #[cfg(not(windows))]
    let _ = tone;
}

/// Lit un fichier audio jusqu’au bout, à appeler hors du fil de l’interface.
/// Rend `false` si le système ne sait pas le lire (format, ou hors de Windows).
pub fn play(path: &std::path::Path) -> bool {
    #[cfg(windows)]
    {
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn mciSendStringW(command: *const u16, answer: *mut u16, len: u32, callback: isize) -> u32;
        }
        let send = |text: &str| {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            // SAFETY : la commande finit par zéro et vit pendant l’appel ; aucune réponse n’est demandée.
            unsafe { mciSendStringW(wide.as_ptr(), std::ptr::null_mut(), 0, 0) == 0 }
        };
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let name = format!("asterelle{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        if !send(&format!("open \"{}\" type mpegvideo alias {name}", path.display())) {
            return false;
        }
        let heard = send(&format!("play {name} wait"));
        send(&format!("close {name}"));
        heard
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}
