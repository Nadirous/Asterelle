//! « Prévisions du projet » (0.8.2, `fE` à `ME`) : carnet JSON gardé dans un bloc
//! ```` ```asterelle-forecast ```` de `Prévisions.md`. Hypothèses à trois valeurs, scénarios
//! (recettes, coûts, marge), jalons estimés en trois points avec dépendances et chemin critique,
//! risques notés sur 5 et décision par critères pondérés.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::portfolio::{cut, js_number};
use crate::study::valid_date;

pub const FILE: &str = "Prévisions.md";
pub const CONFIDENCE: [(&str, &str); 3] = [("low", "À vérifier"), ("medium", "Plausible"), ("high", "Bien établie")];
pub const SCENARIOS: [(&str, &str); 3] = [("optimistic", "Optimiste"), ("base", "Central"), ("cautious", "Prudent")];
pub const PARAMETERS: [(&str, &str); 5] =
    [("quantity", "Quantité"), ("price", "Prix unitaire"), ("unitCost", "Coût par unité"), ("fixed", "Frais fixes"), ("days", "Délai (jours)")];
pub const TABS: [(&str, &str); 5] =
    [("assumptions", "Hypothèses"), ("projection", "Scénarios"), ("tasks", "Délais et jalons"), ("risks", "Risques"), ("options", "Décision")];
pub const UNREADABLE: &str = "Le carnet de prévision est illisible. Le fichier du projet est conservé.";
pub const FULL: &str = "Le carnet contient déjà cent éléments de ce type.";

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-forecast[ \t]*\r?\n((?s:.*?))^`{3}[ \t]*$").unwrap());

pub fn path(folder: &str) -> String {
    format!("{folder}/{FILE}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Assumption {
    pub id: String,
    pub name: String,
    pub date: String,
    pub source: String,
    pub confidence: String,
    /// Optimiste, central, prudent.
    pub values: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Risk {
    pub id: String,
    pub name: String,
    pub probability: f64,
    pub impact: f64,
    pub consequence: String,
    pub response: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Milestone {
    pub id: String,
    pub name: String,
    pub best: f64,
    pub usual: f64,
    pub worst: f64,
    pub done: bool,
    pub deps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Criterion {
    pub id: String,
    pub name: String,
    pub weight: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub name: String,
    /// Notes sur 10, dans l’ordre des critères.
    pub scores: Vec<(String, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub assumptions: Vec<Assumption>,
    pub risks: Vec<Risk>,
    pub tasks: Vec<Milestone>,
    pub criteria: Vec<Criterion>,
    pub options: Vec<Choice>,
    /// Paramètre → identifiant d’hypothèse, dans l’ordre de `PARAMETERS`.
    pub projection: Vec<(String, String)>,
}

/// `vE` : texte coupé, vide pour une valeur non textuelle.
fn text(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str).map_or(String::new(), |s| cut(s.trim(), max))
}

fn id(v: Option<&Value>) -> String {
    text(v, 70)
}

/// `bE` : texte requis.
fn required(v: Option<&Value>, what: &str, max: usize) -> Result<String, String> {
    let t = text(v, max);
    if t.is_empty() { Err(format!("Renseigne {what}.")) } else { Ok(t) }
}

/// `xE` : nombre compris entre deux bornes.
fn number(v: Option<&Value>, min: f64, max: f64, what: &str) -> Result<f64, String> {
    let bad = || format!("Indique {what} entre {} et {}.", js(min), js(max));
    let v = match v {
        None | Some(Value::Null) => return Err(bad()),
        Some(Value::String(s)) if s.is_empty() => return Err(bad()),
        Some(v) => v,
    };
    let n = js_number(v);
    if !n.is_finite() || n < min || n > max { Err(bad()) } else { Ok(n) }
}

/// Nombre écrit comme JavaScript (`String(n)`).
pub fn js(n: f64) -> String {
    if n.fract() == 0. && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{n}") }
}

fn num(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

/// `SE`.
pub fn assumption(e: &Value) -> Result<Assumption, String> {
    let date = text(e.get("date"), 10);
    if !valid_date(&date) {
        return Err("Indique une date de référence valide.".into());
    }
    let id = id(e.get("id"));
    let name = required(e.get("name"), "le nom de l’hypothèse", 90)?;
    let source = required(e.get("source"), "la source ou le raisonnement", 400)?;
    let confidence = e.get("confidence").and_then(Value::as_str).filter(|c| CONFIDENCE.iter().any(|(k, _)| k == c)).unwrap_or("low").to_owned();
    let mut values = [0.; 3];
    for (i, (k, _)) in SCENARIOS.iter().enumerate() {
        values[i] = number(e.get("values").and_then(|v| v.get(k)), 0., 1e9, "une valeur")?;
    }
    Ok(Assumption { id, name, date, source, confidence, values })
}

/// `CE`.
pub fn risk(e: &Value) -> Result<Risk, String> {
    Ok(Risk {
        id: id(e.get("id")),
        name: required(e.get("name"), "le risque", 90)?,
        probability: number(e.get("probability"), 1., 5., "une probabilité")?,
        impact: number(e.get("impact"), 1., 5., "un impact")?,
        consequence: required(e.get("consequence"), "l’effet attendu", 350)?,
        response: required(e.get("response"), "l’action prévue", 350)?,
    })
}

/// `wE`.
pub fn milestone(e: &Value) -> Result<Milestone, String> {
    let best = number(e.get("best"), 0., 5e3, "une durée favorable")?;
    let usual = number(e.get("usual"), 0., 5e3, "une durée habituelle")?;
    let worst = number(e.get("worst"), 0., 5e3, "une durée défavorable")?;
    if best > usual || usual > worst {
        return Err("Respecte l’ordre des durées favorable, habituelle et défavorable.".into());
    }
    let mut deps: Vec<String> = Vec::new();
    for d in e.get("deps").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
        let d = id(Some(d));
        if !d.is_empty() && !deps.contains(&d) {
            deps.push(d);
        }
    }
    let done = matches!(e.get("done"), Some(Value::Bool(true))) || e.get("done").and_then(Value::as_str) == Some("on");
    Ok(Milestone { id: id(e.get("id")), name: required(e.get("name"), "le jalon", 90)?, best, usual, worst, done, deps })
}

/// `TE`.
pub fn criterion(e: &Value) -> Result<Criterion, String> {
    Ok(Criterion { id: id(e.get("id")), name: required(e.get("name"), "le nom du critère", 90)?, weight: number(e.get("weight"), 1., 100., "un poids")? })
}

/// `EE` : notes gardées pour les critères connus, dans leur ordre.
pub fn choice(e: &Value, criteria: &[Criterion]) -> Result<Choice, String> {
    let id = id(e.get("id"));
    let name = required(e.get("name"), "le nom de l’option", 90)?;
    let mut scores = Vec::new();
    for c in criteria {
        match e.get("scores").and_then(|s| s.get(&c.id)) {
            None | Some(Value::Null) => {}
            Some(Value::String(s)) if s.is_empty() => {}
            v => scores.push((c.id.clone(), number(v, 0., 10., "une note")?)),
        }
    }
    Ok(Choice { id, name, scores })
}

fn list<T>(e: &Value, key: &str, f: impl Fn(&Value) -> Result<T, String>) -> Result<Vec<T>, String> {
    e[key].as_array().map(Vec::as_slice).unwrap_or_default().iter().map(f).collect()
}

/// `AE` : carnet validé.
pub fn validate(e: &Value) -> Result<Book, String> {
    let lists = ["assumptions", "risks", "tasks", "criteria", "options"];
    if e.get("version") != Some(&json!(1)) || lists.iter().any(|k| e.get(*k).and_then(Value::as_array).is_none_or(|a| a.len() > 100)) {
        return Err("Prévision illisible.".into());
    }
    let criteria = list(e, "criteria", criterion)?;
    let book = Book {
        assumptions: list(e, "assumptions", assumption)?,
        risks: list(e, "risks", risk)?,
        tasks: list(e, "tasks", milestone)?,
        options: list(e, "options", |o| choice(o, &criteria))?,
        criteria,
        projection: PARAMETERS.iter().map(|(k, _)| ((*k).to_owned(), id(e.get("projection").and_then(|p| p.get(*k))))).filter(|(_, v)| !v.is_empty()).collect(),
    };
    let ids: [Vec<&str>; 5] = [
        book.assumptions.iter().map(|x| x.id.as_str()).collect(),
        book.risks.iter().map(|x| x.id.as_str()).collect(),
        book.tasks.iter().map(|x| x.id.as_str()).collect(),
        book.criteria.iter().map(|x| x.id.as_str()).collect(),
        book.options.iter().map(|x| x.id.as_str()).collect(),
    ];
    for list in ids {
        if list.iter().any(|i| i.is_empty()) || list.iter().collect::<HashSet<_>>().len() != list.len() {
            return Err("Le carnet contient des identifiants en double.".into());
        }
    }
    schedule(&book.tasks, None)?;
    Ok(book)
}

impl Book {
    pub fn to_json(&self) -> Value {
        let values = |v: &[f64; 3]| Value::Object(SCENARIOS.iter().zip(v).map(|((k, _), n)| ((*k).to_owned(), num(*n))).collect());
        json!({
            "version": 1,
            "assumptions": self.assumptions.iter().map(|a| json!({"id": a.id, "name": a.name, "date": a.date, "source": a.source, "confidence": a.confidence, "values": values(&a.values)})).collect::<Vec<_>>(),
            "risks": self.risks.iter().map(|r| json!({"id": r.id, "name": r.name, "probability": num(r.probability), "impact": num(r.impact), "consequence": r.consequence, "response": r.response})).collect::<Vec<_>>(),
            "tasks": self.tasks.iter().map(|t| json!({"id": t.id, "name": t.name, "best": num(t.best), "usual": num(t.usual), "worst": num(t.worst), "done": t.done, "deps": t.deps})).collect::<Vec<_>>(),
            "criteria": self.criteria.iter().map(|c| json!({"id": c.id, "name": c.name, "weight": num(c.weight)})).collect::<Vec<_>>(),
            "options": self.options.iter().map(|o| json!({"id": o.id, "name": o.name, "scores": Value::Object(o.scores.iter().map(|(k, n)| (k.clone(), num(*n))).collect::<Map<_, _>>())})).collect::<Vec<_>>(),
            "projection": Value::Object(self.projection.iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
        })
    }

    pub fn assumption(&self, id: &str) -> Option<&Assumption> {
        self.assumptions.iter().find(|a| a.id == id)
    }
}

/// `jE` : carnet de la note, vide sans bloc.
pub fn read(text: &str) -> Result<Book, String> {
    let Some(c) = BLOCK.captures(text) else { return Ok(Book::default()) };
    serde_json::from_str::<Value>(&c[1]).ok().and_then(|v| validate(&v).ok()).ok_or_else(|| UNREADABLE.to_owned())
}

/// `ME` : remplace le bloc ou l’ajoute en fin de note, fins de ligne gardées.
pub fn write(text: &str, book: &Book) -> Result<String, String> {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let checked = validate(&book.to_json())?;
    let block = ["```asterelle-forecast", &checked.to_json().to_string(), "```"].join(nl);
    Ok(match BLOCK.find(text) {
        Some(m) => format!("{}{block}{}", &text[..m.start()], &text[m.end()..]),
        None => format!("{text}{}{block}{nl}", if text.ends_with(nl) { nl.to_owned() } else { format!("{nl}{nl}") }),
    })
}

/// Résultat d’un scénario (`DE`).
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub id: &'static str,
    pub label: &'static str,
    pub quantity: f64,
    pub days: f64,
    pub revenue: f64,
    pub expense: f64,
    pub margin: f64,
}

pub fn scenarios(book: &Book) -> Vec<Outcome> {
    let picked: Option<Vec<&Assumption>> =
        PARAMETERS.iter().map(|(k, _)| book.projection.iter().find(|(p, _)| p == k).and_then(|(_, id)| book.assumption(id))).collect();
    let Some(picked) = picked else { return Vec::new() };
    SCENARIOS
        .iter()
        .enumerate()
        .map(|(i, (id, label))| {
            let [q, p, u, f, d] = [0, 1, 2, 3, 4].map(|k| picked[k].values[i]);
            let (revenue, expense) = (q * p, f + q * u);
            Outcome { id, label, quantity: q, days: d, revenue, expense, margin: revenue - expense }
        })
        .collect()
}

/// `OE` : note pondérée sur 10 de chaque option, la meilleure en premier.
pub fn ratings(book: &Book) -> Vec<(&Choice, Option<f64>)> {
    let total: f64 = book.criteria.iter().map(|c| c.weight).sum();
    let mut out: Vec<(&Choice, Option<f64>)> = book
        .options
        .iter()
        .map(|o| {
            let score = |id: &str| o.scores.iter().find(|(k, _)| k == id).map(|(_, n)| *n);
            let complete = total != 0. && book.criteria.iter().all(|c| score(&c.id).is_some());
            (o, complete.then(|| book.criteria.iter().map(|c| c.weight * score(&c.id).unwrap_or(0.)).sum::<f64>() / total))
        })
        .collect();
    out.sort_by(|a, b| b.1.unwrap_or(-1.).total_cmp(&a.1.unwrap_or(-1.)).then_with(|| collate(&a.0.name, &b.0.name)));
    out
}

fn collate(a: &str, b: &str) -> std::cmp::Ordering {
    use unicode_normalization::UnicodeNormalization;
    let fold = |s: &str| s.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase();
    fold(a).cmp(&fold(b)).then_with(|| a.cmp(b))
}

/// Jalon placé dans le temps (`kE`).
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub task: Milestone,
    pub length: f64,
    pub start: f64,
    pub end: f64,
    pub critical: bool,
}

/// `kE` : durée PERT, début au plus tôt, fin du projet et chemin critique ; `delay` ajoute
/// des jours à un jalon.
pub fn schedule(tasks: &[Milestone], delay: Option<(&str, f64)>) -> Result<(f64, Vec<Planned>), String> {
    let by_id: HashMap<&str, &Milestone> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut rows: Vec<Planned> = Vec::new();
    let mut done: HashMap<String, usize> = HashMap::new();
    fn visit(
        t: &Milestone,
        by_id: &HashMap<&str, &Milestone>,
        delay: Option<(&str, f64)>,
        open: &mut HashSet<String>,
        done: &mut HashMap<String, usize>,
        rows: &mut Vec<Planned>,
    ) -> Result<f64, String> {
        if open.contains(&t.id) {
            return Err("Ces dépendances forment une boucle. Choisis des étapes antérieures.".into());
        }
        if let Some(&i) = done.get(&t.id) {
            return Ok(rows[i].end);
        }
        open.insert(t.id.clone());
        let mut start: f64 = 0.;
        for d in &t.deps {
            let dep = by_id.get(d.as_str()).ok_or("Un jalon dépend d’une étape absente.")?;
            start = start.max(visit(dep, by_id, delay, open, done, rows)?);
        }
        let extra = delay.filter(|(id, _)| *id == t.id).map_or(0., |(_, d)| d);
        let length = (t.best + 4. * t.usual + t.worst) / 6. + extra;
        open.remove(&t.id);
        done.insert(t.id.clone(), rows.len());
        rows.push(Planned { task: t.clone(), length, start, end: start + length, critical: false });
        Ok(start + length)
    }
    let mut open = HashSet::new();
    for t in tasks {
        visit(t, &by_id, delay, &mut open, &mut done, &mut rows)?;
    }
    let end = rows.iter().map(|r| r.end).fold(0., f64::max);
    let mut next: HashMap<&str, Vec<&str>> = HashMap::new();
    for r in &rows {
        for d in &r.task.deps {
            next.entry(d.as_str()).or_default().push(r.task.id.as_str());
        }
    }
    let mut latest: HashMap<String, f64> = HashMap::new();
    for r in rows.iter().rev() {
        let after = next.get(r.task.id.as_str()).map_or(end, |n| n.iter().map(|id| latest[*id]).fold(f64::INFINITY, f64::min));
        latest.insert(r.task.id.clone(), after - r.length);
    }
    let marks: Vec<bool> = rows.iter().map(|r| (latest[&r.task.id] - r.start).abs() < 1e-8).collect();
    for (r, c) in rows.iter_mut().zip(marks) {
        r.critical = c;
    }
    Ok((end, rows))
}

/// `FE` : « 1 234,5 » (2 décimales au plus, espace insécable fine comme `Intl` en français).
pub fn fr(n: f64) -> String {
    let rounded = (n * 100.).round() / 100.;
    let neg = rounded < 0.;
    let abs = rounded.abs();
    let int = abs.trunc() as u64;
    let mut frac = format!("{:.2}", abs.fract());
    frac = frac.trim_start_matches('0').trim_end_matches('0').trim_end_matches('.').to_owned();
    let digits = int.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('\u{202f}');
        }
        grouped.push(c);
    }
    format!("{}{grouped}{}", if neg { "-" } else { "" }, frac.replace('.', ","))
}

/// `IE` : « 1 234,5 € ».
pub fn euros(n: f64) -> String {
    format!("{}\u{a0}€", fr(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_like_intl_fr() {
        assert_eq!(fr(1234.5), "1\u{202f}234,5");
        assert_eq!(fr(-256.), "-256");
        assert_eq!(fr(1.16666), "1,17");
        assert_eq!(euros(15000.), "15\u{202f}000\u{a0}€");
        assert_eq!(js(1e9), "1000000000");
    }
}
