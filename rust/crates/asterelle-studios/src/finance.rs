//! « Banque et administration » du budget, porté de la 0.8.2 (`q3`, `K3`,
//! `J3`, `Y3`, `X3`, `Z3`, `Q3`, `$3`).
//!
//! Les fiches vivent dans la clé `finance` du carnet `asterelle-budget`.
//! Elles restent des objets JSON : une clé inconnue d’une transaction est
//! gardée à sa place, comme le fait la 0.8.2 avec `{...e}`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::budget::{self, Entry};
use crate::drawing::num;
use crate::layout::{js, round};

/// Onglets, dans l’ordre de la 0.8.2 (`e6`).
pub const TABS: [(&str, &str); 8] = [
    ("reserve", "Réserve annuelle"),
    ("fx", "Plusieurs monnaies"),
    ("bank", "Relevés de compte"),
    ("deadlines", "Échéances administratives"),
    ("cases", "Dossiers à compléter"),
    ("clauses", "Clauses internes"),
    ("contracts", "Résumé des contrats"),
    ("profiles", "Coordonnées d’activité"),
];

/// Fiches administratives (`H3`) : rubrique, titre, bouton d’ajout, champs.
pub struct Sheet {
    pub kind: &'static str,
    pub add: &'static str,
    pub fields: &'static [(&'static str, &'static str)],
}

pub const SHEETS: [Sheet; 5] = [
    Sheet {
        kind: "deadlines",
        add: "Ajouter une échéance",
        fields: &[("title", "Formalité ou renouvellement"), ("day", "Date limite"), ("owner", "Responsable"), ("status", "État"), ("source", "Référence ou document")],
    },
    Sheet {
        kind: "cases",
        add: "Préparer un dossier",
        fields: &[
            ("title", "Nom du dossier"),
            ("day", "Date à respecter"),
            ("owner", "Responsable"),
            ("pieces", "Pièces attendues, une par ligne"),
            ("source", "Référence ou document"),
        ],
    },
    Sheet {
        kind: "clauses",
        add: "Garder une clause",
        fields: &[
            ("title", "Nom de la clause"),
            ("body", "Texte validé"),
            ("approved", "Validée par"),
            ("day", "Date de validation"),
            ("source", "Documents auxquels elle s’applique"),
        ],
    },
    Sheet {
        kind: "contracts",
        add: "Résumer un contrat",
        fields: &[
            ("title", "Nom du contrat"),
            ("parties", "Parties au contrat"),
            ("day", "Date de début"),
            ("end", "Date de fin"),
            ("body", "Engagements et échéances clés"),
            ("source", "Fichier original ou lien"),
        ],
    },
    Sheet {
        kind: "profiles",
        add: "Ajouter un profil de coordonnées",
        fields: &[
            ("title", "Nom ou raison sociale"),
            ("address", "Adresse de facturation"),
            ("email", "Courriel"),
            ("phone", "Téléphone"),
            ("registration", "Identifiant d’activité"),
        ],
    },
];

/// États d’une échéance (`t6`).
pub const STATES: [(&str, &str); 3] = [("todo", "À faire"), ("going", "En cours"), ("done", "Terminé")];
/// Séparateurs proposés à l’import.
pub const DELIMITERS: [(&str, &str); 4] = [("auto", "Détecter automatiquement"), ("semicolon", "Point-virgule"), ("comma", "Virgule"), ("tab", "Tabulation")];

const LIMIT: i64 = 9_999_999_999;
const LONG: [&str; 5] = ["body", "pieces", "source", "address", "parties"];
const AMOUNT: &str = "Saisis un montant avec deux décimales au maximum.";
const MATCH: &str = "Les mouvements choisis doivent expliquer le montant exact.";

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").unwrap());
static MONEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([+-]?)(\d{1,8})(?:[,.](\d{1,2}))?$").unwrap());
static FR_DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d\d)[/.](\d\d)[/.](\d{4})$").unwrap());
static EMAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").unwrap());

pub fn sheet(kind: &str) -> Option<&'static Sheet> {
    SHEETS.iter().find(|s| s.kind == kind)
}

pub fn tab_title(kind: &str) -> &'static str {
    TABS.iter().find(|t| t.0 == kind).map_or("", |t| t.1)
}

/// Bouton d’ajout de la rubrique (`paint`).
pub fn add_label(kind: &str) -> &'static str {
    match kind {
        "reserve" => "Préparer une réserve",
        "fx" => "Ajouter un montant en devise",
        "bank" => "Importer des transactions",
        k => sheet(k).map_or("", |s| s.add),
    }
}

pub fn state_label(s: &str) -> &'static str {
    STATES.iter().find(|x| x.0 == s).map_or("", |x| x.1)
}

/// `String(e ?? '')` de JavaScript.
pub fn js_string(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.as_i64().map_or_else(|| js(n.as_f64().unwrap_or(0.)), |i| i.to_string()),
        Some(Value::Array(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { js_string(Some(x)) }).collect::<Vec<_>>().join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// `F3` : texte nettoyé, coupé à `n` unités UTF-16.
pub fn clip(v: Option<&Value>, n: usize) -> String {
    cut(js_string(v).trim(), n)
}

fn cut(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for ch in s.chars() {
        used += ch.len_utf16();
        if used > n {
            break;
        }
        out.push(ch);
    }
    // `slice` peut couper une paire : la 0.8.2 garderait une moitié isolée, ici on s’arrête avant.
    out
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        _ => true,
    }
}

/// `I3` : entier sûr d’au plus 10 chiffres.
fn safe(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    let n = match v.as_i64() {
        Some(n) => n,
        None => {
            let f = v.as_f64()?;
            if !(f.is_finite() && f.fract() == 0.) {
                return None;
            }
            f as i64
        }
    };
    (n.abs() <= LIMIT).then_some(n)
}

fn id_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| ID.is_match(s))
}

fn month_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(budget::month_ok)
}

fn day_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(budget::date_ok)
}

/// `U3` : montant tapé, en centimes.
pub fn amount(input: &str, signed: bool) -> Result<i64, String> {
    let s: String = cut(input.trim(), 40).chars().filter(|c| !matches!(c, ' ' | '\u{202f}' | '\u{a0}')).collect();
    let c = MONEY.captures(&s).ok_or(AMOUNT)?;
    if !signed && &c[1] == "-" {
        return Err(AMOUNT.into());
    }
    let cents = c.get(3).map_or(0, |m| format!("{:0<2}", m.as_str()).parse::<i64>().unwrap_or(0));
    let n = c[2].parse::<i64>().unwrap_or(0) * 100 + cents;
    Ok(if &c[1] == "-" { -n } else { n })
}

/// `W3` : date `AAAA-MM-JJ` ou `JJ/MM/AAAA`.
pub fn date(input: &str) -> Result<String, String> {
    let t = cut(input.trim(), 40);
    let r = match FR_DATE.captures(&t) {
        Some(c) => format!("{}-{}-{}", &c[3], &c[2], &c[1]),
        None => t,
    };
    if budget::date_ok(&r) { Ok(r) } else { Err("La date doit être au format AAAA-MM-JJ ou JJ/MM/AAAA.".into()) }
}

/// `G3` : une pièce par ligne, 60 au plus.
pub fn pieces(text: &str) -> Vec<String> {
    cut(text.trim(), 3500).split('\n').map(str::trim).filter(|s| !s.is_empty()).take(60).map(str::to_owned).collect()
}

/// `K3` : fiche administrative validée.
pub fn card(kind: &str, input: &Map<String, Value>, id: &str) -> Result<Value, String> {
    let sheet = sheet(kind).filter(|_| ID.is_match(id)).ok_or("Cette fiche n’est plus disponible.")?;
    let mut out = Map::new();
    out.insert("id".into(), id.into());
    for (key, label) in sheet.fields {
        let r = clip(input.get(*key), if LONG.contains(key) { 3500 } else { 220 });
        if r.is_empty() {
            return Err(format!("Renseigne « {label} »."));
        }
        if matches!(*key, "day" | "end") && !budget::date_ok(&r) {
            return Err(format!("Vérifie « {label} »."));
        }
        if *key == "email" && !EMAIL.is_match(&r) {
            return Err("Vérifie le courriel.".into());
        }
        if *key == "status" && !STATES.iter().any(|s| s.0 == r) {
            return Err("Choisis l’état.".into());
        }
        out.insert((*key).into(), r.into());
    }
    if kind == "contracts" && out["end"].as_str() < out["day"].as_str() {
        return Err("La fin doit suivre le début.".into());
    }
    if kind == "cases" {
        let list = pieces(out["pieces"].as_str().unwrap_or(""));
        let done: Vec<Value> = match input.get("done") {
            Some(Value::Array(a)) => a.iter().filter(|d| d.as_str().is_some_and(|d| list.iter().any(|p| p == d))).take(60).cloned().collect(),
            _ => vec![],
        };
        out.insert("done".into(), Value::Array(done));
    }
    Ok(Value::Object(out))
}

fn listed<'a>(e: Option<&'a Value>, key: &str, limit: usize) -> impl Iterator<Item = &'a Value> {
    e.and_then(|e| e.get(key)).and_then(Value::as_array).map_or(&[][..], |a| &a[..a.len().min(limit)]).iter()
}

/// `q3` : relit la partie `finance`, fiche par fiche, en écartant ce qui ne tient pas.
pub fn normalize(e: Option<&Value>) -> Value {
    let mut out = Map::new();
    let reserve: Vec<Value> = listed(e, "reserve", 300)
        .filter(|x| {
            let (amount, saved) = (safe(x.get("amount")), safe(x.get("saved")));
            id_ok(x.get("id"))
                && truthy(x.get("title"))
                && amount.zip(saved).is_some_and(|(a, s)| a > 0 && s >= 0 && s <= a)
                && month_ok(x.get("start"))
                && month_ok(x.get("end"))
                && x["start"].as_str() <= x["end"].as_str()
        })
        .cloned()
        .collect();
    out.insert("reserve".into(), Value::Array(reserve));
    let fx: Vec<Value> = listed(e, "fx", 300)
        .filter(|x| {
            id_ok(x.get("id"))
                && truthy(x.get("title"))
                && x.get("currency").and_then(Value::as_str).is_some_and(|c| budget::CURRENCIES.iter().any(|k| k.0 == c))
                && safe(x.get("amount")).is_some()
                && day_ok(x.get("day"))
                && x.get("rate").and_then(Value::as_f64).is_some_and(|r| r.is_finite() && (1e-6..=1e4).contains(&r))
        })
        .cloned()
        .collect();
    out.insert("fx".into(), Value::Array(fx));
    let bank: Vec<Value> = listed(e, "bank", 2000)
        .filter(|x| id_ok(x.get("id")) && truthy(x.get("title")) && day_ok(x.get("day")) && safe(x.get("amount")).is_some_and(|a| a != 0))
        .map(|x| {
            let mut m = x.as_object().cloned().unwrap_or_default();
            let links: Vec<Value> = match x.get("links") {
                Some(Value::Array(a)) => a.iter().filter(|l| id_ok(Some(l))).take(70).cloned().collect(),
                _ => vec![],
            };
            let parts: Vec<Value> = match x.get("parts") {
                Some(Value::Array(a)) => {
                    a.iter().filter(|p| truthy(p.get("category")) && safe(p.get("amount")).is_some_and(|n| n > 0)).take(40).cloned().collect()
                }
                _ => vec![],
            };
            m.insert("links".into(), Value::Array(links));
            m.insert("parts".into(), Value::Array(parts));
            Value::Object(m)
        })
        .collect();
    out.insert("bank".into(), Value::Array(bank));
    for sheet in &SHEETS {
        let list: Vec<Value> = listed(e, sheet.kind, 300)
            .filter_map(|x| {
                let m = x.as_object()?;
                card(sheet.kind, m, x.get("id")?.as_str()?).ok()
            })
            .collect();
        out.insert(sheet.kind.into(), Value::Array(list));
    }
    Value::Object(out)
}

/// Une ligne de relevé, avec son numéro de ligne dans le fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub line: usize,
    pub cells: Vec<String>,
}

/// `_y` : séparateur deviné sur la première ligne.
pub fn sniff(text: &str) -> char {
    let (mut seen, mut quoted) = (HashSet::new(), false);
    for c in text.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            if c == '\r' || c == '\n' {
                break;
            }
            if matches!(c, '\t' | ';' | ',') {
                seen.insert(c);
            }
        }
    }
    if seen.contains(&'\t') {
        '\t'
    } else if seen.contains(&';') {
        ';'
    } else {
        ','
    }
}

/// `vy` : lignes CSV, guillemets doublés, retours à la ligne dans un champ.
pub fn rows(text: &str, sep: char) -> Result<Vec<Row>, String> {
    let chars: Vec<char> = text.chars().collect();
    let (mut out, mut cells, mut cell) = (Vec::new(), Vec::new(), String::new());
    let (mut quoted, mut closed, mut start, mut line) = (false, false, 1, 1);
    let mut l = 0;
    while l < chars.len() {
        let u = chars[l];
        let newline = u == '\n' || u == '\r';
        let next = chars.get(l + 1).copied();
        if quoted && u == '"' {
            if next == Some('"') {
                cell.push('"');
                l += 1;
            } else {
                quoted = false;
                closed = true;
            }
        } else if quoted {
            if newline {
                if u == '\r' && next == Some('\n') {
                    l += 1;
                }
                line += 1;
            }
            cell.push(if newline { '\n' } else { u });
        } else if u == sep || newline {
            cells.push(std::mem::take(&mut cell));
            closed = false;
            if newline {
                out.push(Row { line: start, cells: std::mem::take(&mut cells) });
                if u == '\r' && next == Some('\n') {
                    l += 1;
                }
                line += 1;
                start = line;
            }
        } else if closed {
            if u != ' ' && u != '\t' {
                return Err(format!("Données inattendues après un guillemet, ligne {line}."));
            }
        } else if u == '"' && cell.trim().is_empty() {
            cell.clear();
            quoted = true;
        } else {
            cell.push(u);
        }
        l += 1;
    }
    if quoted {
        return Err(format!("Un champ entre guillemets est incomplet, ligne {start}."));
    }
    if !cell.is_empty() || !cells.is_empty() || closed {
        cells.push(cell);
        out.push(Row { line: start, cells });
    }
    Ok(out.into_iter().filter(|r| r.cells.iter().any(|c| !c.trim().is_empty())).collect())
}

/// Réglages de l’import d’un relevé, tels que tapés dans le formulaire.
pub struct Import<'a> {
    pub day: &'a str,
    pub title: &'a str,
    pub amount: &'a str,
    pub skip: bool,
    pub delimiter: &'a str,
}

/// `Number(x)` de JavaScript pour une saisie de formulaire.
fn js_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() { 0. } else { t.parse::<f64>().unwrap_or(f64::NAN) }
}

fn dedupe_key(day: &str, title: &str, amount: i64) -> (String, String, i64) {
    (day.to_owned(), title.nfc().collect::<String>().to_lowercase(), amount)
}

/// `J3` : transactions nouvelles d’un relevé et nombre de doublons écartés.
pub fn import(text: &str, opts: &Import, bank: &[Value], make_id: &mut dyn FnMut() -> String) -> Result<(Vec<Value>, usize), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text).trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if text.is_empty() || text.encode_utf16().count() > 2_000_000 {
        return Err("Charge un relevé de moins de 2 Mo.".into());
    }
    let sep = match opts.delimiter {
        "semicolon" => ';',
        "tab" => '\t',
        "comma" => ',',
        _ => sniff(text),
    };
    let all = rows(text, sep)?;
    let lines = &all[usize::from(opts.skip).min(all.len())..];
    if lines.is_empty() || lines.len() > 1000 {
        return Err("Importe entre une et mille transactions par fichier.".into());
    }
    let cols: Vec<f64> = [opts.title, opts.day, opts.amount].iter().map(|c| js_number(c) - 1.).collect();
    let distinct = cols.iter().map(|c| c.to_bits()).collect::<HashSet<_>>().len() == 3;
    if !distinct || cols.iter().any(|c| c.fract() != 0. || !c.is_finite() || *c < 0. || *c > 60.) {
        return Err("Choisis trois colonnes distinctes.".into());
    }
    let cols: Vec<usize> = cols.iter().map(|c| *c as usize).collect();
    let mut seen: HashSet<_> = bank
        .iter()
        .map(|b| dedupe_key(&js_string(b.get("day")), &js_string(b.get("title")), safe(b.get("amount")).unwrap_or(0)))
        .collect();
    let (mut fresh, mut duplicates) = (Vec::new(), 0);
    for Row { line, cells } in lines {
        let cell = |i: usize| cells.get(i).map_or("", String::as_str);
        let parsed = (|| {
            let title = cut(cell(cols[0]).trim(), 200);
            let day = date(cell(cols[1]))?;
            let amount = amount(cell(cols[2]), true)?;
            if title.is_empty() || amount == 0 {
                return Err("Le libellé et un montant non nul sont requis.".to_owned());
            }
            Ok((title, day, amount))
        })();
        let (title, day, amount) = parsed.map_err(|e| format!("Ligne {line} · {e}"))?;
        if seen.insert(dedupe_key(&day, &title, amount)) {
            fresh.push(json!({"title": title, "day": day, "amount": amount, "id": make_id(), "parts": [], "links": []}));
        } else {
            duplicates += 1;
        }
    }
    Ok((fresh, duplicates))
}

fn month_index(s: &str) -> f64 {
    let year = s.get(..4).map_or(f64::NAN, js_number);
    let month = s.get(5..7).map_or(f64::NAN, js_number);
    year * 12. + month - 1.
}

/// `Y3` : somme à mettre de côté chaque mois, le reste réparti sur les premiers mois.
pub fn spread(item: &Value) -> Result<Vec<(String, i64)>, String> {
    let start = month_index(&js_string(item.get("start")));
    let months = month_index(&js_string(item.get("end"))) - start + 1.;
    if !(months.is_finite() && months.fract() == 0. && (1. ..=120.).contains(&months)) {
        return Err("Répartis la réserve sur une période de 1 à 120 mois.".into());
    }
    let (r, start) = (months as i64, start as i64);
    let left = safe(item.get("amount")).unwrap_or(0) - safe(item.get("saved")).unwrap_or(0);
    let (base, rest) = (left.div_euclid(r), left % r);
    Ok((0..r).map(|t| {
        let m = start + t;
        (format!("{}-{:02}", m.div_euclid(12), m.rem_euclid(12) + 1), base + i64::from(t < rest))
    })
    .collect())
}

fn links(v: &Value) -> Vec<&str> {
    v.get("links").and_then(Value::as_array).map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect())
}

/// `X3` : mouvements réglés du budget qui peuvent expliquer une transaction.
pub fn candidates<'a>(bank: &[Value], tx: &Value, entries: &'a [Entry]) -> Vec<&'a Entry> {
    let id = tx.get("id");
    let taken: HashSet<&str> = bank.iter().filter(|b| b.get("id") != id).flat_map(links).collect();
    let kind = if safe(tx.get("amount")).unwrap_or(0) < 0 { "expense" } else { "income" };
    entries.iter().filter(|e| e.state == "settled" && !taken.contains(e.id.as_str()) && e.kind == kind).collect()
}

/// `Z3` : rapproche une transaction des mouvements choisis.
pub fn reconcile(bank: &[Value], tx: &Value, entries: &[Entry], chosen: &[String]) -> Result<Value, String> {
    let wanted: HashSet<&str> = chosen.iter().map(String::as_str).collect();
    let mut out = tx.as_object().cloned().unwrap_or_default();
    if wanted.is_empty() {
        out.insert("links".into(), json!([]));
        return Ok(Value::Object(out));
    }
    let found: Vec<&Entry> = candidates(bank, tx, entries).into_iter().filter(|e| wanted.contains(e.id.as_str())).collect();
    let total: i64 = found.iter().map(|e| e.amount).sum();
    if found.len() != wanted.len() || total != safe(tx.get("amount")).unwrap_or(0).abs() {
        return Err(MATCH.into());
    }
    out.insert("links".into(), Value::Array(found.iter().map(|e| Value::from(e.id.clone())).collect()));
    Ok(Value::Object(out))
}

/// `Q3` : répartit une transaction par catégorie et projet.
pub fn split(tx: &Value, text: &str) -> Result<Value, String> {
    let mut parts = Vec::new();
    for line in pieces(text) {
        let cells: Vec<&str> = line.split('|').collect();
        let get = |i: usize| cells.get(i).map(|c| cut(c.trim(), 200));
        let category = get(0).unwrap_or_default();
        if category.is_empty() || cells.len() > 3 {
            return Err("Utilise le format catégorie | projet facultatif | montant.".into());
        }
        let n = amount(&get(2).unwrap_or_default(), false)?;
        if n == 0 {
            return Err("Le montant d’une ligne doit être supérieur à zéro.".into());
        }
        parts.push((category, get(1).unwrap_or_default(), n));
    }
    parts.truncate(40);
    let total: i64 = parts.iter().map(|p| p.2).sum();
    if !parts.is_empty() && total != safe(tx.get("amount")).unwrap_or(0).abs() {
        return Err("Le total des lignes doit correspondre au montant de la transaction.".into());
    }
    let mut out = tx.as_object().cloned().unwrap_or_default();
    out.insert("parts".into(), Value::Array(parts.into_iter().map(|(c, p, a)| json!({"category": c, "project": p, "amount": a})).collect()));
    Ok(Value::Object(out))
}

/// `$3` : totaux par devise, convertis au taux saisi.
pub fn totals(fx: &[Value]) -> Vec<(String, i64, i64)> {
    let mut out: Vec<(String, i64, i64)> = Vec::new();
    for x in fx {
        let currency = js_string(x.get("currency"));
        let amount = safe(x.get("amount")).unwrap_or(0);
        let converted = round(amount as f64 * x.get("rate").and_then(Value::as_f64).unwrap_or(0.)) as i64;
        match out.iter_mut().find(|t| t.0 == currency) {
            Some(t) => {
                t.1 += amount;
                t.2 += converted;
            }
            None => out.push((currency, amount, converted)),
        }
    }
    out
}

/// Montant converti d’une ligne en devise.
pub fn converted(x: &Value) -> i64 {
    round(safe(x.get("amount")).unwrap_or(0) as f64 * x.get("rate").and_then(Value::as_f64).unwrap_or(0.)) as i64
}

/// État de rapprochement d’une transaction (`row`).
pub fn reconciled(tx: &Value, entries: &[Entry]) -> (&'static str, Vec<Entry>) {
    let ids = links(tx);
    let linked: Vec<Entry> = entries.iter().filter(|e| ids.contains(&e.id.as_str())).cloned().collect();
    let total: i64 = linked.iter().map(|e| e.amount).sum();
    let label = if !linked.is_empty() && total == safe(tx.get("amount")).unwrap_or(0).abs() {
        "Rapproché"
    } else if linked.is_empty() {
        "À rapprocher"
    } else {
        "Rapprochement à revoir"
    };
    (label, linked)
}

/// Fiches de la rubrique qui contiennent la recherche, triées comme la 0.8.2.
pub fn visible<'a>(data: &'a Value, kind: &str, query: &str) -> Vec<&'a Value> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<&Value> = data
        .get(kind)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|x| {
            let text = x.as_object().map_or(String::new(), |m| m.values().filter_map(Value::as_str).collect::<Vec<_>>().join(" "));
            text.to_lowercase().contains(&q)
        })
        .collect();
    if matches!(kind, "deadlines" | "contracts" | "bank") {
        out.sort_by(|a, b| {
            js_string(a.get("day")).cmp(&js_string(b.get("day"))).then_with(|| budget::collate(&js_string(a.get("title")), &js_string(b.get("title"))))
        });
    }
    out
}

/// `set` : ajoute, remplace ou retire une fiche d’une rubrique.
pub fn set(data: &Value, kind: &str, id: Option<&str>, item: Option<Value>) -> Result<Value, String> {
    let list = data.get(kind).and_then(Value::as_array).cloned().unwrap_or_default();
    if item.is_some() && id.is_none() && list.len() >= 300 {
        return Err("La rubrique contient déjà 300 fiches.".into());
    }
    let list: Vec<Value> = match id {
        Some(id) => list.into_iter().filter_map(|x| if x.get("id").and_then(Value::as_str) == Some(id) { item.clone() } else { Some(x) }).collect(),
        None => list.into_iter().chain(item).collect(),
    };
    let mut out = data.as_object().cloned().unwrap_or_default();
    out.insert(kind.into(), Value::Array(list));
    Ok(Value::Object(out))
}

/// Champ de formulaire, vide s’il manque.
fn field<'a>(f: &'a [(String, String)], key: &str) -> &'a str {
    f.iter().find(|x| x.0 == key).map_or("", |x| x.1.as_str())
}

/// Réserve annuelle (`reserve`).
pub fn reserve(fields: &[(String, String)], id: &str) -> Result<Value, String> {
    let title = field(fields, "title").trim();
    let total = amount(field(fields, "amount"), false)?;
    let saved = amount(field(fields, "saved"), false)?;
    if title.is_empty() || total == 0 || saved > total {
        return Err("Vérifie le montant et la réserve déjà disponible.".into());
    }
    let item = json!({"id": id, "title": title, "amount": total, "saved": saved, "start": field(fields, "start").trim(), "end": field(fields, "end").trim()});
    spread(&item)?;
    Ok(item)
}

/// Montant en devise (`fx`).
pub fn foreign(fields: &[(String, String)], id: &str) -> Result<Value, String> {
    let title = field(fields, "title").trim();
    let currency = field(fields, "currency").trim();
    let value = amount(field(fields, "amount"), true)?;
    let rate = js_number(field(fields, "rate"));
    if title.is_empty() || !budget::CURRENCIES.iter().any(|c| c.0 == currency) || !(rate.is_finite() && (1e-6..=1e4).contains(&rate)) {
        return Err("Vérifie la devise et son taux.".into());
    }
    let day = date(field(fields, "day"))?;
    Ok(json!({"id": id, "title": title, "amount": value, "currency": currency, "rate": num(rate), "day": day}))
}

/// Fiche administrative tapée par-dessus l’ancienne (`admin`).
pub fn admin(kind: &str, existing: Option<&Value>, fields: &[(String, String)], id: &str) -> Result<Value, String> {
    let mut input = existing.and_then(Value::as_object).cloned().unwrap_or_default();
    for (k, v) in fields {
        input.insert(k.clone(), Value::from(v.clone()));
    }
    card(kind, &input, id)
}

/// Coche ou décoche une pièce d’un dossier.
pub fn toggle_piece(item: &Value, index: usize) -> Option<Value> {
    let piece = pieces(item.get("pieces").and_then(Value::as_str).unwrap_or("")).into_iter().nth(index)?;
    let mut out = item.as_object()?.clone();
    let mut done: Vec<Value> = item.get("done").and_then(Value::as_array).cloned().unwrap_or_default();
    match done.iter().position(|d| d.as_str() == Some(piece.as_str())) {
        Some(i) => {
            done.remove(i);
        }
        None => done.push(piece.into()),
    }
    out.insert("done".into(), Value::Array(done));
    Some(Value::Object(out))
}

/// Coordonnées exportées en Markdown (`profile-export`).
pub fn profile_markdown(item: &Value) -> String {
    let lines: Vec<String> = SHEETS[4].fields[1..].iter().map(|(k, label)| format!("{label} · {}", js_string(item.get(*k)))).collect();
    format!("# {}\n\n{}\n", js_string(item.get("title")), lines.join("\n\n"))
}

/// Centimes en champ de formulaire (`l6`).
pub fn input(cents: i64) -> String {
    format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.unsigned_abs() / 100, cents.unsigned_abs() % 100)
}

/// Entier lu d’une fiche.
pub fn int(v: Option<&Value>) -> i64 {
    safe(v).unwrap_or(0)
}
