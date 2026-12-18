//! « Ouvrir le budget » (0.8.2, `q4` à `M3`) : carnet JSON gardé dans un bloc
//! ```` ```asterelle-budget ```` de `Budget.md`. Montants en centimes, solde de départ et
//! seuil de réserve, enveloppes mensuelles révisées avec leur raison, mouvements prévus ou
//! confirmés, dépenses récurrentes pointées échéance par échéance, simulation d’achat et
//! prévision de trésorerie du mois.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use asterelle_core::date::{civil_from_days, days_from_civil};
use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::study::valid_date;

pub const FILE: &str = "Budget.md";
pub const DEFAULT_TEXT: &str = "# Budget\n";
const LIMIT: i64 = 9_999_999_999;
pub const CURRENCIES: [(&str, &str); 5] = [
    ("EUR", "Euro (EUR)"),
    ("CAD", "Dollar canadien (CAD)"),
    ("USD", "Dollar américain (USD)"),
    ("CHF", "Franc suisse (CHF)"),
    ("GBP", "Livre sterling (GBP)"),
];
pub const FREQUENCIES: [(i64, &str); 3] = [(1, "Tous les mois"), (3, "Tous les trimestres"), (12, "Tous les ans")];
pub const INVALID: &str = "Les données du budget sont invalides.";
pub const CHANGED: &str = "Le budget a changé. Rouvre le formulaire.";

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-budget[ \t]*\r?\n((?s:.*?))^`{3}[ \t]*$").unwrap());
static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^```asterelle-budget(?:[ \t]|\r?$)").unwrap());
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").unwrap());
static MONTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(19\d{2}|20\d{2}|21\d{2})-(0[1-9]|1[0-2])$").unwrap());
static AMOUNT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(-?)(\d{1,8})(?:[,.](\d{1,2}))?$").unwrap());

pub fn path(folder: &str) -> String {
    format!("{folder}/{FILE}")
}

pub fn currency_label(code: &str) -> &'static str {
    CURRENCIES.iter().find(|c| c.0 == code).map_or("", |c| c.1)
}

pub fn frequency_label(n: i64) -> &'static str {
    FREQUENCIES.iter().find(|f| f.0 == n).map_or("", |f| f.1)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub on: String,
    pub balance: i64,
    pub reserve: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Revision {
    pub on: String,
    pub amount: i64,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    pub month: String,
    pub category: String,
    pub initial: i64,
    pub revisions: Vec<Revision>,
}

impl Envelope {
    /// Montant en vigueur (`C3`).
    pub fn current(&self) -> i64 {
        self.revisions.last().map_or(self.initial, |r| r.amount)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub on: String,
    pub kind: String,
    pub category: String,
    pub amount: i64,
    pub state: String,
    pub series: String,
    pub due: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recurring {
    pub id: String,
    pub title: String,
    pub category: String,
    pub amount: i64,
    pub start: String,
    pub end: String,
    pub frequency: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub currency: String,
    pub opening: Option<Opening>,
    pub envelopes: Vec<Envelope>,
    pub entries: Vec<Entry>,
    pub recurring: Vec<Recurring>,
    /// Objet lu tel quel : la 0.8.2 garde les clés qu’elle ne connaît pas
    /// (`finance` de « Banque et administration ») et leur place.
    pub rest: Map<String, Value>,
}

impl Default for Book {
    fn default() -> Self {
        Book { currency: "EUR".into(), opening: None, envelopes: vec![], entries: vec![], recurring: vec![], rest: Map::new() }
    }
}

impl Book {
    pub fn to_json(&self) -> Value {
        let known = json!({
            "version": 1,
            "currency": self.currency,
            "opening": self.opening.as_ref().map(|o| json!({"on": o.on, "balance": o.balance, "reserve": o.reserve})),
            "envelopes": self.envelopes.iter().map(|e| json!({
                "month": e.month, "category": e.category, "initial": e.initial,
                "revisions": e.revisions.iter().map(|r| json!({"on": r.on, "amount": r.amount, "reason": r.reason})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "entries": self.entries.iter().map(|e| json!({
                "id": e.id, "title": e.title, "on": e.on, "kind": e.kind, "category": e.category,
                "amount": e.amount, "state": e.state, "series": e.series, "due": e.due,
            })).collect::<Vec<_>>(),
            "recurring": self.recurring.iter().map(|r| json!({
                "id": r.id, "title": r.title, "category": r.category, "amount": r.amount,
                "start": r.start, "end": r.end, "frequency": r.frequency,
            })).collect::<Vec<_>>(),
        });
        let mut out = self.rest.clone();
        if let Value::Object(known) = known {
            for (k, v) in known {
                out.insert(k, v);
            }
        }
        Value::Object(out)
    }

    /// La partie `finance` (« Banque et administration »), telle qu’écrite.
    pub fn finance(&self) -> Option<&Value> {
        self.rest.get("finance")
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.recurring.is_empty() && self.envelopes.is_empty()
    }

    pub fn recurring(&self, id: &str) -> Option<&Recurring> {
        self.recurring.iter().find(|r| r.id == id)
    }
}

/// `o3` : clé de comparaison des catégories.
pub fn key(s: &str) -> String {
    s.nfc().collect::<String>().to_lowercase()
}

pub fn collate(a: &str, b: &str) -> std::cmp::Ordering {
    let fold = |s: &str| s.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase();
    fold(a).cmp(&fold(b)).then_with(|| b.cmp(a))
}

/// Entier sûr au sens de `Number.isSafeInteger`.
fn int(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    if let Some(n) = v.as_i64() {
        return (n.abs() < (1 << 53)).then_some(n);
    }
    let f = v.as_f64()?;
    (f.is_finite() && f.fract() == 0. && f.abs() <= ((1u64 << 53) - 1) as f64).then_some(f as i64)
}

fn amount_ok(v: Option<&Value>, min: i64) -> Option<i64> {
    int(v).filter(|n| *n >= min && *n <= LIMIT)
}

fn label_ok(v: Option<&Value>, max: usize) -> Option<String> {
    let s = v?.as_str()?;
    (s.trim() == s && !s.is_empty() && s.encode_utf16().count() <= max && !s.contains(['\r', '\n'])).then(|| s.to_owned())
}

pub fn month_ok(s: &str) -> bool {
    MONTH.is_match(s)
}

pub fn date_ok(s: &str) -> bool {
    s.len() == 10 && s.is_char_boundary(7) && month_ok(&s[..7]) && valid_date(s)
}

fn date(v: Option<&Value>) -> Option<String> {
    v?.as_str().filter(|s| date_ok(s)).map(str::to_owned)
}

fn id(v: Option<&Value>) -> Option<String> {
    v?.as_str().filter(|s| ID.is_match(s)).map(str::to_owned)
}

fn string(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_owned)
}

fn list<T>(v: Option<&Value>, max: usize, f: impl Fn(&Value) -> Option<T>, k: impl Fn(&T) -> String) -> Option<Vec<T>> {
    let a = v?.as_array()?;
    if a.len() > max {
        return None;
    }
    let out = a.iter().map(|e| e.as_object().and(f(e))).collect::<Option<Vec<T>>>()?;
    (out.iter().map(&k).collect::<HashSet<_>>().len() == out.len()).then_some(out)
}

/// `y3` : validation complète du carnet.
pub fn validate(e: &Value) -> Option<Book> {
    if e.get("version").and_then(Value::as_f64) != Some(1.) {
        return None;
    }
    let currency = e.get("currency")?.as_str().filter(|c| CURRENCIES.iter().any(|x| x.0 == *c))?.to_owned();
    let opening = match e.get("opening")? {
        Value::Null => None,
        o @ Value::Object(_) => Some(Opening {
            on: date(o.get("on"))?,
            balance: amount_ok(o.get("balance"), -LIMIT)?,
            reserve: match o.get("reserve") {
                Some(Value::Null) => None,
                r => Some(amount_ok(r, 0)?),
            },
        }),
        _ => return None,
    };
    let envelopes = list(
        e.get("envelopes"),
        2400,
        |x| {
            let revisions = x.get("revisions")?.as_array()?;
            if revisions.len() > 300 {
                return None;
            }
            Some(Envelope {
                month: x.get("month")?.as_str().filter(|m| month_ok(m))?.to_owned(),
                category: label_ok(x.get("category"), 80)?,
                initial: amount_ok(x.get("initial"), 0)?,
                revisions: revisions
                    .iter()
                    .map(|r| {
                        r.as_object()?;
                        Some(Revision { on: date(r.get("on"))?, amount: amount_ok(r.get("amount"), 0)?, reason: label_ok(r.get("reason"), 240)? })
                    })
                    .collect::<Option<_>>()?,
            })
        },
        |x| format!("{}@{}", x.month, key(&x.category)),
    )?;
    let recurring = list(
        e.get("recurring"),
        200,
        |x| {
            let start = date(x.get("start"))?;
            let end = string(x.get("end"))?;
            let frequency = x.get("frequency")?.as_f64().filter(|f| f.fract() == 0.)? as i64;
            (FREQUENCIES.iter().any(|f| f.0 == frequency) && (end.is_empty() || (date_ok(&end) && end >= start))).then_some(())?;
            Some(Recurring {
                id: id(x.get("id"))?,
                title: label_ok(x.get("title"), 120)?,
                category: label_ok(x.get("category"), 80)?,
                amount: amount_ok(x.get("amount"), 1)?,
                start,
                end,
                frequency,
            })
        },
        |x| x.id.clone(),
    )?;
    let entries = list(
        e.get("entries"),
        8000,
        |x| {
            let kind = string(x.get("kind")).filter(|k| k == "income" || k == "expense")?;
            let state = string(x.get("state")).filter(|k| k == "settled" || k == "planned")?;
            let category = if kind == "income" { string(x.get("category")).filter(|c| c.is_empty())? } else { label_ok(x.get("category"), 80)? };
            let series = string(x.get("series"))?;
            let due = if series.is_empty() {
                string(x.get("due")).filter(|d| d.is_empty())?
            } else {
                (kind == "expense" && state == "settled" && recurring.iter().any(|r| r.id == series)).then_some(())?;
                date(x.get("due"))?
            };
            Some(Entry {
                id: id(x.get("id"))?,
                title: label_ok(x.get("title"), 120)?,
                on: date(x.get("on"))?,
                kind,
                category,
                amount: amount_ok(x.get("amount"), 1)?,
                state,
                series,
                due,
            })
        },
        |x| x.id.clone(),
    )?;
    let mut seen = HashSet::new();
    for t in entries.iter().filter(|t| !t.series.is_empty()) {
        let r = recurring.iter().find(|r| r.id == t.series)?;
        let (a, b) = range(r, &t.due, &t.due);
        if a > b || !seen.insert(format!("{}@{}", t.series, t.due)) {
            return None;
        }
    }
    Some(Book { currency, opening, envelopes, entries, recurring, rest: e.as_object()?.clone() })
}

/// `b3` : lit le carnet. `None` si le bloc existe mais reste illisible.
pub fn read(text: &str) -> Option<Book> {
    match BLOCK.captures(text) {
        Some(c) => serde_json::from_str::<Value>(&c[1]).ok().and_then(|v| validate(&v)),
        None if OPEN.is_match(text) => None,
        None => Some(Book::default()),
    }
}

/// `x3` : écrit le carnet dans la note, fins de ligne conservées.
pub fn write(text: &str, book: &Book) -> Result<String, String> {
    let json = book.to_json();
    if validate(&json).is_none() {
        return Err(INVALID.into());
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = ["```asterelle-budget", &json.to_string(), "```"].join(nl);
    if let Some(m) = BLOCK.find(text) {
        return Ok(format!("{}{block}{}", &text[..m.start()], &text[m.end()..]));
    }
    if OPEN.is_match(text) {
        return Err("Le bloc du budget est inachevé.".into());
    }
    Ok(format!("{text}{}{block}{nl}", if text.ends_with(nl) { nl.to_owned() } else { format!("{nl}{nl}") }))
}

/// `S3` : catégories connues, sans doublon de casse.
pub fn categories(book: &Book) -> Vec<String> {
    let all = book.envelopes.iter().map(|e| &e.category).chain(book.entries.iter().map(|e| &e.category)).chain(book.recurring.iter().map(|e| &e.category));
    let mut order: Vec<String> = vec![];
    let mut last: HashMap<String, String> = HashMap::new();
    for c in all.filter(|c| !c.is_empty()) {
        let k = key(c);
        if !last.contains_key(&k) {
            order.push(k.clone());
        }
        last.insert(k, c.clone());
    }
    let mut out: Vec<String> = order.into_iter().map(|k| last.remove(&k).unwrap_or_default()).collect();
    out.sort_by(|a, b| collate(a, b));
    out
}

/// `l3` : montant saisi en centimes.
pub fn amount(input: &str, signed: bool, optional: bool) -> Result<Option<i64>, String> {
    let r = input.trim();
    if r.is_empty() && optional {
        return Ok(None);
    }
    let bad = || "Saisis un montant avec deux décimales au maximum.".to_owned();
    let c = AMOUNT.captures(r).ok_or_else(bad)?;
    if !signed && !c[1].is_empty() {
        return Err(bad());
    }
    let frac = format!("{:0<2}", c.get(3).map_or("", |m| m.as_str()));
    let a = (c[2].parse::<i64>().unwrap_or(0) * 100 + frac.parse::<i64>().unwrap_or(0)) * if c[1].is_empty() { 1 } else { -1 };
    if a < if signed { -LIMIT } else { 0 } || a > LIMIT {
        return Err("Le montant dépasse la limite de 99 999 999,99.".into());
    }
    Ok(Some(a))
}

fn month_index(s: &str) -> i64 {
    s.get(..4).and_then(|y| y.parse::<i64>().ok()).unwrap_or(0) * 12 + s.get(5..7).and_then(|m| m.parse::<i64>().ok()).unwrap_or(1) - 1
}

fn month_of(i: i64) -> String {
    format!("{}-{:02}", i.div_euclid(12), i.rem_euclid(12) + 1)
}

/// `f3` : mois décalé.
pub fn shift_month(month: &str, n: i64) -> String {
    month_of(month_index(month) + n)
}

/// `p3` : dernier jour du mois.
pub fn last_day(month: &str) -> String {
    let i = month_index(month) + 1;
    let (y, m, d) = civil_from_days(days_from_civil(i.div_euclid(12), (i.rem_euclid(12) + 1) as u32, 1) - 1);
    format!("{y}-{m:02}-{d:02}")
}

/// `et` : date décalée de `n` jours.
pub fn add_days(day: &str, n: i64) -> String {
    let (y, m, d) = (day[..4].parse().unwrap_or(1970), day[5..7].parse().unwrap_or(1), day[8..10].parse().unwrap_or(1));
    let (y, m, d) = civil_from_days(days_from_civil(y, m, d) + n);
    format!("{y}-{m:02}-{d:02}")
}

/// Lundi de la semaine d’une date.
pub fn monday(day: &str) -> String {
    let (y, m, d) = (day[..4].parse().unwrap_or(1970), day[5..7].parse().unwrap_or(1), day[8..10].parse().unwrap_or(1));
    let n = days_from_civil(y, m, d);
    add_days(day, -(n + 3).rem_euclid(7))
}

/// `h3` : échéance numéro `k`.
pub fn due(r: &Recurring, k: i64) -> String {
    let n = shift_month(&r.start, k * r.frequency);
    let start_day = r.start.get(8..10).and_then(|d| d.parse::<u32>().ok()).unwrap_or(1);
    let last = last_day(&n)[8..10].parse::<u32>().unwrap_or(28);
    format!("{n}-{:02}", start_day.min(last))
}

/// `g3` : rangs des échéances comprises entre deux dates.
pub fn range(r: &Recurring, from: &str, to: &str) -> (i64, i64) {
    let to = if !r.end.is_empty() && r.end.as_str() < to { r.end.as_str() } else { to };
    if from > to || r.start.as_str() > to {
        return (0, -1);
    }
    let f = r.frequency.max(1);
    let mut a = ((month_index(from) - month_index(&r.start)) as f64 / f as f64).ceil().max(0.) as i64;
    let mut b = (month_index(to) - month_index(&r.start)).div_euclid(f);
    if due(r, a).as_str() < from {
        a += 1;
    }
    if due(r, b).as_str() > to {
        b -= 1;
    }
    (a, b)
}

/// `_3` : prochaine échéance non pointée à partir d’une date.
pub fn next_due(book: &Book, r: &Recurring, from: &str) -> Option<String> {
    let (a, b) = range(r, from, "2199-12-31");
    let paid: HashSet<&str> = book.entries.iter().filter(|e| e.series == r.id).map(|e| e.due.as_str()).collect();
    (a..=b).map(|k| due(r, k)).find(|d| !paid.contains(d.as_str()))
}

/// Champs d’un formulaire du budget, comme `FormData`.
pub type Fields = HashMap<String, String>;

fn field<'a>(f: &'a Fields, k: &str) -> &'a str {
    f.get(k).map_or("", |s| s.trim())
}

fn raw<'a>(f: &'a Fields, k: &str) -> &'a str {
    f.get(k).map_or("", String::as_str)
}

/// `T3` : applique une commande du budget (`opening`, `envelope`, `entry`, `settle`, `recurring`).
pub fn apply(book: &Book, op: &str, f: &Fields, today: &str, make_id: &mut dyn FnMut() -> String) -> Result<Book, String> {
    let typed = field(f, "category");
    let category = categories(book).into_iter().find(|c| key(c) == key(typed)).unwrap_or_else(|| typed.to_owned());
    let s = field(f, "id");
    let mut c = book.clone();
    match op {
        "opening" => {
            let t = Some(field(f, "currency")).filter(|t| !t.is_empty()).unwrap_or(&book.currency).to_owned();
            if t != book.currency && !book.is_empty() {
                return Err("La devise est fixée par les montants déjà saisis.".into());
            }
            let on = field(f, "on").to_owned();
            let balance = amount(raw(f, "balance"), true, false)?.unwrap_or(0);
            let reserve = amount(raw(f, "reserve"), false, true)?;
            c.currency = t;
            c.opening = Some(Opening { on, balance, reserve });
        }
        "envelope" => {
            let t = field(f, "month");
            let i = book.envelopes.iter().position(|e| e.month == t && key(&e.category) == key(&category));
            let s = amount(raw(f, "amount"), false, false)?.unwrap_or(0);
            let l = field(f, "reason");
            if let Some(i) = i {
                if s == book.envelopes[i].current() {
                    return Ok(book.clone());
                }
                if l.is_empty() {
                    return Err("Indique pourquoi le montant prévu change.".into());
                }
                c.envelopes[i].revisions.push(Revision { on: today.into(), amount: s, reason: l.into() });
            } else {
                c.envelopes.push(Envelope { month: t.into(), category: category.clone(), initial: s, revisions: vec![] });
            }
        }
        "entry" | "settle" => {
            let r = if op == "entry" { book.entries.iter().find(|e| e.id == s) } else { None };
            let l = if op == "settle" { book.recurring(s) } else { None };
            if !s.is_empty() && r.is_none() && l.is_none() {
                return Err("Ce mouvement n’est plus disponible.".into());
            }
            let kind = if l.is_some() { "expense".to_owned() } else { field(f, "kind").to_owned() };
            let series_entry = r.is_some_and(|r| !r.series.is_empty());
            let state = if l.is_some() || series_entry { "settled".to_owned() } else { field(f, "state").to_owned() };
            let id = r.map_or_else(&mut *make_id, |r| r.id.clone());
            let title = l.map_or_else(|| field(f, "title").to_owned(), |l| l.title.clone());
            let on = field(f, "on").to_owned();
            let cat = if kind == "expense" { l.map_or_else(|| category.clone(), |l| l.category.clone()) } else { String::new() };
            let amount = amount(raw(f, "amount"), false, false)?.unwrap_or(0);
            let entry = Entry {
                id,
                title,
                on,
                kind: kind.clone(),
                category: cat,
                amount,
                state,
                series: l.map(|l| l.id.clone()).or_else(|| r.map(|r| r.series.clone())).unwrap_or_default(),
                due: r.map(|r| r.due.clone()).unwrap_or_else(|| if l.is_some() { field(f, "due").to_owned() } else { String::new() }),
            };
            if series_entry && kind != "expense" {
                return Err("Une échéance réglée reste une dépense.".into());
            }
            if let Some(l) = l
                && book.entries.iter().any(|e| e.series == l.id && e.due == entry.due)
            {
                return Err("Cette échéance a déjà été réglée.".into());
            }
            match c.entries.iter_mut().find(|e| e.id == entry.id) {
                Some(e) => *e = entry,
                None => c.entries.push(entry),
            }
        }
        "recurring" => {
            let t = book.recurring(s);
            if !s.is_empty() && t.is_none() {
                return Err("Cette dépense récurrente n’est plus disponible.".into());
            }
            let id = t.map_or_else(&mut *make_id, |t| t.id.clone());
            let title = field(f, "title").to_owned();
            let amount = amount(raw(f, "amount"), false, false)?.unwrap_or(0);
            let frequency = field(f, "frequency").parse::<f64>().ok().filter(|n| n.fract() == 0. && n.abs() < 1e9).map_or(0, |n| n as i64);
            let r = Recurring { id, title, category: category.clone(), amount, start: field(f, "start").into(), end: field(f, "end").into(), frequency };
            if let Some(t) = t
                && book.entries.iter().any(|e| e.series == t.id)
            {
                if r.start != t.start || r.frequency != t.frequency {
                    return Err("Le rythme et la date de départ sont fixés par les échéances déjà réglées.".into());
                }
                if !r.end.is_empty() && book.entries.iter().any(|e| e.series == t.id && e.due > r.end) {
                    return Err("La fin doit inclure les échéances déjà réglées.".into());
                }
            }
            match c.recurring.iter_mut().find(|e| e.id == r.id) {
                Some(e) => *e = r,
                None => c.recurring.push(r),
            }
        }
        _ => return Err("Cette commande du budget est inconnue.".into()),
    }
    validate(&c.to_json()).ok_or_else(|| "Vérifie les montants, les catégories et les dates du budget.".to_owned())
}

/// Mouvement affiché dans le mois : saisi, échéance à venir ou achat simulé.
#[derive(Clone, Debug, PartialEq)]
pub struct Movement {
    pub id: Option<String>,
    pub title: String,
    pub on: String,
    pub kind: String,
    pub category: String,
    pub amount: i64,
    pub state: String,
    pub series: String,
    pub due: String,
    pub simulated: bool,
}

impl Movement {
    fn of(e: &Entry) -> Self {
        Movement {
            id: Some(e.id.clone()),
            title: e.title.clone(),
            on: e.on.clone(),
            kind: e.kind.clone(),
            category: e.category.clone(),
            amount: e.amount,
            state: e.state.clone(),
            series: e.series.clone(),
            due: e.due.clone(),
            simulated: false,
        }
    }

    pub fn income(&self) -> bool {
        self.kind == "income"
    }

    /// Libellé d’état (`k6`).
    pub fn label(&self) -> &'static str {
        if self.simulated {
            "Simulation"
        } else if self.state == "planned" {
            "Prévu"
        } else if self.income() {
            "Reçu"
        } else {
            "Réglé"
        }
    }

    fn signed(&self) -> i64 {
        if self.income() { self.amount } else { -self.amount }
    }
}

/// `E3` : échéances récurrentes du mois pas encore pointées.
pub fn planned(book: &Book, month: &str) -> Vec<Movement> {
    let (first, last) = (format!("{month}-01"), last_day(month));
    let paid: HashSet<String> = book.entries.iter().filter(|e| !e.series.is_empty()).map(|e| format!("{}@{}", e.series, e.due)).collect();
    let mut out = vec![];
    for t in &book.recurring {
        let (a, b) = range(t, &first, &last);
        if a > b {
            continue;
        }
        let s = due(t, a);
        if paid.contains(&format!("{}@{s}", t.id)) {
            continue;
        }
        out.push(Movement {
            id: None,
            title: t.title.clone(),
            on: s.clone(),
            kind: "expense".into(),
            category: t.category.clone(),
            amount: t.amount,
            state: "planned".into(),
            series: t.id.clone(),
            due: s,
            simulated: false,
        });
    }
    out
}

/// `D3` : achat simulé réparti dans les enveloppes du mois (`part-<rang>`).
pub fn simulate(book: &Book, month: &str, f: &Fields) -> Result<Vec<Movement>, String> {
    let on = field(f, "on");
    if !date_ok(on) || !on.starts_with(&format!("{month}-")) {
        return Err("Choisis une date dans le mois affiché.".into());
    }
    let mut out = vec![];
    for (i, e) in book.envelopes.iter().filter(|e| e.month == month).enumerate() {
        if let Some(a) = amount(raw(f, &format!("part-{i}")), false, true)?.filter(|a| *a != 0) {
            out.push(Movement {
                id: None,
                title: "Achat simulé".into(),
                on: on.into(),
                kind: "expense".into(),
                category: e.category.clone(),
                amount: a,
                state: "planned".into(),
                series: String::new(),
                due: String::new(),
                simulated: true,
            });
        }
    }
    if out.is_empty() {
        return Err("Saisis une dépense dans au moins une enveloppe.".into());
    }
    Ok(out)
}

/// `O3` : variation du solde entre deux dates (fin exclue).
pub fn flow(book: &Book, from: &str, to: &str) -> i64 {
    let mut i = 0;
    for a in &book.entries {
        if a.on.as_str() >= from && a.on.as_str() < to {
            i += if a.kind == "income" { a.amount } else { -a.amount };
        }
        if !a.series.is_empty()
            && a.due.as_str() >= from
            && a.due.as_str() < to
            && let Some(r) = book.recurring(&a.series)
        {
            i += r.amount;
        }
    }
    let end = add_days(to, -1);
    for r in &book.recurring {
        let (a, b) = range(r, from, &end);
        if a <= b {
            i -= (b - a + 1) * r.amount;
        }
    }
    i
}

#[derive(Clone, Debug, PartialEq)]
pub struct Forecast {
    pub start: String,
    pub opening: i64,
    pub closing: i64,
    pub low: (String, i64),
    pub dates: Vec<(String, i64)>,
    pub reserve: Option<i64>,
    pub alert: bool,
}

/// `k3` : trésorerie du mois depuis le solde de départ.
pub fn forecast(book: &Book, month: &str, movements: &[Movement]) -> Option<Forecast> {
    let r = book.opening.as_ref()?;
    if r.on > last_day(month) {
        return None;
    }
    let first = format!("{month}-01");
    let start = if r.on > first { r.on.clone() } else { first };
    let opening = r.balance + flow(book, &r.on, &start);
    let mut days: Vec<(String, i64)> = vec![];
    for e in movements.iter().filter(|e| e.on >= start) {
        match days.iter_mut().find(|d| d.0 == e.on) {
            Some(d) => d.1 += e.signed(),
            None => days.push((e.on.clone(), e.signed())),
        }
    }
    days.sort_by(|a, b| a.0.cmp(&b.0));
    let mut s = opening;
    let mut low = (start.clone(), s);
    let mut dates = vec![];
    for (on, t) in days {
        s += t;
        dates.push((on.clone(), s));
        if s < low.1 {
            low = (on, s);
        }
    }
    Some(Forecast { start, opening, closing: s, alert: r.reserve.is_some_and(|x| low.1 < x), low, dates, reserve: r.reserve })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub category: String,
    pub envelope: Option<Envelope>,
    pub settled: i64,
    pub planned: i64,
}

impl Row {
    /// Reste de l’enveloppe, `None` sans enveloppe.
    pub fn left(&self) -> Option<i64> {
        self.envelope.as_ref().map(|e| e.current() - self.settled - self.planned)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Week {
    pub monday: String,
    pub settled: i64,
    pub planned: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Month {
    pub movements: Vec<Movement>,
    pub rows: Vec<Row>,
    pub weeks: Vec<Week>,
    pub forecast: Option<Forecast>,
}

/// `A3` : vue d’un mois, avec la simulation éventuelle.
pub fn month(book: &Book, month: &str, simulation: &[Movement]) -> Month {
    let prefix = format!("{month}-");
    let mut movements: Vec<Movement> = book.entries.iter().filter(|e| e.on.starts_with(&prefix)).map(Movement::of).collect();
    movements.extend(planned(book, month));
    movements.extend(simulation.iter().cloned());
    movements.sort_by(|a, b| a.on.cmp(&b.on).then_with(|| collate(&a.title, &b.title)));
    let mut rows: Vec<(String, Row)> = book
        .envelopes
        .iter()
        .filter(|e| e.month == month)
        .map(|e| (key(&e.category), Row { category: e.category.clone(), envelope: Some(e.clone()), settled: 0, planned: 0 }))
        .collect();
    let mut weeks: Vec<Week> = vec![];
    for e in movements.iter().filter(|e| !e.income()) {
        let k = key(&e.category);
        let i = match rows.iter().position(|r| r.0 == k) {
            Some(i) => i,
            None => {
                rows.push((k, Row { category: e.category.clone(), envelope: None, settled: 0, planned: 0 }));
                rows.len() - 1
            }
        };
        let settled = e.state == "settled";
        let row = &mut rows[i].1;
        if settled {
            row.settled += e.amount
        } else {
            row.planned += e.amount
        }
        let m = monday(&e.on);
        let w = match weeks.iter().position(|w| w.monday == m) {
            Some(i) => i,
            None => {
                weeks.push(Week { monday: m, settled: 0, planned: 0 });
                weeks.len() - 1
            }
        };
        if settled { weeks[w].settled += e.amount } else { weeks[w].planned += e.amount }
    }
    let mut rows: Vec<Row> = rows.into_iter().map(|r| r.1).collect();
    rows.sort_by(|a, b| collate(&a.category, &b.category));
    let forecast = forecast(book, month, &movements);
    Month { movements, rows, weeks, forecast }
}

/// `M3` : montant formaté comme `Intl.NumberFormat('fr-FR', {style: 'currency'})`.
pub fn money(cents: i64, currency: &str) -> String {
    let n = cents.unsigned_abs();
    let units = (n / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in units.chars().enumerate() {
        if i > 0 && (units.len() - i).is_multiple_of(3) {
            grouped.push('\u{202f}');
        }
        grouped.push(ch);
    }
    let symbol = match currency {
        "EUR" => "€",
        "CAD" => "$CA",
        "USD" => "$US",
        "GBP" => "£GB",
        other => other,
    };
    format!("{}{grouped},{:02}\u{a0}{symbol}", if cents < 0 { "-" } else { "" }, n % 100)
}

/// `g6` : montant prérempli dans un champ (« 12,30 »).
pub fn input(cents: Option<i64>) -> String {
    cents.map_or(String::new(), |c| format!("{}{},{:02}", if c < 0 { "-" } else { "" }, c.unsigned_abs() / 100, c.unsigned_abs() % 100))
}

/// `p6` : « décembre 2026 ».
pub fn month_title(month: &str) -> String {
    const NAMES: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let m = month.get(5..7).and_then(|m| m.parse::<usize>().ok()).unwrap_or(1).clamp(1, 12);
    format!("{} {}", NAMES[m - 1], month.get(..4).unwrap_or(""))
}
