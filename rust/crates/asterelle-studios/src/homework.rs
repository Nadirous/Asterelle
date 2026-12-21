//! « Suivre les devoirs » (0.8.2, `nb` à `Bb`) : cahier JSON gardé dans un bloc
//! ```` ```asterelle-homework ```` de `Devoirs.md`. Chaque devoir garde son sujet, sa date de
//! rendu, un plan d’étapes tiré d’une structure (dissertation, commentaire…), les consignes
//! extraites du sujet, la grille d’évaluation collée, les preuves de remise, la correction et
//! les remarques à reprendre.
//!
//! Le cahier reste un `serde_json::Value` pour réécrire le JSON dans l’ordre exact de la 0.8.2.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::budget::{add_days, monday};
use crate::portfolio::cut;
use crate::study::valid_date;

pub const FILE: &str = "Devoirs.md";
pub const DEFAULT_TEXT: &str = "# Devoirs\n";
pub const INVALID: &str = "Vérifie le sujet, les dates et les champs saisis.";
/// Canaux de remise (`ob`).
pub const CHANNELS: [(&str, &str); 4] = [("class", "En classe"), ("platform", "ENT ou plateforme"), ("email", "Courriel"), ("other", "Autre")];

/// Structure de devoir (`sb`) : étapes avec leur nombre de jours avant la remise, pièces à rendre, conseils.
pub struct Method {
    pub key: &'static str,
    pub label: &'static str,
    pub steps: &'static [(&'static str, i64)],
    pub parts: &'static [&'static str],
    pub guide: &'static [&'static str],
}

pub const METHODS: [Method; 7] = [
    Method { key: "blank", label: "Libre", steps: &[], parts: &[], guide: &[] },
    Method {
        key: "essay",
        label: "Dissertation",
        steps: &[
            ("Lire le sujet et rechercher les arguments", 7),
            ("Construire le plan", 5),
            ("Rédiger les parties", 3),
            ("Relire et vérifier les citations", 1),
        ],
        parts: &["Copie rédigée"],
        guide: &[
            "Reformule la question centrale et définis les mots importants du sujet.",
            "Associe un argument, une explication et un exemple à chaque partie.",
            "Relis la conclusion et vérifie qu’elle répond à la question posée.",
        ],
    },
    Method {
        key: "commentary",
        label: "Commentaire",
        steps: &[("Repérer les passages et les procédés", 5), ("Organiser une interprétation", 3), ("Rédiger et vérifier les citations", 1)],
        parts: &["Commentaire rédigé"],
        guide: &[
            "Choisis des extraits précis et relève les procédés qui produisent un effet dans le texte.",
            "Regroupe les observations par idée et explique l’effet de chaque citation.",
            "Vérifie que les preuves soutiennent ton interprétation.",
        ],
    },
    Method {
        key: "report",
        label: "Rapport",
        steps: &[
            ("Rassembler les sources et les données", 7),
            ("Organiser le plan et les résultats", 5),
            ("Rédiger le rapport", 3),
            ("Vérifier les références et les annexes", 1),
        ],
        parts: &["Rapport", "Annexes demandées"],
        guide: &[
            "Présente la question et la méthode utilisée avant d’exposer les résultats.",
            "Donne un titre aux figures et indique leurs sources.",
            "Vérifie les renvois et l’ordre des annexes.",
        ],
    },
    Method {
        key: "calculation",
        label: "Calcul",
        steps: &[("Relever les données et les unités", 3), ("Écrire le calcul", 2), ("Vérifier le résultat", 1)],
        parts: &["Calculs détaillés"],
        guide: &[
            "Note les grandeurs connues, leurs unités et la grandeur recherchée.",
            "Écris la relation littérale, effectue les conversions puis remplace les variables par leurs valeurs.",
            "Contrôle l’unité et l’ordre de grandeur avant de présenter la réponse.",
        ],
    },
    Method {
        key: "science",
        label: "Compte rendu scientifique",
        steps: &[
            ("Formuler l’hypothèse et préparer le matériel", 6),
            ("Recueillir les observations", 4),
            ("Présenter les résultats et la conclusion", 2),
            ("Vérifier les unités", 1),
        ],
        parts: &["Compte rendu", "Données ou schéma demandés"],
        guide: &[
            "Écris l’hypothèse, le matériel et le protocole avant de relever les mesures.",
            "Sépare les observations mesurées de leur interprétation.",
            "Rapproche la conclusion de l’hypothèse et indique les limites de l’expérience.",
        ],
    },
    Method {
        key: "oral",
        label: "Exposé",
        steps: &[("Rechercher les exemples", 7), ("Structurer la présentation", 5), ("Préparer le support", 3), ("Répéter à voix haute", 1)],
        parts: &["Support de présentation"],
        guide: &[
            "Annonce le sujet et le plan dès le début.",
            "Prépare un exemple et une transition courte pour chaque partie.",
            "Répète à voix haute avec un chronomètre et ajuste les passages trop longs.",
        ],
    },
];

pub fn method(key: &str) -> Option<&'static Method> {
    METHODS.iter().find(|m| m.key == key)
}

pub fn channel_label(key: &str) -> &'static str {
    CHANNELS.iter().find(|c| c.0 == key).map_or("", |c| c.1)
}

/// Listes modifiables ligne à ligne (`mb`), et cochables (`hb`).
pub const LINES: [&str; 4] = ["steps", "parts", "instructions", "questions"];
pub const TOGGLES: [&str; 6] = ["steps", "parts", "instructions", "questions", "criteria", "feedback"];

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-homework[ \t]*\r?\n((?s:.*?))^`{3}[ \t]*$").unwrap());
static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^```asterelle-homework(?:[ \t]|\r?$)").unwrap());
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").unwrap());
static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(19\d{2}|20\d{2}|21\d{2})-\d{2}-\d{2}$").unwrap());
static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]+$").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s+").unwrap());
/// `Db` : puce, case à cocher ou numéro en tête de ligne.
static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:[-*+]\s+(?:\[[ xX]\]\s+)?|\d+[.)]\s+|[a-z][.)]\s+)").unwrap());
/// `Ob` : titre d’une section de consignes.
static SECTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:#{1,6}\s*)?(?:consignes?|travail (?:demandé|à faire)|à rendre|critères(?: d[’']évaluation)?)\s*[:.]?$").unwrap());
/// `kb` : phrase qui commence par un verbe de consigne (`\w` et `\b` ASCII comme en JavaScript).
static VERB: LazyLock<Regex> = LazyLock::new(|| {
    let w = "[A-Za-z0-9_]*";
    Regex::new(&format!(
        r"(?i)^(?:(?:vous|tu)\s+)?(?:lire|relire|rédig{w}|analys{w}|justifi{w}|expliqu{w}|compar{w}|calcul{w}|répond{w}|présent{w}|citez|citer|constru{w}|décri{w}|joign{w}|joindre|identifi{w}|montr{w}|montrer|démontr{w}|détermin{w}|vérifi{w}|remett{w}|rendez|rendre|choisi{w}|indiq{w}|établi{w}|propos{w}|utilis{w}|complét{w}|tracez|tracer|relev{w}|illustr{w}|donnez|donner)(?-u:\b)"
    ))
    .unwrap()
});
/// `Ab` : obligation exprimée dans la phrase.
static DUTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:(?-u:\b)il faut(?-u:\b)|(?-u:\b)(?:doit|doivent|devra|devront|devez|veillez)(?-u:\b)|(?-u:\b)(?:obligatoires?|exigé(?:e|es|s)?|attendu(?:e|es|s)?)(?-u:\b))").unwrap()
});
static CRITERIA_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^critères?$").unwrap());
static POINTS_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^points$").unwrap());
static POINTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]{1,4}(?:[.,][0-9]{1,2})?$").unwrap());

pub fn path(folder: &str) -> String {
    format!("{folder}/{FILE}")
}

pub fn empty() -> Value {
    json!({"version": 1, "works": []})
}

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `lb`.
fn text_ok(v: Option<&Value>, max: usize, required: bool) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| len16(s) <= max && (!required || !s.trim().is_empty()))
}

/// `ub` : une ligne non vide.
fn label_ok(v: Option<&Value>, max: usize) -> bool {
    text_ok(v, max, true) && !v.and_then(Value::as_str).unwrap_or("").contains(['\r', '\n'])
}

/// `fb`.
pub fn date_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| DAY.is_match(s) && valid_date(s))
}

/// `pb`.
fn int_in(v: Option<&Value>, min: i64, max: i64) -> bool {
    v.and_then(Value::as_f64).is_some_and(|n| n.fract() == 0. && n >= min as f64 && n <= max as f64)
}

/// `bb`.
fn line_ok(e: &Value) -> bool {
    text_ok(e.get("title"), 450, true) && e.get("done").is_some_and(Value::is_boolean)
}

/// `xb`.
fn points_ok(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Null) => true,
        Some(v) => v.as_f64().is_some_and(|n| n.is_finite() && (0. ..=1000.).contains(&n)),
        None => false,
    }
}

/// `Cb`.
fn list_ok(v: Option<&Value>, max: usize, f: impl Fn(&Value) -> bool) -> bool {
    let Some(a) = v.and_then(Value::as_array) else { return false };
    a.len() <= max
        && a.iter().all(|e| e.is_object() && e.get("id").and_then(Value::as_str).is_some_and(|i| ID.is_match(i)) && f(e))
        && a.iter().filter_map(|e| e.get("id").and_then(Value::as_str)).collect::<HashSet<_>>().len() == a.len()
}

/// `wb` : validation du cahier.
pub fn validate(e: &Value) -> bool {
    e.get("version").and_then(Value::as_f64) == Some(1.)
        && list_ok(e.get("works"), 350, |w| {
            label_ok(w.get("title"), 140)
                && label_ok(w.get("subject"), 80)
                && label_ok(w.get("topic"), 140)
                && label_ok(w.get("format"), 100)
                && w.get("channel").and_then(Value::as_str).is_some_and(|c| CHANNELS.iter().any(|x| x.0 == c))
                && w.get("method").and_then(Value::as_str).is_some_and(|m| method(m).is_some())
                && date_ok(w.get("due"))
                && int_in(w.get("minutes"), 1, 6000)
                && text_ok(w.get("statement"), 14000, true)
                && (w.get("correction").is_none() || text_ok(w.get("correction"), 14000, false))
                && list_ok(w.get("steps"), 100, |e| line_ok(e) && int_in(e.get("days"), 0, 365))
                && list_ok(w.get("parts"), 100, line_ok)
                && list_ok(w.get("instructions"), 100, line_ok)
                && list_ok(w.get("questions"), 100, line_ok)
                && list_ok(w.get("criteria"), 100, |e| line_ok(e) && points_ok(e.get("points")) && label_ok(e.get("source"), 180))
                && list_ok(w.get("receipts"), 100, |e| date_ok(e.get("on")) && label_ok(e.get("edition"), 120) && text_ok(e.get("proof"), 3000, true))
                && list_ok(w.get("feedback"), 100, |e| date_ok(e.get("on")) && line_ok(e) && text_ok(e.get("quote"), 3000, true))
        })
}

/// `U6`.
fn u6(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str).map_or(String::new(), |s| cut(s.trim(), max))
}

/// Élément d’entraînement (`X6`).
fn practice_entry(kind: &str, t: &Value) -> Result<Value, String> {
    let (title, id) = (u6(t.get("title"), 140), u6(t.get("id"), 72));
    if id.is_empty() || title.is_empty() {
        return Err("Donne un nom à cet élément.".into());
    }
    match kind {
        "hints" => {
            let body = u6(t.get("body"), 1250);
            if body.is_empty() {
                return Err("Écris le texte de l’indice.".into());
            }
            Ok(json!({"id": id, "title": title, "body": body}))
        }
        "reasons" => {
            let (rule, body) = (u6(t.get("rule"), 220), u6(t.get("body"), 1250));
            if rule.is_empty() || body.is_empty() {
                return Err("Relie l’étape à sa règle et explique pourquoi elle s’applique.".into());
            }
            Ok(json!({"id": id, "title": title, "rule": rule, "body": body}))
        }
        "examples" => {
            let body = u6(t.get("body"), 1250);
            if body.is_empty() {
                return Err("Explique pourquoi ce cas entre ou non dans la définition.".into());
            }
            let kind = if t.get("type").and_then(Value::as_str) == Some("counter") { "counter" } else { "example" };
            Ok(json!({"id": id, "title": title, "body": body, "type": kind}))
        }
        _ => Ok(
            json!({"id": id, "title": title, "evidence": u6(t.get("evidence"), 1100), "source": u6(t.get("source"), 500), "draft": u6(t.get("draft"), 3200)}),
        ),
    }
}

fn join_js(a: &[Value]) -> String {
    a.iter()
        .map(|v| match v {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.as_f64().map_or(n.to_string(), |f| if f.fract() == 0. && f.abs() < 1e21 { format!("{}", f as i64) } else { f.to_string() }),
            Value::Array(_) => String::new(),
            Value::Object(_) => "[object Object]".into(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Champs de la fiche d’expérience (`Y6`).
pub const LAB: [(&str, &str); 5] = [
    ("question", "Question à étudier"),
    ("hypothesis", "Hypothèse"),
    ("equipment", "Matériel et méthode"),
    ("observations", "Mesures et observations"),
    ("conclusion", "Conclusion et interprétation"),
];

/// Rubriques d’entraînement en liste.
pub const DRILLS: [&str; 4] = ["hints", "reasons", "examples", "arguments"];

/// Modifie une rubrique d’entraînement (`editor` de `qb`) : fiche ajoutée, remplacée ou retirée,
/// reformulation, expérience ou variantes.
fn drill(current: Option<&Value>, kind: &str, id: &str, f: &Fields, remove: bool, new_id: String) -> Result<Value, String> {
    let mut p = practice(current.filter(|p| truthy(p)).unwrap_or(&json!({})))?;
    let get = |k: &str| f.get(k);
    match kind {
        "rephrase" => {
            let points: Vec<String> = get("points").lines().map(str::to_owned).collect();
            p["rephrase"] = json!({"points": points, "answer": get("answer")});
        }
        "lab" => p["lab"] = Value::Object(LAB.iter().map(|(k, _)| ((*k).to_owned(), json!(get(k)))).collect()),
        "drafts" => p["drafts"] = json!({"original": get("original"), "alternative": get("alternative")}),
        k if DRILLS.contains(&k) => {
            let list = p[k].as_array_mut().ok_or("Cette liste n’est plus disponible.")?;
            let at = list.iter().position(|e| e["id"] == id);
            if at.is_none() && !id.is_empty() {
                return Err("Cette ligne a changé.".into());
            }
            if let (Some(i), true) = (at, remove) {
                list.remove(i);
            } else {
                let mut e: Map<String, Value> =
                    ["title", "body", "rule", "type", "evidence", "source", "draft"].iter().map(|k| ((*k).to_owned(), json!(get(k)))).collect();
                e.insert("id".into(), json!(if at.is_some() { id.to_owned() } else { new_id }));
                let e = practice_entry(k, &Value::Object(e))?;
                match at {
                    Some(i) => list[i] = e,
                    None => list.push(e),
                }
            }
        }
        _ => return Err("Cette liste n’est plus disponible.".into()),
    }
    practice(&p)
}

/// `Z6` : normalise la partie « S’entraîner » d’un devoir.
pub fn practice(e: &Value) -> Result<Value, String> {
    if e.is_null() {
        return Err("Les données d’entraînement sont illisibles.".into());
    }
    let mut out = Map::new();
    for kind in ["hints", "reasons", "examples", "arguments"] {
        let list = match e.get(kind) {
            Some(v) if truthy(v) => match v {
                Value::Array(a) if a.len() <= 30 => a.clone(),
                _ => return Err("Ce devoir peut contenir trente entrées par rubrique.".into()),
            },
            _ => vec![],
        };
        let items = list.iter().map(|t| practice_entry(kind, t)).collect::<Result<Vec<_>, _>>()?;
        if items.iter().filter_map(|i| i["id"].as_str()).collect::<HashSet<_>>().len() != list.len() {
            return Err("Une entrée est en double.".into());
        }
        out.insert(kind.into(), Value::Array(items));
    }
    let rephrase = e.get("rephrase");
    let points = rephrase.and_then(|r| r.get("points")).and_then(Value::as_array).map_or(String::new(), |a| join_js(a));
    let points: Vec<String> = points.split('\n').map(|l| cut(l.trim_end_matches('\r').trim(), 125)).filter(|l| !l.is_empty()).take(20).collect();
    out.insert("rephrase".into(), json!({"points": points, "answer": u6(rephrase.and_then(|r| r.get("answer")), 3200)}));
    let lab = e.get("lab");
    let mut l = Map::new();
    for k in ["question", "hypothesis", "equipment", "observations", "conclusion"] {
        l.insert(k.into(), Value::String(u6(lab.and_then(|x| x.get(k)), 1600)));
    }
    out.insert("lab".into(), Value::Object(l));
    let drafts = e.get("drafts");
    out.insert(
        "drafts".into(),
        json!({"original": u6(drafts.and_then(|d| d.get("original")), 6000), "alternative": u6(drafts.and_then(|d| d.get("alternative")), 6000)}),
    );
    Ok(Value::Object(out))
}

/// `Tb` : lit le cahier ; `None` si le bloc existe mais reste illisible.
pub fn read(text: &str) -> Option<Value> {
    let Some(c) = BLOCK.captures(text) else { return if OPEN.is_match(text) { None } else { Some(empty()) } };
    let mut v: Value = serde_json::from_str(&c[1]).ok()?;
    match v.get_mut("works") {
        Some(Value::Array(works)) => {
            for w in works.iter_mut() {
                if let Some(p) = w.get("practice") {
                    let p = practice(p).ok()?;
                    w["practice"] = p;
                }
            }
        }
        Some(Value::Null) | None => {}
        Some(_) => return None,
    }
    validate(&v).then_some(v)
}

/// `Eb` : écrit le cahier, fins de ligne conservées.
pub fn write(text: &str, book: &Value) -> Result<String, String> {
    if !validate(book) {
        return Err("Les données du cahier de devoirs sont invalides.".into());
    }
    let mut book = book.clone();
    if let Some(works) = book.get_mut("works").and_then(Value::as_array_mut) {
        for w in works.iter_mut() {
            if let Some(p) = w.get("practice").filter(|p| truthy(p)) {
                let p = practice(p)?;
                w["practice"] = p;
            }
        }
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = ["```asterelle-homework", &book.to_string(), "```"].join(nl);
    if let Some(m) = BLOCK.find(text) {
        return Ok(format!("{}{block}{}", &text[..m.start()], &text[m.end()..]));
    }
    if OPEN.is_match(text) {
        return Err("Le bloc des devoirs est inachevé.".into());
    }
    Ok(format!("{text}{}{block}{nl}", if text.ends_with(nl) { nl.to_owned() } else { format!("{nl}{nl}") }))
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        _ => true,
    }
}

/// `gb` : clé de comparaison d’une ligne.
pub fn key(s: &str) -> String {
    let n: String = s.trim().nfc().collect();
    n.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn find<'a>(list: &'a Value, id: &str) -> Option<&'a Value> {
    list.as_array()?.iter().find(|e| e.get("id").and_then(Value::as_str) == Some(id))
}

/// `vb` : remplace l’élément de même identifiant ou l’ajoute.
fn upsert(list: &mut Value, item: Value) {
    let Some(a) = list.as_array_mut() else { return };
    match a.iter_mut().find(|e| e.get("id") == item.get("id")) {
        Some(e) => *e = item,
        None => a.push(item),
    }
}

/// `Fb` : ajoute les lignes nouvelles, sans doublon de texte.
fn merge(list: &Value, add: Vec<Map<String, Value>>, make_id: &mut dyn FnMut() -> String) -> Value {
    let mut seen: HashSet<String> =
        list.as_array().map(|a| a.iter().map(|e| key(e.get("title").and_then(Value::as_str).unwrap_or(""))).collect()).unwrap_or_default();
    let mut out = list.as_array().cloned().unwrap_or_default();
    for mut e in add {
        let k = key(e.get("title").and_then(Value::as_str).unwrap_or(""));
        if seen.insert(k) {
            e.insert("id".into(), Value::String(make_id()));
            e.insert("done".into(), Value::Bool(false));
            out.push(Value::Object(e));
        }
    }
    Value::Array(out)
}

/// Découpe en phrases après « . ! ? ; » suivis d’espaces.
fn sentences(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    let mut prev: Option<char> = None;
    let mut iter = s.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        if c.is_whitespace() && prev.is_some_and(|p| ".!?;".contains(p)) {
            out.push(&s[start..i]);
            let mut end = i + c.len_utf8();
            while let Some(&(j, d)) = iter.peek() {
                if !d.is_whitespace() {
                    break;
                }
                end = j + d.len_utf8();
                iter.next();
            }
            start = end;
            prev = None;
            continue;
        }
        prev = Some(c);
    }
    out.push(&s[start..]);
    out
}

/// `jb` : consignes repérées dans le sujet (40 au plus).
pub fn candidates(statement: &str) -> Vec<String> {
    let mut found: Vec<(String, String)> = vec![];
    let mut in_section = false;
    for raw in statement.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw).trim();
        if SECTION.is_match(line) {
            in_section = true;
            continue;
        }
        if HEADING.is_match(line) {
            in_section = false;
            continue;
        }
        let bullet = BULLET.is_match(line);
        let rest = BULLET.replace(line, "");
        for s in sentences(&rest) {
            let r = s.trim();
            let n = len16(r);
            if !(3..=450).contains(&n) {
                continue;
            }
            if (bullet && in_section) || VERB.is_match(r) || DUTY.is_match(r) {
                let k = key(r);
                match found.iter_mut().find(|f| f.0 == k) {
                    Some(f) => f.1 = r.to_owned(),
                    None => found.push((k, r.to_owned())),
                }
            }
        }
    }
    found.into_iter().take(40).map(|f| f.1).collect()
}

pub(crate) fn num(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

/// `Mb`.
fn points(e: Option<&str>, line: usize) -> Result<Value, String> {
    let Some(e) = e.filter(|e| !e.is_empty()) else { return Ok(Value::Null) };
    if !POINTS.is_match(e) {
        return Err(format!("Vérifie les points à la ligne {line}."));
    }
    let n: f64 = e.replace(',', ".").parse().unwrap_or(f64::NAN);
    if !(0. ..=1000.).contains(&n) {
        return Err(format!("Les points dépassent la limite à la ligne {line}."));
    }
    Ok(num(n))
}

/// `Nb` : grille d’évaluation collée (une ligne par critère, points après une tabulation).
pub fn rubric(content: &str) -> Result<Vec<(String, Value)>, String> {
    let t = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut out = vec![];
    for (i, raw) in t.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw).trim();
        if line.is_empty() || HEADING.is_match(line) || SECTION.is_match(line) {
            continue;
        }
        let cells: Vec<&str> = line.split('\t').collect();
        let title = BULLET.replace(cells[0].trim(), "").into_owned();
        if CRITERIA_HEAD.is_match(&title) && (cells.len() == 1 || POINTS_HEAD.is_match(cells[1].trim())) {
            continue;
        }
        if cells.len() > 2 || len16(&title) > 450 || title.trim().is_empty() {
            return Err(format!("Vérifie le critère à la ligne {}.", i + 1));
        }
        out.push((title, points(cells.get(1).map(|c| c.trim()), i + 1)?));
    }
    if out.is_empty() || out.len() > 60 {
        return Err("La grille doit contenir de 1 à 60 critères.".into());
    }
    Ok(out)
}

/// Champs d’un formulaire, comme `FormData` (`candidate` peut se répéter).
#[derive(Clone, Debug, Default)]
pub struct Fields(pub Vec<(String, String)>);

impl Fields {
    pub fn get(&self, k: &str) -> String {
        self.0.iter().find(|(key, _)| key == k).map_or(String::new(), |(_, v)| v.trim().to_owned())
    }

    pub fn all(&self, k: &str) -> Vec<String> {
        self.0.iter().filter(|(key, _)| key == k).map(|(_, v)| v.clone()).collect()
    }
}

fn digits(s: &str) -> Value {
    if DIGITS.is_match(s) { s.parse::<f64>().map_or(Value::Null, num) } else { Value::Null }
}

/// `Pb` : devoir créé ou modifié.
fn work(f: &Fields, current: Option<&Value>, make_id: &mut dyn FnMut() -> String) -> Result<Value, String> {
    let m = current.and_then(|w| w.get("method")).and_then(Value::as_str).map_or_else(|| f.get("method"), str::to_owned);
    let Some(structure) = method(&m) else { return Err("Choisis une structure de devoir.".into()) };
    let old = |k: &str| current.and_then(|w| w.get(k)).cloned();
    let mut w = Map::new();
    w.insert("id".into(), old("id").unwrap_or_else(|| Value::String(make_id())));
    for k in ["title", "subject", "topic", "format", "channel", "due"] {
        w.insert(k.into(), Value::String(f.get(k)));
    }
    w.insert("minutes".into(), digits(&f.get("minutes")));
    w.insert("statement".into(), Value::String(f.get("statement")));
    w.insert("method".into(), Value::String(m.clone()));
    let steps = old("steps")
        .unwrap_or_else(|| Value::Array(structure.steps.iter().map(|(t, d)| json!({"id": make_id(), "title": t, "days": d, "done": false})).collect()));
    w.insert("steps".into(), steps);
    let parts = old("parts").unwrap_or_else(|| Value::Array(structure.parts.iter().map(|t| json!({"id": make_id(), "title": t, "done": false})).collect()));
    w.insert("parts".into(), parts);
    for k in ["instructions", "criteria", "questions", "receipts", "feedback"] {
        w.insert(k.into(), old(k).unwrap_or_else(|| json!([])));
    }
    w.insert("correction".into(), old("correction").unwrap_or_else(|| json!("")));
    if let Some(p) = old("practice").filter(truthy) {
        w.insert("practice".into(), p);
    }
    Ok(Value::Object(w))
}

/// `Ib` : applique une commande du cahier (`work`, `line`, `toggle`, `extract`, `rubric`,
/// `receipt`, `correction`, `feedback`). Renvoie le cahier et l’identifiant du devoir.
pub fn apply(book: &Value, op: &str, f: &Fields, today: &str, make_id: &mut dyn FnMut() -> String) -> Result<(Value, String), String> {
    let o = f.get("work");
    let works = book.get("works").cloned().unwrap_or_else(|| json!([]));
    let s = find(&works, &o).filter(|_| !o.is_empty());
    if (!o.is_empty() || op != "work") && s.is_none() {
        return Err("Ce devoir n’est plus disponible.".into());
    }
    let c = if op == "work" {
        work(f, s, make_id)?
    } else {
        let mut c = s.cloned().unwrap_or_default();
        let (kind, id) = (f.get("kind"), f.get("id"));
        match op {
            "line" => {
                if !LINES.contains(&kind.as_str()) {
                    return Err("Cette liste n’est plus disponible.".into());
                }
                let t = find(&c[kind.as_str()], &id).filter(|_| !id.is_empty()).cloned();
                if !id.is_empty() && t.is_none() {
                    return Err("Cette ligne a changé.".into());
                }
                let mut n = Map::new();
                n.insert("id".into(), t.as_ref().and_then(|t| t.get("id")).cloned().unwrap_or_else(|| Value::String(make_id())));
                n.insert("title".into(), Value::String(f.get("title")));
                n.insert("done".into(), t.as_ref().and_then(|t| t.get("done")).cloned().unwrap_or(Value::Bool(false)));
                if kind == "steps" {
                    n.insert("days".into(), digits(&f.get("days")));
                }
                upsert(&mut c[kind.as_str()], Value::Object(n));
            }
            "toggle" => {
                if !TOGGLES.contains(&kind.as_str()) {
                    return Err("Cette liste n’est plus disponible.".into());
                }
                let Some(mut t) = find(&c[kind.as_str()], &id).cloned() else { return Err("Cette ligne a changé.".into()) };
                let done = t.get("done").is_some_and(truthy);
                t["done"] = Value::Bool(!done);
                upsert(&mut c[kind.as_str()], t);
            }
            "extract" => {
                let e = candidates(c.get("statement").and_then(Value::as_str).unwrap_or(""));
                let picks = f.all("candidate");
                let ok = !picks.is_empty() && picks.iter().all(|p| DIGITS.is_match(p) && p.parse::<usize>().is_ok_and(|i| i < e.len()));
                if !ok {
                    return Err("Sélectionne les consignes à garder.".into());
                }
                let add = picks
                    .iter()
                    .map(|p| {
                        let mut m = Map::new();
                        m.insert("title".into(), Value::String(e[p.parse::<usize>().unwrap_or(0)].clone()));
                        m
                    })
                    .collect();
                c["instructions"] = merge(&c["instructions"], add, make_id);
            }
            "rubric" => {
                let source = Some(f.get("source")).filter(|s| !s.is_empty()).unwrap_or_else(|| "Grille collée".into());
                let add = rubric(&f.get("content"))?
                    .into_iter()
                    .map(|(title, points)| {
                        let mut m = Map::new();
                        m.insert("title".into(), Value::String(title));
                        m.insert("points".into(), points);
                        m.insert("source".into(), Value::String(source.clone()));
                        m
                    })
                    .collect();
                c["criteria"] = merge(&c["criteria"], add, make_id);
            }
            "receipt" => {
                let r = json!({"id": make_id(), "on": f.get("on"), "edition": f.get("edition"), "proof": f.get("proof")});
                if let Some(a) = c["receipts"].as_array_mut() {
                    a.push(r);
                }
            }
            "practice" => c["practice"] = drill(c.get("practice"), &kind, &id, f, !f.get("remove").is_empty(), make_id())?,
            "correction" => c["correction"] = Value::String(f.get("correction")),
            "feedback" => {
                let r = json!({"id": make_id(), "on": today, "title": f.get("title"), "quote": f.get("quote"), "done": false});
                if let Some(a) = c["feedback"].as_array_mut() {
                    a.push(r);
                }
            }
            _ => return Err("Cette commande du cahier est inconnue.".into()),
        }
        c
    };
    let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut l = book.clone();
    upsert(&mut l["works"], c);
    if !validate(&l) {
        return Err(INVALID.into());
    }
    Ok((l, id))
}

/// `Lb` : étapes de la plus lointaine à la plus proche, avec leur date.
pub fn plan(work: &Value) -> Vec<(Value, String)> {
    let due = work.get("due").and_then(Value::as_str).unwrap_or("");
    let mut steps: Vec<Value> = work.get("steps").and_then(Value::as_array).cloned().unwrap_or_default();
    let days = |s: &Value| s.get("days").and_then(Value::as_i64).unwrap_or(0);
    steps.sort_by_key(|s| std::cmp::Reverse(days(s)));
    steps.into_iter().map(|s| (s.clone(), if valid_date(due) { add_days(due, -days(&s)) } else { String::new() })).collect()
}

/// `Rb` : devoir remis.
pub fn handed_in(work: &Value) -> bool {
    work.get("receipts").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}

fn collate(a: &str, b: &str) -> std::cmp::Ordering {
    fold(a).cmp(&fold(b)).then_with(|| b.cmp(a))
}

/// `zb` : devoirs par date de rendu, puis par titre.
pub fn sorted(book: &Value) -> Vec<Value> {
    let mut works: Vec<Value> = book.get("works").and_then(Value::as_array).cloned().unwrap_or_default();
    let s = |w: &Value, k: &str| w.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    works.sort_by(|a, b| s(a, "due").cmp(&s(b, "due")).then_with(|| collate(&s(a, "title"), &s(b, "title"))));
    works
}

#[derive(Clone, Debug, PartialEq)]
pub struct Week {
    pub monday: String,
    pub minutes: i64,
    pub works: Vec<String>,
}

/// `Bb` : charge de travail par semaine de rendu, devoirs non remis.
pub fn weeks(book: &Value) -> Vec<Week> {
    let mut out: Vec<Week> = vec![];
    for w in sorted(book).iter().filter(|w| !handed_in(w)) {
        let due = w.get("due").and_then(Value::as_str).unwrap_or("");
        let m = monday(due);
        let minutes = w.get("minutes").and_then(Value::as_i64).unwrap_or(0);
        let id = w.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
        match out.iter_mut().find(|x| x.monday == m) {
            Some(x) => {
                x.minutes += minutes;
                x.works.push(id);
            }
            None => out.push(Week { monday: m, minutes, works: vec![id] }),
        }
    }
    out
}

/// `Vb` : « 1 h 5 min ».
pub fn duration(minutes: i64) -> String {
    let (h, m) = (minutes / 60, minutes % 60);
    let mut out = String::new();
    if h != 0 {
        out = format!("{h} h");
    }
    if m != 0 {
        if h != 0 {
            out.push(' ');
        }
        out.push_str(&format!("{m} min"));
    }
    out
}

/// `G6` : minuscules sans accents.
pub(crate) fn fold(s: &str) -> String {
    s.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]+(?:’\p{L}+)?").unwrap());

/// `K6` : mots d’un texte.
pub fn words(s: &str) -> Vec<String> {
    WORD.find_iter(&fold(s)).map(|m| m.as_str().to_owned()).collect()
}

/// `q6` : mots trop courants pour compter.
static STOP: LazyLock<HashSet<String>> = LazyLock::new(|| {
    "allez ainsi alors après assez aucun aussi aux avec avoir c’est dans déjà depuis donc elle elles encore entre est étaient être eux fait faire faut il ils leur leurs lui mais même moins nous notre on par parce pas pendant plus pour puis quand quel quelle quels quelles quoi sans sera seulement ses sous sur tant tous tout très trop une vers vous votre voici"
        .split(' ')
        .map(fold)
        .collect()
});

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub point: String,
    pub present: usize,
    pub total: usize,
    pub found: bool,
}

/// `$6` : chaque idée à reformuler est-elle reprise dans la réponse ? (55 % des mots utiles)
pub fn rephrase(points: &[String], answer: &str) -> Vec<Point> {
    let have: HashSet<String> = words(answer).into_iter().collect();
    points
        .iter()
        .map(|p| {
            let useful: Vec<String> = words(p).into_iter().filter(|w| w.chars().count() > 2 && !STOP.contains(w)).collect();
            let present = useful.iter().filter(|w| have.contains(*w)).count();
            let total = useful.len();
            Point { point: p.clone(), present, total, found: total > 0 && present as f64 >= (total as f64 * 0.55).ceil() }
        })
        .collect()
}

/// `tb` : mots de quatre lettres ou plus écrits au moins trois fois, seize au plus.
pub fn repeated(s: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for w in words(s).into_iter().filter(|w| w.encode_utf16().count() >= 4 && !STOP.contains(w)) {
        match out.iter_mut().find(|o| o.0 == w) {
            Some(o) => o.1 += 1,
            None => out.push((w, 1)),
        }
    }
    out.retain(|o| o.1 >= 3);
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.replace('’', "").cmp(&b.0.replace('’', ""))));
    out.truncate(16);
    out
}
