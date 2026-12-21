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
