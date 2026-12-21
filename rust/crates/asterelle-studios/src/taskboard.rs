//! Tableau des tâches d’un projet (`ox` de la 0.8.2) : colonnes À faire, En cours, À vérifier et
//! Terminé tirées des cases à cocher des notes du projet, métadonnées `asterelle-task` gardées en
//! fin de ligne (identifiant, estimation, énergie, colonne, temps de travail cumulé), limites par
//! colonne, chronomètre avec pause et routines du jour.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::projects::{META, TASK, Task, tasks};

/// Colonnes du tableau (`ni`).
pub const COLUMNS: [(&str, &str); 4] = [("todo", "À faire"), ("doing", "En cours"), ("review", "À vérifier"), ("done", "Terminé")];
/// Niveaux d’énergie (`ti`).
pub const ENERGY: [(&str, &str); 3] = [("low", "Légère"), ("medium", "Moyenne"), ("high", "Soutenue")];
/// Routines proposées (`ix`) et titres (`ax`).
pub const ROUTINES: [(&str, &str, [&str; 2]); 2] = [
    ("first", "Commencer la journée", ["Lire les rendez-vous de la journée", "Choisir la priorité du jour"]),
    ("last", "Clôturer la journée", ["Mettre à jour les tâches restantes", "Vérifier les rendez-vous de demain"]),
];
pub const CHANGED: &str = "La tâche a changé dans le coffre.";
pub const BAD_COLUMN: &str = "Choisis une colonne du tableau.";
pub const TOO_SHORT: &str = "La séance doit durer au moins une seconde.";

/// Métadonnées `<!-- asterelle-task … -->` d’une case (`ui`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meta {
    pub id: Option<String>,
    pub minutes: Option<u32>,
    pub energy: Option<String>,
    pub clarify: Option<bool>,
    pub excerpt: Option<String>,
    pub column: Option<String>,
    pub worked: Option<u64>,
}

/// Case du tableau : tâche, métadonnées et colonne.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub task: Task,
    pub meta: Meta,
    pub column: &'static str,
    pub worked: u64,
}

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").unwrap());
static VAGUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:à voir|à traiter|à faire|penser à|gérer|se renseigner|idée|en attente|préparer|organiser|faire)[.?! ]*$").unwrap());

/// `encodeURIComponent`.
fn encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `decodeURIComponent` : `None` pour une séquence invalide.
fn decode_component(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn utf16_prefix(s: &str, n: usize) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(n).collect::<Vec<u16>>())
}

/// `ui` : métadonnées lisibles d’une ligne, champs invalides ignorés.
pub fn meta(line: &str) -> Meta {
    let Some(c) = META.captures(line) else { return Meta::default() };
    let Some(Value::Object(v)) = decode_component(&c[1]).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Meta::default() };
    let int = |k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.fract() == 0.);
    Meta {
        id: v.get("id").and_then(Value::as_str).filter(|s| ID.is_match(s)).map(str::to_owned),
        minutes: int("minutes").filter(|n| (1. ..=1440.).contains(n)).map(|n| n as u32),
        energy: v.get("energy").and_then(Value::as_str).filter(|e| ENERGY.iter().any(|(k, _)| k == e)).map(str::to_owned),
        clarify: v.get("clarify").and_then(Value::as_bool),
        excerpt: v.get("excerpt").and_then(Value::as_str).map(|s| utf16_prefix(s, 1200)),
        column: v.get("column").and_then(Value::as_str).filter(|c| ["doing", "review"].contains(c)).map(str::to_owned),
        worked: int("worked").filter(|n| *n > 0. && *n <= 9_007_199_254_740_991.).map(|n| n as u64),
    }
}

/// `di` : commentaire de fin de ligne, clés dans l’ordre de la 0.8.2.
pub fn encode(m: &Meta) -> String {
    let mut o = Map::new();
    if let Some(v) = &m.id {
        o.insert("id".into(), json!(v));
    }
    if let Some(v) = m.minutes {
        o.insert("minutes".into(), json!(v));
    }
    if let Some(v) = &m.energy {
        o.insert("energy".into(), json!(v));
    }
    if let Some(v) = m.clarify {
        o.insert("clarify".into(), json!(v));
    }
    if let Some(v) = &m.excerpt {
        o.insert("excerpt".into(), json!(v));
    }
    if let Some(v) = &m.column {
        o.insert("column".into(), json!(v));
    }
    if let Some(v) = m.worked {
        o.insert("worked".into(), json!(v));
    }
    let text = serde_json::to_string(&Value::Object(o)).unwrap_or_default();
    format!(" <!-- asterelle-task {} -->", encode_component(&text).replace('-', "%2D"))
}

/// Cases d’une note, avec leur colonne (`mi`).
pub fn cards(path: &str, text: &str) -> Vec<Card> {
    let lines: Vec<&str> = text.split('\n').collect();
    tasks(path, text)
        .into_iter()
        .map(|task| {
            let line = lines.get(task.line).map(|l| l.strip_suffix('\r').unwrap_or(l)).unwrap_or("");
            let meta = meta(line);
            let column = if task.done {
                "done"
            } else {
                match meta.column.as_deref() {
                    Some("doing") => "doing",
                    Some("review") => "review",
                    _ => "todo",
                }
            };
            let worked = meta.worked.unwrap_or(0);
            Card { task, meta, column, worked }
        })
        .collect()
}

impl Card {
    /// `needsClarity` : demandée dans la fiche, ou intitulé trop vague.
    pub fn needs_clarity(&self) -> bool {
        self.meta.clarify.unwrap_or_else(|| VAGUE.is_match(&self.task.label))
    }
}

/// `_i` : remplace la case de la ligne `index`, fin de ligne gardée.
pub(crate) fn rewrite(text: &str, index: usize, f: impl FnOnce(&regex::Captures, &str) -> Result<String, String>) -> Result<String, String> {
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let Some(raw) = lines.get(index) else { return Err(CHANGED.into()) };
    let (line, cr) = match raw.strip_suffix('\r') {
        Some(l) => (l.to_owned(), "\r"),
        None => (raw.clone(), ""),
    };
    let Some(c) = TASK.captures(&line) else { return Err(CHANGED.into()) };
    let next = f(&c, &line)?;
    lines[index] = format!("{next}{cr}");
    Ok(lines.join("\n"))
}

fn without_meta(s: &str) -> String {
    META.replace(s, "").trim_end().to_owned()
}

/// `bi` : déplace la case dans une colonne ; Terminé coche la case.
pub fn move_to(text: &str, index: usize, column: &str) -> Result<String, String> {
    if !COLUMNS.iter().any(|(k, _)| *k == column) {
        return Err(BAD_COLUMN.into());
    }
    rewrite(text, index, |c, line| {
        let m = Meta { column: ["doing", "review"].contains(&column).then(|| column.to_owned()), ..meta(line) };
        Ok(format!("{}[{}] {}{}", &c[1], if column == "done" { "x" } else { " " }, without_meta(&c[3]), encode(&m)))
    })
}

/// `yi` : donne un identifiant à la case si elle n’en a pas.
pub fn with_id(text: &str, index: usize, id: &str) -> Result<String, String> {
    rewrite(text, index, |_, line| {
        let m = meta(line);
        if m.id.is_some() {
            return Ok(line.to_owned());
        }
        Ok(format!("{}{}", without_meta(line), encode(&Meta { id: Some(id.to_owned()), ..m })))
    })
}

/// `xi` : ajoute une séance (en secondes) au temps de travail cumulé.
pub fn add_worked(text: &str, index: usize, seconds: u64) -> Result<String, String> {
    if seconds < 1 {
        return Err(TOO_SHORT.into());
    }
    rewrite(text, index, |_, line| {
        let m = meta(line);
        let worked =
            m.worked.unwrap_or(0).checked_add(seconds).filter(|n| *n <= 9_007_199_254_740_991).ok_or("La durée cumulée de cette tâche est trop grande.")?;
        Ok(format!("{}{}", without_meta(line), encode(&Meta { worked: Some(worked), ..m })))
    })
}

/// `tx` : « minutes:secondes ».
pub fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// `nx` : limite de chaque colonne, entre 0 et 100 (0 : pas de limite).
pub fn limits(v: &Value) -> [u32; 4] {
    COLUMNS.map(|(k, _)| v.get(k).and_then(Value::as_u64).filter(|n| *n <= 100).unwrap_or(0) as u32)
}

/// Durée de pause : un entier entre 1 et 60 minutes, 5 par défaut.
pub fn break_minutes(v: &Value) -> u32 {
    v.as_f64().map_or(5, |n| (n.round() as i64).clamp(1, 60) as u32)
}

/// Listes de routines lues ou par défaut ; nettoyage du formulaire (12 lignes de 120 caractères).
pub fn routines(v: &Value) -> [Vec<String>; 2] {
    ROUTINES.map(|(k, _, default)| match v.get(k).and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => default.iter().map(|s| (*s).to_owned()).collect(),
    })
}

pub fn clean_routine(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = utf16_prefix(line.trim_end_matches('\r').trim(), 120);
        if !line.is_empty() && !out.contains(&line) {
            out.push(line);
        }
    }
    out.truncate(12);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_matches_encode_uri_component() {
        let m = Meta { id: Some("a-1".into()), excerpt: Some("« é » & ~*'()".into()), ..Meta::default() };
        let line = format!("- [ ] T{}", encode(&m));
        assert!(line.contains("%22a%2D1%22") && line.contains("~*'()"));
        assert_eq!(meta(&line), m);
        assert_eq!(clock(125), "2:05");
        assert_eq!(limits(&json!({"todo": 3, "doing": 101, "review": -1})), [3, 0, 0, 0]);
        assert_eq!(break_minutes(&json!(0.4)), 1);
        assert_eq!(break_minutes(&Value::Null), 5);
        assert_eq!(clean_routine(" a \nb\r\na\n\n"), ["a", "b"]);
    }
}
