//! « Mise en page » (classe `g1` de la 0.8.2) : `Mise en page.md` d’un projet Dessin.
//! Plans de travail, éléments déplaçables avec aimantation, identité typographique et textes
//! chaînés, animation par images clés, contrôles avant impression et exports PDF, SVG et ZIP.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use asterelle_studios::layout::{self as lay, Book, Flow, Snap};
use asterelle_studios::layout_pdf;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, ContentMask, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement, PathBuilder, Pixels, RenderImage, Role, SharedString, StatefulInteractiveElement, Styled, Task, TextAlign, TextRun, Window, canvas, div,
    point, px, rgb,
};
use image::{Frame, RgbaImage};

use crate::actions::Op;
use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Images liées, prêtes à peindre, par (identifiant, opacité en %).
type Images = Rc<RefCell<HashMap<(String, u8), Arc<RenderImage>>>>;

pub const TABS: [(&str, &str); 4] = [("objects", "Éléments"), ("identity", "Styles et textes"), ("motion", "Animation"), ("print", "Publication")];
pub const DEFAULT_TEXT: &str = "# Mise en page\n";
pub const CHANGED: &str = "Le document a changé.";
const INSPECTOR: f32 = 340.;

pub(crate) struct LayoutState {
    pub project: String,
    pub tab: &'static str,
    pub board: String,
    pub object: String,
    pub checked: Vec<String>,
    pub grid: bool,
    pub time: f64,
    /// « Autre couple » de polices comparé (titre, texte).
    pub pair: (String, String),
    pub status: String,
    pub checks: bool,
    pub drag: Option<Drag>,
    playing: Option<Task<()>>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    scale: Rc<Cell<f32>>,
    track: Rc<Cell<Option<Bounds<Pixels>>>>,
    images: Images,
}

/// Élément tiré dans le plan (`drag` de la 0.8.2).
#[derive(Clone)]
pub struct Drag {
    pub id: String,
    pub start: (f64, f64),
    pub original: lay::Element,
    pub row: (f64, f64),
    pub guide: Option<Snap>,
    pub base: Book,
}

static FONTS: AtomicBool = AtomicBool::new(false);

/// Les polices Liberation du document, chargées une fois dans GPUI.
pub fn load_fonts(cx: &App) {
    if !FONTS.swap(true, Ordering::SeqCst) {
        let _ = cx.text_system().add_fonts(vec![Cow::Borrowed(layout_pdf::SANS), Cow::Borrowed(layout_pdf::SERIF), Cow::Borrowed(layout_pdf::MONO)]);
    }
}

fn hex(c: &str, alpha: f64) -> Hsla {
    let mut h: Hsla = rgb(u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0)).into();
    h.a = alpha.clamp(0., 1.) as f32;
    h
}

fn choice(title: &str, options: &[(&str, &str)], selected: &str) -> Choice {
    Choice {
        title: title.to_owned(),
        options: options.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect(),
        selected: options.iter().position(|(k, _)| *k == selected).unwrap_or(0),
    }
}

fn owned_choice(title: &str, options: Vec<(String, String)>, selected: &str) -> Choice {
    let selected = options.iter().position(|(k, _)| k == selected).unwrap_or(0);
    Choice { title: title.to_owned(), options, selected }
}

fn value(key: &str, label: &str, v: impl Into<String>) -> (String, String, String, bool) {
    (key.to_owned(), label.to_owned(), v.into(), false)
}

fn n(v: f64) -> String {
    lay::js(v)
}

/// Nom de fichier proposé (`exportAsset`).
fn export_name(name: &str, ext: &str) -> String {
    let clean: String = name.chars().map(|c| if "<>:\"|?*\\/".contains(c) || c.is_control() { '-' } else { c }).collect();
    format!("{clean}.{ext}")
}

/// Image liée prête pour GPUI (BGRA), à l’opacité de l’élément.
pub(crate) fn render_image(source: &str, alpha: f64) -> Option<Arc<RenderImage>> {
    let img = image::load_from_memory(&lay::asset_bytes(source)).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut data = img.into_raw();
    for p in data.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = (f64::from(p[3]) * alpha).round() as u8;
    }
    let img = RgbaImage::from_raw(w, h, data)?;
    Some(Arc::new(RenderImage::new([Frame::new(img)])))
}

/// Ce que la toile doit peindre : document figé au moment du rendu.
struct Scene {
    book: Book,
    index: usize,
    flow: Flow,
    at: Option<f64>,
    grid: bool,
    selection: Option<(f64, f64, f64, f64)>,
    guide: Option<Snap>,
    accent: Hsla,
    images: Images,
}

fn paint_scene(s: &Scene, bounds: Bounds<Pixels>, scale: f32, window: &mut Window, cx: &mut App) {
    let bd = &s.book.boards[s.index];
    let id = &s.book.identity;
    let o = bounds.origin;
    let at = |x: f64, y: f64| point(o.x + px(x as f32 * scale), o.y + px(y as f32 * scale));
    let rect = |x: f64, y: f64, w: f64, h: f64| Bounds::new(at(x, y), gpui::size(px(w as f32 * scale), px(h as f32 * scale)));
    let text = |window: &mut Window, cx: &mut App, line: &str, family: &str, size: f64, x: f64, baseline: f64, color: Hsla, align_end: bool| {
        if line.is_empty() {
            return;
        }
        let run = TextRun { len: line.len(), font: gpui::font(family.to_owned()), color, background_color: None, underline: None, strikethrough: None };
        let shaped = window.text_system().shape_line(SharedString::from(line.to_owned()), px(size as f32 * scale), &[run], None);
        let left = if align_end { at(x, baseline).x - shaped.width } else { at(x, baseline).x };
        let top = at(x, baseline).y - shaped.ascent;
        let _ = shaped.paint(point(left, top), shaped.ascent + shaped.descent, TextAlign::Left, None, window, cx);
    };
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(gpui::fill(bounds, hex(&id.background, 1.)));
        if bd.content == "contents" {
            let title = lay::style(id, "title");
            let body = lay::style(id, "body");
            let (left, right) = lay::margins(bd, s.index);
            text(window, cx, "Sommaire", lay::font_name(&title.font), title.size, left, id.space + title.size, hex(&id.text, 1.), false);
            for (i, (name, page)) in lay::contents(&s.book.boards).into_iter().enumerate() {
                let y = 2. * id.space + title.size + body.size + i as f64 * (body.size + 10.);
                text(window, cx, &name, lay::font_name(&body.font), body.size, left, y, hex(&id.text, 1.), false);
                text(window, cx, &page.to_string(), lay::font_name(&body.font), body.size, bd.width - right, y, hex(&id.text, 1.), true);
            }
        }
        for el in &bd.elements {
            let e = lay::animate(el, s.at);
            let color = hex(e.fill(id), e.opacity);
            match e.kind.as_str() {
                "rect" => window.paint_quad(gpui::fill(rect(e.x, e.y, e.w, e.h), color)),
                "ellipse" => {
                    let (cx_, cy, rx, ry) = (e.x + e.w / 2., e.y + e.h / 2., e.w / 2., e.h / 2.);
                    let k = 0.5522847498307936;
                    let mut p = PathBuilder::fill();
                    p.move_to(at(cx_ - rx, cy));
                    p.cubic_bezier_to(at(cx_, cy - ry), at(cx_ - rx, cy - ry * k), at(cx_ - rx * k, cy - ry));
                    p.cubic_bezier_to(at(cx_ + rx, cy), at(cx_ + rx * k, cy - ry), at(cx_ + rx, cy - ry * k));
                    p.cubic_bezier_to(at(cx_, cy + ry), at(cx_ + rx, cy + ry * k), at(cx_ + rx * k, cy + ry));
                    p.cubic_bezier_to(at(cx_ - rx, cy), at(cx_ - rx * k, cy + ry), at(cx_ - rx, cy + ry * k));
                    p.close();
                    if let Ok(path) = p.build() {
                        window.paint_path(path, color);
                    }
                }
                "line" => {
                    let mut p = PathBuilder::stroke(px((3. * scale).max(1.)));
                    p.move_to(at(e.x, e.y));
                    p.line_to(at(e.x + e.w, e.y + e.h));
                    if let Ok(path) = p.build() {
                        window.paint_path(path, color);
                    }
                }
                "image" => {
                    if let Some(a) = s.book.asset(&e.asset) {
                        let key = (a.id.clone(), (e.opacity * 100.).round() as u8);
                        let cached = s.images.borrow().get(&key).cloned();
                        let img = cached.or_else(|| {
                            let img = render_image(&a.source, e.opacity)?;
                            s.images.borrow_mut().insert(key, img.clone());
                            Some(img)
                        });
                        if let Some(img) = img {
                            let _ = window.paint_image(bounds, rect(e.x, e.y, e.w, e.h), gpui::Corners::default(), img, 0, false);
                        }
                    }
                }
                "text" => {
                    if let Some(fr) = s.flow.frame(&e.id) {
                        for (i, line) in fr.lines.iter().enumerate() {
                            text(window, cx, line, lay::font_name(&fr.font), fr.size, e.x, e.y + fr.size + i as f64 * fr.line_height, color, false);
                        }
                    }
                }
                _ => {}
            }
        }
        if s.grid {
            for (x, w) in lay::columns(bd, s.index) {
                window.paint_quad(gpui::fill(rect(x, bd.margin, w, bd.height - 2. * bd.margin), s.accent.opacity(0.08)));
            }
        }
        if let Some((x, y, w, h)) = s.selection {
            window.paint_quad(gpui::outline(rect(x, y, w, h), s.accent, gpui::BorderStyle::Solid));
        }
        if let Some(g) = &s.guide {
            if let Some(gx) = g.guide_x {
                window.paint_quad(gpui::fill(Bounds::new(at(gx, 0.), gpui::size(px(1.), px(bd.height as f32 * scale))), s.accent));
            }
            if let Some(gy) = g.guide_y {
                window.paint_quad(gpui::fill(Bounds::new(at(0., gy), gpui::size(px(bd.width as f32 * scale), px(1.))), s.accent));
            }
        }
    });
}

/// Courbe d’accélération d’une image clé (`layout-curve`).
fn curve(ease: [f64; 4], color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let mut p = PathBuilder::stroke(px(2.));
            let at = |x: f64, y: f64| point(b.origin.x + px(x as f32), b.origin.y + px(y as f32));
            p.move_to(at(6., 74.));
            for t in 1..=100 {
                p.line_to(at(6. + f64::from(t) * 1.38, 74. - lay::ease_at(f64::from(t) / 100., &ease) * 68.));
            }
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(150.))
    .h(px(80.))
}

impl Shell {
    pub fn open_layout(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        load_fonts(cx);
        self.projets.open = Some(project.to_owned());
        self.projets.layout = Some(LayoutState {
            project: project.to_owned(),
            tab: "objects",
            board: String::new(),
            object: String::new(),
            checked: vec![],
            grid: true,
            time: 0.,
            pair: ("sans".into(), "serif".into()),
            status: String::new(),
            checks: false,
            drag: None,
            playing: None,
            bounds: Rc::new(Cell::new(None)),
            scale: Rc::new(Cell::new(1.)),
            track: Rc::new(Cell::new(None)),
            images: Rc::new(RefCell::new(HashMap::new())),
        });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_layout(&mut self, cx: &mut Context<Self>) {
        self.projets.layout = None;
        cx.notify();
    }

    fn layout_note(&self) -> Option<(String, String, Project)> {
        let st = self.projets.layout.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = format!("{}/{}", project.folder, lay::FILE);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| DEFAULT_TEXT.to_owned(), |n| n.text.clone());
        Some((path, text, project))
    }

    /// Document lu (`Err` : message, l’atelier passe en lecture seule).
    pub fn layout_book(&self) -> Option<Result<Book, String>> {
        self.layout_note().map(|(_, text, _)| lay::read(&text))
    }

    fn layout_state(&mut self) -> Option<&mut LayoutState> {
        self.projets.layout.as_mut()
    }

    pub fn set_layout_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.playing = None;
            st.tab = tab;
        }
        cx.notify();
    }

    pub fn select_layout_board(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.board = id.to_owned();
            st.checked.clear();
            st.object.clear();
            st.playing = None;
        }
        cx.notify();
    }

    pub fn select_layout_object(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.object = id.to_owned();
        }
        cx.notify();
    }

    pub fn toggle_layout_check(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            if let Some(i) = st.checked.iter().position(|c| c == id) {
                st.checked.remove(i);
            } else {
                st.checked.push(id.to_owned());
            }
        }
        cx.notify();
    }

    pub fn toggle_layout_grid(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.grid = !st.grid;
        }
        cx.notify();
    }

    fn layout_status(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.status = text.into();
        }
        cx.notify();
    }

    /// Ouvre un formulaire de l’atelier (`board`, `board-current`, `object`, `identity`, `pairs`, `story`,
    /// `distribute`, `key`, `marker`, `duration`).
    pub fn ask_layout(&mut self, op: &str, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(book)) = self.layout_book() else {
            return self.layout_status("Enregistre le brouillon pour modifier ce document.", cx);
        };
        let Some(st) = self.projets.layout.as_ref() else { return };
        let bd = book.current(&st.board).clone();
        let (board_id, object_id, checked, time) = (bd.id.clone(), st.object.clone(), st.checked.clone(), st.time);
        let fonts: Vec<(&str, &str)> = lay::FONTS.to_vec();
        let mut values = vec![];
        let mut choices = vec![];
        let mut removable = false;
        let mut target = target.to_owned();
        let (op, title, confirm): (&'static str, String, &'static str) = match op {
            "board" | "board-current" => {
                let e = (op == "board-current").then_some(&bd);
                removable = e.is_some();
                target = e.map(|b| b.id.clone()).unwrap_or_default();
                let g = |f: fn(&lay::Board) -> f64, d: f64| n(e.map_or(d, f));
                values = vec![
                    value("name", "Nom du plan", e.map(|b| b.name.clone()).unwrap_or_default()),
                    value("width", "Largeur du plan (px)", g(|b| b.width, 900.)),
                    value("height", "Hauteur du plan (px)", g(|b| b.height, 540.)),
                    value("columns", "Colonnes", g(|b| b.columns, 6.)),
                    value("gutter", "Gouttière (px)", g(|b| b.gutter, 12.)),
                    value("margin", "Marge simple (px)", g(|b| b.margin, 32.)),
                    value("inner", "Marge intérieure (px)", g(|b| b.inner, 52.)),
                    value("outer", "Marge extérieure (px)", g(|b| b.outer, 28.)),
                    value("bleed", "Fond perdu (px)", g(|b| b.bleed, 0.)),
                ];
                choices = vec![("mode".to_owned(), choice("Type de plan", &lay::MODES, e.map_or("single", |b| b.mode.as_str())))];
                ("board", if e.is_some() { "Gérer ce plan" } else { "Nouveau plan de travail" }.into(), "Enregistrer le plan")
            }
            "object" => {
                let e = bd.elements.iter().find(|x| x.id == target);
                removable = e.is_some();
                let base = e.cloned().unwrap_or_else(|| lay::element(&serde_json::json!({ "id": "nouvel-element" })));
                values = vec![
                    value("name", "Nom de l’élément", e.map(|x| x.name.clone()).unwrap_or_default()),
                    value("x", "Position X", n(base.x)),
                    value("y", "Position Y", n(base.y)),
                    value("w", "Largeur de l’élément", n(base.w)),
                    value("h", "Hauteur de l’élément", n(base.h)),
                    value("color", "Couleur libre", base.color.clone()),
                    value("opacity", "Opacité (%)", n(lay::round(base.opacity * 100.))),
                    ("text".into(), "Texte dans ce cadre".into(), base.text.clone(), true),
                    value("chain", "Ordre du cadre", n(base.chain)),
                ];
                let mut flows = vec![(String::new(), "Aucun".to_owned())];
                flows.extend(book.stories.iter().map(|s| (s.id.clone(), s.name.clone())));
                let mut assets = vec![(String::new(), "Aucune".to_owned())];
                assets.extend(book.assets.iter().map(|a| (a.id.clone(), a.name.clone())));
                choices = vec![
                    ("type".to_owned(), choice("Forme ou contenu", &lay::TYPES, &base.kind)),
                    ("ink".to_owned(), choice("Couleur liée", &lay::INKS, &base.ink)),
                    ("level".to_owned(), choice("Niveau de texte", &lay::LEVELS, &base.level)),
                    ("flow".to_owned(), owned_choice("Texte à faire suivre", flows, &base.flow)),
                    ("asset".to_owned(), owned_choice("Image existante", assets, &base.asset)),
                ];
                ("object", if e.is_some() { "Modifier un élément" } else { "Ajouter un élément" }.into(), "Enregistrer l’élément")
            }
            "identity" => {
                let i = &book.identity;
                values = vec![
                    value("primary", "Couleur principale", i.primary.clone()),
                    value("secondary", "Couleur secondaire", i.secondary.clone()),
                    value("background", "Fond", i.background.clone()),
                    value("text", "Texte", i.text.clone()),
                    value("base", "Taille de base (px)", n(i.base)),
                    value("ratio", "Rapport de l’échelle", n(i.ratio)),
                    value("space", "Espacement commun (px)", n(i.space)),
                ];
                choices = vec![
                    ("title".to_owned(), choice("Police des titres", &fonts, &i.title)),
                    ("body".to_owned(), choice("Police du texte", &fonts, &i.body)),
                ];
                ("identity", "Identité visuelle".into(), "Appliquer les styles")
            }
            "pairs" => {
                let (a, b) = st.pair.clone();
                choices = vec![
                    ("title".to_owned(), choice("Autre police de titre", &fonts, &a)),
                    ("body".to_owned(), choice("Autre police de texte", &fonts, &b)),
                ];
                ("pairs", "Comparer deux couples de polices".into(), "Afficher le couple")
            }
            "story" => {
                let e = book.stories.iter().find(|s| s.id == target);
                removable = e.is_some();
                values = vec![
                    value("name", "Nom du texte", e.map(|s| s.name.clone()).unwrap_or_default()),
                    ("body".into(), "Texte à faire suivre".into(), e.map(|s| s.body.clone()).unwrap_or_default(), true),
                ];
                ("story", if e.is_some() { "Retoucher le texte chaîné" } else { "Créer un texte à chaîner" }.into(), "Enregistrer le texte")
            }
            "distribute" => {
                values = vec![value("gap", "Espacement fixe facultatif (px)", "")];
                choices = vec![("axis".to_owned(), choice("Direction", &[("x", "Horizontale"), ("y", "Verticale")], "x"))];
                ("distribute", "Distribuer les éléments".into(), "Appliquer la distribution")
            }
            "key" => {
                let Some(el) = bd.elements.iter().find(|e| e.id == object_id) else {
                    return self.layout_status("Choisis un élément dans le plan.", cx);
                };
                let index: Option<usize> = target.parse().ok();
                let r = index.and_then(|i| el.keys.get(i));
                removable = r.is_some();
                let k = r.cloned().unwrap_or(lay::Key { time, x: el.x, y: el.y, opacity: el.opacity, ease: lay::EASE });
                values = vec![
                    value("time", "Temps de l’image clé (s)", n(k.time)),
                    value("x", "Position animée X", n(k.x)),
                    value("y", "Position animée Y", n(k.y)),
                    value("opacity", "Opacité animée (%)", n(lay::round(k.opacity * 100.))),
                ];
                values.extend(["X1", "Y1", "X2", "Y2"].iter().enumerate().map(|(i, h)| value(&format!("c{i}"), &format!("Poignée {h}"), n(k.ease[i]))));
                let mut curves = vec![("custom", "Réglage manuel")];
                curves.extend(lay::PRESETS.iter().map(|p| (p.0, p.1)));
                choices = vec![("curve".to_owned(), choice("Courbe d’accélération", &curves, "custom"))];
                ("key", if r.is_some() { "Modifier une image clé" } else { "Ajouter une image clé" }.into(), "Enregistrer l’image clé")
            }
            "marker" => {
                values = vec![value("name", "Nom du marqueur", ""), value("at", "Position du marqueur (s)", n(time))];
                ("marker", "Marquer un moment".into(), "Garder le marqueur")
            }
            "duration" => {
                values = vec![value("duration", "Durée totale (s)", n(book.duration))];
                ("duration", "Durée de la séquence".into(), "Enregistrer la durée")
            }
            _ => return,
        };
        let kind = Kind::Layout { op, target, title, values, choices, confirm, removable, base: Box::new(book), board: board_id, object: object_id, checked };
        self.open_form(kind, window, cx);
    }

    /// Enregistre le document (`persist` puis `save` de la 0.8.2).
    pub(crate) fn save_layout(&mut self, base: Book, outcome: lay::Outcome, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, text, _)) = self.layout_note() else { return };
        if lay::read(&text).as_ref() != Ok(&base) {
            self.notice = Some(Notice { text: CHANGED.into(), problem: true });
            cx.notify();
            return;
        }
        let next = lay::write(&text, &outcome.book);
        if next.len() > 4_000_000 {
            self.notice = Some(Notice { text: "Allège les images pour garder le document sous 4 Mo.".into(), problem: true });
            cx.notify();
            return;
        }
        if let Some(st) = self.layout_state() {
            if let Some(b) = outcome.board {
                st.board = b;
            }
            if let Some(o) = outcome.object {
                st.object = o;
            }
            st.status.clear();
        }
        let expected = self.vault.notes().iter().position(|n| n.path == path).and_then(|i| self.revs.get(i).cloned());
        self.apply_op(Op::Write { path, text: next, expected }, None, "Mise en page enregistrée.", window, cx);
    }

    /// Enregistre un document entier (outils de capture).
    pub fn save_layout_public(&mut self, book: Book, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Ok(base)) = self.layout_book() {
            self.save_layout(base, lay::Outcome { book: book.normalized(), board: None, object: None }, window, cx);
        }
    }

    pub(crate) fn set_layout_pair(&mut self, title: String, body: String, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.pair = (title, body);
        }
        cx.notify();
    }

    /// « Générer le sommaire ».
    pub fn layout_contents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(Ok(book)), Some(st)) = (self.layout_book(), self.projets.layout.as_ref()) else { return };
        match lay::add_contents(&book, &st.board, &mut crate::forms::uuid_like) {
            Ok(Ok(out)) => self.save_layout(book, out, window, cx),
            Ok(Err(existing)) => self.select_layout_board(&existing, cx),
            Err(e) => self.layout_status(e, cx),
        }
    }

    /// « Charger une image » : l’image devient une image liée posée dans le plan.
    pub fn layout_image(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Charger une image".into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = paths.await else { return };
            let Some(file) = paths.pop() else { return };
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bytes = std::fs::metadata(&file).ok().filter(|m| m.len() <= 4_000_000).and_then(|_| std::fs::read(&file).ok()).unwrap_or_default();
            let _ = this.update_in(cx, |this, w, cx| this.link_layout_image(&name, &bytes, w, cx));
        })
        .detach();
    }

    pub fn link_layout_image(&mut self, name: &str, bytes: &[u8], window: &mut Window, cx: &mut Context<Self>) {
        let (Some(Ok(book)), Some(st)) = (self.layout_book(), self.projets.layout.as_ref()) else { return };
        let Some(source) = lay::data_url(bytes) else {
            return self.layout_status("Choisis une image PNG, JPEG ou WebP.", cx);
        };
        match lay::link_image(&book, &st.board, name, &source, &mut crate::forms::uuid_like) {
            Ok(out) => self.save_layout(book, out, window, cx),
            Err(e) => self.layout_status(e, cx),
        }
    }

    /// Exports PDF, SVG et ZIP (`output`).
    pub fn export_layout(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        let (Some(Ok(book)), Some((_, _, project)), Some(st)) = (self.layout_book(), self.layout_note(), self.projets.layout.as_ref()) else { return };
        let index = book.board_index(&book.current(&st.board).id).unwrap_or(0);
        let fl = layout_pdf::flow(&book);
        let (ext, name, bytes) = match kind {
            "pdf" => match layout_pdf::printable(&book) {
                Ok(b) => ("pdf", project.title.clone(), b),
                Err(e) => return self.layout_status(e, cx),
            },
            "package" => match lay::archive(&book, &fl) {
                Ok(b) => ("zip", project.title.clone(), b),
                Err(e) => return self.layout_status(e.to_string(), cx),
            },
            _ => ("svg", book.boards[index].name.clone(), lay::svg_file(&book, index, &fl, false).into_bytes()),
        };
        self.layout_status("Préparation de l’export…", cx);
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&export_name(&name, ext)));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else {
                let _ = this.update(cx, |this, cx| this.layout_status("", cx));
                return;
            };
            let result = std::fs::write(&path, bytes);
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.layout_status(format!("Export {} prêt.", ext.to_uppercase()), cx),
                Err(e) => this.layout_status(format!("Le fichier n’a pas pu être écrit : {e}"), cx),
            });
        })
        .detach();
    }

    pub fn toggle_layout_checks(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.checks = !st.checks;
        }
        cx.notify();
    }

    pub fn seek_layout(&mut self, time: f64, cx: &mut Context<Self>) {
        let duration = self.layout_book().and_then(Result::ok).map_or(12., |b| b.duration);
        if let Some(st) = self.layout_state() {
            st.playing = None;
            st.time = time.clamp(0., duration);
        }
        cx.notify();
    }

    pub fn pause_layout(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.layout_state() {
            st.playing = None;
        }
        cx.notify();
    }

    /// « Lire l’animation » : avance l’instant jusqu’à la fin de la séquence.
    pub fn play_layout(&mut self, cx: &mut Context<Self>) {
        let duration = self.layout_book().and_then(Result::ok).map_or(12., |b| b.duration);
        let Some(st) = self.layout_state() else { return };
        if st.time >= duration {
            st.time = 0.;
        }
        let start = Instant::now() - Duration::from_secs_f64(st.time);
        let task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let go_on = this
                    .update(cx, |this, cx| {
                        let Some(st) = this.projets.layout.as_mut() else { return false };
                        if st.tab != "motion" {
                            st.playing = None;
                            return false;
                        }
                        st.time = start.elapsed().as_secs_f64().min(duration);
                        cx.notify();
                        st.time < duration
                    })
                    .unwrap_or(false);
                if !go_on {
                    break;
                }
            }
        });
        if let Some(st) = self.layout_state() {
            st.playing = Some(task);
        }
        cx.notify();
    }

    /// Point de l’écran d’une position du plan (après un rendu).
    #[cfg(test)]
    pub(crate) fn layout_screen_point(&self, x: f64, y: f64) -> Option<gpui::Point<Pixels>> {
        let st = self.projets.layout.as_ref()?;
        let b = st.bounds.get()?;
        let s = st.scale.get();
        Some(point(b.origin.x + px(x as f32 * s), b.origin.y + px(y as f32 * s)))
    }

    fn layout_point(&self, pos: gpui::Point<Pixels>) -> Option<(f64, f64)> {
        let st = self.projets.layout.as_ref()?;
        let b = st.bounds.get()?;
        let s = f64::from(st.scale.get());
        Some((f64::from(pos.x - b.origin.x) / s, f64::from(pos.y - b.origin.y) / s))
    }

    pub(crate) fn layout_down(&mut self, pos: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let Some((x, y)) = self.layout_point(pos) else { return };
        let Some(book) = self.layout_book() else { return };
        let readonly = book.is_err();
        let book = book.unwrap_or_default();
        let Some(st) = self.projets.layout.as_mut() else { return };
        let bd = book.current(&st.board);
        let at = (st.tab == "motion").then_some(st.time);
        let hit = bd.elements.iter().rev().find(|e| {
            let e = lay::animate(e, at);
            x >= e.x && x <= e.x + e.w && y >= e.y && y <= e.y + e.h
        });
        let Some(el) = hit else { return };
        st.object = el.id.clone();
        if st.tab == "objects" && !readonly {
            st.drag = Some(Drag { id: el.id.clone(), start: (x, y), original: el.clone(), row: (el.x, el.y), guide: None, base: book.clone() });
        }
        cx.notify();
    }

    pub(crate) fn layout_move(&mut self, pos: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let Some((x, y)) = self.layout_point(pos) else { return };
        let Some(Ok(book)) = self.layout_book() else { return };
        let Some(st) = self.projets.layout.as_mut() else { return };
        let Some(d) = st.drag.as_mut() else { return };
        let rects: Vec<lay::Rect> = book.current(&st.board).elements.iter().map(lay::Element::rect).collect();
        let o = &d.original;
        let snap = lay::snap(&rects, &o.rect(), lay::round(o.x + x - d.start.0), lay::round(o.y + y - d.start.1), 6.);
        d.row = (snap.x, snap.y);
        d.guide = Some(snap);
        cx.notify();
    }

    pub(crate) fn layout_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.projets.layout.as_mut().and_then(|s| s.drag.take()) else { return };
        let Some(Ok(book)) = self.layout_book() else { return cx.notify() };
        if d.row != (d.original.x, d.original.y) && book == d.base {
            let board = self.projets.layout.as_ref().map(|s| s.board.clone()).unwrap_or_default();
            let next = lay::move_to(&book, &board, &d.id, d.row.0, d.row.1);
            let out = lay::Outcome { book: next, board: None, object: None };
            self.save_layout(book, out, window, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn render_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_layout(cx)));
        let page = div().id("mise-en-page").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let (Some(book), Some((_, _, project))) = (self.layout_book(), self.layout_note()) else { return page.child(div().flex().child(back)).into_any_element() };
        let (book, error) = match book {
            Ok(b) => (b, None),
            Err(e) => (Book::default(), Some(e)),
        };
        let readonly = error.is_some();
        let Some(st) = self.projets.layout.as_ref() else { return div().into_any_element() };
        let bd = book.current(&st.board).clone();
        let index = book.board_index(&bd.id).unwrap_or(0);
        let tab = st.tab;
        let page = page.child(div().flex().child(back));

        let mut actions = div().flex().flex_wrap().gap(space::S2);
        if !readonly {
            actions = actions
                .child(
                    button("nouveau-plan", "Nouveau plan de travail", ButtonKind::Primary, cx)
                        .child(icon(Icon::Plus, 16., t.on_accent))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, w, cx| this.ask_layout("board", "", w, cx))),
                )
                .child(button("gerer-plan", "Gérer ce plan", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("board-current", "", w, cx))));
        }
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Mise en page", cx)))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(actions);
        let mut tabs = div().id("onglets-mise-en-page").role(Role::TabList).aria_label(tr("Atelier de mise en page", cx)).flex().flex_wrap().gap(space::S1);
        for (i, (key, label)) in TABS.iter().enumerate() {
            let on = *key == tab;
            let key = *key;
            tabs = tabs.child(
                button(("onglet-mise-en-page", i), *label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .role(Role::Tab)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_layout_tab(key, cx))),
            );
        }

        // Plan : choix du plan, colonnes, toile.
        let viewport = window.viewport_size();
        let avail_w = (f32::from(viewport.width) - 2. * 24. - INSPECTOR - 16. - 2. * 20. - 2.).max(240.);
        // Place du lecteur sous la toile dans l’onglet Animation.
        let below = if tab == "motion" { 380. } else { 320. };
        let avail_h = (f32::from(viewport.height) - TOP_BAR - DOCK_ZONE - below).max(220.);
        let scale = (avail_w / bd.width as f32).min(avail_h / bd.height as f32);
        st.scale.set(scale);
        let mut boards = div().flex().flex_wrap().items_center().gap(space::S1).child(div().text_size(px(13.)).text_color(t.text_secondary).mr(space::S1).child(tr("Plan de travail", cx)));
        for (i, b) in book.boards.iter().enumerate() {
            let on = b.id == bd.id;
            let id = b.id.clone();
            boards = boards.child(
                button(("plan-de-travail", i), b.name.clone(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.select_layout_board(&id, cx))),
            );
        }
        let grid = st.grid;
        let grid_toggle = div()
            .id("afficher-colonnes")
            .role(Role::CheckBox)
            .aria_label(tr("Afficher les colonnes", cx))
            .aria_selected(grid)
            .tab_index(0)
            .h(px(32.))
            .flex()
            .items_center()
            .gap(space::S2)
            .cursor_pointer()
            .child(icon(if grid { Icon::SquareCheck } else { Icon::Square }, 16., if grid { t.accent } else { t.text_muted }))
            .child(div().text_size(px(14.)).text_color(t.text).child(tr("Afficher les colonnes", cx)))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_layout_grid(cx)));
        let at = (tab == "motion").then_some(st.time);
        let mut shown = book.clone();
        if let Some(d) = &st.drag {
            for e in shown.boards[index].elements.iter_mut().filter(|e| e.id == d.id) {
                (e.x, e.y) = d.row;
            }
        }
        let selection = shown.boards[index].elements.iter().find(|e| e.id == st.object).filter(|_| tab != "motion" || st.time == 0.).map(|e| (e.x, e.y, e.w, e.h));
        let scene = Scene {
            flow: layout_pdf::flow(&shown),
            book: shown,
            index,
            at,
            grid,
            selection,
            guide: st.drag.as_ref().and_then(|d| d.guide.clone()),
            accent: t.accent,
            images: st.images.clone(),
        };
        let cell = st.bounds.clone();
        let art = canvas(move |b, _, _| cell.set(Some(b)), move |b, _, window, cx| paint_scene(&scene, b, scale, window, cx)).size_full();
        let board_view = div()
            .id("plan-mise-en-page")
            .role(Role::Image)
            .aria_label(tr("Aperçu du plan de travail", cx))
            .w(px(bd.width as f32 * scale))
            .h(px(bd.height as f32 * scale))
            .flex_none()
            .border_1()
            .border_color(t.hairline_strong)
            .when(tab == "objects" && !readonly, |d| d.cursor_move())
            .child(art)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.layout_down(e.position, cx)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.dragging() && this.projets.layout.as_ref().is_some_and(|s| s.drag.is_some()) {
                    this.layout_move(e.position, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, w, cx| this.layout_up(w, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, w, cx| this.layout_up(w, cx)));
        let mut status = st.status.clone();
        if let Some(e) = &error {
            status = e.clone();
        }
        let mut stage = card("plan-de-travail-carte", &t)
            .flex_1()
            .min_w(px(0.))
            .child(div().flex().flex_wrap().items_center().justify_between().gap(space::S3).child(boards).child(grid_toggle))
            .child(div().flex().justify_center().child(board_view));
        if tab == "motion" {
            stage = stage.child(self.layout_player(&book, cx));
        }
        if !status.is_empty() {
            stage = stage.child(div().id("etat-mise-en-page").role(Role::Status).text_size(px(13.)).text_color(if readonly { t.negative } else { t.text_secondary }).child(status));
        }
        let inspector = match tab {
            "identity" => self.layout_styles(&book, cx),
            "motion" => self.layout_motion(&book, &bd, cx),
            "print" => self.layout_publication(&book, index, cx),
            _ => self.layout_objects(&bd, readonly, cx),
        };
        page.child(header)
            .child(tabs)
            .child(div().flex().items_start().gap(space::S4).child(stage).child(card("inspecteur-mise-en-page", &t).w(px(INSPECTOR)).flex_none().child(inspector)))
            .into_any_element()
    }

    fn layout_player(&self, book: &Book, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.layout.as_ref() else { return div().into_any_element() };
        let ratio = (st.time / book.duration).clamp(0., 1.) as f32;
        let cell = st.track.clone();
        let duration = book.duration;
        let track_cell = st.track.clone();
        let track = div()
            .id("position-sequence")
            .role(Role::Slider)
            .aria_label(tr("Position dans la séquence", cx))
            .flex_1()
            .h(px(24.))
            .flex()
            .items_center()
            .cursor_pointer()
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
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if let Some(b) = track_cell.get() {
                        let f = (f64::from(e.position.x - b.origin.x) / f64::from(b.size.width)).clamp(0., 1.);
                        this.seek_layout(lay::round(f * duration * 100.) / 100., cx);
                    }
                }),
            );
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::S2)
            .child(
                button("lire-animation", "Lire l’animation", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Play, 14., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.play_layout(cx))),
            )
            .child(
                button("pause-animation", "Mettre l’animation en pause", ButtonKind::Ghost, cx)
                    .child(icon(Icon::Pause, 14., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.pause_layout(cx))),
            )
            .child(track)
            .child(div().w(px(64.)).text_right().font_family(font::MONO).text_size(px(13.)).text_color(t.text_secondary).child(format!("{} s", n(lay::round(st.time * 100.) / 100.))))
            .into_any_element()
    }

    fn layout_objects(&self, bd: &lay::Board, readonly: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.layout.as_ref() else { return div().into_any_element() };
        let mut out = div().flex().flex_col().gap(space::S3).child(heading("Éléments du plan", &t));
        if !readonly {
            out = out.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(button("ajouter-element", "Ajouter un élément", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("object", "", w, cx))))
                    .child(button("charger-image", "Charger une image", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.layout_image(cx))))
                    .child(button("distribuer", "Distribuer les éléments", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("distribute", "", w, cx)))),
            );
        }
        if bd.elements.is_empty() {
            return out.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Ajoute une forme, un texte ou une image liée", cx))).into_any_element();
        }
        let mut list = div().flex().flex_col().gap(space::S1);
        for (i, e) in bd.elements.iter().enumerate() {
            let checked = st.checked.contains(&e.id);
            let chosen = st.object == e.id;
            let (a, b, c) = (e.id.clone(), e.id.clone(), e.id.clone());
            let mut row = div()
                .flex()
                .items_center()
                .gap(space::S2)
                .px(space::S2)
                .h(px(36.))
                .rounded(radius::CONTROL)
                .when(chosen, |d| d.bg(t.raised))
                .child(
                    div()
                        .id(("cocher-element", i))
                        .role(Role::CheckBox)
                        .aria_label(SharedString::from(e.name.clone()))
                        .aria_selected(checked)
                        .tab_index(0)
                        .cursor_pointer()
                        .child(icon(if checked { Icon::SquareCheck } else { Icon::Square }, 16., if checked { t.accent } else { t.text_muted }))
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_layout_check(&a, cx))),
                )
                .child(
                    div()
                        .id(("choisir-element", i))
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .cursor_pointer()
                        .text_size(px(14.))
                        .text_color(t.text)
                        .child(e.name.clone())
                        .on_click(cx.listener(move |this, _, _, cx| this.select_layout_object(&b, cx))),
                )
                .child(meta(lay::label(&lay::TYPES, &e.kind).to_owned(), cx));
            if !readonly {
                row = row.child(
                    button(("modifier-element", i), "Modifier", ButtonKind::Ghost, cx)
                        .aria_label(SharedString::from(format!("Modifier {}", e.name)))
                        .on_click(cx.listener(move |this, _, w, cx| this.ask_layout("object", &c, w, cx))),
                );
            }
            list = list.child(row);
        }
        out.child(list).into_any_element()
    }

    fn layout_styles(&self, book: &Book, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.layout.as_ref() else { return div().into_any_element() };
        let object = book.current(&st.board).elements.iter().find(|e| e.id == st.object).map(|e| e.text.clone()).filter(|s| !s.is_empty());
        let sample = object
            .or_else(|| book.boards.iter().flat_map(|b| &b.elements).find(|e| e.kind == "text" && !e.text.is_empty()).map(|e| e.text.clone()))
            .unwrap_or_else(|| "Un titre pour ta mise en page".to_owned());
        let sample: String = sample.chars().take(90).collect();
        let mut out = div().flex().flex_col().gap(space::S3).child(heading("Styles et textes", &t)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(button("identite", "Régler l’identité visuelle", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("identity", "", w, cx))))
                .child(button("comparer", "Comparer deux couples de polices", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("pairs", "", w, cx))))
                .child(button("texte-chaine", "Créer un texte à chaîner", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("story", "", w, cx)))),
        );
        for (label, (a, b)) in [("Couple utilisé", (book.identity.title.clone(), book.identity.body.clone())), ("Autre couple", st.pair.clone())] {
            out = out.child(
                div()
                    .p(space::S3)
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().font_family(lay::font_name(&a)).text_size(px(20.)).line_height(px(26.)).text_color(t.text).child(sample.clone()))
                    .child(
                        div()
                            .font_family(lay::font_name(&b))
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .text_color(t.text_secondary)
                            .child(tr("Utilise ce duo pour lire le même texte avec les mêmes tailles sur tous les plans", cx)),
                    )
                    .child(meta(format!("{label} · {} / {}", lay::font_name(&a), lay::font_name(&b)), cx)),
            );
        }
        let mut scale = div().flex().flex_col().gap(space::S1).child(sub("Échelle partagée", &t));
        for (k, l) in lay::LEVELS {
            scale = scale.child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("{l} · {} px", n(lay::style(&book.identity, k).size))));
        }
        out = out.child(scale);
        if !book.stories.is_empty() {
            let fl = layout_pdf::flow(book);
            let mut list = div().flex().flex_col().gap(space::S1).child(sub("Textes chaînés", &t));
            for (i, s) in book.stories.iter().enumerate() {
                let id = s.id.clone();
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(space::S2)
                        .child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("{} · {} caractères hors des cadres", s.name, fl.left(&s.id).unwrap_or(0))))
                        .child(
                            button(("modifier-texte", i), "Modifier", ButtonKind::Ghost, cx)
                                .aria_label(SharedString::from(format!("Modifier {}", s.name)))
                                .on_click(cx.listener(move |this, _, w, cx| this.ask_layout("story", &id, w, cx))),
                        ),
                );
            }
            out = out.child(list);
        }
        out.into_any_element()
    }

    fn layout_motion(&self, book: &Book, bd: &lay::Board, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.layout.as_ref() else { return div().into_any_element() };
        let mut out = div().flex().flex_col().gap(space::S3).child(heading("Animation du plan", &t)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(button("ajouter-marqueur", "Ajouter un marqueur", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("marker", "", w, cx))))
                .child(button("duree", "Durée de la séquence", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("duration", "", w, cx)))),
        );
        let mut pick = div().flex().flex_wrap().gap(space::S1);
        for (i, e) in bd.elements.iter().enumerate() {
            let on = e.id == st.object;
            let id = e.id.clone();
            pick = pick.child(
                button(("element-anime", i), e.name.clone(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.select_layout_object(&id, cx))),
            );
        }
        out = out.child(div().flex().flex_col().gap(space::S1).child(sub("Élément animé", &t)).child(if bd.elements.is_empty() {
            div().text_size(px(14.)).text_color(t.text_muted).child(tr("Sélectionner un élément", cx)).into_any_element()
        } else {
            pick.into_any_element()
        }));
        if let Some(el) = bd.elements.iter().find(|e| e.id == st.object) {
            out = out.child(div().flex().child(
                button("ajouter-image-cle", "Ajouter une image clé", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_layout("key", "", w, cx))),
            ));
            let mut keys = div().flex().flex_col().gap(space::S2);
            for (i, k) in el.keys.iter().enumerate() {
                let mut row = div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(format!(
                        "{} s · X {} · Y {} · {} %",
                        n(k.time),
                        n(k.x),
                        n(k.y),
                        n(lay::round(k.opacity * 100.))
                    )));
                if i > 0 {
                    row = row.child(curve(k.ease, t.accent));
                }
                let index = i.to_string();
                row = row.child(
                    div().flex().child(
                        button(("modifier-image-cle", i), format!("Modifier l’image clé {} s", n(k.time)), ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.ask_layout("key", &index, w, cx))),
                    ),
                );
                keys = keys.child(row);
            }
            out = out.child(keys);
        }
        let mut markers = book.markers.clone();
        markers.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut list = div().flex().flex_col().gap(space::S1).child(sub("Marqueurs", &t));
        for (i, m) in markers.iter().enumerate() {
            let at = m.at;
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S2)
                    .child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("{} · {} s", m.name, n(m.at))))
                    .child(
                        button(("aller-marqueur", i), "Y aller", ButtonKind::Ghost, cx)
                            .aria_label(SharedString::from(format!("Aller à {}", m.name)))
                            .on_click(cx.listener(move |this, _, _, cx| this.seek_layout(at, cx))),
                    ),
            );
        }
        out.child(list).into_any_element()
    }

    fn layout_publication(&self, book: &Book, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.layout.as_ref() else { return div().into_any_element() };
        let bd = &book.boards[index];
        let (left, right) = lay::margins(bd, index);
        let mut out = div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(heading("Publication", &t))
            .child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!(
                "Marges gauche et droite · {} px / {} px · Fond perdu {} px",
                n(left),
                n(right),
                n(bd.bleed)
            )))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(space::S2)
                    .child(button("sommaire", "Générer le sommaire", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.layout_contents(w, cx))))
                    .child(
                        button("controles", "Contrôles avant impression", ButtonKind::Secondary, cx)
                            .aria_selected(st.checks)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_layout_checks(cx))),
                    )
                    .child(button("export-pdf", "Exporter tout en PDF", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export_layout("pdf", cx))))
                    .child(button("export-svg", "Exporter les vecteurs en SVG", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export_layout("svg", cx))))
                    .child(button("export-zip", "Emballer les ressources en ZIP", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export_layout("package", cx)))),
            );
        if st.checks {
            let fl = layout_pdf::flow(book);
            let mut list = div().id("controles-impression").flex().flex_col().gap(space::S3).child(sub("Contrôles avant impression", &t));
            for c in lay::checks(book, &fl) {
                let mut fonts: Vec<&str> = c.fonts.to_vec();
                fonts.dedup();
                let mut item = div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(c.name.clone()))
                    .child(line(format!("{} × {} mm · Fond perdu {} mm", n(c.width), n(c.height), n(c.bleed)), &t))
                    .child(line(format!("Polices incorporées au PDF · {}", fonts.join(", ")), &t));
                if c.outside > 0 {
                    item = item.child(line(format!("{} éléments dépassent les dimensions finies.", c.outside), &t));
                }
                if c.missing > 0 {
                    item = item.child(line(format!("{} images liées manquent.", c.missing), &t));
                }
                if c.unplaced {
                    item = item.child(line("Du texte reste hors des cadres.".to_owned(), &t));
                }
                list = list.child(item);
            }
            out = out.child(list);
        }
        out.into_any_element()
    }
}

fn card(id: &'static str, t: &Theme) -> gpui::Stateful<Div> {
    div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S4)
}

fn heading(text: &str, t: &Theme) -> Div {
    div().text_size(px(18.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(text.to_owned())
}

fn sub(text: &str, t: &Theme) -> Div {
    div().text_size(px(13.)).text_color(t.text_secondary).child(text.to_owned())
}

fn line(text: String, t: &Theme) -> Div {
    div().text_size(px(13.)).text_color(t.text_secondary).child(text)
}
