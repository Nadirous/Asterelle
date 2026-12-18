//! « Interfaces du jeu » de la 0.8.2 (`IS`, `LS`, `RS`, `zS`, `BS`, `VS`, `HS`, `US`) :
//! écrans du prototype d’interface, contrôles ancrés, aperçu par appareil, traductions et
//! contrôles de taille et de position.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::carnet;
use crate::portfolio::{cut, js_number};

static FENCE: LazyLock<Regex> = LazyLock::new(|| carnet::fence(NAME));
const NAME: &str = "asterelle-game-screens";

pub const UNREADABLE: &str = "Le bloc des interfaces du jeu est illisible. Ouvre la note du projet pour le corriger.";
pub const MAX_SCREENS: usize = 24;
pub const MAX_CONTROLS: usize = 48;

/// Ancrages (`AS`).
pub const ANCHORS: [(&str, &str); 9] = [
    ("tl", "Haut gauche"),
    ("tc", "Haut centre"),
    ("tr", "Haut droite"),
    ("ml", "Milieu gauche"),
    ("mc", "Centre"),
    ("mr", "Milieu droite"),
    ("bl", "Bas gauche"),
    ("bc", "Bas centre"),
    ("br", "Bas droite"),
];
/// Types de contrôle.
pub const KINDS: [(&str, &str); 2] = [("button", "Bouton"), ("text", "Texte")];
/// Langues livrables (`MS`).
pub const LANGUAGES: [(&str, &str); 4] = [("en", "Anglais"), ("es", "Espagnol"), ("de", "Allemand"), ("pt", "Portugais")];

/// Appareil d’aperçu (`jS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Device {
    pub key: &'static str,
    pub label: &'static str,
    pub width: f64,
    pub height: f64,
}

pub const DEVICES: [Device; 4] = [
    Device { key: "pc", label: "PC · 1280 × 720", width: 1280., height: 720. },
    Device { key: "phone", label: "Téléphone · 390 × 844", width: 390., height: 844. },
    Device { key: "small", label: "Petit téléphone · 320 × 640", width: 320., height: 640. },
    Device { key: "tablet", label: "Tablette · 768 × 1024", width: 768., height: 1024. },
];

/// Problèmes repérés dans l’aperçu (`JS`).
pub const ISSUES: [(&str, &str); 5] = [
    ("offscreen", "hors de l’écran"),
    ("clipped", "texte coupé"),
    ("small", "cible sous 44 px"),
    ("reach", "en dehors de la zone facile à toucher"),
    ("close", "trop proche d’un autre contrôle"),
];

/// Champs du formulaire d’un contrôle (type, ancrage et écran ouvert sont des listes).
pub const CONTROL_FIELDS: [carnet::Field; 6] = {
    use carnet::{FieldKind as K, f};
    [
        f("label", "Texte du contrôle", K::Text(120), true),
        f("x", "Décalage horizontal (px)", K::Text(6), true),
        f("y", "Décalage vertical (px)", K::Text(6), true),
        f("width", "Largeur (px)", K::Count(16, 480), true),
        f("height", "Hauteur (px)", K::Count(16, 220), true),
        f("size", "Taille du texte (px)", K::Count(10, 78), true),
    ]
};
pub const CHOICE_LABELS: [(&str, &str); 3] = [("kind", "Type de contrôle"), ("anchor", "Ancrage"), ("target", "Écran ouvert par le bouton")];
pub const SCREEN_FIELDS: [carnet::Field; 1] = [carnet::f("title", "Nom de l’écran", carnet::FieldKind::Text(75), true)];

pub fn book_path(folder: &str) -> String {
    format!("{folder}/Interfaces du jeu.md")
}

fn ns(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str).map_or(String::new(), |s| cut(s.trim(), max))
}

/// `FS` : entier borné, sinon la valeur par défaut (`undefined` ou `''`).
fn fs(v: Option<&Value>, lo: f64, hi: f64, default: i64) -> Value {
    let Some(v) = v else { return Value::from(default) };
    if v.as_str() == Some("") {
        return Value::from(default);
    }
    let n = js_number(v);
    if n.is_finite() && n.fract() == 0. { Value::from(n.clamp(lo, hi) as i64) } else { Value::from(default) }
}

fn has(list: &[(&str, &str)], v: &Value) -> bool {
    v.as_str().is_some_and(|k| list.iter().any(|(x, _)| *x == k))
}

/// `IS` : contrôle normalisé.
pub fn control(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    let label = ns(g("label"), 120);
    if label.is_empty() {
        return Err("Donne un texte au contrôle.".into());
    }
    let mut translation = Map::new();
    for (lang, _) in LANGUAGES {
        let t = ns(e.get("translation").and_then(|x| x.get(lang)), 150);
        if !t.is_empty() {
            translation.insert(lang.into(), json!(t));
        }
    }
    let mut out = Map::new();
    out.insert("id".into(), json!(ns(g("id"), 64)));
    out.insert("label".into(), json!(label));
    out.insert("kind".into(), json!(if e["kind"] == "text" { "text" } else { "button" }));
    out.insert("anchor".into(), if has(&ANCHORS, &e["anchor"]) { e["anchor"].clone() } else { json!("mc") });
    out.insert("x".into(), fs(g("x"), -1200., 1200., 0));
    out.insert("y".into(), fs(g("y"), -1200., 1200., 0));
    out.insert("width".into(), fs(g("width"), 16., 480., 180));
    out.insert("height".into(), fs(g("height"), 16., 220., 48));
    out.insert("target".into(), json!(ns(g("target"), 64)));
    out.insert("size".into(), fs(g("size"), 10., 78., 18));
    out.insert("translation".into(), Value::Object(translation));
    Ok(Value::Object(out))
}

/// `LS` : prototype de départ (titre, partie, pause, options).
pub fn fresh() -> Value {
    let e = |id: &str, label: &str, target: &str, anchor: &str, y: i64| {
        control(&json!({"id": id, "label": label, "target": target, "anchor": anchor, "y": y})).expect("contrôle")
    };
    let hero =
        control(&json!({"id": "hero", "label": "Mon jeu", "kind": "text", "anchor": "tc", "y": 42, "width": 280, "height": 60, "size": 32})).expect("titre");
    json!({
        "version": 1,
        "translations": [],
        "screens": [
            {"id": "title", "title": "Écran titre", "controls": [hero, e("play", "Jouer", "play", "mc", -34), e("settings", "Options", "options", "mc", 33)]},
            {"id": "play", "title": "Partie", "controls": [e("pause", "Pause", "pause", "tr", 12)]},
            {"id": "pause", "title": "Pause", "controls": [e("resume", "Reprendre", "play", "mc", -34), e("stop", "Menu principal", "title", "mc", 33)]},
            {"id": "options", "title": "Options", "controls": [e("back", "Retour", "title", "bc", 0)]},
        ],
    })
}

/// `RS` : prototype lu dans la note (de départ si le bloc manque).
pub fn read(note: &str) -> Result<Value, &'static str> {
    let Some(m) = FENCE.captures(note) else { return Ok(fresh()) };
    let parsed: Value = serde_json::from_str(&m[1]).map_err(|_| UNREADABLE)?;
    let (Some(screens), Some(langs)) = (parsed["screens"].as_array(), parsed["translations"].as_array()) else { return Err(UNREADABLE) };
    if parsed["version"] != 1 || screens.is_empty() || screens.len() > MAX_SCREENS {
        return Err(UNREADABLE);
    }
    let (mut ids, mut controls) = (HashSet::new(), HashSet::new());
    let mut out = Vec::new();
    for sc in screens {
        let id = ns(sc.get("id"), 64);
        let title = ns(sc.get("title"), 75);
        let list = sc["controls"].as_array().ok_or(UNREADABLE)?;
        if id.is_empty() || ids.contains(&id) || title.is_empty() || list.len() > MAX_CONTROLS {
            return Err(UNREADABLE);
        }
        ids.insert(id.clone());
        let mut cs = Vec::new();
        for c in list {
            let c = control(c).map_err(|_| UNREADABLE)?;
            let cid = c["id"].as_str().unwrap_or("").to_owned();
            if cid.is_empty() || !controls.insert(cid) {
                return Err(UNREADABLE);
            }
            cs.push(c);
        }
        out.push(json!({"id": id, "title": title, "controls": cs}));
    }
    let targets_ok = out.iter().flat_map(|sc| sc["controls"].as_array().into_iter().flatten()).all(|c| {
        let t = c["target"].as_str().unwrap_or("");
        t.is_empty() || ids.contains(t)
    });
    if !targets_ok {
        return Err(UNREADABLE);
    }
    let translations: Vec<&str> = LANGUAGES.iter().map(|(k, _)| *k).filter(|k| langs.iter().any(|l| l == k)).collect();
    Ok(json!({"version": 1, "screens": out, "translations": translations}))
}

/// `zS`.
pub fn write(note: &str, book: &Value) -> String {
    carnet::write(&FENCE, NAME, note, book)
}

/// Rectangle d’un contrôle dans l’aperçu (`BS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

pub fn rect(c: &Value, d: &Device) -> Rect {
    let n = |k: &str| c[k].as_f64().unwrap_or(0.);
    let (w, h) = (n("width"), n("height"));
    let anchor = c["anchor"].as_str().unwrap_or("mc");
    let mut chars = anchor.chars();
    let (v, hz) = (chars.next().unwrap_or('m'), chars.next().unwrap_or('c'));
    let left = match hz {
        'l' => 12.,
        'r' => d.width - w - 12.,
        _ => (d.width - w) / 2.,
    };
    let top = match v {
        't' => 12.,
        'b' => d.height - h - 12.,
        _ => (d.height - h) / 2.,
    };
    Rect { left: left + n("x"), top: top + n("y"), width: w, height: h }
}

/// `VS` : pseudo-traduction (accents et longueur accrue de 30 %).
pub fn pseudo(label: &str) -> String {
    let swap = |c: char| match c {
        'a' => 'á',
        'e' => 'é',
        'i' => 'ï',
        'o' => 'ö',
        'u' => 'ü',
        'c' => 'ç',
        'n' => 'ñ',
        'A' => 'Á',
        'E' => 'É',
        'I' => 'Ï',
        'O' => 'Ö',
        'U' => 'Ü',
        'C' => 'Ç',
        'N' => 'Ñ',
        other => other,
    };
    let units = label.encode_utf16().count() as f64;
    format!("［{} {}］", label.chars().map(swap).collect::<String>(), "~".repeat((units * 0.3).ceil() as usize))
}

/// `HS` : texte affiché dans la langue choisie (`fr`, `pseudo` ou une traduction).
pub fn shown(c: &Value, lang: &str) -> String {
    let label = c["label"].as_str().unwrap_or("");
    if lang == "pseudo" {
        return pseudo(label);
    }
    c["translation"][lang].as_str().filter(|t| !t.is_empty()).unwrap_or(label).to_owned()
}

/// Largeur estimée d’un texte (repli de la 0.8.2 sans canevas : 0,6 × taille par unité).
pub fn estimate(text: &str, size: f64) -> f64 {
    text.encode_utf16().count() as f64 * size * 0.6
}

/// `US` : problèmes de l’écran sur l’appareil, dans la langue choisie : (contrôle, libellé, problème).
pub fn issues(screen: &Value, d: &Device, lang: &str, measure: impl Fn(&str, f64) -> f64) -> Vec<(String, String, &'static str)> {
    let controls = screen["controls"].as_array().map_or(&[][..], Vec::as_slice);
    let boxes: Vec<(&Value, Rect)> = controls.iter().map(|c| (c, rect(c, d))).collect();
    let mut out = Vec::new();
    let mut push = |c: &Value, kind: &'static str| out.push((c["id"].as_str().unwrap_or("").to_owned(), c["label"].as_str().unwrap_or("").to_owned(), kind));
    for (c, b) in &boxes {
        let n = |k: &str| c[k].as_f64().unwrap_or(0.);
        if b.left < 0. || b.top < 0. || b.left + b.width > d.width || b.top + b.height > d.height {
            push(c, "offscreen");
        }
        if measure(&shown(c, lang), n("size")) > n("width") - 14. || n("size") * 1.25 > n("height") - 4. {
            push(c, "clipped");
        }
        if c["kind"] == "button" && d.width < 800. {
            if b.width.min(b.height) < 44. {
                push(c, "small");
            }
            if b.top + b.height < d.height * 0.32 {
                push(c, "reach");
            }
        }
    }
    let buttons: Vec<&(&Value, Rect)> = boxes.iter().filter(|(c, _)| c["kind"] == "button").collect();
    for (i, (_, a)) in buttons.iter().enumerate() {
        for (c, b) in &buttons[i + 1..] {
            let dx = (b.left - a.left - a.width).max(a.left - b.left - b.width).max(0.);
            let dy = (b.top - a.top - a.height).max(a.top - b.top - b.height).max(0.);
            if dx.hypot(dy) < 8. {
                push(c, "close");
            }
        }
    }
    out
}

fn screens(book: &Value) -> &[Value] {
    book["screens"].as_array().map_or(&[], Vec::as_slice)
}

/// Crée ou renomme un écran ; rend le carnet et l’écran choisi.
pub fn save_screen(book: &Value, id: Option<&str>, title: &str, fresh_id: impl FnOnce() -> String) -> Result<(Value, String), String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Donne un nom à l’écran.".into());
    }
    let list = screens(book);
    let current = id.and_then(|id| list.iter().find(|x| x["id"] == id));
    if current.is_none() && list.len() >= MAX_SCREENS {
        return Err("Ce prototype contient déjà 24 écrans.".into());
    }
    let lower = title.to_lowercase();
    if list.iter().any(|x| current.is_none_or(|c| x["id"] != c["id"]) && x["title"].as_str().unwrap_or("").to_lowercase() == lower) {
        return Err("Ce nom est déjà utilisé.".into());
    }
    let mut next = current.cloned().unwrap_or_else(|| json!({}));
    let sid = current.map_or_else(fresh_id, |c| c["id"].as_str().unwrap_or("").to_owned());
    next["id"] = json!(sid);
    next["title"] = json!(title);
    if current.is_none() {
        next["controls"] = json!([]);
    }
    let mut out = book.clone();
    out["screens"] = Value::Array(match current {
        Some(_) => list.iter().map(|x| if x["id"] == next["id"] { next.clone() } else { x.clone() }).collect(),
        None => list.iter().cloned().chain(std::iter::once(next)).collect(),
    });
    Ok((out, sid))
}

/// Ajoute ou modifie un contrôle de l’écran `screen` (les traductions sont gardées).
pub fn save_control(book: &Value, screen: &str, fields: &carnet::Fields, fresh_id: impl FnOnce() -> String) -> Result<Value, String> {
    let list = screens(book);
    let sc = list.iter().find(|x| x["id"] == screen).ok_or("Choisis l’écran du contrôle.")?;
    let controls = sc["controls"].as_array().map_or(&[][..], Vec::as_slice);
    let id = fields.get("id").and_then(Value::as_str).unwrap_or("");
    let current = (!id.is_empty()).then(|| controls.iter().find(|c| c["id"] == id)).flatten();
    if current.is_none() && controls.len() >= MAX_CONTROLS {
        return Err("Cet écran contient déjà 48 contrôles.".into());
    }
    let mut raw = Value::Object(fields.clone());
    raw["id"] = json!(current.map_or_else(fresh_id, |c| c["id"].as_str().unwrap_or("").to_owned()));
    raw["translation"] = current.map_or(Value::Null, |c| c["translation"].clone());
    let c = control(&raw)?;
    let next: Vec<Value> = match current {
        Some(_) => controls.iter().map(|x| if x["id"] == c["id"] { c.clone() } else { x.clone() }).collect(),
        None => controls.iter().cloned().chain(std::iter::once(c)).collect(),
    };
    let mut out = book.clone();
    out["screens"] = Value::Array(
        list.iter()
            .map(|x| {
                let mut x = x.clone();
                if x["id"] == screen {
                    x["controls"] = Value::Array(next.clone());
                }
                x
            })
            .collect(),
    );
    Ok(out)
}

/// Traductions : langues livrées et textes `id/langue`.
pub fn save_matrix(book: &Value, languages: &[&str], cells: &carnet::Fields) -> Value {
    let mut out = book.clone();
    out["translations"] = json!(LANGUAGES.iter().map(|(k, _)| *k).filter(|k| languages.contains(k)).collect::<Vec<_>>());
    out["screens"] = Value::Array(
        screens(book)
            .iter()
            .map(|sc| {
                let mut sc = sc.clone();
                let controls: Vec<Value> = sc["controls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| {
                        let mut raw = c.clone();
                        let id = c["id"].as_str().unwrap_or("");
                        let t: Map<String, Value> =
                            LANGUAGES.iter().filter_map(|(l, _)| cells.get(&format!("{id}/{l}")).map(|v| ((*l).to_owned(), v.clone()))).collect();
                        raw["translation"] = Value::Object(t);
                        control(&raw).unwrap_or_else(|_| c.clone())
                    })
                    .collect();
                sc["controls"] = Value::Array(controls);
                sc
            })
            .collect(),
    );
    out
}
