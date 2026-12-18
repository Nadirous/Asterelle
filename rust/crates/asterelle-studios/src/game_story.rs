//! « Récit du jeu » de la 0.8.2 : carnet `asterelle-game-story` de la note `Récit du jeu.md`.
//! Scènes reliées par des choix (objet requis, choix préalable, objet obtenu, objectif),
//! personnages, vocabulaire du monde, indices et chronologie ; vérification des branches, essai
//! du récit, durée des répliques et export CSV pour le doublage.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

pub use crate::carnet::Fields;
use crate::carnet::{self, Field, FieldKind as K, f};
use crate::portfolio::{cut, js_number};

static FENCE: LazyLock<Regex> = LazyLock::new(|| carnet::fence(NAME));
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)*").expect("mot"));
const NAME: &str = "asterelle-game-story";

pub const UNREADABLE: &str = "Le bloc du récit est illisible. Ouvre la note du projet pour le corriger.";
pub const MAX_ROWS: usize = 140;
pub const MAX_CHOICES: usize = 20;

/// Collections : clé, titre du formulaire.
pub const KINDS: [(&str, &str); 6] = [
    ("scenes", "Scène du récit"),
    ("choices", "Choix du joueur"),
    ("characters", "Personnage"),
    ("terms", "Terme du monde"),
    ("clues", "Indice narratif"),
    ("events", "Événement du récit"),
];

/// Onglets.
pub const TABS: [(&str, &str); 5] =
    [("graph", "Dialogues"), ("play", "Essayer le récit"), ("people", "Personnages et vocabulaire"), ("clues", "Indices"), ("timeline", "Chronologie")];

/// Rythmes de lecture (mots par minute).
pub const SPEEDS: [(u32, &str); 3] = [(110, "Posé · 110 mots/min"), (145, "Naturel · 145 mots/min"), (190, "Rapide · 190 mots/min")];

/// Champs saisis de chaque collection (libellés et forme pour le formulaire) ; les listes
/// (personnage, scène suivante, choix préalable…) sont proposées par l’écran.
const SCENES: [Field; 7] = [
    f("title", "Nom de la scène", K::Text(130), true),
    f("speaker", "Personnage", K::Text(64), false),
    f("chapter", "Chapitre", K::Count(1, 100), true),
    f("line", "Réplique", K::Long(2000), true),
    f("context", "Contexte pour le doublage", K::Long(500), false),
    f("pause", "Pause après la réplique (s)", K::Count(0, 45), true),
    f("ending", "Cette scène termine le récit", K::Text(3), false),
];

const CHOICES: [Field; 6] = [
    f("label", "Texte du choix", K::Text(130), true),
    f("target", "Scène suivante", K::Text(64), true),
    f("item", "Objet requis", K::Text(80), false),
    f("prior", "Choix préalable", K::Text(64), false),
    f("gives", "Objet obtenu", K::Text(80), false),
    f("objective", "Objectif débloqué", K::Text(190), false),
];

const CHARACTERS: [Field; 4] = [
    f("name", "Nom du personnage", K::Text(130), true),
    f("role", "Rôle dans le récit", K::Long(400), true),
    f("arc", "Évolution prévue", K::Long(700), false),
    f("voice", "Indication de jeu pour la voix", K::Long(400), false),
];

const TERMS: [Field; 3] = [
    f("title", "Terme de référence", K::Text(66), true),
    f("meaning", "Définition", K::Long(400), true),
    f("aliases", "Variantes séparées par des virgules", K::Text(370), false),
];

const CLUES: [Field; 5] = [
    f("title", "Nom de l’indice", K::Text(130), true),
    f("found", "Première apparition", K::Text(64), true),
    f("reveal", "Révélation du sens", K::Text(64), true),
    f("solved", "Moment de résolution", K::Text(64), true),
    f("notes", "Notes sur l’indice", K::Long(600), false),
];

const EVENTS: [Field; 6] = [
    f("title", "Nom de l’événement", K::Text(130), true),
    f("scene", "Scène liée", K::Text(64), true),
    f("day", "Jour de l’histoire", K::Count(0, 999), true),
    f("hour", "Heure de l’histoire", K::Count(0, 23), true),
    f("after", "Doit arriver après", K::Text(64), false),
    f("notes", "Notes de chronologie", K::Long(550), false),
];

pub fn fields(kind: &str) -> &'static [Field] {
    match kind {
        "scenes" => &SCENES,
        "choices" => &CHOICES,
        "characters" => &CHARACTERS,
        "terms" => &TERMS,
        "clues" => &CLUES,
        "events" => &EVENTS,
        _ => &[],
    }
}

pub fn book_path(folder: &str) -> String {
    format!("{folder}/Récit du jeu.md")
}

pub fn fresh() -> Value {
    json!({"version": 1, "start": "", "scenes": [], "characters": [], "terms": [], "clues": [], "events": []})
}

/// `sw` : texte nettoyé et coupé (130 unités par défaut).
fn sw(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str).map_or(String::new(), |s| cut(s.trim(), max))
}

fn cw(v: Option<&Value>) -> String {
    sw(v, 64)
}

/// `lw` : entier borné, valeur par défaut si absent ou non entier.
fn lw(v: Option<&Value>, lo: f64, hi: f64, default: i64) -> Value {
    let n = match v {
        None => f64::NAN,
        Some(Value::String(s)) if s.is_empty() => f64::NAN,
        Some(x) => js_number(x),
    };
    if n.is_finite() && n.fract() == 0. { Value::from(n.clamp(lo, hi) as i64) } else { Value::from(default) }
}

fn need(value: String, what: &str) -> Result<Value, String> {
    if value.is_empty() { Err(format!("Renseigne {what}.")) } else { Ok(Value::String(value)) }
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Map<_, _>>())
}

/// `pw` : scène (les choix sont gardés tels quels, normalisés à part).
pub fn scene(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    let ending = matches!(g("ending"), Some(Value::Bool(true))) || g("ending").and_then(Value::as_str) == Some("yes");
    let choices = match g("choices") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => json!([]),
        Some(Value::String(s)) if s.is_empty() => json!([]),
        Some(Value::Number(n)) if n.as_f64() == Some(0.) => json!([]),
        Some(v) => v.clone(),
    };
    Ok(obj(vec![
        ("id", Value::String(cw(g("id")))),
        ("title", need(sw(g("title"), 130), "le nom de la scène")?),
        ("speaker", Value::String(cw(g("speaker")))),
        ("chapter", lw(g("chapter"), 1., 100., 1)),
        ("line", need(sw(g("line"), 2000), "la réplique")?),
        ("context", Value::String(sw(g("context"), 500))),
        ("pause", lw(g("pause"), 0., 45., 0)),
        ("ending", Value::Bool(ending)),
        ("choices", choices),
    ]))
}

/// `mw` : choix du joueur.
pub fn choice(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    Ok(obj(vec![
        ("id", Value::String(cw(g("id")))),
        ("label", need(sw(g("label"), 130), "le texte du choix")?),
        ("target", need(cw(g("target")), "la scène suivante")?),
        ("item", Value::String(sw(g("item"), 80))),
        ("prior", Value::String(cw(g("prior")))),
        ("gives", Value::String(sw(g("gives"), 80))),
        ("objective", Value::String(sw(g("objective"), 190))),
    ]))
}

pub fn character(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    Ok(obj(vec![
        ("id", Value::String(cw(g("id")))),
        ("name", need(sw(g("name"), 130), "le nom du personnage")?),
        ("role", need(sw(g("role"), 400), "son rôle dans le récit")?),
        ("arc", Value::String(sw(g("arc"), 700))),
        ("voice", Value::String(sw(g("voice"), 400))),
    ]))
}

/// `gw` : terme ; `aliases` arrive en texte séparé par des virgules.
pub fn term(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    let mut aliases: Vec<String> = Vec::new();
    for a in sw(g("aliases"), 370).split(',') {
        let a = cut(a.trim(), 66);
        if !a.is_empty() && !aliases.contains(&a) {
            aliases.push(a);
        }
    }
    aliases.truncate(10);
    Ok(obj(vec![
        ("id", Value::String(cw(g("id")))),
        ("title", need(sw(g("title"), 66), "le terme")?),
        ("meaning", need(sw(g("meaning"), 400), "sa définition")?),
        ("aliases", json!(aliases)),
    ]))
}

pub fn clue(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    Ok(obj(vec![
        ("id", Value::String(cw(g("id")))),
        ("title", need(sw(g("title"), 130), "l’indice")?),
        ("found", need(cw(g("found")), "la première apparition")?),
        ("reveal", need(cw(g("reveal")), "la scène qui révèle son sens")?),
        ("solved", need(cw(g("solved")), "la résolution")?),
        ("notes", Value::String(sw(g("notes"), 600))),
    ]))
}

pub fn event(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    Ok(obj(vec![
        ("id", Value::String(cw(g("id")))),
        ("title", need(sw(g("title"), 130), "le nom de l’événement")?),
        ("scene", need(cw(g("scene")), "la scène liée")?),
        ("day", lw(g("day"), 0., 999., 0)),
        ("hour", lw(g("hour"), 0., 23., 0)),
        ("after", Value::String(cw(g("after")))),
        ("notes", Value::String(sw(g("notes"), 550))),
    ]))
}

/// Normalise une fiche d’une collection.
pub fn row(kind: &str, e: &Value) -> Result<Value, String> {
    match kind {
        "scenes" => scene(e),
        "choices" => choice(e),
        "characters" => character(e),
        "terms" => term(e),
        "clues" => clue(e),
        "events" => event(e),
        _ => Err(UNREADABLE.into()),
    }
}

/// `Array.prototype.join(', ')` sur un tableau JSON.
fn joined(v: &Value) -> Option<Value> {
    match v {
        Value::Null => None,
        Value::Array(a) => Some(Value::String(
            a.iter()
                .map(|x| match x {
                    Value::Null => String::new(),
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
        )),
        _ => Some(Value::Bool(false)),
    }
}

pub fn read(text: &str) -> Result<Value, &'static str> {
    let Some(c) = FENCE.captures(text) else { return Ok(fresh()) };
    let data: Value = serde_json::from_str(&c[1]).map_err(|_| UNREADABLE)?;
    if data.get("version") != Some(&json!(1)) {
        return Err(UNREADABLE);
    }
    let list = |k: &str| data.get(k).and_then(Value::as_array).filter(|a| a.len() <= MAX_ROWS).ok_or(UNREADABLE);
    let (scenes_raw, characters, terms, clues, events) = (list("scenes")?, list("characters")?, list("terms")?, list("clues")?, list("events")?);
    let bad = |_| UNREADABLE;
    let (mut seen, mut seen_choices) = (HashSet::new(), HashSet::new());
    let mut scenes = Vec::new();
    for raw in scenes_raw {
        if !raw.is_object() {
            return Err(UNREADABLE);
        }
        let mut s = scene(raw).map_err(bad)?;
        let id = s["id"].as_str().unwrap_or("").to_owned();
        let choices = s["choices"].as_array().filter(|a| a.len() <= MAX_CHOICES).ok_or(UNREADABLE)?.clone();
        if id.is_empty() || !seen.insert(id) {
            return Err(UNREADABLE);
        }
        let mut out = Vec::new();
        for c in &choices {
            if !c.is_object() {
                return Err(UNREADABLE);
            }
            let c = choice(c).map_err(bad)?;
            let cid = c["id"].as_str().unwrap_or("").to_owned();
            if cid.is_empty() || !seen_choices.insert(cid) {
                return Err(UNREADABLE);
            }
            out.push(c);
        }
        s["choices"] = Value::Array(out);
        scenes.push(s);
    }
    let map = |rows: &Vec<Value>, f: fn(&Value) -> Result<Value, String>, alias: bool| -> Result<Vec<Value>, &'static str> {
        let mut ids = HashSet::new();
        let mut out = Vec::new();
        for r in rows {
            if !r.is_object() {
                return Err(UNREADABLE);
            }
            let mut r = r.clone();
            if alias {
                match r.get("aliases").map(joined) {
                    Some(Some(Value::Bool(false))) => return Err(UNREADABLE),
                    Some(Some(v)) => r["aliases"] = v,
                    _ => {
                        r.as_object_mut().map(|o| o.remove("aliases"));
                    }
                }
            }
            let r = f(&r).map_err(|_| UNREADABLE)?;
            let id = r["id"].as_str().unwrap_or("").to_owned();
            if id.is_empty() || !ids.insert(id) {
                return Err(UNREADABLE);
            }
            out.push(r);
        }
        Ok(out)
    };
    Ok(json!({
        "version": 1,
        "start": cw(data.get("start")),
        "scenes": scenes,
        "characters": map(characters, character, false)?,
        "terms": map(terms, term, true)?,
        "clues": map(clues, clue, false)?,
        "events": map(events, event, false)?,
    }))
}

pub fn write(text: &str, book: &Value) -> String {
    carnet::write(&FENCE, NAME, text, book)
}

fn rows<'a>(book: &'a Value, key: &str) -> &'a [Value] {
    book[key].as_array().map_or(&[], Vec::as_slice)
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// Scène de départ : `start`, sinon la première.
pub fn start(book: &Value) -> Option<&str> {
    let first = rows(book, "scenes").first().map(|x| s(x, "id"));
    Some(book["start"].as_str().filter(|x| !x.is_empty())).flatten().or(first)
}

/// Enregistre une fiche ; `scene` : scène qui contient un choix.
pub fn save(book: &Value, kind: &str, fields: &Fields, scene_id: Option<&str>, fresh_id: impl FnOnce() -> String) -> Result<Value, String> {
    let id = fields.get("id").and_then(Value::as_str).unwrap_or("");
    let parent = if kind == "choices" {
        Some(rows(book, "scenes").iter().find(|x| Some(s(x, "id")) == scene_id).ok_or("Choisis la scène qui contient le dialogue.")?)
    } else {
        None
    };
    if matches!(kind, "clues" | "events") && rows(book, "scenes").is_empty() {
        return Err("Ajoute au moins une scène dans Dialogues.".into());
    }
    let list: &[Value] = match parent {
        Some(p) => p["choices"].as_array().map_or(&[], Vec::as_slice),
        None => rows(book, kind),
    };
    let existing = (!id.is_empty()).then(|| list.iter().find(|r| s(r, "id") == id)).flatten();
    let mut merged = existing.cloned().unwrap_or_else(|| json!({}));
    for (k, v) in fields {
        merged[k.as_str()] = v.clone();
    }
    merged["id"] = Value::String(existing.map_or_else(fresh_id, |_| id.to_owned()));
    if kind == "scenes" {
        merged["ending"] = Value::Bool(fields.get("ending").and_then(Value::as_str) == Some("yes"));
    }
    let r = row(kind, &merged)?;
    let mut out = book.clone();
    if let Some(p) = parent {
        if list.len() >= MAX_CHOICES && existing.is_none() {
            return Err("Cet écran propose déjà 20 choix.".into());
        }
        let choices: Vec<Value> = match existing {
            Some(_) => list.iter().map(|x| if x["id"] == r["id"] { r.clone() } else { x.clone() }).collect(),
            None => list.iter().cloned().chain(std::iter::once(r)).collect(),
        };
        let pid = p["id"].clone();
        out["scenes"] = Value::Array(
            rows(book, "scenes")
                .iter()
                .map(|x| {
                    let mut x = x.clone();
                    if x["id"] == pid {
                        x["choices"] = Value::Array(choices.clone());
                    }
                    x
                })
                .collect(),
        );
    } else {
        if existing.is_none() && list.len() >= MAX_ROWS {
            return Err(format!("Ce récit contient déjà {MAX_ROWS} fiches de ce type."));
        }
        out[kind] = Value::Array(match existing {
            Some(_) => list.iter().map(|x| if x["id"] == r["id"] { r.clone() } else { x.clone() }).collect(),
            None => list.iter().cloned().chain(std::iter::once(r.clone())).collect(),
        });
        if kind == "scenes" && carnet::blank(&out["start"]) {
            out["start"] = r["id"].clone();
        }
    }
    Ok(out)
}

/// Définit la scène de départ.
pub fn set_start(book: &Value, id: &str) -> Option<Value> {
    rows(book, "scenes").iter().any(|x| s(x, "id") == id).then(|| {
        let mut out = book.clone();
        out["start"] = json!(id);
        out
    })
}

/// Vérification des branches : scènes sans accès, sans issue, choix vers une scène absente.
pub struct Branches<'a> {
    pub unreachable: Vec<&'a Value>,
    pub blocked: Vec<&'a Value>,
    pub broken: Vec<(&'a Value, &'a Value)>,
}

pub fn branches(book: &Value) -> Branches<'_> {
    let scenes = rows(book, "scenes");
    let by_id: HashMap<&str, &Value> = scenes.iter().map(|x| (s(x, "id"), x)).collect();
    let mut incoming: HashMap<&str, Vec<&str>> = scenes.iter().map(|x| (s(x, "id"), Vec::new())).collect();
    let (mut broken, mut endings) = (Vec::new(), Vec::new());
    for sc in scenes {
        if sc["ending"] == true {
            endings.push(s(sc, "id"));
        }
        for c in sc["choices"].as_array().into_iter().flatten() {
            match incoming.get_mut(s(c, "target")) {
                Some(list) => list.push(s(sc, "id")),
                None => broken.push((sc, c)),
            }
        }
    }
    let walk = |seeds: Vec<&str>, next: &dyn Fn(&str) -> Vec<String>| {
        let mut seen: HashSet<String> = HashSet::new();
        let mut queue: Vec<String> = seeds.into_iter().map(str::to_owned).collect();
        let mut i = 0;
        while i < queue.len() {
            let a = queue[i].clone();
            if !seen.contains(&a) && by_id.contains_key(a.as_str()) {
                seen.insert(a.clone());
                queue.extend(next(&a));
            }
            i += 1;
        }
        seen
    };
    let forward = |id: &str| by_id[id]["choices"].as_array().into_iter().flatten().map(|c| s(c, "target").to_owned()).collect::<Vec<_>>();
    let backward = |id: &str| incoming.get(id).map(|l| l.iter().map(|x| (*x).to_owned()).collect()).unwrap_or_default();
    let reach = walk(start(book).into_iter().collect(), &forward);
    let exits = walk(endings, &backward);
    Branches {
        unreachable: scenes.iter().filter(|x| !reach.contains(s(x, "id"))).collect(),
        blocked: scenes.iter().filter(|x| !exits.contains(s(x, "id"))).collect(),
        broken,
    }
}

/// Mots d’une réplique et durée de lecture en secondes.
pub fn timing(scene: &Value, wpm: u32) -> (usize, f64) {
    let words = WORD.find_iter(s(scene, "line")).count();
    (words, words as f64 * 60. / f64::from(wpm) + scene["pause"].as_f64().unwrap_or(0.))
}

/// Clé sans accents ni casse (`dw`).
pub fn key(v: &str) -> String {
    crate::game_tests::term_key(v)
}

/// Variantes d’un terme présentes dans une réplique (`Nw`).
pub fn variants_in<'a>(scene: &Value, term: &'a Value) -> Vec<&'a str> {
    let line = key(s(scene, "line"));
    term["aliases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|a| {
            let k = key(a);
            !k.is_empty() && Regex::new(&format!(r"(^|[^\p{{L}}\p{{N}}]){}([^\p{{L}}\p{{N}}]|$)", regex::escape(&k))).is_ok_and(|re| re.is_match(&line))
        })
        .collect()
}

/// Alertes de chronologie : (événement, message).
pub fn timeline_warnings(book: &Value) -> Vec<(&Value, String)> {
    let events = rows(book, "events");
    let by_id: HashMap<&str, &Value> = events.iter().map(|e| (s(e, "id"), e)).collect();
    let chapters: HashMap<&str, f64> = rows(book, "scenes").iter().map(|x| (s(x, "id"), x["chapter"].as_f64().unwrap_or(0.))).collect();
    let at = |e: &Value| e["day"].as_f64().unwrap_or(0.) * 24. + e["hour"].as_f64().unwrap_or(0.);
    let mut out = Vec::new();
    for ev in events {
        let before = by_id.get(s(ev, "after")).copied();
        if !s(ev, "after").is_empty() && before.is_none() {
            out.push((ev, "Préalable introuvable".to_owned()));
        }
        if let Some(b) = before {
            let later_chapter = matches!((chapters.get(s(b, "scene")), chapters.get(s(ev, "scene"))), (Some(x), Some(y)) if x > y);
            if at(b) > at(ev) || later_chapter {
                out.push((ev, format!("Le préalable « {} » arrive après l’événement.", s(b, "title"))));
            }
        }
        let mut seen: HashSet<&str> = HashSet::from([s(ev, "id")]);
        let mut cur = before;
        while let Some(c) = cur {
            if seen.contains(s(c, "id")) {
                break;
            }
            seen.insert(s(c, "id"));
            cur = by_id.get(s(c, "after")).copied();
        }
        if cur.is_some() {
            out.push((ev, "Le lien de causalité forme une boucle.".to_owned()));
        }
    }
    out
}

/// Événements par jour puis heure.
pub fn sorted_events(book: &Value) -> Vec<&Value> {
    let mut out: Vec<&Value> = rows(book, "events").iter().collect();
    let n = |e: &Value, k: &str| e[k].as_f64().unwrap_or(0.);
    out.sort_by(|a, b| n(a, "day").total_cmp(&n(b, "day")).then(n(a, "hour").total_cmp(&n(b, "hour"))));
    out
}

/// Répliques pour le doublage (CSV `;`, BOM, cellules protégées des formules).
pub fn csv(book: &Value) -> String {
    let people: HashMap<&str, &Value> = rows(book, "characters").iter().map(|c| (s(c, "id"), c)).collect();
    let mut lines: Vec<Vec<String>> =
        vec![["ID de scène", "Scène", "Chapitre", "Personnage", "Réplique", "Contexte", "Indication de jeu", "Pause (s)"].map(str::to_owned).to_vec()];
    for sc in rows(book, "scenes") {
        let who = people.get(s(sc, "speaker"));
        lines.push(vec![
            s(sc, "id").to_owned(),
            s(sc, "title").to_owned(),
            carnet::shown(&sc["chapter"]),
            who.map(|c| s(c, "name").to_owned()).unwrap_or_default(),
            s(sc, "line").to_owned(),
            s(sc, "context").to_owned(),
            who.map(|c| s(c, "voice").to_owned()).unwrap_or_default(),
            carnet::shown(&sc["pause"]),
        ]);
    }
    let cell = |t: &str| {
        let risky = t.trim_start_matches(|c: char| c.is_whitespace() && !matches!(c, '\t' | '\r')).starts_with(['=', '@', '+', '-', '\t', '\r']);
        format!("\"{}\"", if risky { format!("'{t}") } else { t.to_owned() }.replace('"', "\"\""))
    };
    format!("\u{feff}{}\r\n", lines.iter().map(|l| l.iter().map(|c| cell(c)).collect::<Vec<_>>().join(";")).collect::<Vec<_>>().join("\r\n"))
}

/// Partie en cours dans l’essai du récit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Play {
    pub scene: String,
    /// Objets obtenus : (clé, libellé), dans l’ordre.
    pub items: Vec<(String, String)>,
    pub choices: HashSet<String>,
    pub objectives: Vec<String>,
    pub route: Vec<String>,
}

impl Play {
    /// Scène affichée.
    pub fn current<'a>(&self, book: &'a Value) -> Option<&'a Value> {
        let scenes = rows(book, "scenes");
        let want = if self.scene.is_empty() { book["start"].as_str().unwrap_or("") } else { &self.scene };
        scenes.iter().find(|x| s(x, "id") == want).or_else(|| scenes.first())
    }

    /// Un choix est-il ouvert (`Sw`) ?
    pub fn open(&self, c: &Value) -> bool {
        (s(c, "item").is_empty() || self.items.iter().any(|(k, _)| *k == key(s(c, "item"))))
            && (s(c, "prior").is_empty() || self.choices.contains(s(c, "prior")))
    }

    /// Fait un choix de la scène affichée ; faux s’il est fermé.
    pub fn pick(&mut self, book: &Value, choice_id: &str) -> bool {
        let Some(scene) = self.current(book) else { return false };
        let Some(c) = scene["choices"].as_array().into_iter().flatten().find(|c| s(c, "id") == choice_id) else { return false };
        let exists = rows(book, "scenes").iter().any(|x| s(x, "id") == s(c, "target"));
        if !self.open(c) || !exists || scene["ending"] == true {
            return false;
        }
        self.scene = s(c, "target").to_owned();
        self.choices.insert(choice_id.to_owned());
        self.route.push(s(c, "label").to_owned());
        if !s(c, "gives").is_empty() {
            let k = key(s(c, "gives"));
            match self.items.iter_mut().find(|(x, _)| *x == k) {
                Some(slot) => slot.1 = s(c, "gives").to_owned(),
                None => self.items.push((k, s(c, "gives").to_owned())),
            }
        }
        let objective = s(c, "objective");
        if !objective.is_empty() && !self.objectives.iter().any(|o| o == objective) {
            self.objectives.push(objective.to_owned());
        }
        true
    }
}
