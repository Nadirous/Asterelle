//! Tâches Markdown de tout le coffre : filtres, groupes, tâches proches, fiche d’une tâche et
//! créneaux libres de l’agenda, avec les règles de la 0.8.2.

use std::collections::{HashMap, VecDeque};
use std::sync::LazyLock;

use asterelle_core::agenda::{Event, clock_label, parse_day, time_minutes};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::projects::{BAD_DUE, BAD_TASK};
use crate::taskboard::{Card, ENERGY, Meta, encode, meta, rewrite};

pub const STATUSES: [(&str, &str); 5] =
    [("all", "Toutes les tâches"), ("active", "À faire"), ("done", "Terminées"), ("clarify", "À clarifier"), ("quick", "Tâches rapides")];
pub const ORDERS: [(&str, &str); 3] = [("note", "Ordre des notes"), ("minutes", "Durée estimée"), ("energy", "Niveau d’énergie")];
pub const BAD_MINUTES: &str = "Indique une durée entre 1 et 1 440 minutes.";
pub const BAD_SLOT: &str = "Choisis une durée et des marges de 0 à 180 minutes.";
pub const BAD_RANGE: &str = "Choisis une plage dont la fin suit le début.";
pub const BUSY: &str = "Ce créneau et ses marges doivent être libres dans la journée.";

/// Filtres, dans la forme gardée par la 0.8.2.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filters {
    pub status: String,
    pub minutes: String,
    pub energy: String,
    pub order: String,
}

impl Default for Filters {
    fn default() -> Self {
        Self { status: "all".into(), minutes: String::new(), energy: String::new(), order: "note".into() }
    }
}

/// Durée écrite à la main : chiffres seuls, de 1 à 1 440.
fn minutes(text: &str) -> Option<u32> {
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok()).flatten().filter(|n| (1..=1440).contains(n))
}

impl Filters {
    /// Relit des filtres enregistrés ; une valeur inconnue revient à son défaut.
    pub fn clean(v: &Value) -> Self {
        let text = |k: &str| match &v[k] {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let known = |list: &[(&str, &str)], k: &str, default: &str| {
            let t = text(k);
            if list.iter().any(|(key, _)| *key == t) { t } else { default.to_owned() }
        };
        Self {
            status: known(&STATUSES, "status", "all"),
            minutes: minutes(&text("minutes")).map(|n| n.to_string()).unwrap_or_default(),
            energy: known(&ENERGY, "energy", ""),
            order: known(&ORDERS, "order", "note"),
        }
    }

    fn keeps(&self, c: &Card) -> bool {
        let status = match self.status.as_str() {
            "active" => !c.task.done,
            "done" => c.task.done,
            "clarify" => !c.task.done && c.needs_clarity(),
            "quick" => !c.task.done && c.meta.minutes.is_some_and(|m| m <= 15),
            _ => true,
        };
        status && minutes(&self.minutes).is_none_or(|max| c.meta.minutes.is_some_and(|m| m <= max)) && (self.energy.is_empty() || c.meta.energy.as_deref() == Some(&self.energy))
    }

    /// Tâches retenues, triées puis groupées ; un seul groupe sans titre dans l’ordre des notes.
    pub fn groups(&self, cards: &[Card]) -> Vec<(&'static str, Vec<Card>)> {
        let mut kept: Vec<&Card> = cards.iter().filter(|c| self.keeps(c)).collect();
        match self.order.as_str() {
            "minutes" => kept.sort_by_key(|c| c.meta.minutes.unwrap_or(1441)),
            "energy" => kept.sort_by_key(|c| ENERGY.iter().position(|(k, _)| Some(*k) == c.meta.energy.as_deref()).unwrap_or(3)),
            _ => {}
        }
        let mut out: Vec<(&'static str, Vec<Card>)> = Vec::new();
        for card in kept {
            let label = match self.order.as_str() {
                "minutes" => match card.meta.minutes {
                    None => "Sans estimation",
                    Some(..=15) => "15 min ou moins",
                    Some(..=30) => "16 à 30 min",
                    Some(..=60) => "31 à 60 min",
                    Some(_) => "Plus d’une heure",
                },
                "energy" => energy_label(card).unwrap_or("Énergie non renseignée"),
                _ => "",
            };
            match out.iter_mut().find(|(l, _)| *l == label) {
                Some((_, list)) => list.push(card.clone()),
                None => out.push((label, vec![card.clone()])),
            }
        }
        out
    }
}

pub fn energy_label(c: &Card) -> Option<&'static str> {
    ENERGY.iter().find(|(k, _)| Some(*k) == c.meta.energy.as_deref()).map(|(_, l)| *l)
}

/// « 25 min », « 1 h 15 min ».
pub fn duration_label(n: u32) -> String {
    match (n / 60, n % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Dossier retenu : vide pour tout le coffre, « / » pour la racine.
pub fn in_folder(path: &str, folder: &str) -> bool {
    match folder {
        "" => true,
        "/" => !path.contains('/'),
        f => path.strip_prefix(f).is_some_and(|rest| rest.starts_with('/')),
    }
}

/// Tous les dossiers, parents compris.
pub fn folders<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    for path in paths {
        out.extend(path.match_indices('/').map(|(i, _)| path[..i].to_owned()));
    }
    let mut out: Vec<String> = out.into_iter().collect();
    out.sort_by_cached_key(|f| fold(f));
    out
}

static VAGUE_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?-u:\b)(?:après[- ]demain|demain|aujourd’hui|aujourd'hui|(?:cette|la|le) (?:semaine|mois|week[- ]end) (?:prochain(?:e)?|en cours)",
        r"|(?:lundi|mardi|mercredi|jeudi|vendredi|samedi|dimanche) prochain)(?-u:\b)",
        r"|(?:avant|pour|d’ici|d'ici) (?:ce |cet )?(?:lundi|mardi|mercredi|jeudi|vendredi|samedi|dimanche)(?-u:\b)"
    ))
    .unwrap()
});

/// Échéance écrite en toutes lettres (« demain », « avant vendredi ») d’une tâche sans vraie date.
pub fn vague_date(c: &Card) -> Option<&str> {
    if c.task.real_due().is_some() {
        return None;
    }
    VAGUE_DATE.find(&c.task.label).map(|m| m.as_str())
}

fn fold(s: &str) -> String {
    s.to_lowercase().nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect()
}

fn words(label: &str) -> Vec<String> {
    const COMMON: [&str; 16] =
        ["une", "les", "des", "aux", "dans", "sur", "chez", "pour", "avec", "faire", "tout", "cette", "celui", "cela", "leur", "leurs"];
    let mut out: Vec<String> = Vec::new();
    for w in fold(label).split(|c: char| !c.is_alphanumeric()) {
        if w.encode_utf16().count() >= 3 && !COMMON.contains(&w) && !out.iter().any(|o| o == w) {
            out.push(w.to_owned());
        }
    }
    out
}

/// Paires de tâches ouvertes aux intitulés proches, trente au plus, les plus proches d’abord.
pub fn similar(cards: &[Card]) -> Vec<(&Card, &Card)> {
    let entries: Vec<(&Card, Vec<String>)> = cards.iter().filter(|c| !c.task.done && !c.needs_clarity()).map(|c| (c, words(&c.task.label))).collect();
    let mut seen: HashMap<&str, VecDeque<usize>> = HashMap::new();
    let mut pairs: Vec<(usize, usize, f64)> = Vec::new();
    let sort = |pairs: &mut Vec<(usize, usize, f64)>| pairs.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (i, (_, mine)) in entries.iter().enumerate() {
        let mut common: Vec<(usize, usize)> = Vec::new();
        for j in mine.iter().filter_map(|w| seen.get(w.as_str())).flatten() {
            match common.iter_mut().find(|(k, _)| k == j) {
                Some((_, n)) => *n += 1,
                None => common.push((*j, 1)),
            }
        }
        for (j, n) in common {
            let score = n as f64 / (mine.len() + entries[j].1.len() - n) as f64;
            if (mine.len() >= 2 && score == 1.) || (n >= 3 && score >= 0.65) {
                pairs.push((j, i, score));
                if pairs.len() >= 120 {
                    sort(&mut pairs);
                    pairs.truncate(30);
                }
            }
        }
        for w in mine {
            let list = seen.entry(w).or_default();
            if list.len() == 64 {
                list.pop_front();
            }
            list.push_back(i);
        }
    }
    sort(&mut pairs);
    pairs.into_iter().take(30).map(|(a, b, _)| (entries[a].0, entries[b].0)).collect()
}

/// Champs de la fiche d’une tâche, tels que saisis.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields {
    pub title: String,
    pub due: String,
    pub minutes: String,
    pub energy: String,
    pub clarify: bool,
}

/// Champs vérifiés : intitulé, échéance, estimation.
fn check(fields: &Fields) -> Result<(&str, &str, Option<u32>), String> {
    let [title, due, time] = [&fields.title, &fields.due, &fields.minutes].map(|t| t.trim());
    if title.is_empty() || title.encode_utf16().count() > 180 || title.contains(['\r', '\n']) {
        return Err(BAD_TASK.into());
    }
    if !due.is_empty() && parse_day(due).is_none() {
        return Err(BAD_DUE.into());
    }
    let estimate = minutes(time);
    if !time.is_empty() && estimate.is_none() {
        return Err(BAD_MINUTES.into());
    }
    if !fields.energy.is_empty() && !ENERGY.iter().any(|(k, _)| *k == fields.energy) {
        return Err("Choisis un niveau d’énergie.".into());
    }
    Ok((title, due, estimate))
}

/// « Ajouter une tâche » en tête de note, avec le passage qui l’a fait naître.
pub fn create(text: &str, fields: &Fields, excerpt: &str, id: &str) -> Result<String, String> {
    let (title, due, estimate) = check(fields)?;
    let meta = Meta {
        id: Some(id.to_owned()),
        minutes: estimate,
        energy: Some(fields.energy.clone()).filter(|e| !e.is_empty()),
        clarify: fields.clarify.then_some(true),
        excerpt: Some(excerpt.to_owned()).filter(|e| !e.is_empty()),
        ..Meta::default()
    };
    crate::projects::add_task_with(text, title, Some(due).filter(|d| !d.is_empty()), &encode(&meta))
}

/// « Modifier la tâche » : réécrit la case, garde identifiant, passage, colonne et temps travaillé.
pub fn update(text: &str, line: usize, fields: &Fields, id: &str) -> Result<String, String> {
    let (title, due, estimate) = check(fields)?;
    rewrite(text, line, |c, old| {
        let old = meta(old);
        let next = Meta {
            id: old.id.or_else(|| Some(id.to_owned())),
            minutes: estimate,
            energy: Some(fields.energy.clone()).filter(|e| !e.is_empty()),
            clarify: fields.clarify.then_some(true),
            excerpt: old.excerpt.filter(|e| !e.is_empty()),
            column: old.column,
            worked: old.worked,
        };
        let due = if due.is_empty() { String::new() } else { format!(" @{due}") };
        Ok(format!("{}[{}] {title}{due}{}", &c[1], &c[2], encode(&next)))
    })
}

/// Durée et marges d’un créneau, en minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub duration: u32,
    pub buffer_before: u32,
    pub buffer_after: u32,
}

impl Slot {
    fn valid(&self) -> bool {
        (1..=1440).contains(&self.duration) && self.buffer_before <= 180 && self.buffer_after <= 180
    }

    /// Lit les trois champs du formulaire ; une marge vide vaut zéro.
    pub fn read(duration: &str, before: &str, after: &str) -> Result<Self, String> {
        let number = |t: &str| if t.trim().is_empty() { Some(0) } else { t.trim().parse().ok() };
        match (number(duration), number(before), number(after)) {
            (Some(duration), Some(buffer_before), Some(buffer_after)) => Some(Self { duration, buffer_before, buffer_after }).filter(Self::valid),
            _ => None,
        }
        .ok_or_else(|| BAD_SLOT.to_owned())
    }
}

/// Minutes occupées un jour : sans heure, la journée entière ; sans durée, trente minutes.
fn busy(events: &[Event], day: &str) -> Vec<(u32, u32)> {
    let margin = |e: &Event, k: &str| e.extra.get(k).and_then(Value::as_u64).filter(|n| *n <= 180).unwrap_or(0) as u32;
    events
        .iter()
        .filter(|e| e.occurrence.as_deref().unwrap_or(&e.day) == day)
        .map(|e| match time_minutes(&e.time) {
            None => (0, 1440),
            Some(start) => {
                let length = if (1..=1440).contains(&e.duration) { e.duration } else { 30 };
                (start.saturating_sub(margin(e, "bufferBefore")), (start + length + margin(e, "bufferAfter")).min(1440))
            }
        })
        .collect()
}

fn overlaps(busy: &[(u32, u32)], from: u32, to: u32) -> bool {
    busy.iter().any(|(a, b)| from < *b && to > *a)
}

/// Le créneau et ses marges tiennent-ils dans la journée, sans toucher un rendez-vous ?
pub fn is_free(events: &[Event], day: &str, time: &str, slot: Slot) -> bool {
    let Some(start) = time_minutes(time).filter(|_| slot.valid()) else { return false };
    let end = start + slot.duration + slot.buffer_after;
    start >= slot.buffer_before && end <= 1440 && !overlaps(&busy(events, day), start - slot.buffer_before, end)
}

/// Heures de début libres dans une plage, tous les quarts d’heure.
pub fn free_slots(events: &[Event], day: &str, from: &str, to: &str, slot: Slot) -> Result<Vec<String>, String> {
    let (from, to) = time_minutes(from).zip(time_minutes(to)).filter(|(a, b)| a < b).ok_or(BAD_RANGE)?;
    if !slot.valid() {
        return Err("Vérifie la durée et les marges.".into());
    }
    let busy = busy(events, day);
    let after = slot.duration + slot.buffer_after;
    Ok((from + slot.buffer_before..)
        .step_by(15)
        .take_while(|t| t + after <= to)
        .filter(|t| !overlaps(&busy, t - slot.buffer_before, t + after))
        .map(clock_label)
        .collect())
}
