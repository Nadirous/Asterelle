//! « Tester mon idée » d’un projet Business : le cahier de tests de la 0.8.2
//! (`Cahier de tests.md`, bloc `asterelle-business`) avec hypothèses, éléments observés,
//! essais à seuils, mesures, décisions et bilan d’exploration en Markdown.
//!
//! Le cahier reste du JSON tel que lu : les clés inconnues et l’ordre des clés sont gardés.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use crate::drawing::num;
use crate::study::valid_date;

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-business[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static OPENING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^```asterelle-business(?:[ \t]|\r?$)").expect("début"));
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").expect("id"));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[+-]?(?:\d+(?:\.\d+)?|\.\d+)$").expect("nombre"));

pub const INVALID: &str = "Une donnée du cahier de tests est invalide.";
pub const UNFINISHED: &str = "Le bloc du cahier est inachevé.";
pub const CHECK_FIELDS: &str = "Vérifie les champs et la date avant d’enregistrer.";
pub const BAD_THRESHOLDS: &str = "Saisis deux seuils distincts dans l’ordre du sens d’amélioration.";
pub const BAD_MEASURE: &str = "Saisis une mesure numérique entre −1 milliard et 1 milliard.";
pub const MEASURED: &str = "Cet essai a déjà des mesures. Crée un autre essai pour changer les seuils.";

/// États d’une hypothèse (`m2`).
pub const STATES: [(&str, &str); 4] = [("todo", "À tester"), ("testing", "En cours"), ("supported", "Étayée"), ("revise", "À revoir")];
/// Natures d’un élément observé (`h2`).
pub const KINDS: [(&str, &str); 3] = [("said", "Déclaration"), ("tried", "Essai observé"), ("committed", "Engagement")];
/// Signaux d’un essai (`g2`).
pub const SIGNALS: [(&str, &str); 4] = [("wait", "En attente d’une mesure"), ("go", "Poursuivre"), ("adjust", "Ajuster"), ("stop", "Arrêter")];
/// Sens d’amélioration (`_2`).
pub const DIRECTIONS: [(&str, &str); 2] = [("higher", "Plus élevé"), ("lower", "Plus bas")];

pub fn label(list: &[(&'static str, &'static str)], key: &str) -> &'static str {
    list.iter().find(|(k, _)| *k == key).map_or("", |(_, v)| *v)
}

/// `p2` : la note du cahier dans le dossier du projet.
pub fn book_path(project_folder: &str) -> String {
    format!("{project_folder}/Cahier de tests.md")
}

/// `v2` : cahier vide.
pub fn empty() -> Value {
    json!({ "version": 1, "hypotheses": [], "proofs": [], "trials": [], "decisions": [] })
}

fn text_ok(v: &Value, max: usize, required: bool) -> bool {
    v.as_str().is_some_and(|s| s.encode_utf16().count() <= max && (!required || !s.trim().is_empty()))
}

fn finite(v: &Value) -> bool {
    v.as_f64().is_some_and(|n| n.is_finite() && n.abs() <= 1e9)
}

fn note_ok(v: &Value) -> bool {
    let Some(s) = v.as_str() else { return false };
    if !text_ok(v, 240, false) {
        return false;
    }
    s.is_empty()
        || (s.to_lowercase().ends_with(".md")
            && !s.chars().any(|c| c == '\\' || c.is_control())
            && s.split('/').all(|p| !p.is_empty() && p != "." && p != ".."))
}

fn date_ok(v: &Value) -> bool {
    v.as_str().is_some_and(valid_date)
}

fn thresholds_ok(t: &Value) -> bool {
    finite(&t["stop"]) && finite(&t["go"]) && {
        let (stop, go) = (t["stop"].as_f64().unwrap_or(0.), t["go"].as_f64().unwrap_or(0.));
        match t["direction"].as_str() {
            Some("higher") => stop < go,
            Some("lower") => stop > go,
            _ => false,
        }
    }
}

/// `D2` : liste d’objets aux identifiants valides et uniques.
fn list_ok(v: &Value, each: impl Fn(&Value) -> bool) -> bool {
    let Some(items) = v.as_array() else { return false };
    let mut seen = HashSet::new();
    items
        .iter()
        .all(|e| e.is_object() && e["id"].as_str().is_some_and(|i| ID.is_match(i)) && each(e) && seen.insert(e["id"].as_str().unwrap_or_default().to_owned()))
}

fn has(list: &[(&str, &str)], v: &Value) -> bool {
    v.as_str().is_some_and(|s| list.iter().any(|(k, _)| *k == s))
}

/// `O2` : cahier valide.
pub fn valid(b: &Value) -> bool {
    if b["version"] != 1 || !list_ok(&b["hypotheses"], |h| text_ok(&h["title"], 140, true) && text_ok(&h["missing"], 1200, true) && has(&STATES, &h["state"])) {
        return false;
    }
    let ids: HashSet<&str> = b["hypotheses"].as_array().into_iter().flatten().filter_map(|h| h["id"].as_str()).collect();
    let known = |v: &Value| v.as_str().is_some_and(|s| ids.contains(s));
    list_ok(&b["proofs"], |p| {
        known(&p["hypothesis"])
            && has(&KINDS, &p["kind"])
            && text_ok(&p["detail"], 1600, true)
            && text_ok(&p["source"], 180, true)
            && date_ok(&p["on"])
            && note_ok(&p["note"])
    }) && list_ok(&b["trials"], |t| {
        known(&t["hypothesis"])
            && text_ok(&t["title"], 140, true)
            && text_ok(&t["metric"], 80, true)
            && text_ok(&t["unit"], 30, false)
            && thresholds_ok(t)
            && list_ok(&t["observations"], |o| date_ok(&o["on"]) && finite(&o["value"]) && text_ok(&o["comment"], 1000, false))
    }) && list_ok(&b["decisions"], |d| {
        d["hypothesis"].as_str().is_some_and(|h| h.is_empty() || ids.contains(h))
            && text_ok(&d["title"], 140, true)
            && text_ok(&d["reason"], 1800, true)
            && text_ok(&d["next"], 1000, false)
            && date_ok(&d["on"])
    })
}

/// `k2` : cahier lu ; vide s’il n’y a pas de bloc, `None` s’il est abîmé ou inachevé.
pub fn parse(text: &str) -> Option<Value> {
    let Some(c) = BLOCK.captures(text) else { return if OPENING.is_match(text) { None } else { Some(empty()) } };
    serde_json::from_str::<Value>(c.get(1).map_or("", |m| m.as_str())).ok().filter(valid)
}

/// `A2` : écrit le cahier dans la note.
pub fn write_into(text: &str, book: &Value) -> Result<String, &'static str> {
    if !valid(book) {
        return Err(INVALID);
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = format!("```asterelle-business{nl}{book}{nl}```");
    if let Some(m) = BLOCK.find(text) {
        return Ok(format!("{}{block}{}", &text[..m.start()], &text[m.end()..]));
    }
    if OPENING.is_match(text) {
        return Err(UNFINISHED);
    }
    let gap = if text.ends_with(nl) { nl.to_owned() } else { format!("{nl}{nl}") };
    Ok(format!("{text}{gap}{block}{nl}"))
}

/// `j2` : nombre tapé (virgule acceptée), `NaN` sinon.
fn number(s: &str) -> f64 {
    let s = s.trim().replacen(',', ".", 1);
    if NUMBER.is_match(&s) { s.parse().unwrap_or(f64::NAN) } else { f64::NAN }
}

fn find<'a>(list: &'a Value, id: &str) -> Option<&'a Value> {
    list.as_array()?.iter().find(|e| e["id"] == id)
}

/// `M2` : remplace l’élément de même identifiant ou l’ajoute.
fn upsert(list: &Value, item: Value) -> Value {
    let mut items = list.as_array().cloned().unwrap_or_default();
    match items.iter_mut().find(|e| e["id"] == item["id"]) {
        Some(e) => *e = item,
        None => items.push(item),
    }
    Value::Array(items)
}

/// Opérations du cahier (`N2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Hypothesis,
    Proof,
    Trial,
    Measure,
    Decision,
}

/// `N2` : applique un formulaire au cahier. `form` donne les champs saisis (absents : vides).
pub fn apply(book: &Value, op: Operation, form: &HashMap<&str, String>, mut fresh: impl FnMut() -> String) -> Result<Value, &'static str> {
    let get = |k: &str| form.get(k).map(|s| s.trim().to_owned()).unwrap_or_default();
    let (id, on, hypothesis, title) = (get("id"), get("on"), get("hypothesis"), get("title"));
    let mut next = book.clone();
    match op {
        Operation::Hypothesis => {
            let old = find(&book["hypotheses"], &id);
            if !id.is_empty() && old.is_none() {
                return Err("Cette hypothèse n’est plus disponible.");
            }
            let id = old.map_or_else(&mut fresh, |o| o["id"].as_str().unwrap_or_default().to_owned());
            let item = json!({ "id": id, "title": title, "missing": get("missing"), "state": get("state") });
            next["hypotheses"] = upsert(&book["hypotheses"], item);
        }
        Operation::Proof => {
            let old = find(&book["proofs"], &id);
            if !id.is_empty() && old.is_none() {
                return Err("Cet élément n’est plus disponible.");
            }
            let item = json!({
                "id": old.map_or_else(&mut fresh, |o| o["id"].as_str().unwrap_or_default().to_owned()),
                "hypothesis": old.map_or(Value::from(hypothesis), |o| o["hypothesis"].clone()),
                "kind": get("kind"), "detail": get("detail"), "source": get("source"), "on": on, "note": get("note"),
            });
            next["proofs"] = upsert(&book["proofs"], item);
        }
        Operation::Trial => {
            let old = find(&book["trials"], &id);
            if !id.is_empty() && old.is_none() {
                return Err("Cet essai n’est plus disponible.");
            }
            if old.is_some_and(|o| o["observations"].as_array().is_some_and(|a| !a.is_empty())) {
                return Err(MEASURED);
            }
            let (stop, go) = (number(&get("stop")), number(&get("go")));
            let item = json!({
                "id": old.map_or_else(&mut fresh, |o| o["id"].as_str().unwrap_or_default().to_owned()),
                "hypothesis": old.map_or(Value::from(hypothesis), |o| o["hypothesis"].clone()),
                "title": title, "metric": get("metric"), "unit": get("unit"), "direction": get("direction"),
                "stop": if stop.is_finite() { num(stop) } else { Value::Null },
                "go": if go.is_finite() { num(go) } else { Value::Null },
                "observations": [],
            });
            if !thresholds_ok(&item) {
                return Err(BAD_THRESHOLDS);
            }
            next["trials"] = upsert(&book["trials"], item);
        }
        Operation::Measure => {
            let trial = find(&book["trials"], &id).ok_or("Cet essai n’est plus disponible.")?;
            let value = number(&get("value"));
            if !value.is_finite() || value.abs() > 1e9 {
                return Err(BAD_MEASURE);
            }
            let mut trial = trial.clone();
            let observation = json!({ "id": fresh(), "on": on, "value": num(value), "comment": get("comment") });
            if let Some(list) = trial["observations"].as_array_mut() {
                list.push(observation);
            }
            next["trials"] = upsert(&book["trials"], trial);
        }
        Operation::Decision => {
            let item = json!({ "id": fresh(), "hypothesis": hypothesis, "title": title, "reason": get("reason"), "next": get("next"), "on": on });
            if let Some(list) = next["decisions"].as_array_mut() {
                list.push(item);
            }
        }
    }
    if !valid(&next) {
        return Err(CHECK_FIELDS);
    }
    Ok(next)
}

/// `P2` : signal de la dernière mesure d’un essai.
pub fn signal(trial: &Value, last: Option<&Value>) -> &'static str {
    let Some(v) = last.and_then(|o| o["value"].as_f64()) else { return "wait" };
    let (stop, go) = (trial["stop"].as_f64().unwrap_or(0.), trial["go"].as_f64().unwrap_or(0.));
    if trial["direction"] == "higher" {
        if v >= go {
            return "go";
        }
        if v <= stop {
            return "stop";
        }
    } else {
        if v <= go {
            return "go";
        }
        if v >= stop {
            return "stop";
        }
    }
    "adjust"
}

/// `F2` : du plus récent au plus ancien (à date égale, le dernier ajouté d’abord).
pub fn newest_first(items: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = items.iter().rev().cloned().collect();
    out.sort_by(|a, b| b["on"].as_str().unwrap_or("").cmp(a["on"].as_str().unwrap_or("")));
    out
}

/// `L2` : nombre à la française, sans séparateur de milliers, suivi de l’unité.
pub fn amount(v: f64, unit: &str) -> String {
    let n = format!("{v}").replace('.', ",");
    if unit.is_empty() { n } else { format!("{n} {unit}") }
}

/// `R2` : texte sur une ligne, échappé pour le Markdown.
fn md(s: &str) -> String {
    let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    for c in one.chars() {
        if "\\`*_{}[]<>|".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// `z2` : bilan d’exploration en Markdown.
pub fn report(title: &str, book: &Value, on: &str, limits: &str, questions: &str) -> String {
    let empty = Vec::new();
    let arr = |v: &Value| v.as_array().unwrap_or(&empty).clone();
    let mut a: Vec<String> = vec![format!("# Bilan d’exploration — {}", md(title)), String::new(), on.to_owned(), String::new()];
    for h in arr(&book["hypotheses"]) {
        a.extend([
            format!("## {}", md(s(&h["title"]))),
            String::new(),
            format!("- État : {}", label(&STATES, s(&h["state"]))),
            format!("- À prouver : {}", md(s(&h["missing"]))),
            String::new(),
        ]);
        let proofs: Vec<Value> = arr(&book["proofs"]).into_iter().filter(|p| p["hypothesis"] == h["id"]).collect();
        for p in newest_first(&proofs) {
            let note = s(&p["note"]);
            a.push(format!(
                "- {} · {} · {} — {}{}",
                s(&p["on"]),
                label(&KINDS, s(&p["kind"])),
                md(s(&p["source"])),
                md(s(&p["detail"])),
                if note.is_empty() { String::new() } else { format!(" (note du coffre : {})", md(note)) }
            ));
        }
        for t in arr(&book["trials"]).into_iter().filter(|t| t["hypothesis"] == h["id"]) {
            let obs = newest_first(&arr(&t["observations"]));
            let unit = s(&t["unit"]);
            let higher = t["direction"] == "higher";
            a.extend([
                String::new(),
                format!("### {}", md(s(&t["title"]))),
                String::new(),
                format!("- Mesure : {}", md(s(&t["metric"]))),
                format!("- Seuil d’arrêt {}{}", if higher { "≤ " } else { "≥ " }, md(&amount(t["stop"].as_f64().unwrap_or(0.), unit))),
                format!("- Seuil de poursuite {}{}", if higher { "≥ " } else { "≤ " }, md(&amount(t["go"].as_f64().unwrap_or(0.), unit))),
                format!("- Signal actuel : {}", label(&SIGNALS, signal(&t, obs.first()))),
            ]);
            for o in &obs {
                let comment = s(&o["comment"]);
                a.push(format!(
                    "- {} · {}{}",
                    s(&o["on"]),
                    md(&amount(o["value"].as_f64().unwrap_or(0.), unit)),
                    if comment.is_empty() { String::new() } else { format!(" — {}", md(comment)) }
                ));
            }
        }
        a.push(String::new());
    }
    let decisions = arr(&book["decisions"]);
    if !decisions.is_empty() {
        a.extend(["## Décisions prises".to_owned(), String::new()]);
        for d in newest_first(&decisions) {
            let h = find(&book["hypotheses"], s(&d["hypothesis"]));
            let next = s(&d["next"]);
            a.push(format!(
                "- {} · {}{} — {}{}",
                s(&d["on"]),
                md(s(&d["title"])),
                h.map_or(String::new(), |h| format!(" · {}", md(s(&h["title"])))),
                md(s(&d["reason"])),
                if next.is_empty() { String::new() } else { format!(" · Suite : {}", md(next)) }
            ));
        }
        a.push(String::new());
    }
    if !limits.trim().is_empty() {
        a.extend(["## Limites observées".to_owned(), String::new(), md(limits), String::new()]);
    }
    if !questions.trim().is_empty() {
        a.extend(["## Questions à creuser".to_owned(), String::new(), md(questions), String::new()]);
    }
    a.join("\n")
}
