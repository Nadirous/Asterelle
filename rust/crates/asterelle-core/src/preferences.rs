//! « Personnaliser Asterelle » de la 0.8.2 : la clé `personalisation-v1`, sa
//! normalisation (`b5`), les raccourcis par espace (`v5`, `y5`), les horaires
//! silencieux (`x5`) et le fichier « Préférences Asterelle.json ».

use serde_json::{Map, Value, json};

pub const KEY: &str = "personalisation-v1";
pub const PROFILES_KEY: &str = "personalisation-profils";
pub const FILE_NAME: &str = "Préférences Asterelle.json";
pub const FORMAT: &str = "asterelle-preferences";
pub const IMPORTED: &str = "Préférences importées.";
pub const EXPORTED: &str = "Préférences exportées.";
pub const TOO_BIG: &str = "Choisis un fichier de préférences Asterelle de moins de 96 Ko.";
pub const INCOMPATIBLE: &str = "Ce fichier ne contient pas de préférences Asterelle compatibles.";
pub const NO_PROFILE_NAME: &str = "Donne un nom à cette configuration.";
pub const TOO_MANY_PROFILES: &str = "Retire un profil avant d’en ajouter un autre.";
pub const PROFILE_SAVED: &str = "Configuration enregistrée.";
pub const PROFILE_USED: &str = "Configuration appliquée.";
pub const SHORTCUT_TAKEN: &str = "Cette combinaison est déjà utilisée dans cet espace ou par Asterelle.";
pub const SHORTCUT_FORM: &str = "Saisis deux modificateurs et une lettre, par exemple Alt+Shift+J.";

/// Onglets de la barre latérale de la 0.8.2, sans l’Atelier (`nav`).
pub const NAV: [&str; 6] = ["notes", "atlas", "agenda", "journal", "coworking", "assistant"];

/// Espaces de la 0.8.2 (`hk`) et leur nom.
pub const VIEWS: [(&str, &str); 30] = [
    ("home", "Atelier"),
    ("atlas", "Atlas"),
    ("notes", "Notes"),
    ("journal", "Journal"),
    ("agenda", "Agenda"),
    ("assistant", "Assistant"),
    ("coworking", "Coworking"),
    ("project", "Projet"),
    ("levels", "Atelier 2D"),
    ("study", "Révisions"),
    ("drawing", "Dessin"),
    ("business", "Cahier de tests"),
    ("budget", "Budget"),
    ("homework", "Devoirs"),
    ("layout", "Mise en page"),
    ("roblox", "Roblox Studio"),
    ("scene3d", "Scène 3D"),
    ("forecast", "Prévisions"),
    ("taskboard", "Tableau des tâches"),
    ("stock", "Stocks"),
    ("assets", "Ressources du jeu"),
    ("guide", "Guide du jeu"),
    ("tests", "Essais du jeu"),
    ("screens", "Interfaces du jeu"),
    ("design", "Conception du jeu"),
    ("release", "Sortie du jeu"),
    ("story", "Récit du jeu"),
    ("progression", "Progression du jeu"),
    ("versions", "Versions du projet"),
    ("montage", "Montage"),
];

pub const PALETTES: [&str; 11] = ["Signature", "Midnight", "Pearl", "Forest", "Obsidian", "Aurora", "Spectrum", "Mono", "Gold", "Ice", "Velours"];
pub const GRAPHICS: [(&str, &str); 4] = [("economy", "Économie"), ("balanced", "Équilibré"), ("high", "Haute qualité"), ("ultra", "Ultra")];
pub const FONTS: [(&str, &str); 4] = [("default", "Police de l’atelier"), ("serif", "Georgia"), ("human", "Verdana"), ("mono", "JetBrains Mono")];
pub const SURFACES: [(&str, &str); 3] = [("solid", "Uni"), ("grid", "Quadrillé"), ("dots", "Pointillé")];
pub const VISIONS: [(&str, &str); 5] =
    [("off", "Vue habituelle"), ("deuter", "Deutéranopie"), ("protan", "Protanopie"), ("tritan", "Tritanopie"), ("mono", "Niveaux de gris")];
pub const TONES: [(&str, &str); 3] = [("soft", "Note douce"), ("clear", "Note aiguë"), ("low", "Note grave")];
pub const MARKS: [(&str, &str); 4] = [("circle", "Cercle"), ("diamond", "Losange"), ("square", "Carré"), ("triangle", "Triangle")];
pub const SHORTCUTS: [(&str, &str); 4] = [
    ("search", "Ouvrir la recherche"),
    ("capture", "Ouvrir la capture rapide"),
    ("new", "Créer une note"),
    ("preferences", "Ouvrir la personnalisation"),
];
const MODIFIERS: [&str; 3] = ["Ctrl", "Alt", "Shift"];
const RESERVED: [&str; 2] = ["Ctrl+Alt+N", "Ctrl+Shift+N"];

fn keys<const N: usize>(list: &[(&'static str, &'static str); N]) -> Vec<&'static str> {
    list.iter().map(|(k, _)| *k).collect()
}

/// Nombre JSON écrit comme JavaScript l’écrirait (`100`, pas `100.0`).
pub fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

/// `n5` : nombre fini borné, sinon la valeur par défaut.
fn clamp(v: Option<&Value>, default: f64, min: f64, max: f64) -> Value {
    match v.and_then(Value::as_f64).filter(|n| n.is_finite()) {
        Some(n) => number(n.max(min).min(max)),
        None => number(default),
    }
}

/// `r5` : texte coupé à 30 unités UTF-16 après `trim`.
pub fn short_name(v: Option<&Value>) -> String {
    let Some(s) = v.and_then(Value::as_str) else { return String::new() };
    let mut out = String::new();
    let mut units = 0;
    for c in s.trim().chars() {
        units += c.len_utf16();
        if units > 30 {
            break;
        }
        out.push(c);
    }
    out
}

/// `i5` : valeur d’une liste, sinon la valeur par défaut.
fn pick(v: Option<&Value>, list: &[&str], default: &str) -> Value {
    json!(v.and_then(Value::as_str).filter(|s| list.contains(s)).unwrap_or(default))
}

/// `a5` : couleur `#rrggbb` en minuscules, sinon vide.
pub fn color(v: Option<&Value>) -> String {
    match v.and_then(Value::as_str) {
        Some(s) if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) => s.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// `o5` : heure `HH:MM`, sinon vide.
fn time(v: Option<&Value>) -> String {
    match v.and_then(Value::as_str) {
        Some(s)
            if s.len() == 5
                && s.as_bytes()[2] == b':'
                && s[..2].parse::<u8>().is_ok_and(|h| h < 24)
                && s[..2].bytes().all(|b| b.is_ascii_digit())
                && s[3..].bytes().all(|b| b.is_ascii_digit())
                && s[3..].parse::<u8>().is_ok_and(|m| m < 60) =>
        {
            s.into()
        }
        _ => String::new(),
    }
}

/// `s5` : objet, sinon objet vide.
fn object(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}

/// `v5` : deux modificateurs au moins et une lettre (« Alt+Shift+J »), sinon vide.
pub fn combo(text: &str) -> String {
    let mut parts: Vec<String> = text.split('+').map(|p| p.trim().to_lowercase()).collect();
    let key = parts.pop().map(|k| k.to_uppercase()).unwrap_or_default();
    let mods: Vec<&str> = MODIFIERS.iter().copied().filter(|m| parts.contains(&m.to_lowercase())).collect();
    if mods.len() >= 2 && mods.len() == parts.len() && key.len() == 1 && key.bytes().all(|b| b.is_ascii_uppercase()) {
        let mut out: Vec<String> = mods.iter().map(|m| (*m).to_string()).collect();
        out.push(key);
        out.join("+")
    } else {
        String::new()
    }
}

/// `y5` : raccourcis d’un espace, sans doublon ni combinaison réservée.
fn shortcuts(v: Option<&Value>) -> Value {
    let mut out = Map::new();
    let mut seen = Vec::new();
    for (k, val) in object(v) {
        if !SHORTCUTS.iter().any(|(id, _)| *id == k) {
            continue;
        }
        let Some(s) = val.as_str() else { continue };
        let c = combo(s);
        if c.is_empty() || seen.contains(&c) || RESERVED.contains(&c.as_str()) {
            continue;
        }
        seen.push(c.clone());
        out.insert(k, json!(c));
    }
    Value::Object(out)
}

/// `b5` : préférences complètes et bornées, dans l’ordre des clés de la 0.8.2.
pub fn normalize(raw: &Value) -> Value {
    let r = raw.as_object().cloned().unwrap_or_default();
    let g = |k: &str| r.get(k);
    let views: Vec<&str> = VIEWS.iter().map(|(k, _)| *k).collect();
    let per_view = |k: &str, f: &dyn Fn(Option<&Value>) -> Value, list: &[&str]| {
        let src = object(g(k));
        Value::Object(list.iter().map(|v| ((*v).to_string(), f(src.get(*v)))).collect())
    };
    let bool_true = |k: &str| json!(g(k) == Some(&Value::Bool(true)));
    let order: Vec<Value> = {
        let mut seen: Vec<&str> = Vec::new();
        if let Some(list) = g("order").and_then(Value::as_array) {
            for v in list.iter().filter_map(Value::as_str) {
                if NAV.contains(&v) && !seen.contains(&v) {
                    seen.push(v);
                }
            }
        }
        for v in NAV {
            if !seen.contains(&v) {
                seen.push(v);
            }
        }
        seen.into_iter().map(|s| json!(s)).collect()
    };
    let pins: Vec<Value> = match g("pins").and_then(Value::as_array) {
        Some(list) => {
            let mut out: Vec<&str> = Vec::new();
            for (i, v) in list.iter().enumerate() {
                if let Some(s) = v.as_str()
                    && NAV.contains(&s)
                    && list.iter().position(|x| x == v) == Some(i)
                {
                    out.push(s);
                }
            }
            out.into_iter().map(|s| json!(s)).collect()
        }
        None => NAV.iter().map(|s| json!(s)).collect(),
    };
    let mut start = vec!["home"];
    start.extend(NAV);
    let panels = {
        let src = object(g("panels"));
        Value::Object(
            views
                .iter()
                .map(|v| {
                    let p = object(src.get(*v));
                    let b = |k: &str| p.get(k).filter(|x| x.is_boolean()).cloned().unwrap_or(Value::Null);
                    ((*v).to_string(), json!({ "library": b("library"), "inspector": b("inspector") }))
                })
                .collect(),
        )
    };
    let marks = keys(&MARKS);
    let mut out = Map::new();
    let mut put = |k: &str, v: Value| {
        out.insert(k.into(), v);
    };
    put("scale", per_view("scale", &|v| clamp(v, 100., 80., 150.), &views));
    put("names", per_view("names", &|v| json!(short_name(v)), &NAV));
    put("tints", per_view("tints", &|v| json!(color(v)), &views));
    put("shortcuts", per_view("shortcuts", &shortcuts, &views));
    put("order", Value::Array(order));
    put("pins", Value::Array(pins));
    put("start", pick(g("start"), &start, "home"));
    put("libraryWidth", clamp(g("libraryWidth"), 214., 180., 342.));
    put("inspectorWidth", clamp(g("inspectorWidth"), 235., 174., 320.));
    put("librarySide", pick(g("librarySide"), &["left", "right"], "left"));
    put("inspectorSide", pick(g("inspectorSide"), &["left", "right"], "right"));
    put("panels", panels);
    put("accent", json!(color(g("accent"))));
    put("appearance", pick(g("appearance"), &["day", "night"], "day"));
    put("palette", pick(g("palette"), &PALETTES, "Signature"));
    put("graphics", pick(g("graphics"), &keys(&GRAPHICS), "balanced"));
    put("glass", clamp(g("glass"), 70., 0., 100.));
    put("reflections", clamp(g("reflections"), 65., 0., 100.));
    put("lighting", clamp(g("lighting"), 70., 0., 100.));
    put("railNarrow", bool_true("railNarrow"));
    put("surface", pick(g("surface"), &keys(&SURFACES), "solid"));
    put("density", pick(g("density"), &["standard", "compact", "large"], "standard"));
    put("contrast", bool_true("contrast"));
    put("targets", bool_true("targets"));
    put("touch", bool_true("touch"));
    put("detail", pick(g("detail"), &["brief", "full"], "full"));
    put("workMark", pick(g("workMark"), &marks, "circle"));
    put("waitMark", pick(g("waitMark"), &marks, "diamond"));
    put("doneMark", pick(g("doneMark"), &marks, "square"));
    put("motion", pick(g("motion"), &["system", "reduced", "full"], "system"));
    put("font", pick(g("font"), &keys(&FONTS), "default"));
    put("leading", clamp(g("leading"), 1.65, 1.25, 2.4));
    put("width", clamp(g("width"), 75., 38., 100.));
    put("margin", clamp(g("margin"), 24., 8., 66.));
    put("guide", bool_true("guide"));
    put("sections", bool_true("sections"));
    put("pages", pick(g("pages"), &["continuous", "section"], "continuous"));
    put("day", bool_true("day"));
    put("sound", bool_true("sound"));
    put("soundTone", pick(g("soundTone"), &keys(&TONES), "soft"));
    put("feedback", json!(g("feedback") != Some(&Value::Bool(false))));
    put("keepDraft", bool_true("keepDraft"));
    put("confirmDelete", bool_true("confirmDelete"));
    put("quietFrom", json!(time(g("quietFrom"))));
    put("quietTo", json!(time(g("quietTo"))));
    put("vision", pick(g("vision"), &keys(&VISIONS), "off"));
    Value::Object(out)
}

/// Préférences lues comme la 0.8.2 : `appearance`, `theme` et `pinned-spaces`
/// servent de valeurs de départ sous `personalisation-v1`.
pub fn load(stored: Option<&Value>, appearance: Option<&Value>, theme: Option<&Value>, pinned: Option<&Value>) -> Value {
    let stored = object(stored);
    let mut base = Map::new();
    base.insert("appearance".into(), appearance.cloned().unwrap_or_else(|| json!("day")));
    base.insert("palette".into(), theme.cloned().unwrap_or_else(|| json!("Signature")));
    for (k, v) in &stored {
        base.insert(k.clone(), v.clone());
    }
    let pins = stored.get("pins").filter(|v| !v.is_null()).cloned().or_else(|| pinned.cloned()).unwrap_or(Value::Null);
    base.insert("pins".into(), pins);
    normalize(&Value::Object(base))
}

/// `x5` : l’heure `now` (« HH:MM ») tombe-t-elle dans les horaires silencieux ?
pub fn quiet(values: &Value, now: &str) -> bool {
    let (from, to) = (values["quietFrom"].as_str().unwrap_or(""), values["quietTo"].as_str().unwrap_or(""));
    if from.is_empty() || to.is_empty() || from == to {
        return false;
    }
    if from < to { now >= from && now < to } else { now >= from || now < to }
}

/// Profils nommés (`personalisation-profils`) : noms valides, 20 au plus.
pub fn profiles(raw: Option<&Value>) -> Vec<(String, Value)> {
    object(raw).into_iter().filter(|(k, _)| short_name(Some(&json!(k))) == *k).take(20).collect()
}

/// Contenu de « Préférences Asterelle.json ».
pub fn export(values: &Value) -> String {
    serde_json::to_string_pretty(&json!({ "format": FORMAT, "version": 1, "values": values })).unwrap_or_default()
}

/// Lecture d’un fichier exporté, avec les mêmes refus que la 0.8.2.
pub fn import(bytes: &[u8]) -> Result<Value, &'static str> {
    if bytes.len() > 96_000 {
        return Err(TOO_BIG);
    }
    let file: Value = serde_json::from_slice(bytes).map_err(|_| INCOMPATIBLE)?;
    match (&file["format"], &file["version"], &file["values"]) {
        (Value::String(f), v, Value::Object(_)) if f == FORMAT && v.as_f64() == Some(1.0) => Ok(normalize(&file["values"])),
        _ => Err(INCOMPATIBLE),
    }
}

/// Vérifie un raccourci saisi pour `id` dans un espace (`saveShortcut`).
/// `Ok(None)` retire le raccourci.
pub fn check_shortcut(values: &Value, space: &str, id: &str, text: &str, system: &str) -> Result<Option<String>, &'static str> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let c = combo(text.trim());
    if c.is_empty() {
        return Err(SHORTCUT_FORM);
    }
    let taken = values["shortcuts"][space].as_object().is_some_and(|m| m.iter().any(|(k, v)| k != id && v.as_str() == Some(c.as_str())));
    if RESERVED.contains(&c.as_str()) || combo(&system.replace("CommandOrControl", "Ctrl").replace("Control", "Ctrl")) == c || taken {
        return Err(SHORTCUT_TAKEN);
    }
    Ok(Some(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_wrap_past_midnight() {
        let v = json!({ "quietFrom": "22:00", "quietTo": "07:00" });
        assert!(quiet(&v, "23:30") && quiet(&v, "06:59") && !quiet(&v, "07:00"));
        assert!(!quiet(&json!({ "quietFrom": "10:00", "quietTo": "10:00" }), "10:00"));
    }

    #[test]
    fn exported_files_come_back_identical() {
        let v = normalize(&json!({ "appearance": "night", "leading": 1.8 }));
        let text = export(&v);
        assert!(text.starts_with("{\n  \"format\": \"asterelle-preferences\",\n  \"version\": 1,"));
        assert_eq!(import(text.as_bytes()).unwrap(), v);
        assert_eq!(import(b"{\"format\":\"autre\",\"version\":1,\"values\":{}}"), Err(INCOMPATIBLE));
        assert_eq!(import(b"pas du json"), Err(INCOMPATIBLE));
        assert_eq!(import(&vec![b' '; 96_001]), Err(TOO_BIG));
    }

    #[test]
    fn shortcuts_refuse_reserved_and_taken_combinations() {
        let mut v = normalize(&json!({}));
        v["shortcuts"]["notes"]["search"] = json!("Alt+Shift+J");
        assert_eq!(check_shortcut(&v, "notes", "new", "alt+shift+j", "CommandOrControl+Alt+N"), Err(SHORTCUT_TAKEN));
        assert_eq!(check_shortcut(&v, "notes", "new", "Ctrl+Shift+N", ""), Err(SHORTCUT_TAKEN));
        assert_eq!(check_shortcut(&v, "notes", "new", "Ctrl+Alt+K", "CommandOrControl+Alt+K"), Err(SHORTCUT_TAKEN));
        assert_eq!(check_shortcut(&v, "notes", "new", "Ctrl+K", ""), Err(SHORTCUT_FORM));
        assert_eq!(check_shortcut(&v, "notes", "search", "alt+shift+j", ""), Ok(Some("Alt+Shift+J".into())));
        assert_eq!(check_shortcut(&v, "notes", "search", "  ", ""), Ok(None));
    }
}
