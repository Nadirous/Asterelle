//! « Portefeuille de projets » d’un projet Organisation : le carnet `asterelle-portfolio` de la
//! 0.8.2 (`Portefeuille.md`) avec projets suivis par objectif, charge par semaine, dépendances
//! entre projets et modèles de rôles.
//!
//! Comme la 0.8.2, le portefeuille est normalisé à la lecture (`Qg`) : il est réécrit sous sa
//! forme propre.

use std::collections::HashSet;
use std::sync::LazyLock;

use asterelle_core::date::days_from_civil;
use regex::Regex;
use serde_json::{Value, json};

use crate::drawing::num;
use crate::study::{add_days, valid_date};

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-portfolio[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static CONTROL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[<>:"|?*\\/\p{Cc}]"#).expect("contrôle"));

pub const UNREADABLE: &str = "Le contenu du portefeuille est illisible.";
pub const BAD_ITEM: &str = "Choisis un projet, un objectif, une période et des heures par semaine.";
pub const TAKEN: &str = "Ce projet est déjà dans le portefeuille.";
pub const SAME: &str = "Choisis deux projets distincts.";
pub const EDGE_TAKEN: &str = "Cette dépendance existe déjà.";
pub const LOOP: &str = "Ce lien créerait une boucle entre les projets.";
pub const BAD_ROLES: &str = "Écris un rôle et une personne par ligne, séparés par |.";
pub const SHEET_TAKEN: &str = "Ce modèle est déjà dans ce projet.";

/// États d’un projet suivi (`u_`).
pub const STATES: [(&str, &str); 3] = [("planned", "Prévu"), ("active", "En cours"), ("done", "Terminé")];
/// Vues du portefeuille (`l_`).
pub const TABS: [(&str, &str); 4] = [("goals", "Par objectif"), ("capacity", "Capacité par semaine"), ("edges", "Dépendances"), ("roles", "Modèles de rôles")];

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub path: String,
    pub goal: String,
    pub start: String,
    pub end: String,
    pub effort: f64,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub before: String,
    pub after: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Role {
    pub role: String,
    pub person: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub roles: Vec<Role>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub items: Vec<Item>,
    pub edges: Vec<Edge>,
    pub roles: Vec<Template>,
    pub capacity: f64,
}

impl Default for Book {
    fn default() -> Self {
        Book { items: Vec::new(), edges: Vec::new(), roles: Vec::new(), capacity: 35. }
    }
}

/// `Ug` : la note du portefeuille dans le dossier du projet.
pub fn book_path(project_folder: &str) -> String {
    format!("{project_folder}/Portefeuille.md")
}

/// `Wg` : texte nettoyé (`String(e ?? '')`).
pub(crate) fn plain(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { plain(x) }).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// Coupe à `max` unités UTF-16, comme `slice` en JavaScript.
pub(crate) fn cut(s: &str, max: usize) -> String {
    let mut n = 0;
    let mut out = String::new();
    for c in s.chars() {
        n += c.len_utf16();
        if n > max {
            break;
        }
        out.push(c);
    }
    out
}

/// `Gg` : texte nettoyé et coupé.
fn short(v: &Value, max: usize) -> String {
    cut(&plain(v), max)
}

/// `qg` : date valide ou vide.
fn date(v: &Value) -> String {
    v.as_str().filter(|s| valid_date(s)).unwrap_or("").to_owned()
}

/// `Jg` : chemin d’une fiche de projet.
pub fn project_path(s: &str) -> bool {
    s.starts_with("Projets/") && s.ends_with(".md") && s.encode_utf16().count() <= 600
}

fn path_of(v: &Value) -> Option<String> {
    v.as_str().filter(|s| project_path(s)).map(str::to_owned)
}

/// `Number(e)` de JavaScript, `NaN` pour ce qui ne se lit pas.
pub(crate) fn js_number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => text_number(s),
        _ => f64::NAN,
    }
}

fn text_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.;
    }
    match t {
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ if t.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) => t.parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// `Yg` : nombre borné entre 0 et `max`, arrondi au dixième (`NaN` et 0 donnent 0).
fn tenth(n: f64, max: f64) -> f64 {
    let n = if n.is_nan() { 0. } else { n };
    (n.clamp(0., max) * 10.).round() / 10.
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| &a[..a.len().min(300)])
}

/// `i_` : rôles gardés (24 au plus).
fn roles_of(v: &Value) -> Vec<Role> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter(|r| !short(&r["role"], 180).is_empty() && !short(&r["person"], 180).is_empty())
                .take(24)
                .map(|r| Role { role: short(&r["role"], 180), person: short(&r["person"], 180), detail: short(&r["detail"], 400) })
                .collect()
        })
        .unwrap_or_default()
}

/// `Qg` : portefeuille normalisé.
pub fn normalize(v: &Value) -> Book {
    let items = list(&v["items"])
        .iter()
        .filter_map(|e| {
            let path = path_of(&e["path"])?;
            let state = e["state"].as_str().filter(|s| STATES.iter().any(|(k, _)| k == s)).unwrap_or("planned").to_owned();
            Some(Item {
                path,
                goal: short(&e["goal"], 180),
                start: date(&e["start"]),
                end: date(&e["end"]),
                effort: tenth(js_number(&e["effort"]), 140.),
                state,
            })
        })
        .collect();
    let edges = list(&v["edges"])
        .iter()
        .filter_map(|e| {
            let (before, after) = (path_of(&e["before"])?, path_of(&e["after"])?);
            (before != after).then(|| Edge { before, after, reason: short(&e["reason"], 420) })
        })
        .collect();
    let roles = list(&v["roles"])
        .iter()
        .filter(|e| e["id"].is_string() && !short(&e["name"], 180).is_empty())
        .map(|e| Template { id: e["id"].as_str().unwrap_or_default().to_owned(), name: short(&e["name"], 180), roles: roles_of(&e["roles"]) })
        .collect();
    let capacity = match &v["capacity"] {
        Value::Null => 35.,
        c => tenth(js_number(c), 280.),
    };
    Book { items, edges, roles, capacity }
}

impl Book {
    /// `$g` : lecture de la note ; vide sans bloc.
    pub fn parse(text: &str) -> Result<Book, &'static str> {
        let Some(c) = BLOCK.captures(text) else { return Ok(Book::default()) };
        let v: Value = serde_json::from_str(c.get(1).map_or("", |m| m.as_str())).map_err(|_| UNREADABLE)?;
        Ok(normalize(&v))
    }

    pub fn to_json(&self) -> Value {
        json!({
            "version": 1,
            "items": self.items.iter().map(|i| json!({ "path": i.path, "goal": i.goal, "start": i.start, "end": i.end, "effort": num(i.effort), "state": i.state })).collect::<Vec<_>>(),
            "edges": self.edges.iter().map(|e| json!({ "before": e.before, "after": e.after, "reason": e.reason })).collect::<Vec<_>>(),
            "roles": self.roles.iter().map(|t| json!({
                "id": t.id, "name": t.name,
                "roles": t.roles.iter().map(|r| json!({ "role": r.role, "person": r.person, "detail": r.detail })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "capacity": num(self.capacity),
        })
    }

    /// `e_` : écrit le portefeuille dans la note.
    pub fn write_into(&self, text: &str) -> String {
        let block = format!("```asterelle-portfolio\n{}\n```", normalize(&self.to_json()).to_json());
        match BLOCK.find(text) {
            Some(m) => format!("{}{block}{}", &text[..m.start()], &text[m.end()..]),
            None => format!("{}\n\n{block}\n", text.trim_end()),
        }
    }

    /// Ajoute ou remplace le projet suivi `old` (« Enregistrer le projet »).
    pub fn save_item(&mut self, old: Option<&str>, item: Item) -> Result<(), &'static str> {
        let rest: Vec<Item> = self.items.iter().filter(|e| Some(e.path.as_str()) != old).cloned().collect();
        if rest.iter().any(|e| e.path == item.path) {
            return Err(TAKEN);
        }
        self.items = rest;
        self.items.push(item);
        Ok(())
    }

    /// `n_` : relie deux projets, sans doublon ni boucle.
    pub fn add_edge(&mut self, before: &str, after: &str, reason: &str) -> Result<(), &'static str> {
        if !project_path(before) || !project_path(after) || before == after {
            return Err(SAME);
        }
        if self.edges.iter().any(|e| e.before == before && e.after == after) {
            return Err(EDGE_TAKEN);
        }
        let mut stack = vec![after.to_owned()];
        let mut seen = HashSet::new();
        while let Some(n) = stack.pop() {
            if n == before {
                return Err(LOOP);
            }
            if seen.insert(n.clone()) {
                stack.extend(self.edges.iter().filter(|e| e.before == n).map(|e| e.after.clone()));
            }
        }
        self.edges.push(Edge { before: before.into(), after: after.into(), reason: cut(reason.trim(), 420) });
        Ok(())
    }

    /// Ajoute ou remplace un modèle de rôles.
    pub fn save_template(&mut self, template: Template) {
        match self.roles.iter_mut().find(|t| t.id == template.id) {
            Some(t) => *t = template,
            None => self.roles.push(template),
        }
    }
}

/// `t_` : projet suivi saisi dans le formulaire.
pub fn item(path: &str, goal: &str, start: &str, end: &str, effort: &str, state: &str) -> Result<Item, &'static str> {
    let (path, goal) = (path.trim().to_owned(), cut(goal.trim(), 180));
    let (start, end) = (date(&Value::from(start)), date(&Value::from(end)));
    let effort = tenth(text_number(effort), 140.);
    if !project_path(&path) || goal.is_empty() || start.is_empty() || end.is_empty() || end < start || effort == 0. {
        return Err(BAD_ITEM);
    }
    Ok(Item { path, goal, start, end, effort, state: state.to_owned() })
}

/// `Number(capacity)` du formulaire de capacité, normalisé comme à l’écriture.
pub fn capacity(text: &str) -> f64 {
    tenth(text_number(text), 280.)
}

/// `Xg` : lundi de la semaine d’une date.
pub fn monday(day: &str) -> String {
    let (y, m, d) = (day[..4].parse::<i64>().unwrap_or(1970), day[5..7].parse::<u32>().unwrap_or(1), day[8..].parse::<i64>().unwrap_or(1));
    let weekday = (days_from_civil(y, m, d) + 3).rem_euclid(7);
    add_days(day, -weekday)
}

/// Une semaine de charge (`r_`).
#[derive(Clone, Debug, PartialEq)]
pub struct Week {
    pub day: String,
    pub last: String,
    pub active: Vec<Item>,
    pub sum: f64,
    pub extra: f64,
}

/// `r_` : `n` semaines de charge à partir de la semaine de `day`.
pub fn weeks(book: &Book, day: &str, n: usize) -> Vec<Week> {
    let first = monday(day);
    (0..n)
        .map(|k| {
            let day = add_days(&first, 7 * k as i64);
            let last = add_days(&day, 6);
            let active: Vec<Item> = book
                .items
                .iter()
                .filter(|e| e.state != "done" && !e.start.is_empty() && !e.end.is_empty() && e.start <= last && e.end >= day)
                .cloned()
                .collect();
            let sum = (active.iter().map(|e| e.effort).sum::<f64>() * 10.).round() / 10.;
            let extra = (((sum - book.capacity) * 10.).round() / 10.).max(0.);
            Week { day, last, active, sum, extra }
        })
        .collect()
}

/// `a_` : modèle de rôles saisi, une ligne « Rôle | Personne | Mission » par rôle.
pub fn template(name: &str, lines: &str, id: &str) -> Result<Template, &'static str> {
    let name = cut(name.trim(), 180);
    let rows: Vec<&str> = lines.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect();
    let raw: Vec<Value> = rows
        .iter()
        .map(|l| {
            let mut parts = l.split('|');
            let role = parts.next().map_or(Value::Null, Value::from);
            let person = parts.next().map_or(Value::Null, Value::from);
            let detail = parts.collect::<Vec<_>>().join("|");
            json!({ "role": role, "person": person, "detail": detail })
        })
        .collect();
    let roles = roles_of(&Value::Array(raw));
    if name.is_empty() || roles.is_empty() || roles.len() != rows.len() {
        return Err(BAD_ROLES);
    }
    Ok(Template { id: id.to_owned(), name, roles })
}

/// Texte d’un modèle pour le formulaire (`[role, person, detail].join(' | ')`).
pub fn template_lines(t: &Template) -> String {
    t.roles.iter().map(|r| format!("{} | {} | {}", r.role, r.person, r.detail)).collect::<Vec<_>>().join("\n")
}

/// `o_` : texte sur une ligne, sans balisage Markdown.
fn bare(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !"<>`*_\\".contains(*c)).collect()
}

/// `s_` : fiche « Rôles du projet » créée dans un projet.
pub fn sheet(t: &Template) -> String {
    let mut lines = vec!["# Rôles du projet".to_owned(), String::new(), format!("Modèle · {}", bare(&t.name)), String::new()];
    for r in &t.roles {
        let detail = if r.detail.is_empty() { String::new() } else { format!(" · {}", bare(&r.detail)) };
        lines.push(format!("- **{}** · {}{detail}", bare(&r.role), bare(&r.person)));
    }
    lines.push(String::new());
    lines.join("\n")
}

/// Chemin de la fiche de rôles dans le dossier du projet destinataire.
pub fn sheet_path(target_folder: &str, name: &str) -> String {
    let clean = CONTROL.replace_all(name, "-");
    let clean = clean.trim_start_matches('.').trim_end_matches(['.', ' ']);
    let clean = if clean.is_empty() { "Modèle" } else { clean };
    format!("{target_folder}/Rôles du projet - {clean}.md")
}

/// `c_` : « 3 mars », « 15 janv. ».
pub fn day_month(day: &str) -> String {
    const MONTHS: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    let m = day.get(5..7).and_then(|m| m.parse::<usize>().ok()).unwrap_or(1).clamp(1, 12);
    let d = day.get(8..10).and_then(|d| d.parse::<u32>().ok()).unwrap_or(1);
    format!("{d} {}", MONTHS[m - 1])
}

/// Heures à la française (« 2,5 »).
pub fn hours(v: f64) -> String {
    format!("{v}").replace('.', ",")
}
