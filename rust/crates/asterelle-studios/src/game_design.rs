//! « Conception du jeu » de la 0.8.2 : carnet `asterelle-game-design` de la note
//! `Conception du jeu.md`. Des concepts comparés selon les ressources disponibles, et pour le
//! concept actif : boucle, motivations, références, hypothèses, limites, décisions, promesses
//! par public et tutoriel.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::LazyLock;

use asterelle_core::disk::collation_key;
use regex::Regex;
use serde_json::{Value, json};

pub use crate::carnet::Fields;
use crate::carnet::{self, Field, FieldKind as K, f};
use crate::game_tests::term_key;

static FENCE: LazyLock<Regex> = LazyLock::new(|| carnet::fence("asterelle-game-design"));
const NAME: &str = "asterelle-game-design";

pub const UNREADABLE: &str = "Le bloc de conception du jeu est illisible. Ouvre la note du projet pour le corriger.";
/// Fiches d’un type au plus.
pub const MAX_ROWS: usize = 160;

/// Motivations du joueur.
pub const MOTIVATIONS: [(&str, &str); 5] =
    [("exploration", "Explorer"), ("progress", "Progresser"), ("mastery", "Maîtriser"), ("social", "Jouer ensemble"), ("expression", "Créer")];
/// Résultat d’une hypothèse.
pub const STATUSES: [(&str, &str); 4] = [("pending", "À tester"), ("running", "En test"), ("yes", "Confirmée"), ("no", "Infirmée")];

const T: K = K::Text(150);
const L: K = K::Long(1500);

/// Une collection du carnet : clé, titre, action d’ajout, champs.
pub struct Collection {
    pub key: &'static str,
    pub title: &'static str,
    pub add: &'static str,
    pub fields: &'static [Field],
}

pub const COLLECTIONS: [Collection; 9] = [
    Collection {
        key: "concepts",
        title: "Concepts du jeu",
        add: "Ajouter un concept",
        fields: &[
            f("title", "Nom du concept", T, true),
            f("promise", "Promesse du jeu", T, true),
            f("audience", "Public visé", T, true),
            f("mechanic", "Mécanique centrale", T, true),
            f("limits", "Contraintes du concept", L, true),
            f("days", "Durée estimée (jours)", K::Number, false),
            f("skills", "Compétences nécessaires", K::List, false),
            f("equipment", "Matériel nécessaire", K::List, false),
        ],
    },
    Collection {
        key: "loop",
        title: "Boucle de jeu",
        add: "Ajouter une action",
        fields: &[f("title", "Action du joueur", T, true), f("gain", "Ce que l’action apporte", T, true)],
    },
    Collection {
        key: "motivations",
        title: "Motivations du joueur",
        add: "Relier une motivation",
        fields: &[
            f("motivation", "Motivation", K::Choice(&MOTIVATIONS), true),
            f("system", "Système de jeu", T, true),
            f("payoff", "Effet attendu pour le joueur", T, true),
        ],
    },
    Collection {
        key: "references",
        title: "Carnet de références",
        add: "Ajouter une référence",
        fields: &[
            f("title", "Nom de la référence", T, true),
            f("author", "Auteur ou origine", T, true),
            f("link", "Lien source", K::Url, false),
            f("angle", "Ce qui inspire le jeu", L, true),
        ],
    },
    Collection {
        key: "hypotheses",
        title: "Hypothèses à vérifier",
        add: "Ajouter une hypothèse",
        fields: &[
            f("title", "Intention à tester", T, true),
            f("expected", "Résultat qui confirmerait l’intention", L, true),
            f("protocol", "Méthode d’observation", L, true),
            f("status", "Résultat", K::Status(&STATUSES), false),
            f("observed", "Résultat observé", L, false),
        ],
    },
    Collection {
        key: "quotas",
        title: "Limites de la version",
        add: "Fixer une limite",
        fields: &[
            f("title", "Type de contenu", T, true),
            f("maximum", "Limite pour cette version", K::Number, true),
            f("planned", "Quantité prévue", K::Number, true),
        ],
    },
    Collection {
        key: "decisions",
        title: "Journal des décisions",
        add: "Noter une décision",
        fields: &[
            f("title", "Changement décidé", T, true),
            f("date", "Date de décision", K::Date, true),
            f("reason", "Raison du changement", L, true),
            f("before", "Choix précédent", T, false),
        ],
    },
    Collection {
        key: "promises",
        title: "Promesse par public",
        add: "Adapter la description",
        fields: &[f("audience", "Public", T, true), f("promise", "Description adaptée", L, true)],
    },
    Collection {
        key: "tutorial",
        title: "Tutoriel progressif",
        add: "Ajouter une étape",
        fields: &[
            f("title", "Étape du tutoriel", T, true),
            f("mechanic", "Mécanique découverte", T, true),
            f("hint", "Consigne affichée au joueur", T, true),
        ],
    },
];

/// Ressources disponibles de l’équipe.
pub const CONSTRAINTS: [Field; 3] = [
    f("days", "Temps disponible (jours)", K::Number, false),
    f("skills", "Compétences disponibles", K::List, false),
    f("equipment", "Matériel disponible", K::List, false),
];

/// Onglets de l’écran : clé, libellé.
pub const TABS: [(&str, &str); 4] =
    [("concept", "Idée et variantes"), ("loop", "Boucle et motivations"), ("development", "Références et hypothèses"), ("production", "Limites et tutoriel")];

/// Collections dont l’ordre compte (montées et descendues).
pub fn ordered(key: &str) -> bool {
    matches!(key, "loop" | "tutorial")
}

pub fn collection(key: &str) -> Option<&'static Collection> {
    COLLECTIONS.iter().find(|c| c.key == key)
}

/// `Conception du jeu.md` du dossier du projet.
pub fn book_path(folder: &str) -> String {
    format!("{folder}/Conception du jeu.md")
}

fn constraints(raw: &Value) -> Value {
    json!({
        "days": carnet::number(raw.get("days")),
        "skills": carnet::list(raw.get("skills")).join(", "),
        "equipment": carnet::list(raw.get("equipment")).join(", "),
    })
}

/// Carnet vide.
pub fn fresh() -> Value {
    let mut book = json!({"version": 1, "active": "", "constraints": constraints(&json!({}))});
    for c in &COLLECTIONS {
        book[c.key] = json!([]);
    }
    book
}

/// Fiche normalisée d’une collection.
pub fn row(key: &str, raw: &Value) -> Result<Fields, String> {
    let c = collection(key).ok_or_else(|| UNREADABLE.to_owned())?;
    let out = carnet::row(c.fields, &["concept"], raw, "")?;
    if key == "hypotheses" && matches!(out["status"].as_str(), Some("yes" | "no")) && carnet::blank(&out["observed"]) {
        return Err("Ajoute le résultat observé avant de conclure.".into());
    }
    Ok(out)
}

/// Carnet normalisé, ou carnet vide sans bloc.
pub fn read(text: &str) -> Result<Value, &'static str> {
    let Some(c) = FENCE.captures(text) else { return Ok(fresh()) };
    let data: Value = serde_json::from_str(&c[1]).map_err(|_| UNREADABLE)?;
    if data.get("version") != Some(&json!(1)) {
        return Err(UNREADABLE);
    }
    let mut book = fresh();
    book["active"] = Value::String(carnet::text(data.get("active"), 64));
    book["constraints"] = match data.get("constraints") {
        None => constraints(&json!({})),
        Some(v @ Value::Object(_)) => constraints(v),
        Some(Value::Null) => return Err(UNREADABLE),
        Some(v) => constraints(v),
    };
    for c in &COLLECTIONS {
        let rows = data.get(c.key).and_then(Value::as_array).filter(|a| a.len() <= MAX_ROWS).ok_or(UNREADABLE)?;
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(rows.len());
        for raw in rows {
            if raw.is_null() {
                return Err(UNREADABLE);
            }
            let r = row(c.key, raw).map_err(|_| UNREADABLE)?;
            let id = r["id"].as_str().unwrap_or("").to_owned();
            if id.is_empty() || !seen.insert(id) {
                return Err(UNREADABLE);
            }
            out.push(Value::Object(r));
        }
        book[c.key] = Value::Array(out);
    }
    let active = book["active"].as_str().unwrap_or("").to_owned();
    if !active.is_empty() && !rows(&book, "concepts").iter().any(|c| c["id"] == active.as_str()) {
        book["active"] = json!("");
    }
    Ok(book)
}

/// Remplace le bloc ou l’ajoute.
pub fn write(text: &str, book: &Value) -> String {
    carnet::write(&FENCE, NAME, text, book)
}

fn rows<'a>(book: &'a Value, key: &str) -> &'a [Value] {
    book[key].as_array().map_or(&[], Vec::as_slice)
}

/// Concept actif.
pub fn active(book: &Value) -> Option<&Value> {
    let id = book["active"].as_str().filter(|s| !s.is_empty())?;
    rows(book, "concepts").iter().find(|c| c["id"] == id)
}

/// Fiches du concept actif ; les décisions de la plus récente à la plus ancienne.
pub fn scoped<'a>(book: &'a Value, key: &str) -> Vec<&'a Value> {
    let active = book["active"].as_str().unwrap_or("");
    let mut out: Vec<&Value> = rows(book, key).iter().filter(|r| r["concept"] == active).collect();
    if key == "decisions" {
        out.sort_by(|a, b| b["date"].as_str().unwrap_or("").cmp(a["date"].as_str().unwrap_or("")));
    }
    out
}

/// Enregistre une fiche (neuve si `fields["id"]` ne désigne aucune fiche).
pub fn save(book: &Value, key: &str, fields: &Fields, fresh_id: impl FnOnce() -> String) -> Result<Value, String> {
    if key != "concepts" && active(book).is_none() {
        return Err("Choisis le concept à travailler.".into());
    }
    let list = rows(book, key);
    let id = fields.get("id").and_then(Value::as_str).unwrap_or("");
    let existing = (!id.is_empty()).then(|| list.iter().find(|r| r["id"] == id)).flatten();
    let mut raw = Value::Object(fields.clone());
    raw["id"] = Value::String(existing.map_or_else(fresh_id, |_| id.to_owned()));
    let scope = existing.and_then(|r| r["concept"].as_str()).filter(|s| !s.is_empty()).unwrap_or(book["active"].as_str().unwrap_or(""));
    raw["concept"] = Value::String(scope.to_owned());
    let r = Value::Object(row(key, &raw)?);
    if existing.is_none() && list.len() >= MAX_ROWS {
        return Err(format!("Ce carnet contient déjà {MAX_ROWS} fiches de ce type."));
    }
    let mut out = book.clone();
    let list = match existing {
        Some(_) => list.iter().map(|x| if x["id"] == r["id"] { r.clone() } else { x.clone() }).collect(),
        None => list.iter().cloned().chain(std::iter::once(r.clone())).collect(),
    };
    out[key] = Value::Array(list);
    if key == "concepts" && carnet::blank(&out["active"]) {
        out["active"] = r["id"].clone();
    }
    Ok(out)
}

/// Enregistre les ressources disponibles.
pub fn save_constraints(book: &Value, fields: &Fields) -> Value {
    let mut out = book.clone();
    out["constraints"] = constraints(&Value::Object(fields.clone()));
    out
}

/// Rend un concept actif.
pub fn choose(book: &Value, id: &str) -> Option<Value> {
    rows(book, "concepts").iter().any(|c| c["id"] == id).then(|| {
        let mut out = book.clone();
        out["active"] = json!(id);
        out
    })
}

/// Monte ou descend une fiche parmi celles du concept actif.
pub fn shift(book: &Value, key: &str, id: &str, up: bool) -> Option<Value> {
    if !ordered(key) {
        return None;
    }
    let visible = scoped(book, key);
    let at = visible.iter().position(|r| r["id"] == id)?;
    let other = if up { at.checked_sub(1)? } else { at + 1 };
    let (a, b) = ((*visible[at]).clone(), (*visible.get(other)?).clone());
    let mut out = book.clone();
    out[key] = Value::Array(
        rows(book, key)
            .iter()
            .map(|x| {
                if x["id"] == a["id"] {
                    b.clone()
                } else if x["id"] == b["id"] {
                    a.clone()
                } else {
                    x.clone()
                }
            })
            .collect(),
    );
    Some(out)
}

/// Un concept classé : jours au-delà du temps disponible, compétences et matériel manquants.
#[derive(Debug, Clone, PartialEq)]
pub struct Rank {
    pub concept: Value,
    pub over: Option<i64>,
    pub skills: Vec<String>,
    pub equipment: Vec<String>,
    pub blockers: usize,
}

/// Concepts classés : moins d’écarts, puis durée la plus courte, puis nom.
pub fn ranking(book: &Value) -> Vec<Rank> {
    let have = |k: &str| carnet::list(book["constraints"].get(k)).iter().map(|s| term_key(s)).collect::<HashSet<_>>();
    let (skills, equipment) = (have("skills"), have("equipment"));
    let available = book["constraints"]["days"].as_i64();
    let mut out: Vec<Rank> = rows(book, "concepts")
        .iter()
        .map(|c| {
            let over = available.zip(c["days"].as_i64()).map(|(a, d)| (d - a).max(0));
            let missing = |k: &str, have: &HashSet<String>| carnet::list(c.get(k)).into_iter().filter(|s| !have.contains(&term_key(s))).collect::<Vec<_>>();
            let (s, e) = (missing("skills", &skills), missing("equipment", &equipment));
            let blockers = s.len() + e.len() + usize::from(over.is_some_and(|o| o > 0));
            Rank { concept: c.clone(), over, skills: s, equipment: e, blockers }
        })
        .collect();
    let days = |r: &Rank| r.concept["days"].as_i64().map_or(f64::INFINITY, |d| d as f64);
    out.sort_by(|a, b| {
        a.blockers.cmp(&b.blockers).then(days(a).partial_cmp(&days(b)).unwrap_or(Ordering::Equal)).then_with(|| {
            collation_key(a.concept["title"].as_str().unwrap_or("")).cmp(&collation_key(b.concept["title"].as_str().unwrap_or("")))
        })
    });
    out
}

/// Ligne de synthèse d’un concept classé (« 12 j · Compétences à trouver · Lua »).
pub fn rank_line(r: &Rank) -> String {
    let mut parts = Vec::new();
    if let Some(o) = r.over.filter(|o| *o > 0) {
        parts.push(format!("{o} jours au-delà du temps disponible"));
    }
    if !r.skills.is_empty() {
        parts.push(format!("Compétences à trouver · {}", r.skills.join(", ")));
    }
    if !r.equipment.is_empty() {
        parts.push(format!("Matériel à trouver · {}", r.equipment.join(", ")));
    }
    let days = r.concept["days"].as_i64().map_or_else(|| "Durée à estimer".to_owned(), |d| format!("{d} j"));
    if !parts.is_empty() {
        format!("{days} · {}", parts.join(" · "))
    } else if r.blockers == 0 {
        format!("{days} · Aucun écart renseigné")
    } else {
        days
    }
}

/// Titre d’une fiche : son nom, sa motivation ou son public.
pub fn heading(row: &Value) -> String {
    let title = row["title"].as_str().unwrap_or("");
    if !title.is_empty() {
        return title.to_owned();
    }
    let motivation = carnet::label(&MOTIVATIONS, row["motivation"].as_str().unwrap_or(""));
    if !motivation.is_empty() {
        return motivation.to_owned();
    }
    row["audience"].as_str().unwrap_or("").to_owned()
}

/// Détails affichés d’une fiche : (libellé, valeur, est un lien).
pub fn details(key: &str, row: &Value) -> Vec<(&'static str, String, bool)> {
    let Some(c) = collection(key) else { return Vec::new() };
    let titled = !row["title"].as_str().unwrap_or("").is_empty();
    c.fields
        .iter()
        .filter(|fl| fl.key != "title" && (fl.key != "audience" || titled) && fl.key != "motivation")
        .filter_map(|fl| {
            let v = row.get(fl.key)?;
            if carnet::blank(v) {
                return None;
            }
            let text = match fl.kind {
                K::Choice(l) | K::Status(l) => carnet::label(l, v.as_str().unwrap_or("")).to_owned(),
                _ => carnet::shown(v),
            };
            Some((fl.label, text, fl.kind == K::Url))
        })
        .collect()
}

/// Dépassement d’une limite de version.
pub fn overflow(row: &Value) -> Option<i64> {
    let (m, p) = (row["maximum"].as_i64()?, row["planned"].as_i64()?);
    (p > m).then_some(p - m)
}
