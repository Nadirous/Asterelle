//! Toiles de l’atelier de dessin, au format de la 0.8.2 : un bloc ```` ```asterelle-drawing ````
//! dans `<projet>/Toiles/<Nom>.md`, journal de gestes (`edits`) et curseur pour annuler.

use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde_json::{Map, Value, json};

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-drawing[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").expect("id"));
static BASE64: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9+/]+={0,2}$").expect("base64"));
static REF_IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^data:image/(?:png|webp|jpeg);base64,[A-Za-z0-9+/]+={0,2}$").expect("image"));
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
    pub edits: Vec<Arc<Value>>,
    pub references: Option<References>,
    /// Contour du lasso, gardé avec la toile.
    pub selection: Option<Vec<[f64; 2]>>,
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
    /// Calque plus bas qui sert de masque, vide sans écrêtage.
    pub clip: String,
    pub strokes: Vec<Arc<Value>>,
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

/// `fd` : références, cadrages et rapport de tailles de la toile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct References {
    pub refs: Vec<Reference>,
    pub crops: Vec<Crop>,
    pub sizes: Vec<Expected>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub id: String,
    pub source: String,
    pub name: String,
    pub angle: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Crop {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Crop {
    pub fn fits(&self, width: i64, height: i64) -> bool {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        let (w, h) = (width as f64, height as f64);
        ok(self.x, 0., w - 1.) && ok(self.y, 0., h - 1.) && ok(self.w, 1., w - self.x) && ok(self.h, 1., h - self.y)
    }
}

/// Livrable suivi : toile visée et dimensions attendues.
#[derive(Clone, Debug, PartialEq)]
pub struct Expected {
    pub id: String,
    pub name: String,
    pub target: String,
    pub w: i64,
    pub h: i64,
}

/// Éléments au plus dans chaque rubrique des références.
pub const MAX_REFS: usize = 10;

/// `sd` : nom sans blancs autour, cent caractères au plus.
pub fn ref_name(s: &str) -> String {
    String::from_utf16_lossy(&s.trim().encode_utf16().take(100).collect::<Vec<_>>())
}

/// `ud` : image de référence assez légère pour la note.
pub fn ref_source(s: &str) -> bool {
    s.len() <= 480_000 && REF_IMAGE.is_match(s)
}

impl References {
    fn read(v: &Value, width: i64, height: i64) -> Self {
        let list = |k: &str| {
            let s = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            let all = v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            all.iter().take(MAX_REFS).map(|m| (s(m, "id"), ref_name(&s(m, "name")), m.clone())).filter(|(id, name, _)| ID.is_match(id) && !name.is_empty()).collect::<Vec<_>>()
        };
        let f = |m: &Value, k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let n = |m: &Value, k: &str, lo: i64, hi: i64| integer(m.get(k)).filter(|v| (lo..=hi).contains(v));
        Self {
            refs: list("refs")
                .into_iter()
                .filter_map(|(id, name, m)| Some(Reference { id, source: m.get("source")?.as_str().filter(|s| ref_source(s))?.to_owned(), name, angle: n(&m, "angle", -180, 180)? }))
                .collect(),
            crops: list("crops")
                .into_iter()
                .map(|(id, name, m)| Crop { id, name, x: f(&m, "x"), y: f(&m, "y"), w: f(&m, "w"), h: f(&m, "h") })
                .filter(|c| c.fits(width, height))
                .collect(),
            sizes: list("sizes")
                .into_iter()
                .filter_map(|(id, name, m)| {
                    let target = ref_name(m.get("target")?.as_str()?);
                    Some(Expected { id, name, target: Some(target).filter(|t| !t.is_empty())?, w: n(&m, "w", 1, 10_000)?, h: n(&m, "h", 1, 10_000)? })
                })
                .collect(),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "refs": self.refs.iter().map(|r| json!({ "id": r.id, "source": r.source, "name": r.name, "angle": r.angle })).collect::<Vec<_>>(),
            "crops": self.crops.iter().map(|c| json!({ "id": c.id, "name": c.name, "x": num(c.x), "y": num(c.y), "w": num(c.w), "h": num(c.h) })).collect::<Vec<_>>(),
            "sizes": self.sizes.iter().map(|s| json!({ "id": s.id, "name": s.name, "target": s.target, "w": s.w, "h": s.h })).collect::<Vec<_>>(),
        })
    }
}

/// Contour de 3 à 512 points dans la toile (`Gp`).
fn contour(v: Option<&Value>, width: i64, height: i64) -> Option<Vec<[f64; 2]>> {
    let a = v?.as_array().filter(|a| (3..=512).contains(&a.len()))?;
    a.iter()
        .map(|p| {
            let p = p.as_array().filter(|p| p.len() == 2)?;
            (in_range(p.first(), 0., width as f64) && in_range(p.get(1), 0., height as f64)).then(|| [p[0].as_f64().unwrap_or(0.), p[1].as_f64().unwrap_or(0.)])
        })
        .collect()
}

/// Geste valide pour cette toile (`pm`).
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
        Some("warp") => contour(m.get("path"), width, height).is_some() && in_range(m.get("x"), 0.1, 0.9) && in_range(m.get("y"), 0.1, 0.9),
        Some("bitmap") => {
            let n = |k: &str| integer(m.get(k)).unwrap_or(-1);
            let (x, y, w, h) = (n("x"), n("y"), n("w"), n("h"));
            (0..width).contains(&x)
                && (0..height).contains(&y)
                && (1..=width - x).contains(&w)
                && (1..=height - y).contains(&h)
                && s("data").is_some_and(|d| d.len() <= 2_800_000 && BASE64.is_match(d))
        }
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
        d.edits = edits.into_iter().map(Arc::new).collect();
        d.references = raw.get("references").filter(|r| !is_falsy(r)).map(|r| References::read(r, d.width, d.height));
        d.selection = contour(raw.get("selection"), d.width, d.height);
        Some(d)
    }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        for (k, v) in [("version", 1), ("width", self.width), ("height", self.height), ("dpi", self.dpi), ("cursor", self.cursor as i64)] {
            m.insert(k.into(), v.into());
        }
        m.insert("edits".into(), Value::Array(self.edits.iter().map(|e| (**e).clone()).collect()));
        if let Some(r) = &self.references {
            m.insert("references".into(), r.to_json());
        }
        if let Some(s) = &self.selection {
            m.insert("selection".into(), s.iter().map(|p| json!([num(p[0]), num(p[1])])).collect());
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
        self.edits.push(Arc::new(edit));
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
            clip: String::new(),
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
                        clip: s("clip"),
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
    /// Clé de `BRUSHES`.
    pub kind: &'static str,
    pub color: u32,
    pub size: f64,
    pub opacity: f64,
    /// `none`, `vertical` ou `horizontal`, et place de l’axe entre 0 et 1.
    pub symmetry: &'static str,
    pub axis: f64,
}

/// Geste « stroke » de la 0.8.2 : points arrondis au centième, pression 1 à la souris.
pub fn stroke(layer: &str, brush: &Brush, alpha_lock: bool, points: &[(f64, f64)]) -> Value {
    let pts: Vec<Value> = points.iter().map(|(x, y)| json!([num((x * 100.).round() / 100.), num((y * 100.).round() / 100.), 1])).collect();
    json!({
        "type": "stroke", "id": layer, "tool": if brush.erase { "erase" } else { "brush" }, "brush": brush.kind,
        "color": format!("#{:06x}", brush.color), "size": num(brush.size), "opacity": num(brush.opacity), "alphaLock": alpha_lock,
        "symmetry": brush.symmetry, "axis": num(brush.axis), "points": pts
    })
}

impl Layer {
    /// Calque neuf : visible, opaque, sans fusion ni verrou.
    pub fn new(id: &str, name: &str, group: &str) -> Self {
        let (id, name, group) = (id.to_owned(), name.to_owned(), group.to_owned());
        Self { id, name, group, visible: true, opacity: 1., blend: "source-over".into(), alpha_lock: false, clip: String::new(), strokes: Vec::new() }
    }

    /// `layerEdit` : geste qui pose tous les réglages du calque.
    pub fn edit(&self) -> Value {
        json!({ "type": "layer", "id": self.id, "name": self.name, "group": self.group, "visible": self.visible, "opacity": num(self.opacity),
            "blend": self.blend, "alphaLock": self.alpha_lock, "clip": self.clip })
    }
}

impl Group {
    pub fn edit(&self) -> Value {
        json!({ "type": "group", "id": self.id, "name": self.name, "visible": self.visible })
    }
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
