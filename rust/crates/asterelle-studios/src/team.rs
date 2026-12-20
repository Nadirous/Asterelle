//! « Travail d’équipe » (classe `A0` de la 0.8.2) : carnet ```` ```asterelle-team ```` de
//! `<projet>/Équipe.md` — ordre du jour avec votes, séances, responsabilités, guide d’accueil,
//! demandes internes, FAQ et fils de commentaires sur les blocs des notes du projet.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::finance::clip;
use crate::venture::{day_ok, js_num};

/// `t0`.
static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^```asterelle-team\r?\n((?s:.)*?)^```[ \t]*(\r?)$").unwrap());
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").unwrap());
/// `ae` : ancre de bloc ` ^id` en fin de ligne.
static ANCHOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+\^([a-zA-Z0-9_-]{1,72})[ \t]*$").unwrap());
static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(```|~~~)").unwrap());
static SKIP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:---+|<!--.*)\s*$").unwrap());
static FRONT_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:---|\.\.\.)\s*$").unwrap());

pub const DEFAULT_TEXT: &str = "# Travail d’équipe\n";
pub const UNREADABLE: &str = "Le carnet d’équipe ne peut pas être ouvert.";
pub const CHANGED: &str = "Le carnet d’équipe a changé.";
pub const FULL: &str = "Cette rubrique contient déjà 200 fiches.";
pub const NO_BLOCK: &str = "Dans une note du projet, crée d’abord un lien vers un bloc depuis Outils de cette note.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    /// Texte court : longueur, obligatoire.
    Text(usize, bool),
    /// Texte long (3 000) : obligatoire.
    Long(bool),
    Date,
    /// Note du projet : obligatoire.
    Note(bool),
    Options(&'static [(&'static str, &'static str)]),
}

impl Field {
    pub fn required(self) -> bool {
        match self {
            Self::Text(_, r) | Self::Long(r) | Self::Note(r) => r,
            Self::Date | Self::Options(_) => true,
        }
    }

    fn max(self) -> usize {
        match self {
            Self::Text(n, _) => n,
            Self::Long(_) => 3000,
            _ => 600,
        }
    }
}

pub struct Sheet {
    pub kind: &'static str,
    pub label: &'static str,
    pub add: &'static str,
    pub fields: &'static [(&'static str, &'static str, Field)],
}

const PERSON: Field = Field::Text(160, true);
const SHORT: Field = Field::Text(180, true);
pub const PRIORITIES: [(&str, &str); 3] = [("high", "Haute"), ("medium", "Normale"), ("low", "Basse")];
pub const REQUEST_STATES: [(&str, &str); 3] = [("open", "À traiter"), ("going", "En cours"), ("done", "Terminé")];
pub const FAQ_STATES: [(&str, &str); 2] = [("draft", "Brouillon"), ("approved", "Validée")];

/// `h0`, dans l’ordre de la 0.8.2.
pub const SHEETS: [Sheet; 6] = [
    Sheet {
        kind: "agenda",
        label: "Ordre du jour",
        add: "Proposer un sujet",
        fields: &[
            ("title", "Sujet", SHORT),
            ("author", "Proposé par", PERSON),
            ("day", "Jour de la réunion", Field::Date),
            ("duration", "Minutes prévues", Field::Text(4, true)),
            ("owner", "Pilote du sujet", PERSON),
            ("body", "Question à trancher", Field::Long(true)),
            ("note", "Document à préparer", Field::Note(false)),
        ],
    },
    Sheet {
        kind: "meetings",
        label: "Préparer une séance",
        add: "Préparer une réunion",
        fields: &[
            ("title", "Réunion", SHORT),
            ("day", "Date de la réunion", Field::Date),
            ("owner", "Animateur", PERSON),
            ("objective", "Objectif de la séance", Field::Long(true)),
            ("prep", "À lire et à préparer", Field::Long(true)),
            ("decision", "Décisions attendues", Field::Long(true)),
            ("note", "Document de préparation", Field::Note(false)),
        ],
    },
    Sheet {
        kind: "responsibility",
        label: "Responsabilités",
        add: "Répartir un livrable",
        fields: &[
            ("title", "Livrable", SHORT),
            ("driver", "Responsable du travail", PERSON),
            ("approver", "Personne qui valide", PERSON),
            ("consulted", "Personnes à consulter", Field::Text(300, false)),
            ("informed", "Personnes à informer", Field::Text(300, false)),
            ("note", "Note du livrable", Field::Note(false)),
        ],
    },
    Sheet {
        kind: "onboarding",
        label: "Guide d’accueil",
        add: "Préparer l’accueil d’un membre",
        fields: &[
            ("title", "Nouveau membre ou guide", SHORT),
            ("mentor", "Référent", PERSON),
            ("context", "Bienvenue et rôle dans l’équipe", Field::Long(true)),
            ("list", "Étapes à suivre, une par ligne", Field::Long(true)),
            ("note", "Ressource pour commencer", Field::Note(false)),
        ],
    },
    Sheet {
        kind: "requests",
        label: "Demandes internes",
        add: "Déposer une demande",
        fields: &[
            ("title", "Demande", SHORT),
            ("author", "Demandeur", PERSON),
            ("owner", "Responsable", Field::Text(160, false)),
            ("day", "Date souhaitée", Field::Date),
            ("priority", "Priorité", Field::Options(&PRIORITIES)),
            ("state", "État", Field::Options(&REQUEST_STATES)),
            ("body", "Action demandée", Field::Long(true)),
            ("note", "Note de contexte", Field::Note(false)),
        ],
    },
    Sheet {
        kind: "faq",
        label: "FAQ de l’équipe",
        add: "Rédiger une réponse",
        fields: &[
            ("title", "Question", SHORT),
            ("body", "Réponse de l’équipe", Field::Long(true)),
            ("reviewer", "Validée par", Field::Text(160, false)),
            ("state", "Validation", Field::Options(&FAQ_STATES)),
            ("note", "Source de la réponse", Field::Note(false)),
        ],
    },
];

/// Onglets (`S0`) : les commentaires d’abord, puis les rubriques.
pub fn tabs() -> Vec<(&'static str, &'static str)> {
    std::iter::once(("threads", "Commentaires")).chain(SHEETS.iter().map(|s| (s.kind, s.label))).collect()
}

pub fn sheet(kind: &str) -> Option<&'static Sheet> {
    SHEETS.iter().find(|s| s.kind == kind)
}

pub fn path(project_folder: &str) -> String {
    format!("{project_folder}/Équipe.md")
}

fn id_ok(id: &str) -> bool {
    ID.is_match(id)
}

/// `g0` : étapes d’accueil, une par ligne (50 au plus).
pub fn steps(list: &str) -> Vec<String> {
    list.trim().split('\n').map(str::trim).filter(|s| !s.is_empty()).take(50).map(str::to_owned).collect()
}

fn array(v: Option<&Value>, max: usize) -> Vec<Value> {
    v.and_then(Value::as_array).map(|a| a.iter().take(max).cloned().collect()).unwrap_or_default()
}

/// `_0` : fiche vérifiée d’une rubrique, avec les messages de la 0.8.2.
pub fn card(kind: &str, input: &Map<String, Value>, id: &str) -> Result<Value, String> {
    let sheet = sheet(kind).filter(|_| id_ok(id)).ok_or("Choisis une rubrique de l’équipe.")?;
    let mut o = Map::new();
    o.insert("id".into(), json!(id));
    for (key, label, field) in sheet.fields {
        let v = clip(input.get(*key), field.max());
        if v.is_empty() {
            if field.required() {
                return Err(format!("Renseigne « {label} »."));
            }
        } else {
            if *field == Field::Date && !day_ok(&v) {
                return Err("Vérifie la date.".into());
            }
            if let Field::Options(opts) = field
                && !opts.iter().any(|(k, _)| *k == v)
            {
                return Err(format!("Choisis « {label} »."));
            }
        }
        o.insert((*key).into(), json!(v));
    }
    if kind == "agenda" {
        let d = js_num(o.get("duration"));
        if d.fract() != 0. || !(1. ..=480.).contains(&d) {
            return Err("Choisis une durée de 1 à 480 minutes.".into());
        }
        o.insert("duration".into(), json!(d as i64));
        let mut votes: Vec<String> = Vec::new();
        for v in array(input.get("votes"), 100) {
            let v = clip(Some(&v), 160);
            if !v.is_empty() && !votes.contains(&v) {
                votes.push(v);
            }
        }
        o.insert("votes".into(), json!(votes));
    }
    if kind == "faq" && o["state"] == "approved" && o["reviewer"] == "" {
        return Err("Indique qui a validé cette réponse.".into());
    }
    if kind == "onboarding" {
        let list = steps(o["list"].as_str().unwrap_or_default());
        let done: Vec<Value> = array(input.get("done"), 50).into_iter().filter(|d| d.as_str().is_some_and(|d| list.iter().any(|s| s == d))).collect();
        o.insert("done".into(), Value::Array(done));
    }
    Ok(Value::Object(o))
}

/// `v0` : un message (auteur, texte, date en millisecondes).
fn message(v: &Value, now: f64) -> (String, String, f64) {
    let at = js_num(v.get("at"));
    (clip(v.get("author"), 160), clip(v.get("body"), 3000), if at.is_nan() || at == 0. { now } else { at })
}

fn number(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

/// `y0` : fil de commentaires sur un bloc d’une note.
pub fn thread(input: &Value, id: &str, now: f64) -> Result<Value, String> {
    let path = input.get("path").and_then(Value::as_str).unwrap_or_default();
    let block = input.get("block").and_then(Value::as_str).unwrap_or_default();
    if !id_ok(id) || !path.ends_with(".md") || !id_ok(block) {
        return Err("Choisis un bloc adressable du projet.".into());
    }
    let (author, body, at) = message(input, now);
    if author.is_empty() || body.is_empty() {
        return Err("Indique ton nom et ton commentaire.".into());
    }
    let replies: Vec<Value> = array(input.get("replies"), 100)
        .iter()
        .map(|r| message(r, now))
        .filter(|(a, b, _)| !a.is_empty() && !b.is_empty())
        .map(|(a, b, t)| json!({ "author": a, "body": b, "at": number(t) }))
        .collect();
    Ok(json!({
        "id": id, "path": path, "block": block, "author": author, "body": body, "at": number(at),
        "closed": input.get("closed") == Some(&Value::Bool(true)), "replies": replies,
    }))
}

/// `b0` : carnet relu ; les fiches invalides sont écartées.
pub fn read(text: &str, now: f64) -> Result<Value, &'static str> {
    let raw: Value = match BLOCK.captures(text) {
        Some(c) => serde_json::from_str(&c[1]).map_err(|_| UNREADABLE)?,
        None => json!({}),
    };
    let mut o = Map::new();
    for s in &SHEETS {
        let items: Vec<Value> = array(raw.get(s.kind), 200)
            .iter()
            .filter_map(|v| {
                let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
                card(s.kind, v.as_object()?, id).ok()
            })
            .collect();
        o.insert(s.kind.into(), Value::Array(items));
    }
    let threads: Vec<Value> =
        array(raw.get("threads"), 200).iter().filter_map(|v| thread(v, v.get("id").and_then(Value::as_str).unwrap_or_default(), now).ok()).collect();
    o.insert("threads".into(), Value::Array(threads));
    Ok(Value::Object(o))
}

/// `x0` : remplace le bloc, ou l’ajoute après le texte.
pub fn write(text: &str, book: &Value) -> String {
    let block = format!("```asterelle-team\n{book}\n```");
    match BLOCK.captures(text) {
        Some(c) => {
            let (start, end) = (c.get(0).map_or(0, |m| m.start()), c.get(2).map_or(0, |m| m.start()));
            format!("{}{block}{}", &text[..start], &text[end..])
        }
        None => format!("{}\n\n{block}\n", text.trim_end()),
    }
}

/// Bloc de texte d’une note (`ce`) : ligne, ancre `^id` éventuelle, texte sans l’ancre.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub index: usize,
    pub id: String,
    pub value: String,
}

pub fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut front = lines.first().is_some_and(|l| l.trim_start_matches('\u{feff}').trim() == "---");
    let mut fence = String::new();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if front {
            if i > 0 && FRONT_END.is_match(line) {
                front = false;
            }
            continue;
        }
        if let Some(c) = FENCE.captures(line) {
            if fence.is_empty() {
                fence = c[1].to_owned();
            } else if fence == c[1] {
                fence.clear();
            }
            continue;
        }
        if !fence.is_empty() || line.trim().is_empty() || SKIP.is_match(line) {
            continue;
        }
        match ANCHOR.captures(line) {
            Some(c) => out.push(Block { index: i, id: c[1].to_owned(), value: line[..c.get(0).unwrap().start()].to_owned() }),
            None => out.push(Block { index: i, id: String::new(), value: (*line).to_owned() }),
        }
    }
    out
}

/// `persist` : ajoute ou remplace une fiche (200 par rubrique).
pub fn put(book: &Value, kind: &str, item: Value) -> Result<Value, &'static str> {
    let mut out = book.clone();
    let list = out.get_mut(kind).and_then(Value::as_array_mut).ok_or(UNREADABLE)?;
    let id = item["id"].clone();
    match list.iter().position(|x| x["id"] == id) {
        Some(i) => list[i] = item,
        None if list.len() >= 200 => return Err(FULL),
        None => list.push(item),
    }
    Ok(out)
}

/// Fiches d’un onglet dans l’ordre d’affichage de la 0.8.2.
pub fn ordered(book: &Value, tab: &str) -> Vec<Value> {
    let mut rows: Vec<Value> = book.get(tab).and_then(Value::as_array).cloned().unwrap_or_default();
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    match tab {
        "agenda" | "meetings" => rows.sort_by_key(|a| s(a, "day")),
        "requests" => {
            let rank = |p: &str| PRIORITIES.iter().position(|(k, _)| *k == p).unwrap_or(3);
            rows.sort_by(|a, b| {
                (s(a, "state") == "done")
                    .cmp(&(s(b, "state") == "done"))
                    .then(rank(&s(a, "priority")).cmp(&rank(&s(b, "priority"))))
                    .then(s(a, "day").cmp(&s(b, "day")))
            });
        }
        "faq" => rows.sort_by(|a, b| (s(a, "state") == "draft").cmp(&(s(b, "state") == "draft")).then_with(|| crate::budget::collate(&s(a, "title"), &s(b, "title")))),
        _ => {}
    }
    rows
}

/// Ordre du jour groupé par jour : (jour, minutes, sujets).
pub fn agenda_days(rows: &[Value]) -> Vec<(String, i64, Vec<Value>)> {
    let mut days: Vec<(String, i64, Vec<Value>)> = Vec::new();
    for r in rows {
        let day = r["day"].as_str().unwrap_or_default().to_owned();
        let minutes = r["duration"].as_i64().unwrap_or(0);
        match days.iter_mut().find(|d| d.0 == day) {
            Some(d) => {
                d.1 += minutes;
                d.2.push(r.clone());
            }
            None => days.push((day, minutes, vec![r.clone()])),
        }
    }
    days
}

/// Vote d’une personne (une fois, sans tenir compte de la casse).
pub fn vote(item: &Value, author: &str) -> Result<Value, &'static str> {
    let author = author.trim();
    let votes = item["votes"].as_array().cloned().unwrap_or_default();
    if author.is_empty() || votes.iter().any(|v| v.as_str().is_some_and(|v| v.to_lowercase() == author.to_lowercase())) {
        return Err("Cette personne a déjà voté ou son nom est vide.");
    }
    let mut out = item.clone();
    out["votes"] = Value::Array(votes.into_iter().chain([json!(author)]).collect());
    Ok(out)
}

/// Réponse ajoutée à un fil ouvert (100 au plus).
pub fn reply(item: &Value, author: &str, body: &str, now: f64) -> Result<Value, &'static str> {
    let replies = item["replies"].as_array().cloned().unwrap_or_default();
    if replies.len() >= 100 {
        return Err("Ce fil contient déjà 100 réponses.");
    }
    let (author, body) = (author.trim(), body.trim());
    if author.is_empty() || body.is_empty() {
        return Err("Indique un nom et une réponse.");
    }
    let mut out = item.clone();
    out["replies"] = Value::Array(replies.into_iter().chain([json!({ "author": author, "body": body, "at": number(now) })]).collect());
    Ok(out)
}

/// Étape d’accueil cochée ou décochée.
pub fn toggle_step(item: &Value, index: usize) -> Option<Value> {
    let step = steps(item["list"].as_str().unwrap_or_default()).into_iter().nth(index)?;
    let mut done = item["done"].as_array().cloned().unwrap_or_default();
    match done.iter().position(|d| d == &json!(step)) {
        Some(i) => {
            done.remove(i);
        }
        None => done.push(json!(step)),
    }
    let mut out = item.clone();
    out["done"] = Value::Array(done);
    Some(out)
}
