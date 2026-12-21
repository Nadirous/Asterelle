//! « Scène 3D » des projets de jeu et Roblox (0.8.2) : bloc
//! `asterelle-scene-3d` de `Scène 3D.md`, lu et réécrit comme `A9`, `k9`,
//! `j9`, avec les mêmes bornes (`C9`, `w9`, `T9`, `E9`, `D9`), la simulation
//! du soleil (`O9`) et la vérification des modèles glTF (`M9`).
//!
//! Les sections avancées (`motion`, `walk`, `terrain`, `display`, `effects`,
//! `materials`) sont gardées telles quelles : l’aperçu ne les modifie pas.

use std::sync::LazyLock;

use base64::Engine;
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::carnet;

pub const NAME: &str = "asterelle-scene-3d";
pub const FILE: &str = "Scène 3D.md";
pub const UNREADABLE: &str = "La scène 3D est illisible. Le contenu original est conservé dans le projet.";
pub const INVALID: &str = "Scène 3D invalide.";
pub const SAVED: &str = "Scène enregistrée dans le projet.";
pub const TOO_MANY_OBJECTS: &str = "Cette scène contient déjà 180 objets.";
pub const TOO_MANY_NOTES: &str = "La scène contient déjà 100 notes.";
pub const TOO_MANY_LIGHTS: &str = "La scène contient déjà 20 éclairages.";
pub const EMPTY_NOTE: &str = "Écris ta remarque avant de l’ajouter à la scène.";
pub const MODEL_TOO_BIG: &str = "Choisis un GLB ou glTF avec textures intégrées de 1,5 Mo maximum.";
pub const SHAPES: [(&str, &str); 5] = [("box", "Cube"), ("sphere", "Sphère"), ("column", "Colonne"), ("ramp", "Rampe"), ("model", "Modèle glTF")];
const EXTRAS: [&str; 6] = ["motion", "walk", "terrain", "display", "effects", "materials"];

static FENCE: LazyLock<Regex> = LazyLock::new(|| carnet::fence(NAME));

/// Nombre écrit comme `JSON.stringify` (`1`, pas `1.0`).
pub fn num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

/// `Number(e)` de JavaScript pour les valeurs d’un formulaire ou d’un fichier.
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => {
            let s = s.trim();
            match s {
                "" => 0.,
                "Infinity" | "+Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                _ if s.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) => s.parse().unwrap_or(f64::NAN),
                _ => f64::NAN,
            }
        }
        _ => f64::NAN,
    }
}

/// `y9` : nombre borné, valeur par défaut si vide ou illisible.
pub fn bounded(v: Option<&Value>, min: f64, max: f64, default: f64) -> f64 {
    match v {
        None | Some(Value::Null) => default,
        Some(Value::String(s)) if s.is_empty() => default,
        Some(v) => {
            let n = js_number(v);
            if n.is_finite() { n.max(min).min(max) } else { default }
        }
    }
}

/// `_9` : texte coupé (unités UTF-16) après `trim`.
pub fn text(v: Option<&Value>, max: usize) -> String {
    carnet::text(v, max)
}

fn id(v: Option<&Value>) -> String {
    text(v, 72)
}

/// `b9` : couleur `#rrggbb` gardée telle quelle.
fn color(v: Option<&Value>, default: &str) -> String {
    match v.and_then(Value::as_str) {
        Some(s) if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) => s.into(),
        _ => default.into(),
    }
}

/// `x9` : trois coordonnées bornées.
fn triple(v: Option<&Value>, min: f64, max: f64, default: f64) -> Value {
    let get = |i: usize| match v {
        Some(Value::Array(a)) => a.get(i),
        Some(Value::Object(o)) => o.get(&i.to_string()),
        _ => None,
    };
    Value::Array((0..3).map(|i| num(bounded(get(i), min, max, default))).collect())
}

/// Éclairage par défaut (`g9`).
pub fn day_light() -> Value {
    json!({ "id": "day", "name": "Jour doux", "sky": "#272d44", "color": "#ffe7c0", "power": 2, "fill": 1.55, "azimuth": 40, "height": 48 })
}

/// Scène vide (`S9`).
pub fn fresh() -> Value {
    json!({ "version": 1, "forms": [], "objects": [], "notes": [], "lights": [day_light()], "light": "day", "budget": 10000, "player": { "point": [0, 1.65, 7], "angle": 0 } })
}

/// `C9` : forme d’un volume.
pub fn form(e: &Value) -> Result<Value, String> {
    let shape = e["shape"].as_str().filter(|s| SHAPES.iter().any(|(k, _)| k == s)).unwrap_or("box");
    let mut out = Map::new();
    out.insert("id".into(), json!(id(e.get("id"))));
    out.insert("shape".into(), json!(shape));
    out.insert("color".into(), json!(color(e.get("color"), "#9b82e8")));
    out.insert("dimensions".into(), triple(e.get("dimensions"), 0.05, 200., 1.));
    out.insert("sides".into(), num(bounded(e.get("sides"), 3., 48., 16.).round()));
    if shape == "model" {
        let format = e["format"].as_str().filter(|f| ["glb", "gltf"].contains(f));
        let data = e["data"].as_str().filter(|d| {
            d.len() <= 2_000_000 && !d.is_empty() && d.len() % 4 == 0 && {
                let body = d.trim_end_matches('=');
                d.len() - body.len() <= 2 && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
            }
        });
        let (Some(format), Some(data)) = (format, data) else {
            return Err("Choisis un modèle glTF ou GLB de 1,5 Mo maximum.".into());
        };
        out.insert("format".into(), json!(format));
        out.insert("data".into(), json!(data));
    }
    Ok(Value::Object(out))
}

/// `w9` : objet placé dans la scène.
pub fn object(e: &Value) -> Result<Value, String> {
    let part = e.get("part");
    if let Some(p) = part
        && !p.as_array().is_some_and(|a| a.len() <= 64 && a.iter().all(|x| x.as_f64().is_some_and(|n| n.fract() == 0. && (0. ..=10_000.).contains(&n))))
    {
        return Err("Une pièce importée a un chemin invalide.".into());
    }
    let name = text(e.get("name"), 80);
    let mut out = Map::new();
    out.insert("id".into(), json!(id(e.get("id"))));
    out.insert("form".into(), json!(id(e.get("form"))));
    out.insert("name".into(), json!(if name.is_empty() { "Objet".into() } else { name }));
    out.insert("point".into(), triple(e.get("point"), -200., 200., 0.));
    out.insert("angle".into(), num(bounded(e.get("angle"), -360., 360., 0.)));
    out.insert("scale".into(), num(bounded(e.get("scale"), 0.05, 20., 1.)));
    out.insert("requirement".into(), json!(text(e.get("requirement"), 240)));
    out.insert("assumption".into(), json!(text(e.get("assumption"), 240)));
    if let Some(p) = part {
        out.insert("part".into(), p.clone());
    }
    Ok(Value::Object(out))
}

/// `T9` : ambiance lumineuse.
pub fn light(e: &Value) -> Value {
    let name = text(e.get("name"), 70);
    json!({
        "id": id(e.get("id")),
        "name": if name.is_empty() { "Éclairage".into() } else { name },
        "sky": color(e.get("sky"), "#272d44"),
        "color": color(e.get("color"), "#ffe7c0"),
        "power": num(bounded(e.get("power"), 0., 8., 2.)),
        "fill": num(bounded(e.get("fill"), 0., 5., 1.5)),
        "azimuth": num(bounded(e.get("azimuth"), -360., 360., 40.)),
        "height": num(bounded(e.get("height"), -85., 85., 48.)),
    })
}

/// `E9` : remarque placée dans la scène.
pub fn note(e: &Value) -> Result<Value, String> {
    let body = text(e.get("body"), 500);
    if body.is_empty() {
        return Err(EMPTY_NOTE.into());
    }
    Ok(json!({ "id": id(e.get("id")), "body": body, "point": triple(e.get("point"), -200., 200., 0.) }))
}

/// `D9` : point de vue du joueur.
pub fn player(e: &Value) -> Value {
    json!({ "point": triple(e.get("point"), -200., 200., 0.), "angle": num(bounded(e.get("angle"), -360., 360., 0.)) })
}

fn list<'a>(e: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    e.get(key).and_then(Value::as_array)
}

/// `k9` : scène complète vérifiée.
pub fn check(e: &Value) -> Result<Value, String> {
    let (Some(forms), Some(objects), Some(lights), Some(notes)) = (list(e, "forms"), list(e, "objects"), list(e, "lights"), list(e, "notes")) else {
        return Err(INVALID.into());
    };
    if e.get("version") != Some(&json!(1)) || forms.len() > 180 || objects.len() > 180 || notes.len() > 100 || lights.is_empty() || lights.len() > 20 {
        return Err(INVALID.into());
    }
    let forms = forms.iter().map(form).collect::<Result<Vec<_>, _>>()?;
    let objects = objects.iter().map(object).collect::<Result<Vec<_>, _>>()?;
    let lights: Vec<Value> = lights.iter().map(light).collect();
    let notes = notes.iter().map(note).collect::<Result<Vec<_>, _>>()?;
    for group in [&forms, &objects, &lights, &notes] {
        let ids: Vec<&str> = group.iter().map(|x| x["id"].as_str().unwrap_or("")).collect();
        let unique: std::collections::HashSet<&&str> = ids.iter().collect();
        if ids.iter().any(|i| i.is_empty()) || unique.len() != ids.len() {
            return Err("Des identifiants de la scène sont en double.".into());
        }
    }
    let form_of = |o: &Value| forms.iter().find(|f| f["id"] == o["form"]);
    if objects.iter().any(|o| form_of(o).is_none()) {
        return Err("Un objet référence un modèle manquant.".into());
    }
    if objects.iter().any(|o| o.get("part").is_some() && form_of(o).map(|f| f["shape"] != "model").unwrap_or(true)) {
        return Err("Une pièce référence un modèle absent.".into());
    }
    let used: Vec<&Value> = objects.iter().map(|o| &o["form"]).collect();
    let light_id = lights.iter().find(|l| Some(&l["id"]) == e.get("light")).unwrap_or(&lights[0])["id"].clone();
    let mut out = Map::new();
    out.insert("version".into(), json!(1));
    out.insert("forms".into(), Value::Array(forms.iter().filter(|f| used.contains(&&f["id"])).cloned().collect()));
    out.insert("objects".into(), Value::Array(objects));
    out.insert("notes".into(), Value::Array(notes));
    out.insert("lights".into(), Value::Array(lights));
    out.insert("light".into(), light_id);
    out.insert("budget".into(), num(bounded(e.get("budget"), 10., 5e6, 1e4).round()));
    out.insert("player".into(), player(e.get("player").filter(|p| !p.is_null()).unwrap_or(&json!({ "point": [0, 1.65, 7] }))));
    for key in EXTRAS {
        if let Some(v) = e.get(key) {
            out.insert(key.into(), v.clone());
        }
    }
    Ok(Value::Object(out))
}

/// `A9` : scène de la note, ou scène vide sans bloc.
pub fn read(text: &str) -> Result<Value, &'static str> {
    let Some(c) = FENCE.captures(text) else { return Ok(fresh()) };
    serde_json::from_str::<Value>(&c[1]).ok().and_then(|v| check(&v).ok()).ok_or(UNREADABLE)
}

/// `j9` : remplace le bloc ou l’ajoute.
pub fn write(text: &str, book: &Value) -> Result<String, String> {
    Ok(carnet::write(&FENCE, NAME, text, &check(book)?))
}

/// `O9` : ambiance réglée sur la course du soleil (latitude, jour, heure solaire).
pub fn sun(light: &Value, latitude: f64, day: f64, hour: f64) -> Value {
    let rad = std::f64::consts::PI / 180.;
    let decl = 23.44 * rad * (2. * std::f64::consts::PI * (day - 81.) / 365.).sin();
    let lat = latitude * rad;
    let h = (hour - 12.) * 15. * rad;
    let c = lat.sin() * decl.sin() + lat.cos() * decl.cos() * h.cos();
    let height = c.clamp(-1., 1.).asin() / rad;
    let azimuth = (-h.sin() * decl.cos()).atan2(decl.sin() * lat.cos() - decl.cos() * lat.sin() * h.cos()) / rad;
    let d = ((height + 7.) / 50.).clamp(0., 1.);
    let f = (1. - (height - 4.).abs() / 18.).max(0.);
    let p = |a: f64, b: f64, n: f64| format!("{:02x}", (a + (b - a) * d + n * f + 0.5).floor() as i64);
    let mut out = light.clone();
    out["height"] = num(height);
    out["azimuth"] = num(azimuth);
    out["power"] = num(light["power"].as_f64().unwrap_or(2.) * d);
    out["fill"] = num(light["fill"].as_f64().unwrap_or(1.5) * (0.16 + 0.84 * d));
    out["sky"] = json!(format!("#{}{}{}", p(15., 102., 45.), p(14., 150., 9.), p(36., 211., 0.)));
    if height < 18. {
        out["color"] = json!("#ffaf72");
    }
    out
}

/// `M9` : vérifie un modèle glTF 2.0 ou GLB et le rend en base64.
pub fn model(bytes: &[u8], kind: &str) -> Result<String, &'static str> {
    if bytes.len() > 1_500_000 {
        return Err("Le modèle doit peser au maximum 1,5 Mo.");
    }
    const UNREADABLE_MODEL: &str = "Ce fichier n’est pas un modèle glTF 2.0 lisible.";
    let u32_at = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let doc: Value = match kind {
        "glb" => {
            if u32_at(0) != Some(0x4654_6c67) || u32_at(4) != Some(2) || u32_at(8) != Some(bytes.len() as u32) || u32_at(16) != Some(0x4e4f_534a) {
                return Err(UNREADABLE_MODEL);
            }
            let len = u32_at(12).ok_or(UNREADABLE_MODEL)? as usize;
            let json = bytes.get(20..20 + len).ok_or(UNREADABLE_MODEL)?;
            serde_json::from_slice(json).map_err(|_| UNREADABLE_MODEL)?
        }
        "gltf" => serde_json::from_slice(bytes).map_err(|_| UNREADABLE_MODEL)?,
        _ => return Err(UNREADABLE_MODEL),
    };
    if doc["asset"]["version"] != "2.0" || !doc["meshes"].as_array().is_some_and(|m| !m.is_empty()) {
        return Err("Le fichier doit contenir au moins un maillage glTF 2.0.");
    }
    let embedded = |uri: &str| {
        let lower = uri.to_ascii_lowercase();
        ["data:application/octet-stream;base64,", "data:application/gltf-buffer;base64,", "data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,"]
            .iter()
            .find(|p| lower.starts_with(*p))
            .is_some_and(|p| !uri[p.len()..].is_empty() && uri[p.len()..].bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b) || b.is_ascii_whitespace()))
    };
    let outside = ["buffers", "images"].iter().flat_map(|k| doc[*k].as_array().cloned().unwrap_or_default()).any(|e| match e.get("uri") {
        None => false,
        Some(u) => !u.as_str().is_some_and(embedded),
    });
    if outside {
        return Err("Exporte ton modèle en GLB ou en glTF avec les textures incorporées.");
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Forme d’un objet.
pub fn form_of<'a>(book: &'a Value, object: &Value) -> Option<&'a Value> {
    book["forms"].as_array()?.iter().find(|f| f["id"] == object["form"])
}

/// Ajoute un volume et sa forme (`add`).
pub fn add(book: &Value, object: Value, new_form: Option<Value>) -> Result<Value, String> {
    if book["objects"].as_array().is_some_and(|o| o.len() >= 180) {
        return Err(TOO_MANY_OBJECTS.into());
    }
    let mut out = book.clone();
    if let Some(f) = new_form {
        out["forms"].as_array_mut().ok_or(INVALID)?.push(f);
    }
    out["objects"].as_array_mut().ok_or(INVALID)?.push(object);
    check(&out)
}

/// « Créer une instance » : même forme, décalée de 1,5 sur X.
pub fn instance(book: &Value, id: &str, new_id: String) -> Result<Value, String> {
    let o = book["objects"].as_array().and_then(|a| a.iter().find(|o| o["id"] == id)).ok_or(INVALID)?;
    let mut copy = o.clone();
    copy["id"] = json!(new_id);
    let name: String = format!("{} · instance", o["name"].as_str().unwrap_or("")).encode_utf16().take(80).collect::<Vec<u16>>().pipe(|u| String::from_utf16_lossy(&u));
    copy["name"] = json!(name);
    let x = o["point"][0].as_f64().unwrap_or(0.);
    copy["point"][0] = num((x + 1.5).min(200.));
    add(book, copy, None)
}

/// « Retirer de la scène ».
pub fn remove(book: &Value, id: &str) -> Result<Value, String> {
    let mut out = book.clone();
    out["objects"].as_array_mut().ok_or(INVALID)?.retain(|o| o["id"] != id);
    release_joint(&mut out, id);
    check(&out)
}

/// `P7` : l’articulation d’un volume retiré disparaît, ses enfants passent à son parent et ses
/// poses quittent les animations. Sans cela, la 0.8.2 refuserait de relire la scène.
fn release_joint(book: &mut Value, object: &str) {
    let Some(motion) = book.get_mut("motion") else { return };
    let Some(joints) = motion.get_mut("joints").and_then(Value::as_array_mut) else { return };
    let Some(i) = joints.iter().position(|j| j["object"] == object) else { return };
    let gone = joints.remove(i);
    for j in joints.iter_mut().filter(|j| j.get("parent").is_some_and(|p| *p == gone["id"])) {
        j["parent"] = gone.get("parent").cloned().unwrap_or(Value::Null);
    }
    for clip in motion.get_mut("clips").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(keys) = clip.get_mut("keys").and_then(Value::as_array_mut) {
            keys.retain(|k| k["joint"] != gone["id"]);
        }
    }
}

trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> Pipe for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instances_share_their_form_and_shift_on_x() {
        let book = add(&fresh(), json!({ "id": "o1", "form": "f1", "name": "Tour", "point": [199, 0, 0] }), Some(json!({ "id": "f1", "shape": "column", "sides": 6 }))).unwrap();
        let two = instance(&book, "o1", "o2".into()).unwrap();
        assert_eq!(two["objects"][1]["name"], "Tour · instance");
        assert_eq!(two["objects"][1]["point"], json!([200, 0, 0]));
        assert_eq!(two["forms"].as_array().unwrap().len(), 1);
        let one = remove(&two, "o1").unwrap();
        assert_eq!(one["objects"].as_array().unwrap().len(), 1);
        assert_eq!(remove(&one, "o2").unwrap()["forms"], json!([]), "la forme sans objet disparaît");
    }

    #[test]
    fn removing_an_animated_volume_releases_its_joint_like_0_8_2() {
        let mut book = fresh();
        for id in ["a", "b", "c"] {
            book = add(&book, json!({ "id": id, "form": id, "name": id }), Some(json!({ "id": id }))).unwrap();
        }
        let joint = |id: &str, object: &str, parent: &str| json!({ "id": id, "object": object, "parent": parent, "name": id });
        book["motion"] = json!({ "joints": [joint("j1", "a", ""), joint("j2", "b", "j1"), joint("j3", "c", "j2")],
            "clips": [{ "id": "k", "keys": [{ "joint": "j1", "time": 0 }, { "joint": "j2", "time": 1 }] }], "autre": 1 });
        let next = remove(&book, "b").unwrap();
        assert_eq!(next["motion"], json!({ "joints": [joint("j1", "a", ""), joint("j3", "c", "j1")], "clips": [{ "id": "k", "keys": [{ "joint": "j1", "time": 0 }] }], "autre": 1 }));
    }
}
