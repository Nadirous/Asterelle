//! Socle des carnets de projet de la 0.8.2 (conception, récit, progression…) : un bloc JSON
//! ```` ```asterelle-… ```` dans une note du projet, des fiches aux champs typés normalisés à la
//! lecture comme à l’enregistrement, le bloc réécrit entier.

use regex::Regex;
use serde_json::{Map, Value};

use crate::portfolio::{cut, js_number};

pub type Fields = Map<String, Value>;

/// Forme d’un champ et sa normalisation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// Texte d’une ligne coupé à `n` unités.
    Text(usize),
    /// Texte de plusieurs lignes coupé à `n` unités.
    Long(usize),
    /// Entier de 0 à 9999, ou vide (`null` vaut 0).
    Number,
    /// Entier de `min` à `max`, ou vide.
    Count(u32, u32),
    /// Nombre de `min` à `max`, ou vide.
    Decimal(u32, u32),
    /// Date `AAAA-MM-JJ` valide, ou vide.
    Date,
    /// Lien HTTPS sans port ni identifiants, ou vide.
    Url,
    /// Liste séparée par des virgules (15 éléments, 56 unités chacun), sans doublon.
    List,
    /// Clé connue, ou vide.
    Choice(&'static [(&'static str, &'static str)]),
    /// Clé connue, sinon la première.
    Status(&'static [(&'static str, &'static str)]),
}

/// Champ d’une fiche : clé, libellé, forme, obligatoire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
    pub required: bool,
}

pub const fn f(key: &'static str, label: &'static str, kind: FieldKind, required: bool) -> Field {
    Field { key, label, kind, required }
}

/// Texte nettoyé et coupé, vide pour une valeur non textuelle.
pub fn text(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str).map_or(String::new(), |s| cut(s.trim(), max))
}

/// Liste `a, b` : 15 éléments au plus, sans doublon exact.
pub fn list(v: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in text(v, 300).split(',') {
        let part = cut(part.trim(), 56);
        if !part.is_empty() && !out.contains(&part) {
            out.push(part);
        }
    }
    out.truncate(15);
    out
}

/// Entier de 0 à 9999 ou chaîne vide.
pub fn number(v: Option<&Value>) -> Value {
    let empty = Value::String(String::new());
    match v {
        None => empty,
        Some(Value::String(s)) if s.is_empty() => empty,
        Some(x) => {
            let n = js_number(x);
            if n.is_finite() && n.fract() == 0. && (0. ..=9999.).contains(&n) { Value::from(n as i64) } else { empty }
        }
    }
}

/// Date ISO courte valide ou chaîne vide.
pub fn date(v: Option<&Value>) -> String {
    let Some(s) = v.and_then(Value::as_str) else { return String::new() };
    let ok = s.len() == 10 && s.as_bytes().iter().enumerate().all(|(i, b)| if i == 4 || i == 7 { *b == b'-' } else { b.is_ascii_digit() });
    if ok && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() { s.to_owned() } else { String::new() }
}

pub const BAD_LINK: &str = "Choisis un lien HTTPS valide.";

/// Lien HTTPS normalisé (`URL.href`), ou vide.
pub fn link(v: Option<&Value>) -> Result<String, String> {
    let raw = text(v, 500);
    if raw.is_empty() {
        return Ok(String::new());
    }
    let url = url::Url::parse(&raw).map_err(|_| BAD_LINK.to_owned())?;
    if url.scheme() != "https" || url.port().is_some() || !url.username().is_empty() || url.password().is_some() || url.as_str().encode_utf16().count() > 500 {
        return Err(BAD_LINK.into());
    }
    Ok(url.as_str().to_owned())
}

fn known(list: &[(&str, &str)], v: Option<&Value>) -> Option<String> {
    let key = v?.as_str()?;
    list.iter().any(|(k, _)| *k == key).then(|| key.to_owned())
}

/// Valeur normalisée d’un champ.
pub fn value(kind: FieldKind, v: Option<&Value>) -> Result<Value, String> {
    Ok(match kind {
        FieldKind::Text(n) | FieldKind::Long(n) => Value::String(text(v, n)),
        FieldKind::Number => number(v),
        FieldKind::Count(lo, hi) | FieldKind::Decimal(lo, hi) => {
            let n = match v {
                None | Some(Value::Null) => f64::NAN,
                Some(Value::String(s)) if s.is_empty() => f64::NAN,
                Some(x) => js_number(x),
            };
            let whole = matches!(kind, FieldKind::Count(..));
            if n.is_finite() && n >= f64::from(lo) && n <= f64::from(hi) && (!whole || n.fract() == 0.) { js_value(n) } else { Value::String(String::new()) }
        }
        FieldKind::Date => Value::String(date(v)),
        FieldKind::Url => Value::String(link(v)?),
        FieldKind::List => Value::String(list(v).join(", ")),
        FieldKind::Choice(c) => Value::String(known(c, v).unwrap_or_default()),
        FieldKind::Status(c) => Value::String(known(c, v).unwrap_or_else(|| c[0].0.to_owned())),
    })
}

/// Vide au sens de la 0.8.2 (`''`).
pub fn blank(v: &Value) -> bool {
    v.as_str() == Some("")
}

/// Nombre JSON comme `JSON.stringify` : entier sans décimale.
pub fn js_value(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 { Value::from(n as i64) } else { serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number) }
}

/// Fiche normalisée : `id`, puis les clés de `scope` (64 unités), puis chaque champ ;
/// un champ obligatoire vide donne « Renseigne « libellé »`suffix`. ».
pub fn row(fields: &[Field], scope: &[&str], raw: &Value, suffix: &str) -> Result<Fields, String> {
    let mut out = Fields::new();
    out.insert("id".into(), Value::String(text(raw.get("id"), 64)));
    for key in scope {
        out.insert((*key).into(), Value::String(text(raw.get(*key), 64)));
    }
    for field in fields {
        let v = value(field.kind, raw.get(field.key))?;
        if field.required && blank(&v) {
            return Err(format!("Renseigne « {} »{suffix}.", field.label));
        }
        out.insert(field.key.into(), v);
    }
    Ok(out)
}

/// Libellé d’une clé dans une liste `(clé, libellé)`.
pub fn label(list: &[(&'static str, &'static str)], key: &str) -> &'static str {
    list.iter().find(|(k, _)| *k == key).map_or("", |(_, l)| l)
}

/// Motif du bloc `name`.
pub fn fence(name: &str) -> Regex {
    Regex::new(&format!(r"(?mR)^```{}[ \t]*\r?\n((?s:.)*?)^```[ \t]*$", regex::escape(name))).expect("bloc")
}

/// Remplace le bloc ou l’ajoute en gardant le style de fin de ligne.
pub fn write(re: &Regex, name: &str, text: &str, book: &Value) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = format!("```{name}{newline}{book}{newline}```");
    if re.is_match(text) {
        return re.replace(text, regex::NoExpand(&block)).into_owned();
    }
    let sep = if text.ends_with(newline) { newline.to_owned() } else { format!("{newline}{newline}") };
    format!("{text}{sep}{block}{newline}")
}

/// Texte d’une valeur pour l’affichage ou un champ de formulaire.
pub fn shown(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => if *b { "oui" } else { "non" }.into(),
        _ => String::new(),
    }
}

/// Identifiant neuf (`crypto.randomUUID`).
pub fn fresh_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Nombre au format français, deux décimales au plus (`Intl.NumberFormat('fr')`).
pub fn fr_number(n: f64) -> String {
    if !n.is_finite() {
        return n.to_string();
    }
    let raw = format!("{}", n.abs());
    let (int, frac) = raw.split_once('.').unwrap_or((&raw, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().chain(std::iter::repeat(b'0')).take(2)).map(|b| b - b'0').collect();
    if frac.as_bytes().get(2).is_some_and(|d| *d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let split = digits.len() - 2;
    let int: String = digits[..split].iter().map(|d| char::from(b'0' + d)).collect();
    let mut frac: String = digits[split..].iter().map(|d| char::from(b'0' + d)).collect();
    while frac.ends_with('0') {
        frac.pop();
    }
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            grouped.push('\u{202f}');
        }
        grouped.push(c);
    }
    let negative = n < 0. && (grouped != "0" || !frac.is_empty());
    format!("{}{grouped}{}{frac}", if negative { "-" } else { "" }, if frac.is_empty() { "" } else { "," })
}
