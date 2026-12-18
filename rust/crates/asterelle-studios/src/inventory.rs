//! « Gérer les stocks » (0.8.2, `JE` à `sD`) : inventaire JSON gardé dans un bloc
//! ```` ```asterelle-inventory ```` de `Stocks.md`. Articles avec seuil minimal,
//! emplacements, journal des entrées, sorties et transferts ; le stock d’un emplacement
//! ne peut jamais devenir négatif.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use crate::study::valid_date;

pub const FILE: &str = "Stocks.md";
pub const DEFAULT_TEXT: &str = "# Stocks\n";
pub const UNREADABLE: &str = "La note Stocks est illisible. Le fichier du projet est conservé.";
pub const QUANTITY: &str = "Indique une quantité entière valide.";
pub const FULL: &str = "Ce projet contient déjà 300 articles.";
/// Types de mouvement (`dD`).
pub const DIRECTIONS: [(&str, &str); 3] = [("incoming", "Entrée"), ("outgoing", "Sortie"), ("transfer", "Transfert")];

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-inventory[ \t]*\r?\n((?s:.*?))^`{3}[ \t]*$").unwrap());
static DECIMAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$").unwrap());
static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap());

pub fn path(folder: &str) -> String {
    format!("{folder}/{FILE}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub reference: String,
    pub minimum: i64,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub id: String,
    pub item: String,
    pub date: String,
    /// Vide pour une entrée.
    pub from: String,
    /// Vide pour une sortie.
    pub to: String,
    pub quantity: i64,
    pub reason: String,
}

impl Move {
    /// Libellé du journal : « Réserve → Stand », « Sortie · Stand », « Entrée · Réserve ».
    pub fn label(&self, book: &Book) -> String {
        let name = |id: &str| book.places.iter().find(|p| p.id == id).map_or(String::new(), |p| p.name.clone());
        match (self.from.is_empty(), self.to.is_empty()) {
            (false, false) => format!("{} → {}", name(&self.from), name(&self.to)),
            (false, true) => format!("Sortie · {}", name(&self.from)),
            _ => format!("Entrée · {}", name(&self.to)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub items: Vec<Item>,
    pub places: Vec<Place>,
    pub moves: Vec<Move>,
}

impl Default for Book {
    fn default() -> Self {
        Book { items: vec![], places: vec![Place { id: "main".into(), name: "Réserve".into() }], moves: vec![] }
    }
}

impl Book {
    pub fn to_json(&self) -> Value {
        json!({
            "version": 1,
            "items": self.items.iter().map(|i| json!({"id": i.id, "name": i.name, "reference": i.reference, "minimum": i.minimum, "unit": i.unit})).collect::<Vec<_>>(),
            "places": self.places.iter().map(|p| json!({"id": p.id, "name": p.name})).collect::<Vec<_>>(),
            "moves": self.moves.iter().map(|m| json!({"id": m.id, "item": m.item, "date": m.date, "from": m.from, "to": m.to, "quantity": m.quantity, "reason": m.reason})).collect::<Vec<_>>(),
        })
    }
}

/// `ZE` : texte coupé à `max` unités UTF-16 après `trim`.
fn clean(v: Option<&Value>, max: usize) -> String {
    let Some(s) = v.and_then(Value::as_str) else { return String::new() };
    let mut out = String::new();
    let mut n = 0;
    for c in s.trim().chars() {
        n += c.len_utf16();
        if n > max {
            break;
        }
        out.push(c);
    }
    out
}

fn id(v: Option<&Value>) -> String {
    clean(v, 64)
}

fn required(s: String, what: &str) -> Result<String, String> {
    if s.is_empty() { Err(format!("Renseigne {what}.")) } else { Ok(s) }
}

/// `Number(v)` de JavaScript pour une valeur JSON.
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => 0.,
        Value::String(s) => {
            let t = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            if t.is_empty() {
                return 0.;
            }
            for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
                if let Some(rest) = t.strip_prefix(prefix) {
                    return u64::from_str_radix(rest, radix).map_or(f64::NAN, |n| n as f64);
                }
            }
            match t {
                "Infinity" | "+Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                _ if DECIMAL.is_match(t) => t.parse().unwrap_or(f64::NAN),
                _ => f64::NAN,
            }
        }
        _ => f64::NAN,
    }
}

/// `eD` : quantité entière entre `min` et dix millions.
pub fn quantity(v: Option<&Value>, min: i64) -> Result<i64, String> {
    let Some(v) = v.filter(|v| !v.is_null() && v.as_str() != Some("")) else { return Err(QUANTITY.into()) };
    let n = js_number(v);
    if !n.is_finite() || n.fract() != 0. || n.abs() > 9_007_199_254_740_991. || n < min as f64 || n > 1e7 {
        return Err(QUANTITY.into());
    }
    Ok(n as i64)
}

/// `tD`.
pub fn place(e: &Value) -> Result<Place, String> {
    Ok(Place { id: id(e.get("id")), name: required(clean(e.get("name"), 90), "le nom de l’emplacement")? })
}

/// `nD`.
pub fn item(e: &Value) -> Result<Item, String> {
    let unit = clean(e.get("unit"), 35);
    Ok(Item {
        id: id(e.get("id")),
        name: required(clean(e.get("name"), 90), "le nom de l’article")?,
        reference: clean(e.get("reference"), 48),
        minimum: quantity(e.get("minimum"), 0)?,
        unit: if unit.is_empty() { "pièces".into() } else { unit },
    })
}

/// `rD`.
pub fn movement(e: &Value) -> Result<Move, String> {
    let (from, to, date) = (id(e.get("from")), id(e.get("to")), clean(e.get("date"), 10));
    if (from.is_empty() && to.is_empty()) || from == to {
        return Err("Choisis des emplacements différents pour le départ et l’arrivée.".into());
    }
    if !DAY.is_match(&date) || !valid_date(&date) {
        return Err("Choisis la date de ce mouvement.".into());
    }
    Ok(Move {
        id: id(e.get("id")),
        item: id(e.get("item")),
        date,
        from,
        to,
        quantity: quantity(e.get("quantity"), 1)?,
        reason: required(clean(e.get("reason"), 300), "la raison du mouvement")?,
    })
}

/// Stock d’un article par emplacement, dans l’ordre des emplacements.
pub type Levels = Vec<(String, Vec<(String, i64)>)>;

/// `iD` : rejoue le journal ; refuse un stock négatif.
pub fn levels(book: &Book) -> Result<Levels, String> {
    let mut out: Levels = book.items.iter().map(|i| (i.id.clone(), book.places.iter().map(|p| (p.id.clone(), 0)).collect())).collect();
    for m in &book.moves {
        let absent = || "Un mouvement référence un article ou un emplacement absent.".to_owned();
        let row = &mut out.iter_mut().find(|r| r.0 == m.item).ok_or_else(absent)?.1;
        let has = |row: &Vec<(String, i64)>, p: &str| p.is_empty() || row.iter().any(|x| x.0 == p);
        if !has(row, &m.from) || !has(row, &m.to) {
            return Err(absent());
        }
        if let Some(x) = row.iter_mut().find(|x| !m.from.is_empty() && x.0 == m.from) {
            if x.1 - m.quantity < 0 {
                return Err("Cette sortie dépasse le stock disponible à l’emplacement de départ.".into());
            }
            x.1 -= m.quantity;
        }
        if let Some(x) = row.iter_mut().find(|x| !m.to.is_empty() && x.0 == m.to) {
            x.1 += m.quantity;
        }
    }
    Ok(out)
}

/// Stock total d’un article et stock à un emplacement (`None` : tous).
pub fn stock(levels: &Levels, item: &str, place: Option<&str>) -> (i64, i64) {
    let Some((_, row)) = levels.iter().find(|r| r.0 == item) else { return (0, 0) };
    let total = row.iter().map(|x| x.1).sum();
    (place.map_or(total, |p| row.iter().find(|x| x.0 == p).map_or(0, |x| x.1)), total)
}

/// `aD` : validation et normalisation de l’inventaire.
pub fn validate(e: &Value) -> Result<Book, String> {
    let list = |k: &str, max: usize, min: usize| e.get(k).and_then(Value::as_array).filter(|a| a.len() <= max && a.len() >= min);
    let (Some(items), Some(places), Some(moves)) = (list("items", 300, 0), list("places", 60, 1), list("moves", 3000, 0)) else {
        return Err("Inventaire illisible.".into());
    };
    if e.get("version").and_then(Value::as_f64) != Some(1.) {
        return Err("Inventaire illisible.".into());
    }
    let book = Book {
        items: items.iter().map(item).collect::<Result<_, _>>()?,
        places: places.iter().map(place).collect::<Result<_, _>>()?,
        moves: moves.iter().map(movement).collect::<Result<_, _>>()?,
    };
    let ids: [Vec<&str>; 3] = [
        book.items.iter().map(|x| x.id.as_str()).collect(),
        book.places.iter().map(|x| x.id.as_str()).collect(),
        book.moves.iter().map(|x| x.id.as_str()).collect(),
    ];
    for list in ids {
        if list.iter().any(|i| i.is_empty()) || list.iter().collect::<HashSet<_>>().len() != list.len() {
            return Err("Des fiches de stock sont en double.".into());
        }
    }
    levels(&book)?;
    Ok(book)
}

/// `oD` : lit l’inventaire ; sans bloc, l’inventaire de départ.
pub fn read(text: &str) -> Result<Book, String> {
    let Some(c) = BLOCK.captures(text) else { return Ok(Book::default()) };
    serde_json::from_str::<Value>(&c[1]).map_err(|_| ()).and_then(|v| validate(&v).map_err(|_| ())).map_err(|_| UNREADABLE.to_owned())
}

/// `sD` : écrit l’inventaire validé, fins de ligne conservées.
pub fn write(text: &str, book: &Book) -> Result<String, String> {
    let json = validate(&book.to_json())?.to_json();
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = ["```asterelle-inventory", &json.to_string(), "```"].join(nl);
    if let Some(m) = BLOCK.find(text) {
        return Ok(format!("{}{block}{}", &text[..m.start()], &text[m.end()..]));
    }
    Ok(format!("{text}{}{block}{nl}", if text.ends_with(nl) { nl.to_owned() } else { format!("{nl}{nl}") }))
}

/// Articles dont le nom ou la référence contient la recherche.
pub fn search<'a>(book: &'a Book, query: &str) -> Vec<&'a Item> {
    let q = query.trim().to_lowercase();
    book.items.iter().filter(|i| format!("{} {}", i.name, i.reference).to_lowercase().contains(&q)).collect()
}
