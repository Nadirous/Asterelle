//! « Scène 3D » des projets de jeu et Roblox (classe `dE` de la 0.8.2) : volumes, modèles glTF,
//! ambiances, notes et caméra du joueur, gardés dans `Scène 3D.md` du projet. L’aperçu est calculé
//! par `asterelle_studios::scene3d_view`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use asterelle_core::Vault;
use asterelle_studios::projects::{Project, Template};
use asterelle_studios::scene3d::{self as model, num};
use asterelle_studios::scene3d_view::{self as view, Camera, Options, Orbit, Picture, Stage, VIEWS};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, icon, meta};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, ContentMask, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels,
    Point, RenderImage, Role, ScrollEvent, SharedString, StatefulInteractiveElement, Styled, TextAlign, TextRun, Window, canvas, div, img, point, px,
};
use serde_json::{Value, json};

use crate::actions::Op;
use crate::forms::{Choice, Kind, Submit, uuid_like};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

const REOPEN: &str = "Rouvre cette scène avant de l’enregistrer.";
const CUTS: [&str; 4] = ["Aucun", "Coupe X", "Coupe Y", "Coupe Z"];
const SIDES: [(&str, &str); 6] =
    [("+x", "X positif"), ("-x", "X négatif"), ("+y", "Y positif"), ("-y", "Y négatif"), ("+z", "Z positif"), ("-z", "Z négatif")];
const GALLERY: usize = 8;

/// Scène lue une seule fois tant que la note ne change pas.
struct Loaded {
    vault: Arc<Vault>,
    text: String,
    scene: Result<Rc<(Value, Stage)>, String>,
}

/// Image déjà calculée d’une vue.
struct Shot {
    key: String,
    image: Arc<RenderImage>,
    notes: Vec<Option<(f32, f32)>>,
}

pub struct SceneState {
    pub project: String,
    pub selected: String,
    pub checked: HashSet<String>,
    pub view: &'static str,
    pub orbit: Orbit,
    /// La caméra a déjà cadré la scène à l’ouverture.
    framed: bool,
    pub spin: bool,
    ticked: Cell<Option<Instant>>,
    /// 0 : aucun plan ; 1 à 3 : X, Y, Z.
    pub cut: usize,
    pub cut_at: f64,
    /// Sections dépliées : `cut`, `gallery`, `sun`, `copies`.
    pub open: HashSet<&'static str>,
    pub latitude: f64,
    pub day: f64,
    pub hour: f64,
    pub page: usize,
    drag: Option<(Point<Pixels>, MouseButton)>,
    loaded: RefCell<Option<Loaded>>,
    shots: Rc<RefCell<[Option<Shot>; 2]>>,
    thumbs: RefCell<HashMap<String, Arc<RenderImage>>>,
    stage: Rc<Cell<Option<Bounds<Pixels>>>>,
    tracks: [Rc<Cell<Option<Bounds<Pixels>>>>; 4],
}

impl SceneState {
    fn new(project: &str) -> Self {
        Self {
            project: project.to_owned(),
            selected: String::new(),
            checked: HashSet::new(),
            view: "orbit",
            orbit: Orbit::default(),
            framed: false,
            spin: false,
            ticked: Cell::new(None),
            cut: 0,
            cut_at: 0.,
            open: HashSet::new(),
            latitude: 48.,
            day: 172.,
            hour: 12.,
            page: 0,
            drag: None,
            loaded: RefCell::new(None),
            shots: Rc::default(),
            thumbs: RefCell::default(),
            stage: Rc::default(),
            tracks: Default::default(),
        }
    }
}

/// Nombre affiché comme `Intl.NumberFormat("fr", { maximumFractionDigits: 2 })`.
fn fr(n: f64) -> String {
    asterelle_studios::forecast::fr(n)
}

/// Nombre d’un champ : trois décimales au plus, virgule française.
fn shown(v: &Value) -> String {
    let n = v.as_f64().unwrap_or(0.);
    num((n * 1000.).round() / 1000.).to_string().replace('.', ",")
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

fn find<'a>(book: &'a Value, list: &str, id: &str) -> Option<&'a Value> {
    book[list].as_array()?.iter().find(|x| x["id"] == id)
}

fn render_image(p: Picture) -> Option<Arc<RenderImage>> {
    let img = image::RgbaImage::from_raw(p.width as u32, p.height as u32, p.pixels)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(img)])))
}

/// Bornes d’un champ numérique, comme les attributs `min` et `max` de la 0.8.2.
fn range(key: &str, op: &str) -> Option<(f64, f64)> {
    Some(match key {
        "x" | "y" | "z" => (-200., 200.),
        "angle" | "azimuth" => (-360., 360.),
        "scale" => (0.05, 20.),
        "w" | "h" | "d" => (0.05, 200.),
        "sides" => (3., 48.),
        "budget" => (10., 5e6),
        "power" => (0., 8.),
        "fill" => (0., 5.),
        "height" if op.contains("light") => (-85., 85.),
        "latitude" => (-89., 89.),
        "day" => (1., 365.),
        _ => return None,
    })
}

/// Valeur contrôlée d’un champ : nombre borné, couleur ou texte.
fn checked(key: &str, label: &str, raw: &str, op: &str) -> Result<Value, String> {
    if ["color", "sky"].contains(&key) {
        let c = raw.trim();
        let c = if c.starts_with('#') { c.to_owned() } else { format!("#{c}") };
        return if c.len() == 7 && c[1..].chars().all(|x| x.is_ascii_hexdigit()) { Ok(json!(c)) } else { Err(format!("{label} : écris une couleur comme #9b82e8")) };
    }
    let Some((min, max)) = range(key, op) else { return Ok(json!(raw)) };
    let n: f64 = raw.trim().replace(',', ".").replace([' ', '\u{202f}', '\u{a0}'], "").parse().unwrap_or(f64::NAN);
    if n.is_finite() && (min..=max).contains(&n) { Ok(num(n)) } else { Err(format!("{label} : indique un nombre entre {} et {}", fr(min), fr(max))) }
}

/// Formulaire d’une commande (`editor` de la 0.8.2). `None` si l’élément manque.
fn editor(book: &Value, op: &'static str, id: &str) -> Option<Kind> {
    let v = |key: &str, label: &str, value: String| (key.to_owned(), label.to_owned(), value, false);
    let long = |key: &str, label: &str, value: &str| (key.to_owned(), label.to_owned(), value.to_owned(), true);
    let place = |values: &mut Vec<(String, String, String, bool)>, title: &str, p: &Value| {
        for (i, k) in ["x", "y", "z"].iter().enumerate() {
            values.push(v(k, &format!("{title} {}", k.to_uppercase()), shown(&p[i])));
        }
    };
    let mut values = Vec::new();
    let mut choices: Vec<(String, Choice)> = Vec::new();
    let mut notes = Vec::new();
    let pick = |title: &str, options: Vec<(String, String)>, selected: &str| Choice {
        title: title.to_owned(),
        selected: options.iter().position(|(k, _)| k == selected).unwrap_or(0),
        options,
    };
    let pairs = |list: &[(&str, &str)]| list.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect::<Vec<_>>();
    let mut confirm = "Enregistrer";
    let mut removable = false;
    let title: String = match op {
        "new" | "edit" => {
            let row = if op == "edit" { find(book, "objects", id)?.clone() } else { model::object(&json!({ "name": "Cube", "point": [0, 0.5, 0] })).ok()? };
            let form = match model::form_of(book, &row) {
                Some(f) => f.clone(),
                None => model::form(&json!({})).ok()?,
            };
            values.push(v("name", "Nom du volume", s(&row, "name").into()));
            place(&mut values, "Position", &row["point"]);
            values.push(v("angle", "Rotation (°)", shown(&row["angle"])));
            values.push(v("scale", "Échelle", shown(&row["scale"])));
            if form["shape"] != "model" {
                choices.push(("shape".into(), pick("Forme", pairs(&model::SHAPES[..4]), s(&form, "shape"))));
                for (i, (k, l)) in [("w", "Largeur"), ("h", "Hauteur"), ("d", "Profondeur")].iter().enumerate() {
                    values.push(v(k, l, shown(&form["dimensions"][i])));
                }
                values.push(v("color", "Couleur", s(&form, "color").into()));
                values.push(v("sides", "Facettes de la colonne", shown(&form["sides"])));
            }
            if book["objects"].as_array().is_some_and(|a| a.iter().filter(|o| o["form"] == form["id"] && op == "edit").count() > 1) {
                notes.push("La forme et la couleur sont partagées entre les instances de ce volume.".into());
            }
            values.push(long("requirement", "Besoin", s(&row, "requirement")));
            values.push(long("assumption", "Hypothèse", s(&row, "assumption")));
            if op == "edit" { "Modifier le volume" } else { "Ajouter un volume" }.into()
        }
        "remove" => {
            notes.push(format!("Retirer « {} » de la scène ?", s(find(book, "objects", id)?, "name")));
            confirm = "Retirer de la scène";
            "Retirer ce volume".into()
        }
        "snap" => {
            let row = find(book, "objects", id)?;
            let others: Vec<(String, String)> =
                book["objects"].as_array()?.iter().filter(|o| o["id"] != id).map(|o| (s(o, "id").to_owned(), s(o, "name").to_owned())).collect();
            if others.is_empty() {
                return None;
            }
            choices.push(("target".into(), pick("Objet de référence", others, "")));
            choices.push(("mode".into(), pick("Type d’accrochage", pairs(&[("face", "Face à face"), ("vertex", "Sommet à sommet")]), "")));
            choices.push(("side".into(), pick("Côté de l’objet de référence", pairs(&SIDES), "")));
            format!("Accrocher {}", s(row, "name"))
        }
        "budget" => {
            values.push(v("budget", "Nombre de triangles", shown(&book["budget"])));
            "Budget de triangles".into()
        }
        "pose" => {
            place(&mut values, "Position", &book["player"]["point"]);
            values.push(v("angle", "Orientation (°)", shown(&book["player"]["angle"])));
            "Caméra joueur".into()
        }
        "light" | "new-light" => {
            let mut e = find(book, "lights", s(book, "light"))?.clone();
            if op == "new-light" {
                e = model::day_light();
                e["name"] = json!("Nouvelle ambiance");
            }
            values.push(v("name", "Nom de l’ambiance", s(&e, "name").into()));
            values.push(v("sky", "Couleur du ciel", s(&e, "sky").into()));
            values.push(v("color", "Couleur de la lumière", s(&e, "color").into()));
            for (k, l) in [("power", "Intensité de la lumière"), ("fill", "Lumière ambiante"), ("azimuth", "Direction (°)"), ("height", "Hauteur (°)")] {
                values.push(v(k, l, shown(&e[k])));
            }
            if op == "light" { "Modifier l’éclairage" } else { "Ajouter un éclairage" }.into()
        }
        // `id` : note à modifier, ou volume choisi dont la nouvelle note reprend la position.
        "note" | "edit-note" => {
            let e = if op == "edit-note" {
                find(book, "notes", id)?.clone()
            } else {
                json!({ "body": "", "point": find(book, "objects", id).map_or(json!([0, 1.5, 0]), |o| o["point"].clone()) })
            };
            removable = op == "edit-note";
            values.push(long("body", "Remarque", s(&e, "body")));
            place(&mut values, "Position", &e["point"]);
            if removable { "Modifier le repère" } else { "Ajouter une note dans la scène" }.into()
        }
        _ => return None,
    };
    Some(Kind::Scene { op, id: id.to_owned(), title, values, choices, notes, confirm, removable, book: Box::new(book.clone()) })
}

/// Scène après l’envoi d’un formulaire (`submit` de la 0.8.2) et objet à sélectionner.
pub(crate) fn build(book: &Value, op: &str, id: &str, fields: &[(String, String, String)], remove: bool) -> Result<(Value, Option<String>), String> {
    let mut f = serde_json::Map::new();
    for (key, label, raw) in fields {
        // La touche « Retirer la note » n’a pas besoin des autres champs.
        if !remove {
            f.insert(key.clone(), checked(key, label, raw, op)?);
        }
    }
    let f = Value::Object(f);
    let triple = |keys: [&str; 3]| Value::Array(keys.iter().map(|k| f[*k].clone()).collect());
    let swap = |book: &mut Value, list: &str, row: Value| {
        if let Some(a) = book[list].as_array_mut() {
            match a.iter_mut().find(|x| x["id"] == row["id"]) {
                Some(x) => *x = row,
                None => a.push(row),
            }
        }
    };
    let count = |list: &str| book[list].as_array().map_or(0, Vec::len);
    let mut out = book.clone();
    let mut select = None;
    match op {
        "remove" => out = model::remove(book, id)?,
        "new" | "edit" => {
            let old = find(book, "objects", id).filter(|_| op == "edit");
            let was = old.and_then(|o| model::form_of(book, o));
            let mut merged = f.clone();
            if op == "edit" {
                let old = old.ok_or(REOPEN)?;
                merged["id"] = old["id"].clone();
                merged["form"] = old["form"].clone();
                if let Some(p) = old.get("part") {
                    merged["part"] = p.clone();
                }
            } else {
                merged["id"] = json!(uuid_like());
                merged["form"] = json!(format!("{}-forme", s(&merged, "id")));
            }
            merged["point"] = triple(["x", "y", "z"]);
            let form = if was.is_some_and(|w| w["shape"] == "model") {
                was.cloned().unwrap_or_default()
            } else {
                model::form(&json!({ "id": merged["form"], "shape": f["shape"], "color": f["color"], "sides": f["sides"], "dimensions": triple(["w", "h", "d"]) }))?
            };
            let row = model::object(&merged)?;
            if op == "new" {
                select = Some(s(&row, "id").to_owned());
                out = model::add(book, row, Some(form))?;
            } else {
                swap(&mut out, "forms", form);
                swap(&mut out, "objects", row);
            }
        }
        "snap" => {
            let at = Stage::new(book).snap(id, s(&f, "target"), s(&f, "side"), f["mode"] == "vertex")?;
            let mut row = find(book, "objects", id).ok_or(REOPEN)?.clone();
            row["point"] = Value::Array(at.map(num).to_vec());
            swap(&mut out, "objects", row);
        }
        "pose" => out["player"] = model::player(&json!({ "point": triple(["x", "y", "z"]), "angle": f["angle"] })),
        "budget" => out["budget"] = f["budget"].clone(),
        "note" | "edit-note" if remove => {
            if let Some(a) = out["notes"].as_array_mut() {
                a.retain(|n| n["id"] != id);
            }
        }
        "note" | "edit-note" => {
            if op == "note" && count("notes") >= 100 {
                return Err(model::TOO_MANY_NOTES.into());
            }
            let nid = if op == "note" { uuid_like() } else { id.to_owned() };
            swap(&mut out, "notes", model::note(&json!({ "id": nid, "body": f["body"], "point": triple(["x", "y", "z"]) }))?);
        }
        _ => {
            if op == "new-light" && count("lights") >= 20 {
                return Err(model::TOO_MANY_LIGHTS.into());
            }
            let mut e = f.clone();
            e["id"] = if op == "new-light" { json!(uuid_like()) } else { book["light"].clone() };
            let e = model::light(&e);
            out["light"] = e["id"].clone();
            swap(&mut out, "lights", e);
        }
    }
    Ok((model::check(&out)?, select))
}

/// Ce qu’il faut peindre dans une vue, figé au moment du rendu.
struct Pane {
    scene: Rc<(Value, Stage)>,
    light: Value,
    camera: Camera,
    options: Options,
    slot: usize,
    corners: gpui::Corners<Pixels>,
    shots: Rc<RefCell<[Option<Shot>; 2]>>,
}

impl Pane {
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let scale = window.scale_factor();
        let size = |p: Pixels| (f32::from(p) * scale).round().clamp(1., 4096.) as usize;
        let (w, h) = (size(bounds.size.width), size(bounds.size.height));
        let mut options = self.options.clone();
        // Un écran dense est déjà lissé par ses pixels.
        if w * h > 1_600_000 {
            options.samples = 1;
        }
        let key = format!("{:p} {:?} {:?} {} {w} {h}", Rc::as_ptr(&self.scene), self.camera, options, self.light);
        let mut shots = self.shots.borrow_mut();
        let slot = &mut shots[self.slot];
        if slot.as_ref().is_none_or(|s| s.key != key) {
            let mut picture = view::draw(&self.scene.1, &self.camera, &self.light, &options, w, h);
            let notes = std::mem::take(&mut picture.notes);
            let Some(image) = render_image(picture) else { return };
            if let Some(old) = slot.replace(Shot { key, image, notes }) {
                let _ = window.drop_image(old.image);
            }
        }
        let Some(shot) = slot.as_ref() else { return };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let _ = window.paint_image(bounds, bounds, self.corners, shot.image.clone(), 0, false);
            for (note, at) in self.scene.1.notes.iter().zip(&shot.notes) {
                let Some((x, y)) = at else { continue };
                let mut text: String = note.body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(52).collect();
                if note.body.chars().count() > 52 {
                    text = format!("{}…", text.chars().take(51).collect::<String>());
                }
                let run = TextRun { len: text.len(), font: gpui::font(font::UI), color: gpui::rgb(0xfaf7ff).into(), background_color: None, underline: None, strikethrough: None };
                let line = window.text_system().shape_line(SharedString::from(text), px(12.), &[run], None);
                let (pw, ph) = (line.width + px(16.), px(24.));
                let origin = point(bounds.origin.x + px(x / scale) - pw / 2., bounds.origin.y + px(y / scale) - ph / 2.);
                let chip = Bounds::new(origin, gpui::size(pw, ph));
                window.paint_quad(gpui::fill(chip, gpui::rgb(0x24203e)).corner_radii(px(6.)).border_widths(px(1.)).border_color(gpui::rgb(0xcbb5ff)));
                let top = origin.y + (ph - line.ascent - line.descent) / 2.;
                let _ = line.paint(point(origin.x + px(8.), top), line.ascent + line.descent, TextAlign::Left, None, window, cx);
            }
        });
    }
}

fn card(id: &'static str, t: &Theme) -> gpui::Stateful<Div> {
    div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S4)
}

fn small(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(13.)).line_height(px(20.)).text_color(t.text_secondary).child(text.into())
}

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(space::S2)
}

impl Shell {
    pub fn open_scene(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        if Project::from_path(project).is_none_or(|p| !matches!(p.template, Template::Game | Template::Roblox)) {
            return;
        }
        self.projets.open = Some(project.to_owned());
        self.projets.scene = Some(SceneState::new(project));
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_scene(&mut self, cx: &mut Context<Self>) {
        self.projets.scene = None;
        cx.notify();
    }

    /// État de la scène ouverte (captures).
    pub fn projets_scene(&mut self) -> Option<&mut SceneState> {
        self.projets.scene.as_mut()
    }

    fn scene_mut(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut SceneState)) {
        if let Some(st) = self.projets.scene.as_mut() {
            f(st);
        }
        cx.notify();
    }

    fn scene_note(&self) -> Option<(String, String)> {
        self.scene_note_of(&self.projets.scene.as_ref()?.project)
    }

    /// Note de la scène 3D d’un projet, ou son début si elle manque encore.
    pub(crate) fn scene_note_of(&self, project: &str) -> Option<(String, String)> {
        let project = Project::from_path(project)?;
        let path = format!("{}/{}", project.folder, model::FILE);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| "# Scène 3D\n".to_owned(), |n| n.text.clone());
        Some((path, text))
    }

    /// Scène du projet ouvert et ses maillages, relus seulement quand la note change.
    pub fn scene_model(&self) -> Option<Result<Rc<(Value, Stage)>, String>> {
        let st = self.projets.scene.as_ref()?;
        let mut cache = st.loaded.borrow_mut();
        if let Some(l) = cache.as_ref().filter(|l| Arc::ptr_eq(&l.vault, &self.vault)) {
            return Some(l.scene.clone());
        }
        let (_, text) = self.scene_note()?;
        if let Some(l) = cache.as_mut().filter(|l| l.text == text) {
            l.vault = self.vault.clone();
            return Some(l.scene.clone());
        }
        let scene = model::read(&text).map_err(str::to_owned).map(|book| {
            let stage = Stage::new(&book);
            Rc::new((book, stage))
        });
        *cache = Some(Loaded { vault: self.vault.clone(), text, scene: scene.clone() });
        Some(scene)
    }

    /// Objet choisi, ou le premier de la liste.
    pub fn scene_selected(&self) -> Option<Value> {
        let scene = self.scene_model()?.ok()?;
        let id = &self.projets.scene.as_ref()?.selected;
        find(&scene.0, "objects", id).or_else(|| scene.0["objects"].get(0)).cloned()
    }

    pub fn select_scene_object(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.scene_mut(cx, |st| st.selected = id);
    }

    pub fn set_scene_view(&mut self, view: &'static str, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| st.view = view);
    }

    pub fn toggle_scene_section(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| {
            if !st.open.remove(key) {
                st.open.insert(key);
            }
        });
    }

    pub fn set_scene_cut(&mut self, axis: usize, at: f64, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| (st.cut, st.cut_at) = (axis.min(3), (at.clamp(-30., 30.) * 10.).round() / 10.));
    }

    /// Latitude, jour et heure de la « Simulation du soleil ».
    pub fn set_scene_sun(&mut self, latitude: f64, day: f64, hour: f64, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| {
            st.latitude = latitude.round().clamp(-89., 89.);
            st.day = day.round().clamp(1., 365.);
            st.hour = (hour.clamp(0., 24.) * 4.).round() / 4.;
        });
    }

    /// « Cadrer » : l’objet choisi, comme la 0.8.2.
    pub fn frame_scene(&mut self, cx: &mut Context<Self>) {
        let id = self.scene_selected().map(|o| s(&o, "id").to_owned());
        let bounds = self.scene_model().and_then(Result::ok).and_then(|sc| sc.1.bounds(id.as_deref()));
        self.scene_mut(cx, |st| st.orbit = Orbit::framed(bounds));
    }

    pub fn ask_scene(&mut self, op: &'static str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(scene)) = self.scene_model() else { return };
        if let Some(kind) = editor(&scene.0, op, id) {
            self.open_form(kind, window, cx);
        }
    }

    /// Enregistre la scène si elle n’a pas changé depuis `base`.
    pub(crate) fn save_scene(&mut self, base: &Value, book: &Value, select: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let refuse = |this: &mut Self, text: String, cx: &mut Context<Self>| {
            this.notice = Some(Notice { text: text.into(), problem: true });
            cx.notify();
            false
        };
        let Some((path, text)) = self.scene_note() else { return false };
        if model::read(&text).as_ref() != Ok(base) {
            return refuse(self, REOPEN.into(), cx);
        }
        let next = match model::write(&text, book) {
            Ok(n) if n.len() > 4_000_000 => return refuse(self, "Cette note a atteint la taille maximale du coffre.".into(), cx),
            Ok(n) => n,
            Err(e) => return refuse(self, e, cx),
        };
        if let (Some(st), Some(id)) = (self.projets.scene.as_mut(), select) {
            st.selected = id;
        }
        let expected = self.vault.notes().iter().position(|n| n.path == path).and_then(|i| self.revs.get(i).cloned());
        self.apply_op(Op::Write { path, text: next, expected }, None, model::SAVED, window, cx);
        true
    }

    /// Change la scène sans formulaire (instance, ambiance, import).
    fn change_scene(&mut self, change: impl FnOnce(&Value) -> Result<(Value, Option<String>), String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(scene)) = self.scene_model() else { return };
        match change(&scene.0) {
            Ok((next, select)) => {
                self.save_scene(&scene.0, &next, select, window, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    pub fn save_scene_public(&mut self, book: Value, window: &mut Window, cx: &mut Context<Self>) {
        self.change_scene(|_| Ok((book, None)), window, cx);
    }

    pub fn instance_scene_object(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(o) = self.scene_selected() else { return };
        let id = uuid_like();
        self.change_scene(|book| Ok((model::instance(book, s(&o, "id"), id.clone())?, Some(id))), window, cx);
    }

    pub fn use_scene_light(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = json!(id);
        self.change_scene(
            |book| {
                let mut next = book.clone();
                next["light"] = id;
                Ok((next, None))
            },
            window,
            cx,
        );
    }

    pub fn import_scene_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Importer un modèle GLB ou glTF".into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, w, cx| this.import_scene_model_from(&path, w, cx));
            }
        })
        .detach();
    }

    pub fn import_scene_model_from(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let path: PathBuf = path.to_path_buf();
        self.change_scene(
            |book| {
                if std::fs::metadata(&path).map_err(|_| "Ce fichier est illisible.".to_owned())?.len() > 1_500_000 {
                    return Err(model::MODEL_TOO_BIG.into());
                }
                let bytes = std::fs::read(&path).map_err(|_| "Ce fichier est illisible.".to_owned())?;
                let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                let data = model::model(&bytes, &kind)?;
                let id = uuid_like();
                let form = model::form(&json!({ "id": format!("{id}-forme"), "shape": "model", "format": kind, "data": data }))?;
                view::mesh(&form, None)?;
                let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let row = model::object(&json!({ "id": id, "form": form["id"], "name": name }))?;
                Ok((model::add(book, row, Some(form))?, Some(id)))
            },
            window,
            cx,
        );
    }

    /// Objets cochés, sinon l’objet choisi.
    fn scene_export(&self) -> Option<(String, Result<Vec<u8>, &'static str>)> {
        let scene = self.scene_model()?.ok()?;
        let st = self.projets.scene.as_ref()?;
        let mut ids: Vec<String> = scene.1.objects.iter().filter(|o| st.checked.contains(&o.id)).map(|o| o.id.clone()).collect();
        if ids.is_empty() {
            ids.push(s(&self.scene_selected()?, "id").to_owned());
        }
        Some((if ids.len() == 1 { "Objet 3D.glb" } else { "Sélection 3D.glb" }.to_owned(), scene.1.export(&ids)))
    }

    pub fn export_scene(&mut self, cx: &mut Context<Self>) {
        let Some((name, bytes)) = self.scene_export() else { return };
        if let Err(e) = bytes {
            self.notice = Some(Notice { text: e.into(), problem: true });
            cx.notify();
            return;
        }
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                let _ = this.update(cx, |this, cx| this.export_scene_to(&path, cx));
            }
        })
        .detach();
    }

    pub fn export_scene_to(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some((_, bytes)) = self.scene_export() else { return };
        self.notice = Some(match bytes.map_err(str::to_owned).and_then(|b| std::fs::write(path, b).map_err(|e| format!("Le fichier n’a pas pu être écrit : {e}"))) {
            Ok(()) => Notice { text: "Modèle GLB exporté.".into(), problem: false },
            Err(e) => Notice { text: e.into(), problem: true },
        });
        cx.notify();
    }

    /// Geste dans l’aperçu : tourner (gauche) ou déplacer la cible (droit).
    pub fn scene_down(&mut self, at: Point<Pixels>, button: MouseButton, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| {
            if ["orbit", "dual"].contains(&st.view) {
                st.drag = Some((at, button));
            }
        });
    }

    pub fn scene_move(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| {
            let height = st.stage.get().map_or(400., |b| f64::from(b.size.height));
            if let Some((from, button)) = st.drag {
                let (dx, dy) = (f64::from(at.x - from.x), f64::from(at.y - from.y));
                if button == MouseButton::Right { st.orbit.pan(dx, dy, height) } else { st.orbit.rotate(dx, dy, height) }
                st.drag = Some((at, button));
            }
        });
    }

    pub fn scene_up(&mut self, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| st.drag = None);
    }

    pub fn zoom_scene(&mut self, pixels: f64, cx: &mut Context<Self>) {
        self.scene_mut(cx, |st| {
            if st.view != "player" {
                st.orbit.zoom(pixels);
            }
        });
    }

    fn scene_slider(&self, slot: usize, label: &'static str, value: f64, (min, max): (f64, f64), set: fn(&mut Self, f64, &mut Context<Self>), cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.scene.as_ref() else { return div().into_any_element() };
        let ratio = ((value - min) / (max - min)).clamp(0., 1.) as f32;
        let (cell, read) = (st.tracks[slot].clone(), st.tracks[slot].clone());
        let seek = move |this: &mut Self, x: Pixels, cx: &mut Context<Self>| {
            if let Some(b) = read.get() {
                let f = (f64::from(x - b.origin.x) / f64::from(b.size.width).max(1.)).clamp(0., 1.);
                set(this, min + f * (max - min), cx);
            }
        };
        let drag = seek.clone();
        let step = (max - min) / 60.;
        div()
            .id(("curseur-scene", slot))
            .role(Role::Slider)
            .aria_label(label)
            .tab_index(0)
            .flex_1()
            .min_w(px(120.))
            .h(px(24.))
            .flex()
            .items_center()
            .cursor_pointer()
            .rounded(px(4.))
            .focus_visible(|d| d.bg(t.raised))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(t.hairline_strong)
                    .child(canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
                    .child(div().absolute().left_0().top_0().h_full().w(gpui::relative(ratio)).rounded(px(2.)).bg(t.accent))
                    .child(div().absolute().top(px(-4.)).left(gpui::relative(ratio)).ml(px(-6.)).size(px(12.)).rounded_full().bg(t.accent)),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _, cx| seek(this, e.position.x, cx)))
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.dragging() {
                    drag(this, e.position.x, cx);
                }
            }))
            .on_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, _, cx| {
                let k = match e.keystroke.key.as_str() {
                    "left" | "down" => -step,
                    "right" | "up" => step,
                    _ => return,
                };
                set(this, (value + k).clamp(min, max), cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// Bouton qui déplie une section (`<details>`).
    fn scene_details(&self, key: &'static str, label: impl Into<SharedString>, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let open = self.projets.scene.as_ref().is_some_and(|st| st.open.contains(key));
        div().flex().child(
            button(SharedString::from(format!("section-scene-{key}")), label, ButtonKind::Ghost, cx)
                .child(icon(if open { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
                .flex_row_reverse()
                .aria_expanded(open)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_scene_section(key, cx))),
        )
    }

    /// Ambiance montrée : celle choisie, ou le soleil simulé quand la section est ouverte.
    fn scene_light(&self, book: &Value) -> Value {
        let base = find(book, "lights", s(book, "light")).cloned().unwrap_or_else(model::day_light);
        match self.projets.scene.as_ref() {
            Some(st) if st.open.contains("sun") => model::sun(&base, st.latitude, st.day, st.hour),
            _ => base,
        }
    }

    pub(crate) fn render_scene(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_scene(cx)));
        let page = div().id("scene-3d").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let scene = self.scene_model();
        let Some(project) = self.projets.scene.as_ref().and_then(|st| Project::from_path(&st.project)) else { return page.into_any_element() };
        let page = page.child(div().flex().child(back));
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Scène 3D", cx));
        let scene = match scene {
            Some(Ok(sc)) => sc,
            Some(Err(e)) => {
                let path = format!("{}/{}", project.folder, model::FILE);
                return page
                    .child(title)
                    .child(div().text_size(px(15.)).text_color(t.negative).child(e))
                    .child(div().flex().child(
                        button("ouvrir-note-scene", "Ouvrir la note", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                    ))
                    .into_any_element();
            }
            None => return page.into_any_element(),
        };
        if let Some(st) = self.projets.scene.as_mut() {
            if !st.framed {
                st.framed = true;
                st.orbit = Orbit::framed(scene.1.bounds(None));
            }
            // « Rotation de l’aperçu » : un tour en neuf secondes environ, comme 0,012 radian par image.
            let now = Instant::now();
            if st.spin && st.view == "orbit" {
                if let Some(last) = st.ticked.replace(Some(now)) {
                    st.orbit.theta -= 0.72 * now.duration_since(last).as_secs_f64().min(0.2);
                }
                window.request_animation_frame();
            } else {
                st.ticked.set(None);
            }
        }
        let head = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)))
            .child(
                row()
                    .child(
                        button("importer-modele", "Importer un modèle", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Download, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.import_scene_model(w, cx))),
                    )
                    .child(
                        button("ajouter-volume", "Ajouter un volume", ButtonKind::Primary, cx)
                            .child(icon(Icon::Plus, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.ask_scene("new", "", w, cx))),
                    ),
            );
        let stage = self.scene_stage(&scene, window, cx);
        let tools = self.scene_objects(&scene, cx);
        let extras = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(space::S4)
            .child(self.scene_weight(&scene, cx).flex_1().min_w(px(280.)))
            .child(self.scene_lights(&scene, cx).flex_1().min_w(px(280.)))
            .child(self.scene_notes(&scene, cx).flex_1().min_w(px(280.)));
        page.child(head)
            .child(div().flex().items_start().gap(space::S4).child(stage.flex_1().min_w(px(0.))).child(tools.w(px(300.)).flex_none()))
            .child(extras)
            .into_any_element()
    }

    fn scene_stage(&self, scene: &Rc<(Value, Stage)>, window: &mut Window, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let mut out = card("vue-scene", &t);
        let Some(st) = self.projets.scene.as_ref() else { return out };
        let mut views = row();
        for (i, (key, label)) in VIEWS.into_iter().enumerate() {
            let on = st.view == key;
            views = views.child(
                button(("vue-scene-choix", i), label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_scene_view(key, cx))),
            );
        }
        let spin = st.spin;
        let controls = row()
            .child(
                button("cadrer-scene", "Cadrer", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Target, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.frame_scene(cx))),
            )
            .child(
                div()
                    .id("rotation-scene")
                    .role(Role::CheckBox)
                    .aria_label(tr("Rotation de l’aperçu", cx))
                    .aria_selected(spin)
                    .tab_index(0)
                    .h(px(36.))
                    .px(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .cursor_pointer()
                    .child(icon(if spin { Icon::SquareCheck } else { Icon::Square }, 16., if spin { t.accent } else { t.text_muted }))
                    .child(div().text_size(px(14.)).text_color(t.text).child(tr("Rotation de l’aperçu", cx)))
                    .on_click(cx.listener(|this, _, _, cx| this.scene_mut(cx, |st| st.spin = !st.spin))),
            );
        let light = self.scene_light(&scene.0);
        let selected = self.scene_selected().map(|o| s(&o, "id").to_owned());
        let samples = if st.drag.is_some() || spin { 1 } else { 2 };
        let cut = (st.cut > 0).then(|| (st.cut - 1, st.cut_at));
        let dual = st.view == "dual";
        let pane = |key: &'static str, slot: usize| Pane {
            scene: scene.clone(),
            light: light.clone(),
            camera: Camera::of(key, &st.orbit, &scene.1),
            options: Options { grid: key != "player", selected: selected.clone().filter(|_| key != "player"), cut, only: None, samples },
            slot,
            corners: {
                let (left, right) = (if slot == 0 { radius::CONTROL } else { px(0.) }, if slot == 1 || !dual { radius::CONTROL } else { px(0.) });
                gpui::Corners { top_left: left, bottom_left: left, top_right: right, bottom_right: right }
            },
            shots: st.shots.clone(),
        };
        let mut panes = vec![pane(if dual { "orbit" } else { st.view }, 0)];
        if dual {
            panes.push(pane("player", 1));
        }
        let height = (f32::from(window.viewport_size().height) * 0.5).clamp(300., 560.);
        let cell = st.stage.clone();
        let label = |text: &'static str| {
            div().absolute().top(space::S2).px(space::S2).h(px(24.)).flex().items_center().rounded(px(6.)).bg(gpui::rgb(0x24203e)).text_size(px(12.)).text_color(gpui::rgb(0xfaf7ff)).child(text)
        };
        let mut picture = div()
            .id("apercu-scene")
            .role(Role::Image)
            .aria_label(tr("Aperçu de la scène 3D", cx))
            .relative()
            .w_full()
            .h(px(height))
            .overflow_hidden()
            .rounded(radius::CONTROL)
            .flex()
            .gap(px(2.))
            .bg(t.raised)
            .when(["orbit", "dual"].contains(&st.view), |d| if st.drag.is_some() { d.cursor_grabbing() } else { d.cursor_grab() })
            .child(canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
            .children(panes.into_iter().map(|p| canvas(|_, _, _| {}, move |b, (), window, cx| p.paint(b, window, cx)).flex_1().h_full()))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.scene_down(e.position, MouseButton::Left, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, e: &MouseDownEvent, _, cx| this.scene_down(e.position, MouseButton::Right, cx)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if this.projets.scene.as_ref().is_some_and(|s| s.drag.is_some()) {
                    if e.pressed_button.is_some() { this.scene_move(e.position, cx) } else { this.scene_up(cx) }
                }
            }))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                let d = e.delta.pixel_delta(window.line_height());
                this.zoom_scene(-f64::from(d.y), cx);
                cx.stop_propagation();
            }));
        for b in [MouseButton::Left, MouseButton::Right] {
            picture = picture.on_mouse_up(b, cx.listener(|this, _, _, cx| this.scene_up(cx))).on_mouse_up_out(
                b,
                cx.listener(|this, _, _, cx| {
                    if this.projets.scene.as_ref().is_some_and(|s| s.drag.is_some()) {
                        this.scene_up(cx);
                    }
                }),
            );
        }
        if dual {
            picture = picture.child(label("Édition").left(space::S2)).child(label("Joueur").right(space::S2));
        }
        let info = match scene.1.error {
            Some(e) => e,
            None if scene.1.objects.is_empty() => "Ajoute un volume ou importe un modèle pour commencer.",
            None => "Fais glisser la scène pour tourner. Utilise la molette pour zoomer.",
        };
        out = out.child(div().flex().flex_wrap().items_center().justify_between().gap(space::S3).child(views).child(controls)).child(picture).child(
            small(info, &t).id("etat-scene").role(Role::Status).when(scene.1.error.is_some(), |d| d.text_color(t.negative)),
        );
        out = out.child(self.scene_details("cut", "Coupe et point de vue du joueur", cx));
        if st.open.contains("cut") {
            let (axis, at) = (st.cut, st.cut_at);
            let mut choices = row().child(small("Plan de coupe", &t));
            for (i, label) in CUTS.into_iter().enumerate() {
                choices = choices.child(
                    button(("coupe-scene", i), label, if axis == i { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                        .aria_selected(axis == i)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_scene_cut(i, at, cx))),
                );
            }
            let slider = self.scene_slider(
                0,
                "Position de la coupe",
                at,
                (-30., 30.),
                |this, v, cx| {
                    let axis = this.projets.scene.as_ref().map_or(0, |st| st.cut);
                    this.set_scene_cut(axis, v, cx);
                },
                cx,
            );
            out = out
                .child(choices)
                .child(div().flex().items_center().gap(space::S3).child(small("Position de la coupe", &t)).child(slider).child(value(fr(at), &t)))
                .child(div().flex().child(
                    button("camera-joueur", "Régler la caméra joueur", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_scene("pose", "", w, cx))),
                ));
        }
        out
    }

    fn scene_objects(&self, scene: &Rc<(Value, Stage)>, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let mut out = card("objets-scene", &t)
            .child(card_title(Icon::Panels, "Objets", cx))
            .child(small("Coche les objets à exporter.", &t));
        let Some(st) = self.projets.scene.as_ref() else { return out };
        let selected = self.scene_selected().map(|o| s(&o, "id").to_owned()).unwrap_or_default();
        let objects = &scene.1.objects;
        if objects.is_empty() {
            return out.child(small("Aucun objet.", &t));
        }
        let mut list = div().id("liste-objets-scene").max_h(px(288.)).overflow_y_scroll().flex().flex_col().gap(px(2.));
        for (i, o) in objects.iter().enumerate() {
            let on = o.id == selected;
            let checked = st.checked.contains(&o.id);
            let (id, toggle) = (o.id.clone(), o.id.clone());
            list = list.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(36.))
                    .rounded(radius::CONTROL)
                    .when(on, |d| d.bg(t.raised))
                    .child(
                        div()
                            .id(("objet-scene", i))
                            .role(Role::Button)
                            .aria_label(o.name.clone())
                            .aria_selected(on)
                            .tab_index(0)
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .px(space::S3)
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .child(div().truncate().text_size(px(14.)).text_color(if on { t.text } else { t.text_secondary }).child(o.name.clone()))
                            .on_click(cx.listener(move |this, _, _, cx| this.select_scene_object(&id, cx))),
                    )
                    .child(
                        div()
                            .id(("exporter-objet", i))
                            .role(Role::CheckBox)
                            .aria_label(format!("Exporter {}", o.name))
                            .aria_selected(checked)
                            .tab_index(0)
                            .size(px(36.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icon(if checked { Icon::SquareCheck } else { Icon::Square }, 16., if checked { t.accent } else { t.text_muted }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let id = toggle.clone();
                                this.scene_mut(cx, |st| {
                                    if !st.checked.remove(&id) {
                                        st.checked.insert(id);
                                    }
                                });
                            })),
                    ),
            );
        }
        out = out.child(list);
        let ask = |key: &'static str, label: &'static str, kind: ButtonKind, cx: &mut Context<Self>| {
            let id = selected.clone();
            button(SharedString::from(format!("scene-{key}")), label, kind, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_scene(key, &id, w, cx)))
        };
        out = out.child(
            row()
                .child(ask("edit", "Modifier", ButtonKind::Secondary, cx))
                .child(button("scene-instance", "Créer une instance", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.instance_scene_object(w, cx))))
                .when(objects.len() > 1, |d| d.child(ask("snap", "Accrocher à un objet", ButtonKind::Secondary, cx)))
                .child(ask("remove", "Retirer", ButtonKind::Ghost, cx)),
        );
        out = out.child(
            div().flex().child(
                button("exporter-scene", "Exporter la sélection en GLB", ButtonKind::Ghost, cx)
                    .child(icon(Icon::Upload, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.export_scene(cx))),
            ),
        );
        out = out.child(self.scene_details("gallery", "Miniatures des volumes", cx));
        if st.open.contains("gallery") {
            let light = self.scene_light(&scene.0);
            let pages = objects.len().div_ceil(GALLERY);
            let page = st.page.min(pages - 1);
            let mut grid = div().flex().flex_wrap().gap(space::S2);
            let mut thumbs = st.thumbs.borrow_mut();
            let stamp = format!("{:p} {light}", Rc::as_ptr(scene));
            thumbs.retain(|k, _| k.starts_with(&stamp));
            for (i, o) in objects.iter().enumerate().skip(page * GALLERY).take(GALLERY) {
                let key = format!("{stamp} {}", o.id);
                if !thumbs.contains_key(&key)
                    && let Some(image) = view::thumbnail(&scene.1, &o.id, &light, 240, 160).and_then(render_image)
                {
                    thumbs.insert(key.clone(), image);
                }
                let id = o.id.clone();
                grid = grid.child(
                    div()
                        .id(("miniature-scene", i))
                        .role(Role::Button)
                        .aria_label(o.name.clone())
                        .tab_index(0)
                        .w(px(124.))
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .cursor_pointer()
                        .child(
                            div()
                                .h(px(82.))
                                .overflow_hidden()
                                .rounded(radius::CONTROL)
                                .border_1()
                                .border_color(if o.id == selected { t.accent } else { t.hairline })
                                .children(thumbs.get(&key).map(|im| img(im.clone()).size_full().rounded(radius::CONTROL))),
                        )
                        .child(div().truncate().text_size(px(12.)).text_color(t.text_secondary).child(o.name.clone()))
                        .on_click(cx.listener(move |this, _, _, cx| this.select_scene_object(&id, cx))),
                );
            }
            out = out.child(grid);
            if pages > 1 {
                out = out.child(
                    row()
                        .when(page > 0, |d| {
                            d.child(button("miniatures-avant", "Précédents", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.scene_mut(cx, |st| st.page = page - 1))))
                        })
                        .when(page + 1 < pages, |d| {
                            d.child(button("miniatures-apres", "Suivants", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.scene_mut(cx, |st| st.page = page + 1))))
                        }),
                );
            }
        }
        out
    }

    fn scene_weight(&self, scene: &Rc<(Value, Stage)>, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let stats = &scene.1.stats;
        let budget = scene.0["budget"].as_f64().unwrap_or(10_000.);
        let over = stats.triangles as f64 > budget;
        let line = |label: &'static str, figure: String, warn: bool| {
            div().flex().justify_between().items_center().gap(space::S3).child(small(label, &t)).child(value(figure, &t).when(warn, |d| d.text_color(t.negative)))
        };
        let mut out = card("poids-scene", &t)
            .child(card_title(Icon::HardDrive, "Poids de la scène", cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(line("Triangles", format!("{} / {}", fr(stats.triangles as f64), fr(budget)), over))
                    .child(line("Mémoire graphique estimée", format!("{} Ko", fr(stats.bytes as f64 / 1024.)), false)),
            )
            .when(over, |d| d.child(div().text_size(px(13.)).text_color(t.negative).child(tr("Le budget de triangles est dépassé", cx))));
        if !stats.copies.is_empty() {
            out = out.child(self.scene_details("copies", format!("Géométries identiques ({})", stats.copies.len()), cx));
            if self.projets.scene.as_ref().is_some_and(|st| st.open.contains("copies")) {
                out = out.children(stats.copies.iter().take(20).map(|(a, b)| small(format!("{a} et {b}"), &t)));
            }
        }
        out.child(div().flex().child(
            button("budget-scene", "Régler le budget de triangles", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_scene("budget", "", w, cx))),
        ))
    }

    fn scene_lights(&self, scene: &Rc<(Value, Stage)>, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let mut out = card("eclairages-scene", &t).child(card_title(Icon::Sun, "Éclairages", cx));
        let Some(st) = self.projets.scene.as_ref() else { return out };
        let mut lights = row();
        for (i, l) in scene.0["lights"].as_array().into_iter().flatten().enumerate() {
            let on = l["id"] == scene.0["light"];
            let id = s(l, "id").to_owned();
            lights = lights.child(
                button(("ambiance-scene", i), s(l, "name").to_owned(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(on).on_click(cx.listener(
                    move |this, _, w, cx| {
                        if !on {
                            this.use_scene_light(&id, w, cx);
                        }
                    },
                )),
            );
        }
        out = out.child(div().flex().flex_col().gap(space::S2).child(small("Ambiance", &t)).child(lights)).child(
            row()
                .child(button("modifier-ambiance", "Modifier", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_scene("light", "", w, cx))))
                .child(button("ajouter-ambiance", "Ajouter une ambiance", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.ask_scene("new-light", "", w, cx)))),
        );
        out = out.child(self.scene_details("sun", "Simulation du soleil", cx));
        if st.open.contains("sun") {
            let (latitude, day, hour) = (st.latitude, st.day, st.hour);
            let sun = self.scene_light(&scene.0);
            let line = |label: &'static str, slider: AnyElement, shown: String| {
                div().flex().items_center().gap(space::S3).child(small(label, &t).w(px(112.)).flex_none()).child(slider).child(value(shown, &t).w(px(48.)).flex_none().text_right())
            };
            out = out
                .child(line(
                    "Latitude (°)",
                    self.scene_slider(1, "Latitude", latitude, (-89., 89.), |this, v, cx| {
                        let (d, h) = this.projets.scene.as_ref().map_or((172., 12.), |st| (st.day, st.hour));
                        this.set_scene_sun(v, d, h, cx);
                    }, cx),
                    fr(latitude),
                ))
                .child(line(
                    "Jour de l’année",
                    self.scene_slider(2, "Jour de l’année", day, (1., 365.), |this, v, cx| {
                        let (l, h) = this.projets.scene.as_ref().map_or((48., 12.), |st| (st.latitude, st.hour));
                        this.set_scene_sun(l, v, h, cx);
                    }, cx),
                    fr(day),
                ))
                .child(line(
                    "Heure solaire",
                    self.scene_slider(3, "Heure solaire", hour, (0., 24.), |this, v, cx| {
                        let (l, d) = this.projets.scene.as_ref().map_or((48., 172.), |st| (st.latitude, st.day));
                        this.set_scene_sun(l, d, v, cx);
                    }, cx),
                    fr(hour),
                ))
                .child(small(
                    format!(
                        "{} h solaires · Hauteur {}° · Direction {}° depuis le nord (+Z)",
                        fr(hour),
                        fr(sun["height"].as_f64().unwrap_or(0.)),
                        fr((sun["azimuth"].as_f64().unwrap_or(0.) + 360.) % 360.)
                    ),
                    &t,
                ));
        }
        out
    }

    fn scene_notes(&self, scene: &Rc<(Value, Stage)>, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let mut out = card("notes-scene", &t).child(card_title(Icon::NotebookPen, "Notes placées dans la scène", cx));
        let picked = self.scene_selected();
        if let Some(o) = &picked {
            for (key, label) in [("requirement", "Besoin"), ("assumption", "Hypothèse")] {
                if !s(o, key).is_empty() {
                    out = out.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(meta(format!("{label} · {}", s(o, "name")), cx))
                            .child(div().text_size(px(14.)).line_height(px(20.)).text_color(t.text).child(s(o, key).to_owned())),
                    );
                }
            }
        }
        let notes = scene.0["notes"].as_array().cloned().unwrap_or_default();
        if notes.is_empty() {
            out = out.child(small("Ajoute un repère avec une remarque.", &t));
        }
        for (i, n) in notes.iter().enumerate() {
            let at = n["point"].as_array().into_iter().flatten().map(|x| fr(x.as_f64().unwrap_or(0.))).collect::<Vec<_>>().join(" · ");
            let id = s(n, "id").to_owned();
            out = out.child(
                div()
                    .flex()
                    .items_start()
                    .gap(space::S3)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().text_size(px(14.)).line_height(px(20.)).text_color(t.text).child(s(n, "body").to_owned()))
                            .child(div().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(at)),
                    )
                    .child(
                        button(("modifier-note-scene", i), "Modifier", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_scene("edit-note", &id, w, cx))),
                    ),
            );
        }
        let near = picked.map(|o| s(&o, "id").to_owned()).unwrap_or_default();
        out.child(
            div().flex().child(
                button("ajouter-note-scene", "Ajouter une note", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Plus, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.ask_scene("note", &near, w, cx))),
            ),
        )
    }

    /// Formulaire de la scène envoyé.
    pub(crate) fn submit_scene(&mut self, submit: Submit, window: &mut Window, cx: &mut Context<Self>) {
        if let Submit::Scene { base, book, select } = submit {
            self.save_scene(&base, &book, select, window, cx);
        }
    }
}

fn value(text: String, t: &Theme) -> Div {
    div().font_family(font::MONO).text_size(px(13.)).text_color(t.text).child(text)
}
