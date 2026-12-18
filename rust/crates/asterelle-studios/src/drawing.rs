//! Toiles de l’atelier de dessin, au format de la 0.8.2 : un bloc ```` ```asterelle-drawing ````
//! dans `<projet>/Toiles/<Nom>.md`, journal de gestes (`edits`) et curseur pour annuler.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-drawing[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").expect("id"));
static COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#[a-fA-F0-9]{6}$").expect("couleur"));

pub const BAD_SIZE: &str = "Choisis des dimensions entre 16 et 2048 pixels.";
pub const BAD_DPI: &str = "Choisis une résolution entre 1 et 1 200 ppp.";
pub const NAME_TAKEN: &str = "Ce nom est déjà utilisé dans les toiles.";
pub const BAD_NAME: &str = "Choisis un nom sans barre oblique.";
pub const BAD_EDIT: &str = "Ce geste ou réglage de dessin est invalide.";
pub const GROUP: &str = "illustration";
pub const FIRST_LAYER: &str = "first-layer";
/// Couleurs de départ de la palette (`r2`).
pub const PALETTE: [u32; 6] = [0x25243a, 0xf0b495, 0xf5e6ca, 0x83a99b, 0xb490c5, 0x6b7baa];
pub const BLENDS: [(&str, &str); 6] =
    [("source-over", "Normal"), ("multiply", "Produit"), ("screen", "Écran"), ("overlay", "Incrustation"), ("darken", "Obscurcir"), ("lighten", "Éclaircir")];
pub const BRUSHES: [(&str, &str); 4] = [("round", "Ronde"), ("grain", "Grain de papier"), ("pixel", "Pixel"), ("dither", "Trame pixel")];

/// Nombre écrit comme JavaScript : entier sans « .0 ».
pub fn num(v: f64) -> Value {
    if v.fract() == 0. && v.abs() < 9e15 { Value::from(v as i64) } else { Value::from(v) }
}

fn in_range(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    v.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x >= lo && x <= hi)
}

fn integer(v: Option<&Value>) -> Option<i64> {
    v.and_then(Value::as_f64).filter(|x| x.fract() == 0.).map(|x| x as i64)
}

fn name_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty() && s.encode_utf16().count() <= 80)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub width: i64,
    pub height: i64,
    pub dpi: i64,
    pub cursor: usize,
    pub edits: Vec<Value>,
    references: Option<Value>,
    selection: Option<Value>,
}

/// Calque reconstruit : réglages et traits dans l’ordre.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: String,
    pub name: String,
    pub group: String,
    pub visible: bool,
    pub opacity: f64,
    pub blend: String,
    pub alpha_lock: bool,
    pub strokes: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub visible: bool,
}

/// État de la toile à un point du journal (`vm`).
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub width: i64,
    pub height: i64,
    pub groups: Vec<Group>,
    pub layers: Vec<Layer>,
}

impl Scene {
    pub fn group_visible(&self, id: &str) -> bool {
        self.groups.iter().find(|g| g.id == id).is_none_or(|g| g.visible)
    }
}

/// Geste valide pour cette toile (`pm`) ; déformations et copies ne sont pas reprises ici.
pub fn valid_edit(e: &Value, width: i64, height: i64) -> bool {
    let Some(m) = e.as_object() else { return false };
    if !m.get("id").and_then(Value::as_str).is_some_and(|i| ID.is_match(i)) {
        return false;
    }
    let s = |k: &str| m.get(k).and_then(Value::as_str);
    let b = |k: &str| m.get(k).is_some_and(Value::is_boolean);
    match s("type") {
        Some("group") => name_ok(m.get("name")) && b("visible"),
        Some("layer") => {
            let clip_ok = match m.get("clip") {
                None => true,
                Some(c) => c.as_str().is_some_and(|c| c.is_empty() || (ID.is_match(c) && Some(c) != s("id"))),
            };
            name_ok(m.get("name"))
                && s("group").is_some_and(|g| ID.is_match(g))
                && b("visible")
                && in_range(m.get("opacity"), 0., 1.)
                && s("blend").is_some_and(|b| BLENDS.iter().any(|x| x.0 == b))
                && b("alphaLock")
                && clip_ok
        }
        Some("order") => integer(m.get("delta")).is_some_and(|d| d == 1 || d == -1),
        Some("remove") => true,
        Some("stroke") => {
            let points = m.get("points").and_then(Value::as_array);
            matches!(s("tool"), Some("brush" | "erase"))
                && s("brush").is_some_and(|b| BRUSHES.iter().any(|x| x.0 == b))
                && s("color").is_some_and(|c| COLOR.is_match(c))
                && in_range(m.get("size"), 1., 180.)
                && in_range(m.get("opacity"), 0.01, 1.)
                && b("alphaLock")
                && matches!(s("symmetry"), Some("none" | "vertical" | "horizontal"))
                && in_range(m.get("axis"), 0., 1.)
                && points.is_some_and(|p| {
                    !p.is_empty()
                        && p.iter().all(|pt| {
                            pt.as_array().is_some_and(|a| {
                                a.len() == 3 && in_range(a.first(), 0., width as f64) && in_range(a.get(1), 0., height as f64) && in_range(a.get(2), 0.05, 1.)
                            })
                        })
                })
        }
        _ => false,
    }
}

impl Drawing {
    /// `fm` : toile vierge.
    pub fn new(width: i64, height: i64, dpi: i64) -> Result<Self, &'static str> {
        if ![width, height].iter().all(|v| (16..=2048).contains(v)) {
            return Err(BAD_SIZE);
        }
        if !(1..=1200).contains(&dpi) {
            return Err(BAD_DPI);
        }
        Ok(Self { width, height, dpi, cursor: 0, edits: Vec::new(), references: None, selection: None })
    }

    /// `mm` : `None` si le bloc manque ou si un geste est invalide.
    pub fn parse(text: &str) -> Option<Self> {
        let raw: Value = serde_json::from_str(BLOCK.captures(text)?.get(1)?.as_str()).ok()?;
        if raw.get("version").and_then(Value::as_f64) != Some(1.) {
            return None;
        }
        let edits = raw.get("edits")?.as_array()?.clone();
        let cursor = integer(raw.get("cursor")).filter(|c| *c >= 0 && *c as usize <= edits.len())? as usize;
        let mut d = Self::new(integer(raw.get("width"))?, integer(raw.get("height"))?, integer(raw.get("dpi"))?).ok()?;
        if !edits.iter().all(|e| valid_edit(e, d.width, d.height)) {
            return None;
        }
        d.cursor = cursor;
        d.edits = edits;
        d.references = raw.get("references").filter(|r| !is_falsy(r)).cloned();
        d.selection = raw.get("selection").filter(|r| !is_falsy(r)).cloned();
        Some(d)
    }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        for (k, v) in [("version", 1), ("width", self.width), ("height", self.height), ("dpi", self.dpi), ("cursor", self.cursor as i64)] {
            m.insert(k.into(), v.into());
        }
        m.insert("edits".into(), Value::Array(self.edits.clone()));
        if let Some(r) = &self.references {
            m.insert("references".into(), r.clone());
        }
        if let Some(s) = &self.selection {
            m.insert("selection".into(), s.clone());
        }
        Value::Object(m)
    }

    /// `gm` : remplace le bloc, ou l’ajoute en fin de note.
    pub fn write_into(&self, text: &str) -> String {
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let block = ["```asterelle-drawing", &self.to_json().to_string(), "```"].join(nl);
        if let Some(m) = BLOCK.find(text) {
            return format!("{}{}{}", &text[..m.start()], block, &text[m.end()..]);
        }
        let sep = if text.ends_with(nl) { nl.to_owned() } else { nl.repeat(2) };
        format!("{text}{sep}{block}{nl}")
    }

    /// `_m` : ajoute un geste après le curseur ; ce qui avait été annulé est oublié.
    pub fn push(&mut self, edit: Value) -> Result<(), &'static str> {
        if !valid_edit(&edit, self.width, self.height) {
            return Err(BAD_EDIT);
        }
        self.edits.truncate(self.cursor);
        self.edits.push(edit);
        self.cursor += 1;
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor < self.edits.len()
    }

    /// `vm` : calques et groupes après les `at` premiers gestes.
    pub fn scene(&self, at: usize) -> Scene {
        let mut groups = vec![Group { id: GROUP.into(), name: "Illustration".into(), visible: true }];
        let mut layers = vec![Layer {
            id: FIRST_LAYER.into(),
            name: "Dessin".into(),
            group: GROUP.into(),
            visible: true,
            opacity: 1.,
            blend: "source-over".into(),
            alpha_lock: false,
            strokes: Vec::new(),
        }];
        for e in self.edits.iter().take(at.min(self.edits.len())) {
            let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            let id = s("id");
            match e.get("type").and_then(Value::as_str) {
                Some("group") => {
                    let g = Group { id: id.clone(), name: s("name"), visible: e["visible"].as_bool().unwrap_or(true) };
                    match groups.iter().position(|x| x.id == id) {
                        Some(i) => groups[i] = g,
                        None => groups.push(g),
                    }
                }
                Some("layer") => {
                    let group = s("group");
                    if !groups.iter().any(|g| g.id == group) {
                        continue;
                    }
                    let i = layers.iter().position(|l| l.id == id);
                    let layer = Layer {
                        id: id.clone(),
                        name: s("name"),
                        group,
                        visible: e["visible"].as_bool().unwrap_or(true),
                        opacity: e["opacity"].as_f64().unwrap_or(1.),
                        blend: s("blend"),
                        alpha_lock: e["alphaLock"].as_bool().unwrap_or(false),
                        strokes: i.map(|i| layers[i].strokes.clone()).unwrap_or_default(),
                    };
                    match i {
                        Some(i) => layers[i] = layer,
                        None => layers.push(layer),
                    }
                }
                Some(kind) => {
                    let Some(i) = layers.iter().position(|l| l.id == id) else { continue };
                    match kind {
                        "stroke" | "warp" | "bitmap" => layers[i].strokes.push(e.clone()),
                        "remove" if layers.len() > 1 => {
                            layers.remove(i);
                        }
                        "order" => {
                            let j = i as i64 + e["delta"].as_f64().unwrap_or(0.) as i64;
                            if j >= 0 && (j as usize) < layers.len() {
                                layers.swap(i, j as usize);
                            }
                        }
                        _ => {}
                    }
                }
                None => {}
            }
        }
        Scene { width: self.width, height: self.height, groups, layers }
    }
}

fn is_falsy(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Bool(false)) || v.as_str() == Some("") || v.as_f64() == Some(0.)
}

/// `ym` : libellé d’un geste dans l’historique.
pub fn label(e: &Value) -> String {
    let name = e.get("name").and_then(Value::as_str).unwrap_or("");
    match e.get("type").and_then(Value::as_str) {
        Some("stroke") if e.get("tool").and_then(Value::as_str) == Some("erase") => "Gomme".into(),
        Some("stroke") => "Trait".into(),
        Some("group") => format!("Groupe · {name}"),
        Some("layer") => format!("Calque · {name}"),
        Some("order") => "Déplacer un calque".into(),
        Some("warp") => "Déformer la sélection".into(),
        Some("bitmap") => "Copier la sélection".into(),
        _ => "Retirer un calque".into(),
    }
}

/// Réglages d’un trait.
#[derive(Clone, Debug, PartialEq)]
pub struct Brush {
    pub erase: bool,
    pub color: u32,
    pub size: f64,
    pub opacity: f64,
}

/// Geste « stroke » de la 0.8.2 : points arrondis au centième, pression 1 à la souris.
pub fn stroke(layer: &str, brush: &Brush, alpha_lock: bool, points: &[(f64, f64)]) -> Value {
    let pts: Vec<Value> = points.iter().map(|(x, y)| json!([num((x * 100.).round() / 100.), num((y * 100.).round() / 100.), 1])).collect();
    json!({
        "type": "stroke", "id": layer, "tool": if brush.erase { "erase" } else { "brush" }, "brush": "round",
        "color": format!("#{:06x}", brush.color), "size": num(brush.size), "opacity": num(brush.opacity), "alphaLock": alpha_lock,
        "symmetry": "none", "axis": 0.5, "points": pts
    })
}

/// Nouveau calque (geste « layer ») dans le groupe Illustration.
pub fn new_layer(id: &str, name: &str) -> Value {
    json!({ "type": "layer", "id": id, "name": name, "group": GROUP, "visible": true, "opacity": 1, "blend": "source-over", "alphaLock": false, "clip": "" })
}

/// Le même calque, visible ou non.
pub fn layer_visibility(layer: &Layer, visible: bool) -> Value {
    json!({ "type": "layer", "id": layer.id, "name": layer.name, "group": layer.group, "visible": visible, "opacity": num(layer.opacity),
        "blend": layer.blend, "alphaLock": layer.alpha_lock, "clip": "" })
}

/// `hm` : note de toile du projet (directement dans `Toiles/`).
pub fn is_drawing_note(project_folder: &str, path: &str, text: &str) -> bool {
    let prefix = format!("{project_folder}/Toiles/");
    path.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('/')) && BLOCK.is_match(text)
}

/// Chemin et texte d’une nouvelle toile (`drawing` du formulaire).
pub fn new_drawing_note(project_folder: &str, title: &str, drawing: &Drawing, taken: impl Fn(&str) -> bool) -> Result<(String, String), String> {
    let title = title.trim();
    if title.is_empty() || title.contains(['/', '\\']) {
        return Err(BAD_NAME.into());
    }
    let path = format!("{project_folder}/Toiles/{title}.md");
    if taken(&path) {
        return Err(NAME_TAKEN.into());
    }
    Ok((path, drawing.write_into(&format!("# {title}\n"))))
}
