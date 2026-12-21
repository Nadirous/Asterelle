//! Cartes mémoire d’un cours : `## Cartes mémoire`, puis une carte par titre `###`.
//! Les échéances restent hors du coffre, sous `course-review-progress`, au format de la 0.8.2.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::study::{self, Card, Intervals, Rating};

pub const PROGRESS_KEY: &str = "course-review-progress";

/// Chemin de note → identifiant de carte → échéance.
pub type Progress = BTreeMap<String, BTreeMap<String, Due>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Due {
    pub due: String,
    #[serde(default)]
    pub interval: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flash {
    pub id: String,
    pub label: String,
    pub answer: String,
    pub due: String,
    pub interval: i64,
}

/// Cours qui a des cartes à revoir un jour donné.
#[derive(Clone, Debug, PartialEq)]
pub struct Reminder {
    pub path: String,
    pub title: String,
    pub count: usize,
}

/// Titre d’un cours, sans le suffixe « · Révisions » des fiches générées.
pub fn title(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.strip_suffix(".md").unwrap_or(name);
    name.strip_suffix(" · Révisions").unwrap_or(name).to_owned()
}

/// Lit les cartes d’une note, avec leurs échéances connues.
pub fn cards(path: &str, text: &str, progress: &Progress) -> Vec<Flash> {
    let known = progress.get(path);
    let (mut found, mut inside, mut open) = (Vec::<(String, String)>::new(), false, false);
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if !inside {
            inside = line.ends_with('\n') && bare.trim_end_matches([' ', '\t']) == "## Cartes mémoire";
            continue;
        }
        if line.starts_with("##") && !line.starts_with("###") && line.len() > 2 {
            break;
        }
        if let Some(label) = bare.strip_prefix("### ").filter(|_| line.ends_with('\n')) {
            found.push((label.trim().to_owned(), String::new()));
            open = true;
        } else if open {
            found.last_mut().unwrap().1.push_str(line);
        }
    }
    let found = found.into_iter().map(|(l, a)| (l, a.trim().to_owned())).filter(|(l, a)| !l.is_empty() && !a.is_empty());
    found
        .enumerate()
        .map(|(i, (label, answer))| {
            let id = serde_json::json!([i, label]).to_string();
            let d = known.and_then(|k| k.get(&id));
            Flash { due: d.map_or_else(String::new, |d| d.due.clone()), interval: d.map_or(0, |d| d.interval), id, label, answer }
        })
        .collect()
}

/// Cartes d’une séance, la plus ancienne échéance d’abord. `day` : séance ouverte depuis l’agenda.
pub fn queue(cards: &[Flash], day: Option<&str>, today: &str) -> Vec<Flash> {
    let mut out: Vec<Flash> = cards
        .iter()
        .filter(|c| match day {
            None => c.due.as_str() <= today,
            Some(d) if d == today => !c.due.is_empty() && c.due.as_str() <= today,
            Some(d) => c.due == d,
        })
        .cloned()
        .collect();
    out.sort_by(|a, b| a.due.cmp(&b.due));
    out
}

/// Prochaine échéance : un jour si la carte est oubliée, de plus en plus loin sinon.
pub fn rate(interval: i64, known: bool, today: &str) -> Due {
    let mut card = serde_json::Map::new();
    card.insert("interval".into(), interval.into());
    let interval = study::next_interval(&Card(card), if known { Rating::Known } else { Rating::Again }, &Intervals::default());
    Due { due: study::add_days(today, interval), interval }
}

/// « Cours à réviser » d’un jour ; les retards sont reportés sur aujourd’hui.
pub fn reminders(progress: &Progress, day: &str, today: &str) -> Vec<Reminder> {
    let hit = |d: &Due| !d.due.is_empty() && if day == today { d.due.as_str() <= day } else { d.due == day };
    let mut out: Vec<Reminder> = progress
        .iter()
        .filter_map(|(path, all)| {
            let count = all.values().filter(|d| hit(d)).count();
            (count > 0).then(|| Reminder { path: path.clone(), title: title(path), count })
        })
        .collect();
    out.sort_by_key(|r| r.title.to_lowercase());
    out
}

/// Jours marqués dans le calendrier.
pub fn days(progress: &Progress, today: &str) -> BTreeSet<String> {
    let dues = progress.values().flat_map(|all| all.values()).map(|d| d.due.as_str()).filter(|d| !d.is_empty());
    // Un rappel en retard reste sur son jour et s’ajoute à aujourd’hui.
    dues.flat_map(|d| [d, if d < today { today } else { d }]).map(str::to_owned).collect()
}
