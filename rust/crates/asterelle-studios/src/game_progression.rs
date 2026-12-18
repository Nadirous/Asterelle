//! « Progression du jeu » de la 0.8.2 : carnet `asterelle-game-progression` de la note
//! `Progression du jeu.md`. Paliers d’expérience, apparitions de ressources simulées avec une
//! graine, objectifs et défis vérifiés sur un état du joueur, difficultés du parcours, coût des
//! améliorations, contenus déverrouillables et variantes de jeu comparées.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::LazyLock;

use asterelle_core::disk::collation_key;
use regex::Regex;
use serde_json::{Value, json};

pub use crate::carnet::Fields;
use crate::carnet::{self, Field, FieldKind as K, f};
use crate::game_tests::term_key;

static FENCE: LazyLock<Regex> = LazyLock::new(|| carnet::fence(NAME));
const NAME: &str = "asterelle-game-progression";

pub const UNREADABLE: &str = "Le bloc de progression est illisible. Ouvre la note du projet pour le corriger.";
pub const MAX_ROWS: usize = 150;

/// Variables d’état du joueur.
pub const METRICS: [(&str, &str); 6] = [
    ("level", "Niveau"),
    ("xp", "Expérience"),
    ("coins", "Ressources"),
    ("seconds", "Temps (s)"),
    ("objectives", "Objectifs réalisés"),
    ("lives", "Vies restantes"),
];
pub const OPERATORS: [(&str, &str); 3] = [("min", "au moins"), ("max", "au plus"), ("eq", "exactement")];
pub const OBSTACLES: [(&str, &str); 4] =
    [("practice", "Apprentissage"), ("rest", "Pause ou récupération"), ("check", "Vérification"), ("skill", "Passage difficile")];

const T: K = K::Text(120);
const L: K = K::Long(500);
const NUM: K = K::Count(0, 1_000_000);
const NUM1: K = K::Count(1, 1_000_000);

pub struct Collection {
    pub key: &'static str,
    pub title: &'static str,
    pub add: &'static str,
    pub fields: &'static [Field],
}

pub const COLLECTIONS: [Collection; 8] = [
    Collection {
        key: "levels",
        title: "Paliers d’expérience",
        add: "Ajouter un palier",
        fields: &[f("title", "Niveau ou palier", T, true), f("threshold", "Expérience cumulée", NUM, true), f("reward", "Récompense", T, true)],
    },
    Collection {
        key: "resources",
        title: "Apparition de ressources",
        add: "Ajouter une ressource",
        fields: &[
            f("zone", "Zone", T, true),
            f("title", "Ressource", T, true),
            f("probability", "Chance par essai (%)", K::Count(0, 100), true),
            f("amount", "Quantité par apparition", NUM1, true),
        ],
    },
    Collection {
        key: "objectives",
        title: "Objectifs annexes",
        add: "Ajouter un objectif",
        fields: &[
            f("title", "Objectif annexe", T, true),
            f("system", "Système qui le déclenche", T, true),
            f("signal", "Événement déclencheur", T, true),
            f("reward", "Récompense prévue", T, false),
        ],
    },
    Collection {
        key: "challenges",
        title: "Défis à vérifier",
        add: "Ajouter un défi",
        fields: &[
            f("title", "Défi", T, true),
            f("metric", "Variable vérifiée", K::Choice(&METRICS), true),
            f("operation", "Condition", K::Choice(&OPERATORS), true),
            f("goal", "Seuil à vérifier", NUM, true),
        ],
    },
    Collection {
        key: "obstacles",
        title: "Difficultés du parcours",
        add: "Ajouter un repère",
        fields: &[
            f("scene", "Parcours ou scène", T, true),
            f("point", "Étape du parcours", NUM1, true),
            f("title", "Obstacle ou passage", T, true),
            f("kind", "Besoin du joueur", K::Choice(&OBSTACLES), true),
            f("hint", "Aide ou pause prévue", L, true),
        ],
    },
    Collection {
        key: "upgrades",
        title: "Coût des améliorations",
        add: "Ajouter une amélioration",
        fields: &[
            f("title", "Amélioration", T, true),
            f("cost", "Ressources nécessaires", NUM, true),
            f("rate", "Ressources gagnées par minute", K::Decimal(1, 10_000_000), true),
            f("prerequisite", "Condition préalable", T, false),
        ],
    },
    Collection {
        key: "unlocks",
        title: "Contenus déverrouillables",
        add: "Ajouter un contenu bonus",
        fields: &[
            f("title", "Contenu bonus", T, true),
            f("variant", "Variante déverrouillée", T, true),
            f("metric", "Variable vérifiée", K::Choice(&METRICS), true),
            f("operation", "Condition", K::Choice(&OPERATORS), true),
            f("goal", "Seuil de déverrouillage", NUM, true),
        ],
    },
    Collection {
        key: "modes",
        title: "Variantes de jeu",
        add: "Ajouter un mode",
        fields: &[
            f("title", "Nom du mode", T, true),
            f("scene", "Scène utilisée", T, true),
            f("time", "Temps disponible (s)", NUM1, true),
            f("lives", "Vies au départ", NUM, true),
            f("multiplier", "Ressources obtenues (%)", K::Count(0, 500), true),
            f("note", "Règle particulière", L, false),
        ],
    },
];

/// Onglets : clé, libellé, collections affichées.
pub const TABS: [(&str, &str, &[&str]); 5] = [
    ("curve", "Courbe et récompenses", &["levels"]),
    ("resources", "Ressources", &["resources"]),
    ("tests", "Objectifs et défis", &["objectives", "challenges"]),
    ("route", "Parcours", &["obstacles", "upgrades"]),
    ("modes", "Bonus et variantes", &["unlocks", "modes"]),
];

pub fn collection(key: &str) -> Option<&'static Collection> {
    COLLECTIONS.iter().find(|c| c.key == key)
}

pub fn book_path(folder: &str) -> String {
    format!("{folder}/Progression du jeu.md")
}

pub fn fresh() -> Value {
    let mut book = json!({"version": 1});
    for c in &COLLECTIONS {
        book[c.key] = json!([]);
    }
    book
}

pub fn row(key: &str, raw: &Value) -> Result<Fields, String> {
    let c = collection(key).ok_or_else(|| UNREADABLE.to_owned())?;
    carnet::row(c.fields, &[], raw, " avec une valeur valide")
}

pub fn read(text: &str) -> Result<Value, &'static str> {
    let Some(c) = FENCE.captures(text) else { return Ok(fresh()) };
    let data: Value = serde_json::from_str(&c[1]).map_err(|_| UNREADABLE)?;
    if data.get("version") != Some(&json!(1)) {
        return Err(UNREADABLE);
    }
    let mut book = fresh();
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
    Ok(book)
}

pub fn write(text: &str, book: &Value) -> String {
    carnet::write(&FENCE, NAME, text, book)
}

fn rows<'a>(book: &'a Value, key: &str) -> &'a [Value] {
    book[key].as_array().map_or(&[], Vec::as_slice)
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}

/// Enregistre une fiche (neuve si `fields["id"]` ne désigne aucune fiche).
pub fn save(book: &Value, key: &str, fields: &Fields, fresh_id: impl FnOnce() -> String) -> Result<Value, String> {
    let list = rows(book, key);
    let id = fields.get("id").and_then(Value::as_str).unwrap_or("");
    let existing = (!id.is_empty()).then(|| list.iter().find(|r| r["id"] == id)).flatten();
    let mut raw = Value::Object(fields.clone());
    raw["id"] = Value::String(existing.map_or_else(fresh_id, |_| id.to_owned()));
    let r = Value::Object(row(key, &raw)?);
    if existing.is_none() && list.len() >= MAX_ROWS {
        return Err(format!("Ce projet contient déjà {MAX_ROWS} fiches de ce type."));
    }
    if key == "levels" && list.iter().any(|x| x["id"] != r["id"] && x["threshold"] == r["threshold"]) {
        return Err("Ce palier d’expérience existe déjà.".into());
    }
    let mut out = book.clone();
    out[key] = Value::Array(match existing {
        Some(_) => list.iter().map(|x| if x["id"] == r["id"] { r.clone() } else { x.clone() }).collect(),
        None => list.iter().cloned().chain(std::iter::once(r)).collect(),
    });
    Ok(out)
}

/// Palier trié avec son écart au précédent et la répétition de sa récompense.
pub struct Step<'a> {
    pub item: &'a Value,
    pub increment: f64,
    pub repeat: bool,
}

/// Courbe d’expérience triée par seuil.
pub fn curve(book: &Value) -> Vec<Step<'_>> {
    let mut sorted: Vec<&Value> = rows(book, "levels").iter().collect();
    sorted.sort_by(|a, b| num(&a["threshold"]).partial_cmp(&num(&b["threshold"])).unwrap_or(Ordering::Equal));
    sorted
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let prev = i.checked_sub(1).map(|p| sorted[p]);
            Step {
                item,
                increment: num(&item["threshold"]) - prev.map_or(0., |p| num(&p["threshold"])),
                repeat: prev.is_some_and(|p| term_key(p["reward"].as_str().unwrap_or("")) == term_key(item["reward"].as_str().unwrap_or(""))),
            }
        })
        .collect()
}

/// État du joueur simulé.
pub type Sample = [f64; 6];
pub const SAMPLE: Sample = [1., 0., 0., 0., 0., 3.];

fn metric(sample: &Sample, key: &str) -> f64 {
    METRICS.iter().position(|(k, _)| *k == key).map_or(f64::NAN, |i| sample[i])
}

/// Un défi ou un déverrouillage est-il atteint ?
pub fn reached(rule: &Value, sample: &Sample) -> bool {
    let (n, goal) = (metric(sample, rule["metric"].as_str().unwrap_or("")), num(&rule["goal"]));
    match rule["operation"].as_str() {
        Some("min") => n >= goal,
        Some("max") => n <= goal,
        _ => n == goal,
    }
}

/// Texte d’une règle (« Ressources au moins 30 »).
pub fn rule_text(rule: &Value) -> String {
    format!(
        "{} {} {}",
        carnet::label(&METRICS, rule["metric"].as_str().unwrap_or("")),
        carnet::label(&OPERATORS, rule["operation"].as_str().unwrap_or("")),
        carnet::shown(&rule["goal"])
    )
}

/// Résultat d’une variante sur l’état simulé.
pub struct ModeRun<'a> {
    pub coins: f64,
    pub lives: f64,
    pub within_time: bool,
    pub possible: Vec<&'a Value>,
}

pub fn run_mode<'a>(mode: &Value, sample: &Sample, book: &'a Value) -> ModeRun<'a> {
    let mut state = *sample;
    state[2] = (sample[2] * num(&mode["multiplier"]) / 100.).floor();
    state[5] = num(&mode["lives"]);
    ModeRun {
        coins: state[2],
        lives: state[5],
        within_time: sample[3] <= num(&mode["time"]),
        possible: rows(book, "challenges").iter().filter(|c| reached(c, &state)).collect(),
    }
}

/// Apparitions simulées : attendu et obtenu avec la graine (même tirage que la 0.8.2).
pub fn simulate<'a>(items: &[&'a Value], attempts: u32, seed: &str) -> Vec<(&'a Value, f64, f64)> {
    let mut r = seed.chars().fold(0x811c_9dc5_u32, |e, c| (e ^ c as u32).wrapping_mul(16_777_619));
    if r == 0 {
        r = 1;
    }
    let mut next = || {
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        f64::from(r) / 4_294_967_296.
    };
    items
        .iter()
        .map(|item| {
            let (p, amount) = (num(&item["probability"]), num(&item["amount"]));
            let mut count = 0.;
            for _ in 0..attempts {
                if next() < p / 100. {
                    count += amount;
                }
            }
            (*item, f64::from(attempts) * p * amount / 100., count)
        })
        .collect()
}

/// Repères triés par parcours puis étape ; améliorations par minutes estimées.
pub fn sorted<'a>(book: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut out: Vec<&Value> = rows(book, key).iter().collect();
    match key {
        "obstacles" => out.sort_by(|a, b| {
            collation_key(a["scene"].as_str().unwrap_or(""))
                .cmp(&collation_key(b["scene"].as_str().unwrap_or("")))
                .then(num(&a["point"]).partial_cmp(&num(&b["point"])).unwrap_or(Ordering::Equal))
        }),
        "upgrades" => out.sort_by(|a, b| minutes(a).partial_cmp(&minutes(b)).unwrap_or(Ordering::Equal)),
        _ => {}
    }
    out
}

/// Minutes estimées pour une amélioration.
pub fn minutes(upgrade: &Value) -> f64 {
    num(&upgrade["cost"]) / num(&upgrade["rate"])
}

/// Valeurs distinctes d’un champ, dans l’ordre d’apparition (zones, déclencheurs).
pub fn distinct(book: &Value, key: &str, field: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows(book, key) {
        let v = r[field].as_str().unwrap_or("").to_owned();
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// Ligne descriptive d’une fiche comme la 0.8.2.
pub fn describe(key: &str, r: &Value) -> Vec<String> {
    let s = |k: &str| carnet::shown(&r[k]);
    let fr = |k: &str| carnet::fr_number(num(&r[k]));
    let mut out = match key {
        "resources" => vec![format!("{} · {} % · {} par apparition", s("zone"), s("probability"), s("amount"))],
        "objectives" => vec![format!("{} · {}", s("system"), s("signal"))],
        "challenges" => vec![rule_text(r)],
        "obstacles" => vec![format!("{} · Étape {} · {}", s("scene"), s("point"), carnet::label(&OBSTACLES, &s("kind"))), s("hint")],
        "upgrades" => vec![format!("{} ressources · {} par minute · {} min estimées", fr("cost"), fr("rate"), carnet::fr_number(minutes(r)))],
        "unlocks" => vec![format!("{} · {}", s("variant"), rule_text(r))],
        "modes" => {
            let lives = num(&r["lives"]);
            vec![format!("{} · {} s · {} vie{} · {} % des ressources", s("scene"), s("time"), s("lives"), if lives == 1. || lives == 0. { "" } else { "s" }, s("multiplier"))]
        }
        _ => Vec::new(),
    };
    match key {
        "objectives" if !s("reward").is_empty() => out.push(format!("Récompense · {}", s("reward"))),
        "upgrades" if !s("prerequisite").is_empty() => out.push(s("prerequisite")),
        "modes" if !s("note").is_empty() => out.push(s("note")),
        _ => {}
    }
    out
}

/// Titre d’une fiche.
pub fn heading(r: &Value) -> String {
    let t = r["title"].as_str().unwrap_or("");
    if t.is_empty() { r["scene"].as_str().unwrap_or("").to_owned() } else { t.to_owned() }
}
