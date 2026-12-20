//! Minuteur « Session de concentration » (classe `Ln` de la 0.8.2) : clé
//! `focus-clock` `{active, history}`, une session de 1 à 120 minutes, pause et
//! reprise, 30 sessions terminées gardées, sept montrées pour le coffre ouvert.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const KEY: &str = "focus-clock";
pub const MINUTE: i64 = 60_000;
pub const TITLE: &str = "Session de concentration";
pub const SAVE_FAILED: &str = "Le minuteur fonctionne. Son historique n’a pas pu être enregistré.";

/// Session en cours : `end` nul quand elle est en pause (`remaining` garde le reste).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Active {
    pub title: String,
    pub duration: i64,
    pub end: Option<i64>,
    #[serde(default)]
    pub vault: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Done {
    pub title: String,
    pub duration: i64,
    pub finished: i64,
    #[serde(default)]
    pub vault: Value,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Focus {
    pub active: Option<Active>,
    pub history: Vec<Done>,
}

/// `valid` : titre, durée d’une minute à deux heures, fin ou reste connus.
fn valid(a: &Active) -> bool {
    (MINUTE..=120 * MINUTE).contains(&a.duration) && (a.end.is_some() || a.remaining.is_some())
}

/// `In` : reste en `MM:SS`, secondes arrondies au-dessus.
pub fn label(ms: i64) -> String {
    let s = (ms.max(0) + 999) / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

impl Focus {
    /// Lit la clé `focus-clock` comme la 0.8.2 (valeurs invalides ignorées).
    pub fn read(raw: Option<&Value>) -> Self {
        let Some(raw) = raw else { return Self::default() };
        let active = serde_json::from_value::<Active>(raw["active"].clone()).ok().filter(valid);
        let history = raw["history"]
            .as_array()
            .map(|h| h.iter().filter_map(|d| serde_json::from_value::<Done>(d.clone()).ok()).take(30).collect())
            .unwrap_or_default();
        Self { active, history }
    }

    pub fn remaining(&self, now: i64) -> i64 {
        match &self.active {
            Some(Active { end: Some(end), .. }) => (end - now).max(0),
            Some(a) => a.remaining.unwrap_or(0),
            None => 0,
        }
    }

    pub fn running(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.end.is_some())
    }

    /// Démarre une session ; refusée si une autre tourne ou si la durée sort de 1 à 120 minutes.
    pub fn start(&mut self, title: &str, minutes: &str, vault: Value, now: i64) -> bool {
        let Ok(minutes) = minutes.trim().parse::<i64>() else { return false };
        if self.active.is_some() || !(1..=120).contains(&minutes) {
            return false;
        }
        let title: String = title.trim().chars().take(88).collect();
        let duration = minutes * MINUTE;
        self.active = Some(Active { title: if title.is_empty() { TITLE.into() } else { title }, duration, end: Some(now + duration), vault, remaining: None });
        true
    }

    /// Met en pause ou reprend.
    pub fn toggle(&mut self, now: i64) {
        let left = self.remaining(now);
        if let Some(a) = self.active.as_mut() {
            if a.end.is_some() {
                a.remaining = Some(left);
                a.end = None;
            } else {
                a.end = Some(now + a.remaining.unwrap_or(0));
            }
        }
    }

    pub fn stop(&mut self) {
        self.active = None;
    }

    /// Fin de session : rangée dans l’historique, son titre est rendu pour l’avis.
    pub fn tick(&mut self, now: i64) -> Option<String> {
        let end = self.active.as_ref()?.end?;
        if end > now {
            return None;
        }
        let a = self.active.take()?;
        self.history.insert(0, Done { title: a.title.clone(), duration: a.duration, finished: end, vault: a.vault });
        self.history.truncate(30);
        Some(a.title)
    }

    /// Sessions terminées du coffre ouvert (sept au plus).
    pub fn recent(&self, vault: &Value) -> Vec<&Done> {
        self.history.iter().filter(|d| &d.vault == vault).take(7).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_session_runs_pauses_and_ends_like_0_8_2() {
        let mut f = Focus::default();
        let vault = json!("C:/Coffre");
        assert!(!f.start("Réviser", "0", vault.clone(), 0));
        assert!(!f.start("Réviser", "121", vault.clone(), 0));
        assert!(!f.start("Réviser", "2.5", vault.clone(), 0));
        assert!(f.start("  ", "25", vault.clone(), 1_000));
        assert!(!f.start("Autre", "5", vault.clone(), 1_000));
        assert_eq!(f.active.as_ref().unwrap().title, TITLE);
        assert_eq!(label(f.remaining(1_000)), "25:00");
        assert_eq!(label(f.remaining(1_001)), "25:00");
        assert_eq!(label(f.remaining(2_000)), "24:59");
        f.toggle(61_000);
        assert!(!f.running());
        assert_eq!(f.remaining(10_000_000), 24 * MINUTE);
        assert_eq!(serde_json::to_value(&f).unwrap()["active"], json!({"title": TITLE, "duration": 1_500_000, "end": null, "vault": "C:/Coffre", "remaining": 1_440_000}));
        f.toggle(100_000);
        assert_eq!(f.active.as_ref().unwrap().end, Some(100_000 + 24 * MINUTE));
        assert_eq!(f.tick(100_000 + 24 * MINUTE - 1), None);
        assert_eq!(f.tick(100_000 + 24 * MINUTE).as_deref(), Some(TITLE));
        assert!(f.active.is_none());
        assert_eq!(f.history[0], Done { title: TITLE.into(), duration: 1_500_000, finished: 100_000 + 24 * MINUTE, vault: vault.clone() });
        assert_eq!(f.recent(&vault).len(), 1);
        assert!(f.recent(&json!("autre")).is_empty());
    }

    #[test]
    fn the_stored_clock_is_read_with_the_0_8_2_checks() {
        let raw = json!({
            "active": {"title": "Lire", "duration": 30_000, "end": 5},
            "history": [{"title": "A", "duration": 60_000, "finished": 9, "vault": "v"}, {"title": "B", "duration": 60_000, "finished": "x"}]
        });
        let f = Focus::read(Some(&raw));
        assert!(f.active.is_none(), "moins d’une minute : ignoré");
        assert_eq!(f.history.len(), 1);
        let paused = json!({"active": {"title": "Lire", "duration": 600_000, "end": null, "remaining": 120_000, "vault": "v"}});
        assert_eq!(Focus::read(Some(&paused)).remaining(0), 120_000);
        let broken = json!({"active": {"title": "Lire", "duration": 600_000, "end": null}});
        assert!(Focus::read(Some(&broken)).active.is_none());
        let mut many = Focus::default();
        for i in 0..40 {
            many.start("S", "1", json!("v"), i * 100 * MINUTE);
            many.tick(i * 100 * MINUTE + MINUTE);
        }
        assert_eq!((many.history.len(), many.recent(&json!("v")).len()), (30, 7));
    }
}
