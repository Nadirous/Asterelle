//! Atelier de dessin d’un projet « Dessin » : toiles de `<projet>/Toiles/`, brosses, gomme, lasso,
//! calques et historique. Le journal de gestes est celui de la 0.8.2 ; la toile affichée prend un
//! geste tout de suite, l’écriture dans le coffre suit.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use asterelle_studios::drawing::{self, Brush, Drawing, Layer, PALETTE, Scene};
use asterelle_studios::drawing_raster as raster;
use asterelle_studios::projects::Project;
use asterelle_ui::editor::{Changed, TextEditor};
use gpui::{AnyWindowHandle, AppContext, Bounds, Context, Entity, FocusHandle, Pixels, Point, RenderImage, Subscription, Window};
use serde_json::{Value, json};

use crate::actions::{AfterOp, Op};
use crate::dessin_fiches::{self as fiches, Outcome};
use crate::dessin_panneaux::{Board, Palette};
use crate::dessin_toile::{Art, Look};
use crate::{Notice, Shell};

pub(crate) const UNREADABLE: &str = "Cette toile ne peut pas être lue. Le fichier du coffre est conservé.";
const MOVED: &str = "La toile a changé pendant le geste. Recommence le trait sur la version à jour.";
/// Couleurs gardées par l’atelier, sous la même clé que la 0.8.2.
const COLORS: &str = "drawing-colors";

/// Toile ouverte : version de travail, en avance sur le coffre le temps d’une écriture.
pub(crate) struct Work {
    pub path: String,
    pub title: String,
    /// Texte de la note connu du coffre.
    base: String,
    pub drawing: Drawing,
    pub scene: Rc<Scene>,
    pub rev: u64,
    saved: u64,
}

/// Geste à la souris ou au stylet.
pub(crate) enum Live {
    Stroke { edit: Value, points: Vec<(f64, f64)>, rev: u64 },
    Lasso { points: Vec<[f64; 2]>, rev: u64 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Brush,
    Lasso,
}

/// Place mesurée d’un réglage à glissière.
type Track = Rc<Cell<Option<Bounds<Pixels>>>>;

pub(crate) struct DrawingState {
    pub project: String,
    pub selected: Option<String>,
    pub brush: Brush,
    pub tool: Tool,
    pub layer: Option<String>,
    pub live: Option<Live>,
    pub work: Option<Work>,
    /// Une écriture de la toile est en cours.
    pub busy: bool,
    /// L’atelier se ferme dès que la dernière écriture est faite.
    closing: bool,
    rev: u64,
    window: AnyWindowHandle,
    pub art: Rc<RefCell<Art>>,
    pub before: Rc<RefCell<Art>>,
    /// Étape comparée, et sa scène.
    pub preview: Option<usize>,
    pub before_scene: Option<(u64, usize, Rc<Scene>)>,
    pub smooth: f64,
    pub grid: (f64, f64),
    pub look: Look,
    /// Points de fuite montrés, positions en pour cent et point réglé.
    pub vanishing: usize,
    pub points: [[f64; 2]; 3],
    pub point: usize,
    /// Centre du maillage en pour cent ; `mesh_on` montre sa grille.
    pub mesh: (f64, f64),
    pub mesh_on: bool,
    pub opacity: Option<f64>,
    pub hsl: [f64; 3],
    pub color: Entity<TextEditor>,
    pub kept: Vec<String>,
    pub open: BTreeSet<&'static str>,
    pub board: Board,
    /// Référence qui flotte sur la toile et place de son coin.
    pub float: Option<(String, Point<Pixels>)>,
    pub float_drag: Option<Point<Pixels>>,
    pub pictures: HashMap<String, Option<Arc<RenderImage>>>,
    pub tracks: RefCell<HashMap<&'static str, Track>>,
    pub sliding: Option<&'static str>,
    pub focus: FocusHandle,
    _watch: Subscription,
}

pub(crate) fn hex(color: u32) -> String {
    format!("#{color:06x}")
}

/// Couleur écrite « #83a99b » ou « 83a99b ».
pub(crate) fn parse_hex(text: &str) -> Option<u32> {
    let c = text.trim().trim_start_matches('#');
    (c.len() == 6 && c.is_ascii()).then(|| u32::from_str_radix(c, 16).ok()).flatten()
}

impl DrawingState {
    pub fn active(&self) -> Option<&Layer> {
        let scene = &self.work.as_ref()?.scene;
        self.layer.as_ref().and_then(|id| scene.layers.iter().find(|l| l.id == *id)).or(scene.layers.last())
    }

    fn pending(&self) -> bool {
        self.busy || self.work.as_ref().is_some_and(|w| w.saved != w.rev)
    }

    /// Change la couleur de la brosse et tout ce qui la montre.
    pub fn paint_with(&mut self, color: u32, cx: &mut Context<Shell>) {
        self.brush.color = color;
        if raster::from_hsl(self.hsl) != hex(color) {
            self.hsl = raster::hsl(&hex(color));
        }
        if parse_hex(self.color.read(cx).text()) != Some(color) {
            self.color.update(cx, |e, cx| e.set_text(hex(color), cx));
        }
    }

    pub fn palette(&self) -> Vec<u32> {
        let mut out = PALETTE.to_vec();
        for c in self.kept.iter().filter_map(|c| parse_hex(c)) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }
}

impl Shell {
    pub fn project_drawings(&self, project: &Project) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> =
            self.vault.notes().iter().filter(|n| drawing::is_drawing_note(&project.folder, &n.path, &n.text)).map(|n| (n.path.clone(), n.title.clone())).collect();
        out.sort_by_key(|a| a.1.to_lowercase());
        out
    }

    pub fn open_drawing(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        let color = cx.new(|cx| TextEditor::new(hex(PALETTE[0]), cx).single_line("#25243a"));
        let watch = cx.subscribe(&color, |this: &mut Self, e, _: &Changed, cx| {
            let color = parse_hex(e.read(cx).text());
            if let (Some(c), Some(s)) = (color, this.projets.drawing.as_mut()) {
                s.paint_with(c, cx);
                cx.notify();
            }
        });
        let kept: Vec<String> = self.kv.lock().unwrap().read(COLORS).unwrap_or_default();
        self.projets.drawing = Some(DrawingState {
            project: project.to_owned(),
            selected: None,
            brush: Brush { erase: false, kind: "round", color: PALETTE[0], size: 14., opacity: 1., symmetry: "none", axis: 0.5 },
            tool: Tool::Brush,
            layer: None,
            live: None,
            work: None,
            busy: false,
            closing: false,
            rev: 0,
            window: window.window_handle(),
            art: Rc::default(),
            before: Rc::default(),
            preview: None,
            before_scene: None,
            smooth: 0.,
            grid: (0., 0.),
            look: Look::default(),
            vanishing: 0,
            points: [[30., 45.], [78., 42.], [53., -20.]],
            point: 0,
            mesh: (50., 50.),
            mesh_on: false,
            opacity: None,
            hsl: raster::hsl(&hex(PALETTE[0])),
            color,
            kept,
            open: BTreeSet::new(),
            board: Board::Canvas,
            float: None,
            float_drag: None,
            pictures: HashMap::new(),
            tracks: RefCell::default(),
            sliding: None,
            focus: cx.focus_handle(),
            _watch: watch,
        });
        self.load_drawing();
        self.go(crate::View::Projets, window, cx);
    }

    /// Ferme l’atelier ; un dernier geste encore en route est d’abord écrit.
    pub fn close_drawing(&mut self, cx: &mut Context<Self>) {
        match self.projets.drawing.as_mut() {
            Some(s) if s.pending() => s.closing = true,
            _ => self.projets.drawing = None,
        }
        cx.notify();
    }

    pub fn select_drawing(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            s.selected = Some(path.to_owned());
            (s.layer, s.live, s.preview, s.float, s.mesh_on) = (None, None, None, None, false);
            s.board = Board::Canvas;
            s.pictures.clear();
        }
        self.load_drawing();
        cx.notify();
    }

    /// Relit la toile choisie quand le coffre en a une autre version.
    pub(crate) fn load_drawing(&mut self) {
        let Some(s) = self.projets.drawing.as_ref() else { return };
        if s.pending() {
            return;
        }
        let Some(project) = Project::from_path(&s.project) else { return };
        let folder = format!("{}/", project.folder);
        let known = s.selected.as_ref().or(s.work.as_ref().map(|w| &w.path)).and_then(|p| self.note_at(p));
        // La toile déjà ouverte évite de relire tout le projet à chaque image.
        let note = match known.map(|id| self.vault.note(id)) {
            Some(n) if n.path.starts_with(&folder) && drawing::is_drawing_note(&project.folder, &n.path, &n.text) => Some(n),
            _ => self.project_drawings(&project).first().and_then(|(p, _)| self.note_at(p)).map(|id| self.vault.note(id)),
        };
        let fresh = match (&s.work, note) {
            (Some(w), Some(n)) if w.path == n.path && w.base == n.text => return,
            (_, None) => None,
            (_, Some(n)) => Some((n.path.clone(), n.title.clone(), n.text.clone(), Drawing::parse(&n.text))),
        };
        let mut lost = false;
        if let Some(s) = self.projets.drawing.as_mut() {
            lost = s.live.take().is_some();
            s.rev += 1;
            s.selected = fresh.as_ref().map(|f| f.0.clone());
            let rev = s.rev;
            s.work = fresh.and_then(|(path, title, base, drawing)| {
                let drawing = drawing?;
                let scene = Rc::new(drawing.scene(drawing.cursor));
                Some(Work { path, title, base, drawing, scene, rev, saved: rev })
            });
        }
        if lost {
            self.notice = Some(Notice { text: MOVED.into(), problem: true });
        }
    }

    /// Toile choisie : chemin, texte de la note et toile lue (`None` si illisible).
    pub fn current_drawing(&self) -> Option<(String, String, Option<Drawing>)> {
        let s = self.projets.drawing.as_ref()?;
        if let Some(w) = &s.work {
            return Some((w.path.clone(), w.base.clone(), Some(w.drawing.clone())));
        }
        let note = self.vault.note(self.note_at(s.selected.as_ref()?)?);
        Some((note.path.clone(), note.text.clone(), None))
    }

    pub fn create_drawing(&mut self, title: &str, width: i64, height: i64, dpi: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projets.drawing.as_ref().and_then(|s| Project::from_path(&s.project)) else { return };
        let taken = |p: &str| self.vault.notes().iter().any(|n| n.path.to_lowercase() == p.to_lowercase());
        match Drawing::new(width, height, dpi).map_err(str::to_owned).and_then(|d| drawing::new_drawing_note(&project.folder, title, &d, taken)) {
            Ok((path, text)) => {
                let then: AfterOp = Box::new({
                    let path = path.clone();
                    move |this: &mut Shell, ok, cx| {
                        if ok {
                            this.select_drawing(&path, cx);
                        }
                    }
                });
                self.apply_op_then(Op::Write { path, text, expected: None }, None, "Toile créée", Some(then), window, cx);
            }
            Err(e) => self.drawing_problem(&e, cx),
        }
        cx.notify();
    }

    pub(crate) fn drawing_problem(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.to_owned().into(), problem: true });
        cx.notify();
    }

    pub(crate) fn drawing_say(&mut self, text: &'static str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem: false });
        cx.notify();
    }

    /// Applique un changement à la toile affichée puis l’écrit (`commit`) ; `done` reste vide pour un trait.
    pub(crate) fn commit_drawing(&mut self, change: impl FnOnce(&mut Drawing) -> Result<(), String>, done: &'static str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.load_drawing();
        let Some(w) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()) else {
            self.drawing_problem(UNREADABLE, cx);
            return false;
        };
        let mut d = w.drawing.clone();
        if let Err(e) = change(&mut d) {
            self.drawing_problem(&e, cx);
            return false;
        }
        if d.write_into(&w.base).len() > 4_000_000 {
            self.drawing_problem("Cette toile a atteint la taille maximale du coffre.", cx);
            return false;
        }
        let Some(s) = self.projets.drawing.as_mut() else { return false };
        s.rev += 1;
        s.opacity = None;
        if let Some(w) = s.work.as_mut() {
            // Une sélection ou une référence ne change pas les pixels : la scène garde sa version.
            if d.cursor != w.drawing.cursor || d.edits.len() != w.drawing.edits.len() || d.edits.iter().zip(&w.drawing.edits).any(|(a, b)| !Arc::ptr_eq(a, b)) {
                w.scene = Rc::new(d.scene(d.cursor));
            }
            w.drawing = d;
            w.rev = s.rev;
        }
        self.write_drawing(done, window, cx);
        cx.notify();
        true
    }

    /// Écrit la version de travail, sans jamais écraser une version plus récente du coffre.
    fn write_drawing(&mut self, done: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.drawing.as_mut() else { return };
        let Some(w) = s.work.as_ref().filter(|w| !s.busy && w.saved != w.rev) else {
            return if !done.is_empty() {
                self.drawing_say(done, cx)
            };
        };
        let (path, rev, text) = (w.path.clone(), w.rev, w.drawing.write_into(&w.base));
        s.busy = true;
        let expected = Some(self.note_at(&path).and_then(|id| self.revs.get(id.0).cloned()).unwrap_or_default());
        let base = text.clone();
        let then: AfterOp = Box::new(move |this: &mut Shell, ok, cx| {
            let Some(s) = this.projets.drawing.as_mut() else { return };
            s.busy = false;
            match s.work.as_mut() {
                Some(w) if ok => (w.base, w.saved) = (base, rev),
                // Refusée : la toile du coffre fait foi et sera relue.
                _ => s.work = None,
            }
            if s.pending() {
                let (window, me) = (s.window, cx.entity());
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, cx| me.update(cx, |this, cx| this.write_drawing("", window, cx)));
                });
            } else if s.closing {
                this.projets.drawing = None;
            } else {
                this.load_drawing();
            }
        });
        self.apply_op_then(Op::Write { path, text, expected }, None, done, Some(then), window, cx);
    }

    /// Calque où dessiner, ou le message qui l’empêche.
    fn drawable_layer(&self, erase: bool) -> Result<Layer, &'static str> {
        let s = self.projets.drawing.as_ref().ok_or(UNREADABLE)?;
        let w = s.work.as_ref().ok_or(UNREADABLE)?;
        let layer = s.active().ok_or(UNREADABLE)?;
        if !layer.visible || layer.opacity == 0. || !w.scene.group_visible(&layer.group) {
            return Err("Choisis un calque visible et disponible.");
        }
        if erase && layer.alpha_lock {
            return Err("Désactive le verrouillage de transparence avant de gommer.");
        }
        Ok(layer.clone())
    }

    /// Ajoute un trait en pixels de la toile sur le calque actif.
    pub fn draw_stroke(&mut self, points: &[(f64, f64)], window: &mut Window, cx: &mut Context<Self>) {
        self.load_drawing();
        let Some(brush) = self.projets.drawing.as_ref().map(|s| s.brush.clone()) else { return };
        let layer = match self.drawable_layer(brush.erase) {
            Ok(l) => l,
            Err(e) => return self.drawing_problem(e, cx),
        };
        let Some((w, h)) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()).map(|w| (w.drawing.width as f64, w.drawing.height as f64)) else { return };
        let pts: Vec<(f64, f64)> = points.iter().map(|(x, y)| (x.clamp(0., w), y.clamp(0., h))).collect();
        if !pts.is_empty() {
            let edit = drawing::stroke(&layer.id, &brush, layer.alpha_lock, &pts);
            self.commit_drawing(move |d| Ok(d.push(edit)?), "", window, cx);
        }
    }

    // Gestes à la souris.

    fn canvas_point(&self, p: Point<Pixels>) -> Option<(f64, f64)> {
        let (x, y) = self.projets.drawing.as_ref()?.art.borrow().locate(p)?;
        Some(((x * 100.).round() / 100., (y * 100.).round() / 100.))
    }

    pub(crate) fn drawing_down(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.load_drawing();
        let Some(p) = self.canvas_point(at) else { return };
        let Some((tool, brush)) = self.projets.drawing.as_ref().map(|s| (s.tool, s.brush.clone())) else { return };
        let layer = match self.drawable_layer(brush.erase && tool == Tool::Brush) {
            Ok(l) => l,
            Err(e) => return self.drawing_problem(e, cx),
        };
        let Some(s) = self.projets.drawing.as_mut() else { return };
        window.focus(&s.focus, cx);
        let Some(w) = &s.work else { return };
        s.live = Some(match tool {
            Tool::Lasso => Live::Lasso { points: vec![[p.0, p.1]], rev: w.rev },
            Tool::Brush => {
                let edit = drawing::stroke(&layer.id, &brush, layer.alpha_lock, &[p]);
                s.art.borrow_mut().start(&w.scene, w.rev, &edit, p);
                Live::Stroke { edit, points: vec![p], rev: w.rev }
            }
        });
        cx.notify();
    }

    pub(crate) fn drawing_move(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(p) = self.canvas_point(at) else { return };
        let Some(s) = self.projets.drawing.as_mut() else { return };
        let Some(w) = &s.work else { return };
        match s.live.as_mut() {
            Some(Live::Lasso { points, .. }) => {
                let last = points[points.len() - 1];
                if points.len() < 512 && (p.0 - last[0]).hypot(p.1 - last[1]) >= 2. {
                    points.push([p.0, p.1]);
                    cx.notify();
                }
            }
            Some(Live::Stroke { points, .. }) => {
                let last = points[points.len() - 1];
                let [x, y, _] = raster::steady([last.0, last.1, 1.], [p.0, p.1, 1.], s.smooth);
                if (x - last.0).hypot(y - last.1) >= 0.24 {
                    points.push((x, y));
                    s.art.borrow_mut().extend(&w.scene, (x, y));
                    cx.notify();
                }
            }
            None => {}
        }
    }

    pub(crate) fn drawing_up(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let p = self.canvas_point(at);
        let Some(s) = self.projets.drawing.as_mut() else { return };
        let Some(live) = s.live.take() else { return };
        let now = s.work.as_ref().map(|w| w.rev);
        let (Live::Stroke { rev, .. } | Live::Lasso { rev, .. }) = &live;
        if now != Some(*rev) {
            return self.drawing_problem(MOVED, cx);
        }
        match live {
            Live::Lasso { points, .. } => {
                self.select_drawing_area(points, window, cx);
            }
            Live::Stroke { edit, mut points, .. } => {
                let last = points[points.len() - 1];
                if let Some(p) = p.filter(|p| points.len() > 1 && (p.0 - last.0).hypot(p.1 - last.1) > 0.24) {
                    points.push(p);
                }
                let mut edit = edit;
                edit["points"] = points.iter().map(|(x, y)| json!([drawing::num(*x), drawing::num(*y), 1])).collect();
                if !self.commit_drawing(move |d| Ok(d.push(edit)?), "", window, cx) {
                    self.cancel_stroke(cx);
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn cancel_stroke(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            s.live = None;
            if let Some(w) = &s.work {
                s.art.borrow_mut().cancel(&w.scene);
            }
            cx.notify();
        }
    }

    // Outils.

    /// Couleur et taille du pinceau (passe en pinceau si la gomme était choisie).
    pub fn set_drawing_brush(&mut self, color: u32, size: f64, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            (s.brush.erase, s.tool, s.brush.size) = (false, Tool::Brush, size.clamp(1., 180.));
            s.paint_with(color, cx);
        }
        cx.notify();
    }

    /// Réglages de la brosse, tels que l’écran les propose.
    pub fn tune_drawing_brush(&mut self, change: impl FnOnce(&mut Brush), cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            change(&mut s.brush);
        }
        cx.notify();
    }

    /// Ajoute des couleurs à celles de l’atelier (`drawing-colors`, soixante au plus).
    pub(crate) fn keep_drawing_colors(&mut self, colors: &[String], cx: &mut Context<Self>) {
        let Some(s) = self.projets.drawing.as_mut() else { return };
        for c in colors {
            if !s.kept.contains(c) {
                s.kept.push(c.clone());
            }
        }
        let extra = s.kept.len().saturating_sub(60);
        s.kept.drain(..extra);
        let kept = s.kept.clone();
        if self.kv.lock().unwrap().write(COLORS, &kept).is_err() {
            self.drawing_problem("Les couleurs n’ont pas pu être gardées.", cx);
        }
        cx.notify();
    }

    pub fn seek_drawing(&mut self, step: usize, done: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let ok = self.commit_drawing(
            |d| {
                d.cursor = step.min(d.edits.len());
                Ok(())
            },
            done,
            window,
            cx,
        );
        if let Some(s) = self.projets.drawing.as_mut().filter(|_| ok) {
            s.preview = None;
        }
    }

    fn drawing_steps(&self) -> Option<(usize, usize)> {
        self.projets.drawing.as_ref()?.work.as_ref().map(|w| (w.drawing.cursor, w.drawing.edits.len()))
    }

    pub fn undo_drawing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_drawing();
        if let Some((at, _)) = self.drawing_steps().filter(|s| s.0 > 0) {
            self.seek_drawing(at - 1, "", window, cx);
        }
    }

    pub fn redo_drawing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_drawing();
        if let Some((at, _)) = self.drawing_steps().filter(|s| s.0 < s.1) {
            self.seek_drawing(at + 1, "", window, cx);
        }
    }

    // Calques.

    pub fn add_drawing_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(n) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()).map(|w| w.scene.layers.len() + 1) else { return };
        let layer = Layer::new(&asterelle_studios::levels::fresh_id(), &format!("Calque {n}"), drawing::GROUP);
        let id = layer.id.clone();
        if self.commit_drawing(move |d| Ok(d.push(layer.edit())?), "Calque ajouté", window, cx)
            && let Some(s) = self.projets.drawing.as_mut()
        {
            s.layer = Some(id);
        }
    }

    /// Change les réglages d’un calque ; rien n’est écrit s’ils restent les mêmes.
    pub fn change_drawing_layer(&mut self, id: &str, change: impl FnOnce(&mut Layer), window: &mut Window, cx: &mut Context<Self>) {
        let Some(old) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()?.scene.layers.iter().find(|l| l.id == id).cloned()) else { return };
        let mut layer = old.clone();
        change(&mut layer);
        if layer.edit() != old.edit() {
            self.commit_drawing(move |d| Ok(d.push(layer.edit())?), "", window, cx);
        }
    }

    pub fn toggle_drawing_layer(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change_drawing_layer(id, |l| l.visible = !l.visible, window, cx);
    }

    pub(crate) fn toggle_drawing_group(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut g) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()?.scene.groups.iter().find(|g| g.id == id).cloned()) else { return };
        g.visible = !g.visible;
        self.commit_drawing(move |d| Ok(d.push(g.edit())?), "", window, cx);
    }

    /// Monte (`1`) ou descend (`-1`) le calque actif, ou le retire (`0`).
    pub fn shift_drawing_layer(&mut self, delta: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.projets.drawing.as_ref().and_then(|s| s.active()).map(|l| l.id.clone()) else { return };
        let edit = if delta == 0 { json!({ "type": "remove", "id": id }) } else { json!({ "type": "order", "id": id, "delta": delta }) };
        self.commit_drawing(move |d| Ok(d.push(edit)?), if delta == 0 { "Calque retiré" } else { "" }, window, cx);
    }

    // Sélection.

    /// Garde un contour avec la toile ; trop petit, il est oublié comme dans la 0.8.2.
    pub fn select_drawing_area(&mut self, points: Vec<[f64; 2]>, window: &mut Window, cx: &mut Context<Self>) {
        if points.len() < 3 || raster::frame(&points).is_none_or(|f| f[2] < 4 || f[3] < 4) {
            return;
        }
        self.commit_drawing(
            move |d| {
                d.selection = Some(points);
                Ok(())
            },
            "Sélection conservée avec la toile",
            window,
            cx,
        );
    }

    pub fn clear_drawing_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            s.mesh_on = false;
        }
        self.commit_drawing(
            |d| {
                d.selection = None;
                Ok(())
            },
            "",
            window,
            cx,
        );
    }

    /// Copie la sélection en miroir sur un calque à elle (`horizontal` retourne gauche et droite).
    pub fn mirror_selection(&mut self, horizontal: bool, window: &mut Window, cx: &mut Context<Self>) {
        let id = asterelle_studios::levels::fresh_id();
        let made = self.projets.drawing.as_ref().and_then(|s| {
            let (w, active) = (s.work.as_ref()?, s.active()?);
            let mut art = s.art.borrow_mut();
            art.sync(&w.scene, w.rev);
            let copy = raster::mirror(art.rasters().layer(&active.id)?, w.drawing.selection.as_ref()?, horizontal, &id)?;
            Some((Layer::new(&id, "Copie miroir", &active.group), copy))
        });
        let Some((layer, copy)) = made else { return };
        let done = self.commit_drawing(
            move |d| {
                d.push(layer.edit())?;
                Ok(d.push(copy)?)
            },
            "Copie miroir créée sur un calque distinct",
            window,
            cx,
        );
        if let Some(s) = self.projets.drawing.as_mut().filter(|_| done) {
            s.layer = Some(id);
        }
    }

    /// Étire la sélection autour du centre du maillage.
    pub fn apply_drawing_mesh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let layer = match self.drawable_layer(false) {
            Ok(l) => l,
            Err(e) => return self.drawing_problem(e, cx),
        };
        let Some(s) = self.projets.drawing.as_mut() else { return };
        let Some(path) = s.work.as_ref().and_then(|w| w.drawing.selection.clone()) else { return };
        s.mesh_on = false;
        let edit = json!({ "type": "warp", "id": layer.id, "path": path.iter().map(|p| json!([drawing::num(p[0]), drawing::num(p[1])])).collect::<Vec<_>>(),
            "x": drawing::num(s.mesh.0 / 100.), "y": drawing::num(s.mesh.1 / 100.) });
        self.commit_drawing(move |d| Ok(d.push(edit)?), "Maillage appliqué à la sélection", window, cx);
    }

    // Fiches et exports.

    pub fn open_drawing_form(&mut self, op: &'static str, file: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.load_drawing();
        let Some(s) = self.projets.drawing.as_ref() else { return };
        let Some(w) = &s.work else { return };
        let boards = Project::from_path(&s.project).map(|p| self.project_drawings(&p)).unwrap_or_default();
        let kind = fiches::form(op, &w.drawing, s.active(), file, &boards, &w.path);
        self.open_form(kind, window, cx);
    }

    /// Enregistre la fiche envoyée, si la toile n’a pas changé depuis son ouverture.
    pub(crate) fn save_drawing_outcome(&mut self, base: &Drawing, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) {
        match outcome {
            Outcome::Png(group) => self.export_drawing(group, window, cx),
            Outcome::Canvas { drawing, done, layer } => {
                self.load_drawing();
                let same = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()).is_some_and(|w| w.drawing == *base);
                if !same {
                    return self.drawing_problem("La toile a changé. Rouvre ce formulaire.", cx);
                }
                let ok = self.commit_drawing(
                    move |d| {
                        *d = *drawing;
                        Ok(())
                    },
                    done,
                    window,
                    cx,
                );
                if let Some(s) = self.projets.drawing.as_mut().filter(|_| ok && layer.is_some()) {
                    s.layer = layer;
                }
            }
        }
    }

    /// PNG transparent de la toile, ou d’un de ses groupes.
    pub fn drawing_png(&self, group: Option<&str>) -> Result<(String, Vec<u8>), String> {
        let w = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()).ok_or(UNREADABLE)?;
        let name = match group {
            None => w.title.clone(),
            Some(id) => format!("{} — {}", w.title, w.scene.groups.iter().find(|g| g.id == id).ok_or(fiches::GROUP_GONE)?.name),
        };
        let mut all = raster::Rasters::default();
        all.update(&w.scene);
        let mut out = raster::Raster::new(w.scene.width as usize, w.scene.height as usize);
        let full = out.full();
        all.compose(&w.scene, None, group, full, &mut out);
        Ok((name, out.png(w.drawing.dpi)?))
    }

    fn export_drawing(&mut self, group: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        match self.drawing_png(group.as_deref()) {
            Ok((name, png)) => self.save_drawing_file(&name, "png", png, "PNG exporté", window, cx),
            Err(e) => self.drawing_problem(&e, cx),
        }
    }

    /// Demande où écrire un export, puis l’écrit.
    pub(crate) fn save_drawing_file(&mut self, name: &str, ext: &str, bytes: Vec<u8>, done: &'static str, _: &mut Window, cx: &mut Context<Self>) {
        let name: String = name.chars().map(|c| if c.is_control() || "<>:\"|?*\\/".contains(c) { '-' } else { c }).collect();
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&format!("{name}.{ext}")));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = cx.background_spawn(async move { std::fs::write(&path, bytes) }).await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.drawing_say(done, cx),
                Err(e) => this.drawing_problem(&format!("Le fichier n’a pas pu être écrit : {e}"), cx),
            });
        })
        .detach();
    }

    pub fn open_color_board(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.projets.drawing.as_ref() else { return };
        let Some(w) = &s.work else { return };
        let palette = Palette::new(&w.scene, &hex(s.brush.color), &w.title, cx);
        if let Some(s) = self.projets.drawing.as_mut() {
            s.board = Board::Colors(Box::new(palette));
        }
        cx.notify();
    }
}
