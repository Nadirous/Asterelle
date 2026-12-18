//! « Essais du jeu » de la 0.8.2 (`game-tests.mjs`) : carnet `asterelle-game-tests` de la note
//! `Essais du jeu.md` avec groupes de testeurs, retours, vocabulaire commun, durées prévues,
//! scénarios (vérifications Studio et commandes rejouées), suivi des joueurs et entretien.
//!
//! Comme la 0.8.2, le carnet est normalisé à la lecture puis réécrit entier.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use asterelle_core::disk::collation_key;
use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::drawing::num;
use crate::portfolio::{cut, js_number};

static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-game-tests[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z2-9]{6,12}$").expect("code"));
static CLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(?:[01][0-9]|2[0-3]):[0-5][0-9]|[0-9]{1,3} min)$").expect("heure"));
static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("date"));
static LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\r?\n").expect("lignes"));

pub const UNREADABLE: &str = "Le carnet de test est illisible. Ouvre la note Essais du jeu pour corriger son bloc.";
pub const MAX_REPLAY_COMMANDS: usize = 6;
pub const MAX_STUDIO_CHECKS: usize = 6;

/// Types de retour (`reportTypes`).
pub const REPORT_TYPES: [(&str, &str); 5] =
    [("bug", "Bug"), ("feedback", "Avis joueur"), ("hesitation", "Hésitation"), ("workaround", "Contournement"), ("success", "Réussite")];
/// Résultats de scénario (`scenarioResults`).
pub const RESULTS: [(&str, &str); 3] = [("pending", "À jouer"), ("passed", "Réussi"), ("failed", "À corriger")];
/// Actions rejouées (`replayActions`).
pub const ACTIONS: [(&str, &str); 3] = [("walk", "Rejoindre un objet"), ("jump", "Sauter"), ("wait", "Attendre")];
/// Modes de test (`replayPlatforms`).
pub const PLATFORMS: [(&str, &str); 2] = [("any", "Sans émulation"), ("mobile", "Mobile")];

pub type Fields = Map<String, Value>;

/// Libellé d’une clé dans une liste `(clé, libellé)`.
pub fn label(list: &[(&'static str, &'static str)], key: &str) -> &'static str {
    list.iter().find(|(k, _)| *k == key).map_or("", |(_, l)| l)
}

fn known(list: &[(&str, &str)], v: Option<&Value>) -> Option<String> {
    let key = v?.as_str()?;
    list.iter().any(|(k, _)| *k == key).then(|| key.to_owned())
}

/// `bounded` : texte nettoyé et coupé, vide pour une valeur non textuelle.
fn bounded(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str).map_or(String::new(), |s| cut(s.trim(), max))
}

fn field<'a>(f: &'a Fields, key: &str) -> Option<&'a Value> {
    f.get(key)
}

fn required(value: String, message: &'static str) -> Result<String, &'static str> {
    if value.is_empty() { Err(message) } else { Ok(value) }
}

fn number(v: Option<&Value>) -> f64 {
    v.map_or(f64::NAN, js_number)
}

fn integer(n: f64) -> bool {
    n.is_finite() && n.fract() == 0.
}

/// `termKey` : sans accents ni casse.
pub fn term_key(value: &str) -> String {
    value.trim().nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// `freshTests`.
pub fn fresh() -> Value {
    json!({"version": 1, "groups": [], "reports": [], "terms": [], "plans": [], "scenarios": [], "activity": [], "interview": ""})
}

/// `gameTestsPath`.
pub fn book_path(folder: &str) -> String {
    format!("{folder}/Essais du jeu.md")
}

/// `groupFrom`.
pub fn group(f: &Fields) -> Result<Value, &'static str> {
    let grant = bounded(field(f, "code"), 14).to_uppercase();
    let used = bounded(field(f, "used"), 14).to_uppercase();
    if !CODE.is_match(&grant) || (!used.is_empty() && !CODE.is_match(&used)) {
        return Err("Choisis un code de 6 à 12 caractères avec des lettres ou des chiffres de 2 à 9.");
    }
    Ok(json!({
        "id": bounded(field(f, "id"), 64),
        "name": required(bounded(field(f, "name"), 120), "Indique le nom du groupe.")?,
        "version": required(bounded(field(f, "version"), 72), "Indique la version attribuée au groupe.")?,
        "code": grant,
        "used": used,
        "notes": bounded(field(f, "notes"), 500),
    }))
}

/// Liste séparée par des virgules, sans doublon, 8 termes au plus.
fn terms(v: Option<&Value>, max: usize) -> Vec<String> {
    let mut seen = Vec::new();
    for term in bounded(v, max).split(',') {
        let term = cut(term.trim(), 50);
        if !term.is_empty() && !seen.contains(&term) {
            seen.push(term);
        }
    }
    seen.truncate(8);
    seen
}

/// Date ISO comme `new Date(when).toISOString()`, ou maintenant.
fn instant(v: Option<&Value>, now: &str) -> String {
    let parsed = v.and_then(Value::as_str).and_then(|s| {
        chrono::DateTime::parse_from_rfc3339(s.trim())
            .ok()
            .map(|d| d.with_timezone(&chrono::Utc))
            .or_else(|| chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(0, 0, 0)).map(|d| d.and_utc()))
    });
    parsed.map_or_else(|| now.to_owned(), |d| d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}

/// Instant présent au format `toISOString`.
pub fn now_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

/// `reportFrom` ; `groups` sont les groupes du carnet.
pub fn report(f: &Fields, groups: &[Value], now: &str) -> Result<Value, &'static str> {
    let kind = known(&REPORT_TYPES, field(f, "type")).ok_or("Choisis le type du retour.")?;
    let group = bounded(field(f, "group"), 64);
    let version = bounded(field(f, "version"), 72);
    if !group.is_empty() && !groups.iter().any(|g| g["id"] == group.as_str()) {
        return Err("Ce groupe n’existe plus.");
    }
    let player = bounded(field(f, "player"), 80);
    let scene = required(bounded(field(f, "scene"), 100), "Indique le niveau ou la scène.")?;
    let moment = bounded(field(f, "moment"), 125);
    let minute = field(f, "minute").and_then(Value::as_str).filter(|m| CLOCK.is_match(m)).unwrap_or("").to_owned();
    let expected = bounded(field(f, "expected"), 900);
    let steps = bounded(field(f, "steps"), 1600);
    let body = required(bounded(field(f, "body"), 1600), "Décris ce que tu as observé.")?;
    if kind == "bug" && (steps.is_empty() || expected.is_empty() || (version.is_empty() && group.is_empty())) {
        return Err("Pour un bug, indique la version ou le groupe, les étapes et le résultat attendu.");
    }
    if kind == "feedback" && (moment.is_empty() || player.is_empty()) {
        return Err("Pour un avis, indique le moment ou la mécanique et un alias de testeur.");
    }
    Ok(json!({
        "id": bounded(field(f, "id"), 64),
        "type": kind, "scene": scene, "moment": moment, "minute": minute, "player": player, "group": group,
        "version": version, "expected": expected, "steps": steps, "body": body,
        "tags": terms(field(f, "tags"), 340),
        "when": instant(field(f, "when"), now),
    }))
}

/// `termFrom`.
pub fn term(f: &Fields) -> Result<Value, &'static str> {
    Ok(json!({
        "id": bounded(field(f, "id"), 64),
        "title": required(bounded(field(f, "title"), 50), "Indique le mot commun à utiliser.")?,
        "definition": required(bounded(field(f, "definition"), 380), "Explique le sens de ce mot dans le projet.")?,
        "aliases": terms(field(f, "aliases"), 300),
    }))
}

/// `planFrom`.
pub fn plan(f: &Fields) -> Result<Value, &'static str> {
    let mut minutes = [0i64; 3];
    for (i, key) in ["discover", "practice", "finish"].iter().enumerate() {
        let n = number(field(f, key));
        if !integer(n) || !(0. ..=360.).contains(&n) {
            return Err("Indique des durées entières entre 0 et 360 minutes.");
        }
        minutes[i] = n as i64;
    }
    Ok(json!({
        "id": bounded(field(f, "id"), 64),
        "scene": required(bounded(field(f, "scene"), 100), "Indique le niveau ou la scène.")?,
        "discover": minutes[0], "practice": minutes[1], "finish": minutes[2],
        "notes": bounded(field(f, "notes"), 500),
    }))
}

/// `studioPath` : chemin d’objet dans l’Explorateur (`Décor/Porte`).
pub fn studio_path(v: Option<&Value>) -> Result<Vec<String>, &'static str> {
    let line = match v {
        Some(Value::Array(a)) => {
            a.iter().map(|x| x.as_str().map_or_else(|| if x.is_null() { String::new() } else { x.to_string() }, str::to_owned)).collect::<Vec<_>>().join("/")
        }
        Some(Value::String(s)) => s.clone(),
        _ => return Err("Choisis le chemin de l’objet dans Workspace."),
    };
    let path: Vec<String> = line.split('/').map(|n| n.trim().to_owned()).collect();
    let bad = |n: &String| n.is_empty() || n.encode_utf16().count() > 80 || n.chars().any(|c| c.is_control() || is_format(c));
    if line.encode_utf16().count() > 238 || path.len() > 12 || path.iter().any(bad) {
        return Err("Utilise les noms de l’Explorateur séparés par des barres obliques. Exemple · Décor/Porte.");
    }
    Ok(path)
}

/// Caractères de format Unicode (`\p{Cf}`).
fn is_format(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{8e2}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

/// `studioChecks` : une vérification par ligne, `- ` pour un objet attendu absent.
pub fn studio_checks(v: Option<&Value>) -> Result<Vec<Value>, &'static str> {
    let lines: Vec<&str> = v.and_then(Value::as_str).map(|s| LINES.split(s).map(str::trim).filter(|l| !l.is_empty()).collect()).unwrap_or_default();
    if lines.len() > MAX_STUDIO_CHECKS {
        return Err("Ajoute au maximum 6 vérifications Studio.");
    }
    lines
        .into_iter()
        .map(|line| {
            let absent = line.starts_with("- ");
            let rest = line.strip_prefix("+ ").or_else(|| line.strip_prefix("- ")).unwrap_or(line);
            let path = studio_path(Some(&Value::String(rest.to_owned())))?;
            Ok(json!({"path": path, "absent": absent}))
        })
        .collect()
}

/// `studioCheckLines`.
pub fn studio_check_lines(checks: &Value) -> Result<String, &'static str> {
    let Some(list) = checks.as_array() else { return if checks.is_null() { Ok(String::new()) } else { Err(UNREADABLE) } };
    list.iter()
        .map(|c| {
            let path = c.get("path").and_then(Value::as_array).ok_or(UNREADABLE)?;
            let names: Vec<String> = path.iter().map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned)).collect();
            let absent =
                c.get("absent").is_some_and(|a| a.as_bool() == Some(true) || a.as_str().is_some_and(|s| !s.is_empty()) || a.as_f64().is_some_and(|n| n != 0.));
            Ok(format!("{}{}", if absent { "- " } else { "+ " }, names.join("/")))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|l| l.join("\n"))
}

/// `studioReplay` : commandes du joueur rejouées dans Studio.
pub fn studio_replay(f: &Value) -> Result<Value, &'static str> {
    let players = match f.get("players") {
        None | Some(Value::Null) => 1.,
        v => number(v),
    };
    let platform = known(&PLATFORMS, f.get("platform"));
    if !integer(players) || !(1. ..=4.).contains(&players) || platform.is_none() {
        return Err("Choisis entre un et quatre joueurs et un mode de test.");
    }
    let Some(commands) = f.get("commands").and_then(Value::as_array).filter(|c| c.len() <= MAX_REPLAY_COMMANDS) else {
        return Err("Ajoute au maximum 6 commandes au scénario.");
    };
    let commands = commands
        .iter()
        .map(|row| {
            let (seconds, player) = (number(row.get("seconds")), number(row.get("player")));
            let action = known(&ACTIONS, row.get("action"));
            let Some(action) = action.filter(|_| seconds.is_finite() && (0.25..=6.).contains(&seconds) && integer(player) && player >= 0. && player <= players)
            else {
                return Err("Choisis une action, un joueur présent et une durée de 0,25 à 6 secondes.");
            };
            let mut out = json!({"action": action, "player": player as i64, "seconds": num(seconds)});
            if action == "walk" {
                out["path"] = json!(studio_path(row.get("path"))?);
            }
            Ok(out)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"platform": platform, "players": players as i64, "commands": commands}))
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0. && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `scenarioFrom` : `steps` et `studio` sont des lignes de texte.
pub fn scenario(f: &Fields) -> Result<Value, &'static str> {
    let steps: Vec<String> = LINES.split(&bounded(field(f, "steps"), 4000)).map(|l| cut(l.trim(), 200)).filter(|l| !l.is_empty()).collect();
    if steps.is_empty() || steps.len() > 20 {
        return Err("Indique entre 1 et 20 étapes, une par ligne.");
    }
    let result = known(&RESULTS, field(f, "result")).ok_or("Choisis un résultat de test.")?;
    let replay = if truthy(field(f, "replay")) { Some(studio_replay(&f["replay"])?) } else { None };
    let mut out = json!({
        "id": bounded(field(f, "id"), 64),
        "name": required(bounded(field(f, "name"), 90), "Donne un nom au scénario.")?,
        "place": required(bounded(field(f, "place"), 90), "Indique la place ou le niveau à tester.")?,
        "version": bounded(field(f, "version"), 72),
        "steps": steps,
        "expected": required(bounded(field(f, "expected"), 900), "Indique ce qui doit se passer.")?,
        "result": result,
        "observed": bounded(field(f, "observed"), 1600),
        "studio": studio_checks(field(f, "studio"))?,
    });
    if let Some(replay) = replay.filter(|r| r["commands"].as_array().is_some_and(|c| !c.is_empty())) {
        out["replay"] = replay;
    }
    Ok(out)
}

/// `activityFrom` : joueurs entrés dans une étape et joueurs qui ont continué.
pub fn activity(f: &Fields) -> Result<Value, &'static str> {
    let date = bounded(field(f, "date"), 10);
    if !DAY.is_match(&date) {
        return Err("Choisis la date de mesure.");
    }
    if !crate::study::valid_date(&date) {
        return Err("Choisis une date valide.");
    }
    let empty = |k: &str| field(f, k).and_then(Value::as_str) == Some("");
    let (started, continued) = (number(field(f, "started")), number(field(f, "continued")));
    if empty("started")
        || empty("continued")
        || !integer(started)
        || !integer(continued)
        || !(1. ..=1e9).contains(&started)
        || continued < 0.
        || continued > started
    {
        return Err("Indique le nombre de joueurs entrés dans l’étape et combien ont continué.");
    }
    Ok(json!({
        "id": bounded(field(f, "id"), 64),
        "date": date,
        "version": required(bounded(field(f, "version"), 72), "Indique la version du jeu.")?,
        "scene": required(bounded(field(f, "scene"), 100), "Indique l’étape observée.")?,
        "started": started as i64, "continued": continued as i64,
        "source": bounded(field(f, "source"), 150),
    }))
}

/// `activityFeedback` : retours de la même étape et de la même version.
pub fn activity_feedback<'a>(measure: &Value, book: &'a Value) -> Vec<&'a Value> {
    let groups = book["groups"].as_array().map_or(&[][..], Vec::as_slice);
    let (scene, version) = (term_key(measure["scene"].as_str().unwrap_or("")), term_key(measure["version"].as_str().unwrap_or("")));
    book["reports"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|r| {
            let own = r["version"].as_str().unwrap_or("");
            let v = if own.is_empty() { groups.iter().find(|g| g["id"] == r["group"]).and_then(|g| g["version"].as_str()).unwrap_or("") } else { own };
            term_key(r["scene"].as_str().unwrap_or("")) == scene && term_key(v) == version
        })
        .collect()
}

/// `actualVersion` : version réellement reçue par un groupe (code utilisé).
pub fn actual_version(group: &Value, groups: &[Value]) -> String {
    let used = group["used"].as_str().unwrap_or("");
    if used.is_empty() {
        return String::new();
    }
    groups.iter().find(|g| g["code"] == used).and_then(|g| g["version"].as_str()).unwrap_or("").to_owned()
}

/// Thème d’avis : mot commun, nombre de testeurs, scènes concernées.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    pub title: String,
    pub players: usize,
    pub scenes: Vec<String>,
}

/// `feedbackThemes` : thèmes des avis joueurs, regroupés par vocabulaire commun.
pub fn feedback_themes(book: &Value, rows: &[&Value]) -> Vec<Theme> {
    let mut vocabulary: HashMap<String, String> = HashMap::new();
    for entry in book["terms"].as_array().into_iter().flatten() {
        let title = entry["title"].as_str().unwrap_or("").to_owned();
        let aliases = entry["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str);
        for t in std::iter::once(title.as_str()).chain(aliases) {
            vocabulary.insert(term_key(t), title.clone());
        }
    }
    let mut order: Vec<String> = Vec::new();
    let mut counts: HashMap<String, (String, HashSet<String>, Vec<String>)> = HashMap::new();
    for row in rows {
        let player = row["player"].as_str().unwrap_or("");
        if row["type"] != "feedback" || player.is_empty() {
            continue;
        }
        let player = term_key(player);
        let scene = row["scene"].as_str().unwrap_or("").to_owned();
        for tag in row["tags"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let title = vocabulary.get(&term_key(tag)).cloned().unwrap_or_else(|| tag.to_owned());
            let key = term_key(&title);
            let entry = counts.entry(key.clone()).or_insert_with(|| {
                order.push(key.clone());
                (title, HashSet::new(), Vec::new())
            });
            entry.1.insert(player.clone());
            if !entry.2.contains(&scene) {
                entry.2.push(scene.clone());
            }
        }
    }
    let mut themes: Vec<Theme> =
        order.into_iter().filter_map(|k| counts.remove(&k)).map(|(title, players, scenes)| Theme { title, players: players.len(), scenes }).collect();
    themes.sort_by(|a, b| b.players.cmp(&a.players).then_with(|| collation_key(&a.title).cmp(&collation_key(&b.title))));
    themes
}

/// Joint une liste lue comme `array?.join(',')` ; refuse une valeur qui n’est pas une liste.
fn joined(v: Option<&Value>) -> Result<Value, &'static str> {
    match v {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(Value::Array(a)) => Ok(Value::String(
            a.iter().map(|x| x.as_str().map_or_else(|| if x.is_null() { String::new() } else { x.to_string() }, str::to_owned)).collect::<Vec<_>>().join(","),
        )),
        Some(_) => Err(UNREADABLE),
    }
}

fn object(v: &Value) -> Result<Fields, &'static str> {
    v.as_object().cloned().ok_or(UNREADABLE)
}

fn rows(data: &Value, key: &str, optional: bool) -> Result<Vec<Value>, &'static str> {
    match data.get(key) {
        Some(Value::Array(a)) if a.len() <= 400 => Ok(a.clone()),
        None | Some(Value::Null) if optional => Ok(Vec::new()),
        _ => Err(UNREADABLE),
    }
}

/// `readTests` : carnet normalisé, ou carnet vide sans bloc.
pub fn read(text: &str, now: &str) -> Result<Value, &'static str> {
    let Some(c) = FENCE.captures(text) else { return Ok(fresh()) };
    let data: Value = serde_json::from_str(&c[1]).map_err(|_| UNREADABLE)?;
    if data.get("version") != Some(&json!(1)) {
        return Err(UNREADABLE);
    }
    let bad = |_| UNREADABLE;
    let groups = rows(&data, "groups", false)?.iter().map(|g| object(g).and_then(|f| group(&f).map_err(bad))).collect::<Result<Vec<_>, _>>()?;
    let reports = rows(&data, "reports", false)?
        .iter()
        .map(|r| {
            let mut f = object(r)?;
            let tags = joined(f.get("tags"))?;
            f.insert("tags".into(), tags);
            report(&f, &groups, now).map_err(bad)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let terms = rows(&data, "terms", false)?
        .iter()
        .map(|t| {
            let mut f = object(t)?;
            let aliases = joined(f.get("aliases"))?;
            f.insert("aliases".into(), aliases);
            term(&f).map_err(bad)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let plans = rows(&data, "plans", false)?.iter().map(|p| object(p).and_then(|f| plan(&f).map_err(bad))).collect::<Result<Vec<_>, _>>()?;
    let scenarios = rows(&data, "scenarios", true)?
        .iter()
        .map(|s| {
            let mut f = object(s)?;
            let steps = f.get("steps").and_then(Value::as_array).ok_or(UNREADABLE)?;
            let steps = steps
                .iter()
                .map(|x| x.as_str().map_or_else(|| if x.is_null() { String::new() } else { x.to_string() }, str::to_owned))
                .collect::<Vec<_>>()
                .join("\n");
            let studio = studio_check_lines(f.get("studio").unwrap_or(&Value::Null))?;
            f.insert("steps".into(), Value::String(steps));
            f.insert("studio".into(), Value::String(studio));
            scenario(&f).map_err(bad)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let activity = rows(&data, "activity", true)?.iter().map(|a| object(a).and_then(|f| activity(&f).map_err(bad))).collect::<Result<Vec<_>, _>>()?;
    for list in [&groups, &reports, &terms, &plans, &scenarios, &activity] {
        let ids: Vec<&str> = list.iter().map(|r| r["id"].as_str().unwrap_or("")).collect();
        if ids.iter().any(|id| id.is_empty()) || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(UNREADABLE);
        }
    }
    Ok(json!({
        "version": 1, "groups": groups, "reports": reports, "terms": terms, "plans": plans,
        "scenarios": scenarios, "activity": activity, "interview": bounded(data.get("interview"), 6000),
    }))
}

/// `writeTests` : remplace le bloc ou l’ajoute en gardant le style de fin de ligne.
pub fn write(text: &str, book: &Value) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = format!("```asterelle-game-tests{newline}{book}{newline}```");
    if FENCE.is_match(text) {
        return FENCE.replace(text, regex::NoExpand(&block)).into_owned();
    }
    let sep = if text.ends_with(newline) { newline.to_owned() } else { format!("{newline}{newline}") };
    format!("{text}{sep}{block}{newline}")
}

/// Champs d’un formulaire en `Fields`.
pub fn fields<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Fields {
    pairs.into_iter().map(|(k, v)| (k.to_owned(), Value::String(v.to_owned()))).collect()
}

/// Questions d’entretien proposées par la 0.8.2.
pub const INTERVIEW: &str = "- À quel moment as-tu compris l’objectif ?\n- Où as-tu hésité ou demandé de l’aide ?\n- Qu’est-ce qui t’a donné envie de continuer ?\n- Quel passage essaierais-tu de changer ?\n";

/// Nombre de fiches d’un type au plus.
pub const MAX_ROWS: usize = 400;

/// Type de fiche du carnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Report,
    Group,
    Term,
    Plan,
    Scenario,
    Activity,
}

impl Sheet {
    /// Liste du carnet qui range ce type de fiche.
    pub fn key(self) -> &'static str {
        match self {
            Sheet::Report => "reports",
            Sheet::Group => "groups",
            Sheet::Term => "terms",
            Sheet::Plan => "plans",
            Sheet::Scenario => "scenarios",
            Sheet::Activity => "activity",
        }
    }

    /// Titre de la fenêtre de la fiche.
    pub fn title(self) -> &'static str {
        match self {
            Sheet::Report => "Fiche de retour",
            Sheet::Group => "Groupe de test",
            Sheet::Term => "Terme du glossaire",
            Sheet::Plan => "Durée d’un niveau",
            Sheet::Scenario => "Scénario de test",
            Sheet::Activity => "Mesure de fréquentation",
        }
    }
}

/// Code libre pour un groupe, tiré de `random` (8 octets), comme `vS`.
pub fn group_code(book: &Value, mut random: impl FnMut() -> [u8; 8]) -> Result<String, &'static str> {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let taken: HashSet<&str> = book["groups"].as_array().into_iter().flatten().filter_map(|g| g["code"].as_str()).collect();
    for _ in 0..20 {
        let code: String = random().iter().map(|b| LETTERS[usize::from(b & 31)] as char).collect();
        if !taken.contains(code.as_str()) {
            return Ok(code);
        }
    }
    Err("Impossible de créer un code libre. Réessaie.")
}

/// `submit` : vérifie la fiche, puis la remplace (même `id`) ou l’ajoute au carnet.
/// `id` vide crée une fiche avec `fresh_id`. Un groupe modifié garde sa version et son code.
pub fn save(book: &Value, sheet: Sheet, f: &Fields, now: &str, fresh_id: impl FnOnce() -> String) -> Result<Value, &'static str> {
    let key = sheet.key();
    let list = book[key].as_array().cloned().unwrap_or_default();
    let asked = bounded(f.get("id"), 64);
    let old = list.iter().find(|r| !asked.is_empty() && r["id"] == asked.as_str()).cloned();
    let mut f = f.clone();
    f.insert("id".into(), Value::String(if old.is_some() { asked } else { fresh_id() }));
    if let Some(old) = &old {
        if sheet == Sheet::Report {
            f.insert("when".into(), old["when"].clone());
        }
        if sheet == Sheet::Group {
            f.insert("version".into(), old["version"].clone());
            f.insert("code".into(), old["code"].clone());
        }
    } else {
        f.remove("when");
    }
    let groups = book["groups"].as_array().map_or(&[][..], Vec::as_slice);
    let row = match sheet {
        Sheet::Report => report(&f, groups, now)?,
        Sheet::Group => group(&f)?,
        Sheet::Term => term(&f)?,
        Sheet::Plan => plan(&f)?,
        Sheet::Scenario => scenario(&f)?,
        Sheet::Activity => activity(&f)?,
    };
    if old.is_none() && list.len() >= MAX_ROWS {
        return Err("Ce carnet contient déjà 400 fiches de ce type.");
    }
    let others = || list.iter().filter(|r| r["id"] != row["id"]);
    if sheet == Sheet::Group && others().any(|g| g["code"] == row["code"]) {
        return Err("Ce code a déjà été donné à un autre groupe.");
    }
    if sheet == Sheet::Term {
        let words = |t: &Value| {
            std::iter::once(t["title"].as_str().unwrap_or(""))
                .chain(t["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str))
                .map(term_key)
                .collect::<Vec<_>>()
        };
        let mine = words(&row);
        if others().any(|t| words(t).iter().any(|w| mine.contains(w))) {
            return Err("Un terme ou synonyme est déjà dans le glossaire.");
        }
    }
    let mut next = book.clone();
    next[key] = Value::Array(if old.is_some() {
        list.iter().map(|r| if r["id"] == row["id"] { row.clone() } else { r.clone() }).collect()
    } else {
        list.into_iter().chain([row]).collect()
    });
    Ok(next)
}

/// Questions d’entretien enregistrées (texte nettoyé, 6 000 caractères au plus).
pub fn save_interview(book: &Value, text: &str) -> Result<Value, &'static str> {
    let text = cut(text.trim(), 6000);
    if text.is_empty() {
        return Err("Écris au moins une question.");
    }
    let mut next = book.clone();
    next["interview"] = Value::String(text);
    Ok(next)
}

/// Retours filtrés comme `paint` : type, groupe, niveau ou mécanique (sans accents ni casse).
pub fn filter_reports<'a>(book: &'a Value, scene: &str, kind: &str, group: &str) -> Vec<&'a Value> {
    let needle = term_key(scene);
    book["reports"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| {
            (kind.is_empty() || r["type"] == kind)
                && (group.is_empty() || r["group"] == group)
                && (needle.is_empty() || term_key(&format!("{} {}", r["scene"].as_str().unwrap_or(""), r["moment"].as_str().unwrap_or(""))).contains(&needle))
        })
        .collect()
}

/// Compare comme `localeCompare(…, 'fr', {numeric: true})` : les nombres par valeur.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let digit = c.is_ascii_digit();
            match out.last_mut() {
                Some((d, text)) if *d == digit => text.push(c),
                _ => out.push((digit, c.to_string())),
            }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(&y) {
        let order = match (p.0, q.0) {
            (true, true) => {
                let (m, n) = (p.1.trim_start_matches('0'), q.1.trim_start_matches('0'));
                m.len().cmp(&n.len()).then_with(|| m.cmp(n))
            }
            _ => collation_key(&p.1).0.cmp(&collation_key(&q.1).0),
        };
        if order.is_ne() {
            return order;
        }
    }
    x.len().cmp(&y.len()).then_with(|| collation_key(a).cmp(&collation_key(b)))
}

/// Mesures triées comme la 0.8.2 : version, date la plus récente, étape.
pub fn sorted_activity(book: &Value) -> Vec<&Value> {
    let mut rows: Vec<&Value> = book["activity"].as_array().into_iter().flatten().collect();
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_owned();
    rows.sort_by(|a, b| {
        natural_cmp(&s(a, "version"), &s(b, "version"))
            .then_with(|| s(b, "date").cmp(&s(a, "date")))
            .then_with(|| collation_key(&s(a, "scene")).0.cmp(&collation_key(&s(b, "scene")).0))
    });
    rows
}

/// Vérifications Studio d’un scénario en lignes `Décor/Porte | Présent` (formulaire).
pub fn studio_text(checks: &Value) -> String {
    checks
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let path: Vec<&str> = c["path"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            format!("{} | {}", path.join("/"), if c["absent"] == true { "Absent" } else { "Présent" })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Lignes `Décor/Porte | Présent` (ou `Absent`) en lignes `+ `/`- ` lues par `studio_checks`.
pub fn studio_lines(text: &str) -> Result<String, &'static str> {
    LINES
        .split(text)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|line| {
            let (path, expect) = line.rsplit_once('|').map_or((line, ""), |(p, e)| (p.trim(), e.trim()));
            match term_key(expect).as_str() {
                "" | "present" => Ok(format!("+ {path}")),
                "absent" => Ok(format!("- {path}")),
                _ => Err("Écris chaque vérification ainsi · Décor/Porte | Présent, ou Absent."),
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|l| l.join("\n"))
}

fn seconds_fr(n: f64) -> String {
    num(n).to_string().replace('.', ",")
}

/// Commandes rejouées en lignes `Rejoindre | Joueur 1 | 3 | Décor/Arrivée` (formulaire).
pub fn replay_text(replay: &Value) -> String {
    replay["commands"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let action = match c["action"].as_str().unwrap_or("") {
                "walk" => "Rejoindre",
                "jump" => "Sauter",
                _ => "Attendre",
            };
            let player = match c["player"].as_i64().unwrap_or(1) {
                0 => "Tous".to_owned(),
                n => format!("Joueur {n}"),
            };
            let mut line = format!("{action} | {player} | {}", seconds_fr(c["seconds"].as_f64().unwrap_or(3.)));
            if let Some(path) = c["path"].as_array() {
                line.push_str(" | ");
                line.push_str(&path.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("/"));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Lignes `Action | Joueur | Secondes | Objet` en commandes lues par `studio_replay`.
pub fn replay_commands(text: &str) -> Result<Vec<Value>, &'static str> {
    const BAD: &str = "Écris chaque commande ainsi · Rejoindre | Joueur 1 | 3 | Décor/Arrivée.";
    LINES
        .split(text)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|line| {
            let parts: Vec<&str> = line.split('|').map(str::trim).collect();
            let action = match term_key(parts[0]).split_whitespace().next().unwrap_or("") {
                "rejoindre" | "walk" => "walk",
                "sauter" | "jump" => "jump",
                "attendre" | "wait" => "wait",
                _ => return Err(BAD),
            };
            let player = parts.get(1).map_or(Some(1), |p| {
                let p = term_key(p);
                if p == "tous" { Some(0) } else { p.trim_start_matches("joueur").trim().parse::<i64>().ok() }
            });
            let seconds = parts.get(2).map_or(Some(3.), |s| s.trim_end_matches('s').trim().replace(',', ".").parse::<f64>().ok());
            let (Some(player), Some(seconds)) = (player, seconds) else { return Err(BAD) };
            let mut row = json!({"action": action, "player": player, "seconds": num(seconds)});
            if action == "walk" {
                row["path"] = json!(parts.get(3).copied().unwrap_or(""));
            }
            Ok(row)
        })
        .collect()
}
