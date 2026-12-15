//! Raccourci global de capture, au format de la 0.8.3 (`saveSettingsShortcut` de `desktop/main.mjs`) :
//! `CommandOrControl+Alt+N`, des modificateurs puis une lettre majuscule ou un chiffre.

pub const DEFAULT: &str = "CommandOrControl+Alt+N";
pub const FORMAT_ERROR: &str = "Format attendu : CommandOrControl+Alt+N";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accelerator {
    /// `CommandOrControl` ou `Control` (Ctrl sous Windows et Linux, Cmd pour le premier sous macOS).
    pub control: bool,
    pub command_or_control: bool,
    pub alt: bool,
    pub shift: bool,
    /// `A` à `Z` ou `0` à `9`.
    pub key: char,
}

impl Accelerator {
    /// Libellé lisible, comme l’affichait la 0.8.3 : « Ctrl Alt N ».
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if self.control || self.command_or_control {
            parts.push("Ctrl".to_owned());
        }
        if self.alt {
            parts.push("Alt".to_owned());
        }
        if self.shift {
            parts.push("Maj".to_owned());
        }
        parts.push(self.key.to_string());
        parts.join(" ")
    }
}

/// Lit un raccourci enregistré. `Ok(None)` : raccourci désactivé (chaîne vide), comme la 0.8.3.
pub fn parse(text: &str) -> Result<Option<Accelerator>, &'static str> {
    if text.is_empty() {
        return Ok(None);
    }
    if text.len() > 60 {
        return Err(FORMAT_ERROR);
    }
    let parts: Vec<&str> = text.split('+').collect();
    let (key, modifiers) = parts.split_last().ok_or(FORMAT_ERROR)?;
    if modifiers.is_empty() {
        return Err(FORMAT_ERROR);
    }
    let mut chars = key.chars();
    let key = match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_uppercase() || c.is_ascii_digit() => c,
        _ => return Err(FORMAT_ERROR),
    };
    let mut acc = Accelerator { control: false, command_or_control: false, alt: false, shift: false, key };
    for m in modifiers {
        match *m {
            "CommandOrControl" => acc.command_or_control = true,
            "Control" => acc.control = true,
            "Alt" => acc.alt = true,
            "Shift" => acc.shift = true,
            _ => return Err(FORMAT_ERROR),
        }
    }
    Ok(Some(acc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_0_8_3_format() {
        let a = parse(DEFAULT).unwrap().unwrap();
        assert!(a.command_or_control && a.alt && !a.shift && a.key == 'N');
        assert_eq!(a.label(), "Ctrl Alt N");
        assert_eq!(parse("Control+Shift+7").unwrap().unwrap().label(), "Ctrl Maj 7");
        assert_eq!(parse(""), Ok(None));
    }

    #[test]
    fn refuses_what_the_0_8_3_refused() {
        for bad in ["N", "Alt+n", "Alt+NN", "Alt+F4", "Super+N", "Alt+", "+N", "Alt++N", &"Alt+".repeat(20)] {
            assert_eq!(parse(bad), Err(FORMAT_ERROR), "{bad}");
        }
    }
}
