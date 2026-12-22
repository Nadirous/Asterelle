//! Vue Galaxie : caméra, sélection et rendu.
//!
//! Chaque étoile est un quad arrondi GPUI. Le moteur regroupe les quads en appels
//! instanciés, si bien que 10 000 notes et leur poussière passent en quelques appels GPU.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use asterelle_core::{NoteId, Vault};
use asterelle_ui::theme::{ActiveTheme, Theme, font, motion};
use gpui::{
    Task, App, BorderStyle, Bounds, Context, Corners, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PathBuilder, Pixels, Point, Render, RenderImage, ScrollEvent, SharedString, Styled,
    TextAlign, TextRun, Window, canvas, div, fill, outline, point, px, size,
};

use crate::bake;
use crate::graph::{GraphInput, network_layout};
use crate::model::{GalaxyModel, Projection, Seeded, hub_angles, orbit_point};

pub enum GalaxyEvent {
    Selected(Option<NoteId>),
    Open(NoteId),
    /// Projection choisie au clavier (touches 1 à 4).
    Projection(Projection),
    /// Touche C : masquer ou montrer les panneaux autour de la carte.
    Cinema,
}

/// Durée de « rejouer » (G) : les étoiles apparaissent dans l’ordre du coffre (5,4 s en 0.8.3).
pub const REPLAY: Duration = Duration::from_millis(5400);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Camera {
    pub const HOME: Camera = Camera { x: 0.0, y: 0.0, zoom: 1.0 };

    /// Pixels par unité de monde pour une vue donnée.
    pub fn scale(&self, view: gpui::Size<Pixels>, extent: f32) -> f32 {
        let (w, h) = (f32::from(view.width), f32::from(view.height));
        (w * 0.84).min(h * 1.55) / (2.0 * extent) * self.zoom
    }

    /// Position écran d’un point du monde (projection plane : z ne sert qu’au tri).
    pub fn project(&self, p: [f32; 3], center: Point<Pixels>, scale: f32) -> Point<Pixels> {
        point(center.x + px((p[0] - self.x) * scale), center.y - px((p[1] - self.y) * scale))
    }

    fn lerp(a: Camera, b: Camera, t: f32) -> Camera {
        let l = |x: f32, y: f32| x + (y - x) * t;
        Camera { x: l(a.x, b.x), y: l(a.y, b.y), zoom: l(a.zoom, b.zoom) }
    }
}

/// Étoile la plus proche du pointeur, à moins de `radius` pixels.
pub fn pick(screen: &[Point<Pixels>], at: Point<Pixels>, radius: f32) -> Option<u32> {
    let mut best = None;
    let mut dist = radius * radius;
    for (i, s) in screen.iter().enumerate() {
        let dx = f32::from(s.x - at.x);
        let dy = f32::from(s.y - at.y);
        let d = dx * dx + dy * dy;
        if d < dist {
            dist = d;
            best = Some(i as u32);
        }
    }
    best
}

/// Zoom minimal quand on choisit une étoile : assez près pour lire les titres voisins,
/// assez loin pour garder les constellations autour.
pub const SELECT_ZOOM: f32 = 1.6;

struct Flight {
    from: Camera,
    to: Camera,
    start: Instant,
}

/// Passage d’une projection à l’autre : chaque étoile glisse de sa place à la nouvelle.
struct Morph {
    from: Arc<Vec<[f32; 3]>>,
    start: Instant,
}

/// Durée d’un changement de projection.
pub const MORPH: Duration = Duration::from_millis(620);

/// Étoile du ciel lointain, peinte en point quand la galaxie et ses voiles sont repliés.
#[derive(Clone, Copy)]
struct Ambient {
    pos: [f32; 2],
    size: f32,
    tint: u32,
    alpha: f32,
}

/// `smooth()` de la 0.8.3.
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

struct Drag {
    start: Point<Pixels>,
    camera: Camera,
    moved: bool,
}

pub struct Galaxy {
    model: Arc<GalaxyModel>,
    titles: Arc<Vec<SharedString>>,
    nebula: Option<Layers>,
    nebula_task: Option<Task<()>>,
    camera: Camera,
    flight: Option<Flight>,
    hover: Option<u32>,
    selected: Option<u32>,
    drag: Option<Drag>,
    /// Positions écran des étoiles de notes au dernier dessin, pour la souris.
    screen: Vec<Point<Pixels>>,
    last_scale: f32,
    focus_handle: FocusHandle,
    pub reduced_motion: bool,
    /// Durée CPU du dernier dessin de la galaxie, en millisecondes.
    pub last_paint_ms: f32,
    /// Au-delà de ce nombre de liens, seuls ceux de l’étoile choisie sont tracés.
    pub edge_limit: usize,
    /// Largeur occupée à gauche par des panneaux : la carte se centre dans le reste.
    pub inset_left: f32,
    projection: Projection,
    /// Positions cibles des étoiles de notes dans la projection en cours.
    positions: Arc<Vec<[f32; 3]>>,
    morph: Option<Morph>,
    graph: Arc<GraphInput>,
    network: Option<Arc<Vec<[f32; 3]>>>,
    network_task: Option<Task<()>>,
    /// Voisins de chaque étoile de note (liens dans les deux sens).
    adjacency: Arc<Vec<Vec<u32>>>,
    /// Notes retenues par le filtre, par indice d’étoile.
    mask: Option<Arc<Vec<bool>>>,
    /// Distance à l’étoile choisie (0, 1 ou 2 liens) quand le voisinage est mis en avant.
    highlight: Option<Arc<HashMap<u32, u32>>>,
    ambient: Arc<Vec<Ambient>>,
    /// Touche T : tous les titres, quel que soit le zoom.
    pub all_titles: bool,
    replay: Option<Instant>,
}

impl EventEmitter<GalaxyEvent> for Galaxy {}

impl Focusable for Galaxy {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Galaxy {
    pub fn new(vault: &Vault, dust: usize, cx: &mut Context<Self>) -> Self {
        let model = Arc::new(GalaxyModel::build(vault, dust));
        let titles = Arc::new(vault.notes().iter().map(|n| SharedString::from(n.title.clone())).collect());
        let positions = Arc::new(model.stars[..model.note_count].iter().map(|s| s.pos).collect());
        let mut adjacency = vec![Vec::new(); model.note_count];
        for &(a, b) in &model.edges {
            if a != b {
                adjacency[a as usize].push(b);
                adjacency[b as usize].push(a);
            }
        }
        for list in &mut adjacency {
            list.sort_unstable();
            list.dedup();
        }
        let graph = Arc::new(GraphInput::from_vault(vault, |id| vault.note(id).folder.clone()));
        let ambient = Arc::new(ambient_sky(&model));
        Self {
            model,
            titles,
            nebula: None,
            nebula_task: None,
            camera: Camera::HOME,
            flight: None,
            hover: None,
            selected: None,
            drag: None,
            screen: Vec::new(),
            last_scale: 1.0,
            focus_handle: cx.focus_handle().tab_stop(true),
            reduced_motion: false,
            last_paint_ms: 0.0,
            edge_limit: 4000,
            inset_left: 0.0,
            projection: Projection::Galaxie,
            positions,
            morph: None,
            graph,
            network: None,
            network_task: None,
            adjacency: Arc::new(adjacency),
            mask: None,
            highlight: None,
            ambient,
            all_titles: false,
            replay: None,
        }
    }

    /// Touche G : les étoiles réapparaissent une à une.
    pub fn replay(&mut self, cx: &mut Context<Self>) {
        self.replay = (!self.reduced_motion).then(Instant::now);
        cx.notify();
    }

    /// Part des étoiles visibles pendant « rejouer » (1 hors rejouer).
    fn replay_progress(&self) -> f32 {
        self.replay.map_or(1.0, |t| (t.elapsed().as_secs_f32() / REPLAY.as_secs_f32()).min(1.0))
    }

    /// Touche F : centrer sur l’étoile choisie (ou toute la carte).
    pub fn center(&mut self, cx: &mut Context<Self>) {
        let to = match self.selected {
            Some(s) => {
                let p = self.positions[s as usize];
                Camera { x: p[0], y: p[1], zoom: self.camera().zoom.max(SELECT_ZOOM) }
            }
            None => Camera::HOME,
        };
        self.fly_to(to);
        cx.notify();
    }

    /// Flèches : passe à l’étoile la plus proche dans cette direction (d’abord parmi les voisines).
    pub fn step_selection(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        if self.screen.is_empty() {
            return;
        }
        let Some(from) = self.selected else {
            // Sans étoile choisie : la plus proche du centre de l’écran.
            let n = self.screen.len() as f32;
            let (mx, my) = self.screen.iter().fold((0.0, 0.0), |a, p| (a.0 + f32::from(p.x) / n, a.1 + f32::from(p.y) / n));
            let first = pick(&self.screen, point(px(mx), px(my)), f32::MAX);
            let note = first.and_then(|i| self.model.stars[i as usize].note);
            self.select_note(note, cx);
            return;
        };
        let origin = self.screen[from as usize];
        let best = |candidates: &mut dyn Iterator<Item = u32>| {
            candidates
                .filter(|&i| i != from && self.mask.as_ref().is_none_or(|m| m[i as usize]))
                .filter_map(|i| {
                    let p = self.screen[i as usize];
                    let (vx, vy) = (f32::from(p.x - origin.x), f32::from(p.y - origin.y));
                    let d = vx.hypot(vy).max(0.001);
                    let cos = (vx * dx + vy * dy) / d;
                    // Un cône de 120° ; plus l’étoile est dans l’axe, plus elle compte proche.
                    (cos > 0.5).then_some((i, d / cos))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        let neighbours = self.adjacency[from as usize].clone();
        let next = best(&mut neighbours.into_iter()).or_else(|| best(&mut (0..self.model.note_count as u32)));
        if let Some(i) = next {
            let note = self.model.stars[i as usize].note;
            self.select_note(note, cx);
        }
    }

    pub fn projection(&self) -> Projection {
        self.projection
    }

    /// Vrai quand la disposition Réseau est calculée (elle l’est en arrière-plan).
    pub fn network_ready(&self) -> bool {
        self.network.is_some()
    }

    /// Positions cibles des étoiles de notes dans la projection en cours.
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }

    fn target(&self, projection: Projection) -> Option<Arc<Vec<[f32; 3]>>> {
        let m = &self.model;
        match projection {
            Projection::Galaxie => Some(Arc::new(m.stars[..m.note_count].iter().map(|s| s.pos).collect())),
            Projection::Univers => Some(Arc::new(m.universe.clone())),
            Projection::Cerveau => Some(Arc::new(m.brain.clone())),
            Projection::Reseau => self.network.clone(),
        }
    }

    /// Change de projection ; les étoiles glissent vers leur nouvelle place.
    pub fn set_projection(&mut self, projection: Projection, cx: &mut Context<Self>) {
        if projection == self.projection {
            return;
        }
        self.projection = projection;
        self.update_highlight();
        if projection == Projection::Reseau && self.network.is_none() {
            if self.network_task.is_none() {
                let (graph, model) = (self.graph.clone(), self.model.clone());
                let job = cx.background_executor().spawn(async move {
                    let flat = network_layout(&graph, &mut HashMap::new());
                    // Indices de notes vers indices d’étoiles.
                    let mut out = vec![[0.0f32; 3]; model.note_count];
                    for (note, p) in flat.iter().enumerate() {
                        out[model.star_of[note] as usize] = [p[0], p[1], 0.0];
                    }
                    out
                });
                self.network_task = Some(cx.spawn(async move |this, cx| {
                    let layout = job.await;
                    let _ = this.update(cx, |this, cx| {
                        this.network = Some(Arc::new(layout));
                        this.network_task = None;
                        if this.projection == Projection::Reseau {
                            this.morph_to(Projection::Reseau);
                        }
                        cx.notify();
                    });
                }));
            }
        } else {
            self.morph_to(projection);
        }
        self.fly_to(Camera::HOME);
        cx.notify();
    }

    fn morph_to(&mut self, projection: Projection) {
        let Some(to) = self.target(projection) else { return };
        let from = Arc::new(self.current_positions());
        self.positions = to;
        self.morph = (!self.reduced_motion).then(|| Morph { from, start: Instant::now() });
    }

    /// Positions affichées à cet instant (pendant un changement de projection, entre deux places).
    fn current_positions(&self) -> Vec<[f32; 3]> {
        match &self.morph {
            Some(m) => {
                let t = smooth((m.start.elapsed().as_secs_f32() / MORPH.as_secs_f32()).min(1.0));
                m.from.iter().zip(self.positions.iter()).map(|(a, b)| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)).collect()
            }
            None => self.positions.to_vec(),
        }
    }

    /// Filtre de l’Atlas : notes retenues, par identifiant de note. `None` montre tout.
    pub fn set_filter(&mut self, matches: Option<&[bool]>, cx: &mut Context<Self>) {
        self.mask = matches.map(|m| {
            let mut by_star = vec![true; self.model.note_count];
            for (note, keep) in m.iter().enumerate() {
                if let Some(star) = self.model.star_of.get(note) {
                    by_star[*star as usize] = *keep;
                }
            }
            Arc::new(by_star)
        });
        cx.notify();
    }

    /// Nombre de notes retenues par le filtre.
    pub fn filtered_count(&self) -> usize {
        self.mask.as_ref().map_or(self.model.note_count, |m| m.iter().filter(|k| **k).count())
    }

    /// Hors Galaxie, l’étoile choisie éclaire ses voisins à un et deux liens.
    fn update_highlight(&mut self) {
        self.highlight = match self.selected {
            Some(origin) if self.projection != Projection::Galaxie => {
                let mut distance = HashMap::from([(origin, 0u32)]);
                let mut frontier = vec![origin];
                for level in 1..=2 {
                    let mut next = Vec::new();
                    for s in frontier {
                        for &o in &self.adjacency[s as usize] {
                            if let std::collections::hash_map::Entry::Vacant(e) = distance.entry(o) {
                                e.insert(level);
                                next.push(o);
                            }
                        }
                    }
                    frontier = next;
                }
                Some(Arc::new(distance))
            }
            _ => None,
        };
    }

    /// Voisins mis en avant de l’étoile choisie, avec leur distance.
    pub fn neighbourhood(&self) -> Vec<(NoteId, u32)> {
        let mut out: Vec<(NoteId, u32)> = self
            .highlight
            .iter()
            .flat_map(|h| h.iter())
            .filter_map(|(s, d)| self.model.stars[*s as usize].note.map(|n| (n, *d)))
            .collect();
        out.sort_by_key(|(n, d)| (*d, n.0));
        out
    }

    pub fn model(&self) -> &GalaxyModel {
        &self.model
    }

    pub fn camera(&self) -> Camera {
        self.flight.as_ref().map_or(self.camera, |f| f.to)
    }

    pub fn selected_note(&self) -> Option<NoteId> {
        self.selected.and_then(|s| self.model.stars[s as usize].note)
    }

    /// Choisit l’étoile d’une note et y amène la caméra.
    pub fn select_note(&mut self, note: Option<NoteId>, cx: &mut Context<Self>) {
        self.selected = note.map(|n| self.model.star_of[n.0]);
        self.update_highlight();
        if let Some(s) = self.selected {
            let p = self.positions[s as usize];
            self.fly_to(Camera { x: p[0], y: p[1], zoom: self.camera.zoom.max(SELECT_ZOOM) });
        }
        cx.emit(GalaxyEvent::Selected(note));
        cx.notify();
    }

    pub fn reset_camera(&mut self, cx: &mut Context<Self>) {
        self.fly_to(Camera::HOME);
        cx.notify();
    }

    fn fly_to(&mut self, to: Camera) {
        if self.reduced_motion {
            self.camera = to;
            self.flight = None;
        } else {
            self.flight = Some(Flight { from: self.camera, to, start: Instant::now() });
        }
    }

    /// Avance le vol de caméra et le changement de projection ; vrai tant qu’il reste des images à dessiner.
    fn step_flight(&mut self) -> bool {
        let mut morphing = self.morph.as_ref().is_some_and(|m| m.start.elapsed() < MORPH);
        if !morphing {
            self.morph = None;
        }
        if self.replay.is_some_and(|t| t.elapsed() >= REPLAY) {
            self.replay = None;
        }
        morphing |= self.replay.is_some();
        let Some(f) = &self.flight else { return morphing };
        let t = (f.start.elapsed().as_secs_f32() / motion::ENTER.as_secs_f32()).min(1.0);
        self.camera = Camera::lerp(f.from, f.to, motion::ease(t));
        if t >= 1.0 {
            self.flight = None;
        }
        true
    }

    pub fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        let mut to = self.camera();
        to.zoom = (to.zoom * factor).clamp(0.5, 12.0);
        self.flight = None;
        self.camera = to;
        cx.notify();
    }

    fn on_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        self.drag = Some(Drag { start: e.position, camera: self.camera, moved: false });
        if e.click_count == 2
            && let Some(n) = self.hover.and_then(|h| self.model.stars[h as usize].note)
        {
            cx.emit(GalaxyEvent::Open(n));
        }
    }

    fn on_move(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.as_mut()
            && e.pressed_button == Some(MouseButton::Left)
        {
            let d = e.position - drag.start;
            if f32::from(d.x).abs() + f32::from(d.y).abs() > 3.0 {
                drag.moved = true;
            }
            if drag.moved {
                let k = 1.0 / self.last_scale.max(0.0001);
                self.camera = Camera {
                    x: drag.camera.x - f32::from(d.x) * k,
                    y: drag.camera.y + f32::from(d.y) * k,
                    zoom: drag.camera.zoom,
                };
                self.flight = None;
                cx.notify();
                return;
            }
        }
        let hover = pick(&self.screen, e.position, 14.0);
        if hover != self.hover {
            self.hover = hover;
            cx.notify();
        }
    }

    fn on_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.take()
            && !drag.moved
        {
            let note = self.hover.and_then(|h| self.model.stars[h as usize].note);
            self.select_note(note, cx);
        }
    }

    fn on_scroll(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let dy = f32::from(e.delta.pixel_delta(px(20.)).y);
        self.zoom_by(1.0 + dy * 0.0025, cx);
    }

    fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if m.control || m.alt || m.platform {
            return;
        }
        match e.keystroke.key.as_str() {
            "escape" if self.selected.is_some() => self.select_note(None, cx),
            "escape" => self.reset_camera(cx),
            "enter" => {
                if let Some(n) = self.selected_note() {
                    cx.emit(GalaxyEvent::Open(n));
                }
            }
            "+" | "=" => self.zoom_by(1.25, cx),
            "-" => self.zoom_by(0.8, cx),
            "0" => self.reset_camera(cx),
            "t" => {
                self.all_titles = !self.all_titles;
                cx.notify();
            }
            "f" => self.center(cx),
            "g" => self.replay(cx),
            "c" => cx.emit(GalaxyEvent::Cinema),
            "left" => self.step_selection(-1.0, 0.0, cx),
            "right" => self.step_selection(1.0, 0.0, cx),
            "up" => self.step_selection(0.0, -1.0, cx),
            "down" => self.step_selection(0.0, 1.0, cx),
            key @ ("1" | "2" | "3" | "4") => {
                let p = Projection::ALL[key.parse::<usize>().unwrap_or(1) - 1];
                self.set_projection(p, cx);
                cx.emit(GalaxyEvent::Projection(p));
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// Au-delà de ce nombre de notes, les étoiles sont cuites dans une texture et seules celles
/// visibles de près redeviennent des sprites.
pub const BAKE_ABOVE: usize = 600;
/// Nombre maximal d’étoiles dessinées une à une.
pub const QUAD_BUDGET: usize = 2_000;
/// Texture de la galaxie : 1,6 de rapport, comme le plan monde.
const TEX: (usize, usize) = (3072, 1920);
/// La texture déborde la galaxie : de près, ses bords ne se voient pas.
const COVER: f32 = 1.5;
/// Densité de référence (pixels de texture par unité) pour la taille des grains.
const REF_PER_UNIT: f32 = 178.0;
/// Taille d’une étoile de note à l’écran, en points par unité de `Star::size`, au zoom 1.
const NOTE_PT: f32 = 1.7;

#[derive(Clone)]
struct Layers {
    /// Voiles, poussière et ciel lointain.
    background: Arc<RenderImage>,
    /// Étoiles des notes des grands coffres.
    stars: Option<Arc<RenderImage>>,
    /// Sprite d’étoile par constellation.
    flares: Arc<Vec<Arc<RenderImage>>>,
}

/// Position dans la texture d’un point du monde.
fn texel(model: &GalaxyModel, p: [f32; 3]) -> (f32, f32) {
    let ext = model.extent * COVER;
    ((p[0] / ext * 0.5 + 0.5) * TEX.0 as f32, (0.5 - p[1] / (ext / 1.6) * 0.5) * TEX.1 as f32)
}

/// Le ciel lointain de la texture (`ambientStars`), en points du monde.
fn ambient_sky(model: &GalaxyModel) -> Vec<Ambient> {
    let ext = model.extent * COVER;
    let mut out = Vec::with_capacity(3 * 380);
    for layer in 0..3 {
        let mut rng = Seeded::new(&format!("Atlas · couche {layer}"));
        let tints = [0xcad8f3, 0xb898e8, 0xe5b3ba];
        for k in 0..380 {
            let (u, v) = (rng.unit(), rng.unit());
            let size = 1.0 + 4.0 * rng.unit().powi(3);
            let brightness = 0.23 + rng.unit() * 0.36;
            let _phase = rng.unit();
            out.push(Ambient {
                pos: [(u - 0.5) * 2.0 * ext, (0.5 - v) * 2.0 * ext / 1.6],
                size: (0.9 + size * 0.35) * (1.0 - 0.12 * layer as f32),
                tint: tints[k % 3],
                alpha: brightness * 0.7,
            });
        }
    }
    out
}

/// Cuisson des textures, sur l’exécuteur d’arrière-plan : le fil d’interface n’attend jamais.
fn nebula(model: &GalaxyModel) -> Layers {
    let per_unit = TEX.0 as f32 / (2.0 * model.extent * COVER);
    let grain = per_unit / REF_PER_UNIT;
    let mut acc = bake::Accum::new(TEX.0, TEX.1, bake::hex(bake::SKY));
    // Ciel lointain : trois couches de 380 étoiles (`ambientStars`).
    for layer in 0..3 {
        let mut rng = Seeded::new(&format!("Atlas · couche {layer}"));
        let tints = [0xcad8f3, 0xb898e8, 0xe5b3ba].map(bake::hex);
        for k in 0..380 {
            let (x, y) = (rng.unit() * TEX.0 as f32, rng.unit() * TEX.1 as f32);
            let size = 1.0 + 4.0 * rng.unit().powi(3);
            let brightness = 0.23 + rng.unit() * 0.36;
            let _phase = rng.unit();
            bake::splat(&mut acc, x, y, size * (1.6 - 0.3 * layer as f32) * grain, tints[k % 3], brightness * 0.7, bake::Kind::Dust);
        }
    }
    // Voiles : un voile violet d’ensemble, puis un par constellation (`veil`).
    let veil = |acc: &mut bake::Accum, tint: u32, center: [f32; 3], radius: f32, salt: f32, alpha: f32| {
        let (cx, cy) = texel(model, center);
        let (w, h) = (radius * 2.7 * per_unit, radius * 1.56 * per_unit);
        bake::veil(acc, bake::hex(tint), [cx - w / 2.0, cy - h / 2.0, w, h], salt, alpha);
    };
    veil(&mut acc, bake::VEIL, [0.0, 0.0, 0.0], 7.4, 8.2, 0.28);
    for (g, group) in model.groups.iter().enumerate() {
        veil(&mut acc, bake::constellation(g), group.center, group.scale * 2.85, g as f32 * 5.2, 0.39);
    }
    // Poussière : des dizaines de milliers de grains additionnés.
    let hues: Vec<[f32; 3]> = (0..model.groups.len().max(1)).map(|g| bake::hex(bake::constellation(g))).collect();
    for s in &model.stars[model.note_count..] {
        let (x, y) = texel(model, s.pos);
        bake::splat(&mut acc, x, y, s.size * 3.2 * grain, hues[s.group as usize % hues.len()], s.brightness, bake::Kind::Dust);
    }
    let background = acc.opaque();
    // Étoiles des grands coffres : un calque transparent, masqué quand on s’approche.
    let stars = (model.note_count > BAKE_ABOVE).then(|| {
        let mut layer = bake::Accum::new(TEX.0, TEX.1, [0.0; 3]);
        let tex_per_pt = per_unit / 92.0;
        for s in &model.stars[..model.note_count] {
            let (x, y) = texel(model, s.pos);
            let size = (s.size * NOTE_PT * tex_per_pt * 0.6).max(2.0);
            bake::splat(&mut layer, x, y, size, hues[s.group as usize % hues.len()], s.brightness, bake::Kind::Note);
        }
        layer.transparent()
    });
    let flares = Arc::new(hues.iter().map(|h| bake::flare(*h, 64)).collect());
    Layers { background, stars, flares }
}

struct Label {
    text: SharedString,
    at: Point<Pixels>,
    size: f32,
    color: Hsla,
    family: &'static str,
    weight: FontWeight,
}

/// Façonne puis peint une ligne de texte ; rend sa largeur.
fn paint_label(label: Label, window: &mut Window, cx: &mut App) -> Pixels {
    let mut f = gpui::font(label.family);
    f.weight = label.weight;
    let run = TextRun { len: label.text.len(), font: f, color: label.color, background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(label.text, px(label.size), &[run], None);
    let width = line.width;
    let _ = line.paint(label.at, px(label.size * 1.4), TextAlign::Left, None, window, cx);
    width
}

fn measure(text: &SharedString, size: f32, family: &'static str, weight: FontWeight, window: &mut Window) -> Pixels {
    let mut f = gpui::font(family);
    f.weight = weight;
    let run = TextRun { len: text.len(), font: f, color: gpui::white(), background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(text.clone(), px(size), &[run], None).width
}

/// Ce que la peinture lit de l’entité : une copie, pour ne pas la tenir pendant le dessin.
struct Frame {
    model: Arc<GalaxyModel>,
    /// Positions des étoiles de notes pour cette image.
    positions: Vec<[f32; 3]>,
    /// Galaxie au repos : voiles, orbite et repères visibles.
    galaxy_look: bool,
    mask: Option<Arc<Vec<bool>>>,
    highlight: Option<Arc<HashMap<u32, u32>>>,
    ambient: Arc<Vec<Ambient>>,
    all_titles: bool,
    /// Pendant « rejouer », nombre d’étoiles déjà apparues.
    shown: usize,
    titles: Arc<Vec<SharedString>>,
    nebula: Option<Layers>,
    camera: Camera,
    hover: Option<u32>,
    selected: Option<u32>,
    edge_limit: usize,
    inset_left: f32,
    theme: Theme,
}

/// Paliers d’opacité des liens : un tracé GPU par couleur et par palier.
const EDGE_LEVELS: [f32; 3] = [0.30, 0.16, 0.08];

fn paint_frame(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> (Vec<Point<Pixels>>, f32) {
    let Frame { model, positions, galaxy_look, mask, highlight, ambient, all_titles: titles_key, shown, titles, nebula, camera, hover, selected, edge_limit, inset_left, theme } = frame;
    let galaxy_look = *galaxy_look;
    // Éclat d’une étoile de note : 0 éteinte (filtre ou hors voisinage), 1 normale, plus pour le voisinage.
    let lit = |i: usize| -> f32 {
        if i >= *shown || mask.as_ref().is_some_and(|m| !m[i]) {
            return 0.0;
        }
        match highlight.as_ref().map(|h| h.get(&(i as u32)).copied()) {
            None => 1.0,
            Some(Some(0)) => 1.8,
            Some(Some(1)) => 1.52,
            Some(Some(_)) => 1.12,
            Some(None) => 0.0,
        }
    };
    let (camera, hover, selected) = (*camera, *hover, *selected);
    // La carte se centre dans la zone libre, à droite des panneaux.
    let inset = px(inset_left.clamp(0.0, f32::from(bounds.size.width) * 0.5));
    let free = Bounds::new(point(bounds.left() + inset, bounds.top()), size(bounds.size.width - inset, bounds.size.height));
    let center = free.center();
    let scale = camera.scale(free.size, model.extent);
    let project = |p: [f32; 3]| camera.project(p, center, scale);
    // « Niveaux de gris » : voiles et étoiles perdent leur teinte, comme `.map-stage` en 0.8.2.
    let grey = theme.is_grey();
    let seen = |c: Hsla| if grey { c.grayscale() } else { c };
    let colors: Vec<Hsla> = (0..model.groups.len().max(1)).map(|g| seen(bake::hsla(bake::constellation(g)))).collect();

    // Voiles et poussière : l’image suit la caméra, le GPU l’étire.
    let ext = model.extent * COVER;
    let image_bounds = Bounds::from_corners(project([-ext, ext / 1.6, 0.0]), project([ext, -ext / 1.6, 0.0]));
    if galaxy_look {
        if let Some(layers) = nebula {
            let _ = window.paint_image(bounds, image_bounds, Corners::default(), layers.background.clone(), 0, grey);
        }
    } else {
        // Hors Galaxie : seul le ciel lointain reste, en points.
        for a in ambient.iter() {
            let p = project([a.pos[0], a.pos[1], 0.0]);
            if bounds.contains(&p) {
                let d = px(a.size);
                window.paint_quad(fill(Bounds::centered_at(p, size(d, d)), seen(bake::hsla(a.tint)).opacity(a.alpha)).corner_radii(d / 2.));
            }
        }
    }

    // Orbite pointillée et ses graduations (`orbit()`), par paliers de lumière.
    let hubs: Vec<Point<Pixels>> = hub_angles(&model.groups).into_iter().map(|a| project(orbit_point(a, 1.0))).collect();
    if galaxy_look {
    let orbit = seen(bake::hsla(bake::ORBIT));
    let mut rings: [PathBuilder; 4] = std::array::from_fn(|_| PathBuilder::stroke(px(1.)));
    const SEGMENTS: usize = 192;
    for i in 0..SEGMENTS {
        let tick = i % 12 == 0;
        let phase = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let light = 0.37 + 0.46 * (0.5 + 0.5 * (phase * 2.0 + 0.75).sin()) + if tick { 0.17 } else { 0.0 };
        let level = ((light - 0.37) / 0.64 * 3.0).round().clamp(0.0, 3.0) as usize;
        let (a, b) = if tick {
            (project(orbit_point(phase, 1.0)), project(orbit_point(phase, 1.012)))
        } else {
            (project(orbit_point(phase, 1.0)), project(orbit_point(phase + 0.53 * std::f32::consts::TAU / SEGMENTS as f32, 1.0)))
        };
        rings[level].move_to(a);
        rings[level].line_to(b);
    }
    for (level, ring) in rings.into_iter().enumerate() {
        if let Ok(path) = ring.build() {
            window.paint_path(path, orbit.opacity(0.59 * (0.37 + 0.21 * level as f32)));
        }
    }

    // Tiges des repères : du repère sur l’orbite au cœur de sa constellation.
    for (g, group) in model.groups.iter().enumerate() {
        let mut stem = PathBuilder::stroke(px(1.));
        stem.move_to(hubs[g]);
        stem.line_to(project(group.center));
        if let Ok(path) = stem.build() {
            window.paint_path(path, colors[g].opacity(0.35));
        }
    }
    }

    let screen: Vec<Point<Pixels>> = positions.iter().map(|p| project(*p)).collect();
    let glow: Vec<f32> = (0..model.note_count).map(lit).collect();

    // Liens (`filaments`) : droits dans une constellation, en arc entre deux, d’autant plus
    // discrets qu’ils sont longs. Ceux de l’étoile choisie passent devant, en accent.
    let draw_all = model.edges.len() <= *edge_limit;
    let groups = model.groups.len().max(1);
    let mut buckets: Vec<PathBuilder> = (0..groups * EDGE_LEVELS.len()).map(|_| PathBuilder::stroke(px(1.))).collect();
    let mut used = vec![false; buckets.len()];
    let mut chosen = PathBuilder::stroke(px(1.5));
    let mut any_chosen = false;
    for &(a, b) in &model.edges {
        let (sa, sb) = (&model.stars[a as usize], &model.stars[b as usize]);
        let arc = galaxy_look && sa.group != sb.group;
        let touches = selected.is_some_and(|s| s == a || s == b);
        if !touches && !draw_all || glow[a as usize] == 0.0 || glow[b as usize] == 0.0 {
            continue;
        }
        let (pa, pb) = (screen[a as usize], screen[b as usize]);
        let builder = if touches {
            any_chosen = true;
            &mut chosen
        } else {
            let (pa, pb) = (positions[a as usize], positions[b as usize]);
            let d = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2)).sqrt();
            let alpha = if arc { 0.066 } else { 0.23 / (1.0 + d * 0.41) };
            let level = EDGE_LEVELS.iter().position(|l| alpha >= l * 0.6).unwrap_or(EDGE_LEVELS.len() - 1);
            let k = sa.group as usize % groups * EDGE_LEVELS.len() + level;
            used[k] = true;
            &mut buckets[k]
        };
        builder.move_to(pa);
        if arc {
            // Arc : la flèche monte de 0,53 fois la longueur, comme en 0.8.3.
            let length = f32::from((pb - pa).x).hypot(f32::from((pb - pa).y));
            for step in 1..=5 {
                let t = step as f32 / 5.0;
                let lift = t * (1.0 - t) * length * 0.53 * 0.5;
                builder.line_to(point(pa.x + (pb.x - pa.x) * t, pa.y + (pb.y - pa.y) * t - px(lift)));
            }
        } else {
            builder.line_to(pb);
        }
    }
    for (k, builder) in buckets.into_iter().enumerate() {
        if used[k] && let Ok(path) = builder.build() {
            window.paint_path(path, colors[k / EDGE_LEVELS.len()].opacity(EDGE_LEVELS[k % EDGE_LEVELS.len()]));
        }
    }
    if any_chosen && let Ok(path) = chosen.build() {
        window.paint_path(path, theme.accent.opacity(0.8));
    }

    // Étoiles des notes : un sprite par étoile pour les petits coffres ; pour les grands,
    // le calque cuit, et des sprites seulement de près, quand peu d’étoiles sont visibles.
    // Le calque cuit ne vaut que pour la Galaxie au repos, sans filtre ni voisinage.
    let plain = galaxy_look && mask.is_none() && highlight.is_none() && *shown >= model.note_count;
    let baked = model.note_count > BAKE_ABOVE && plain;
    let visible: Vec<usize> = (0..model.note_count).filter(|&i| bounds.contains(&screen[i])).collect();
    let bright = visible.iter().filter(|&&i| glow[i] > 0.0).count();
    let as_sprites = if baked { visible.len() <= QUAD_BUDGET } else { bright <= QUAD_BUDGET };
    if let Some(layers) = nebula {
        if baked && !as_sprites && let Some(stars) = layers.stars.clone() {
            let _ = window.paint_image(bounds, image_bounds, Corners::default(), stars, 0, grey);
        }
        let grow = 0.85 + 0.15 * camera.zoom.clamp(1.0, 4.0);
        if !baked || as_sprites {
            for &i in &visible {
                let (s, p) = (&model.stars[i], screen[i]);
                let color = colors[s.group as usize % colors.len()];
                if i >= *shown {
                    continue;
                }
                if glow[i] == 0.0 {
                    // Étoile éteinte : un point discret, pour garder la forme d’ensemble.
                    let d = px(3.5);
                    window.paint_quad(fill(Bounds::centered_at(p, size(d, d)), color.opacity(0.3)).corner_radii(d / 2.));
                } else if as_sprites {
                    let d = px(s.size * NOTE_PT * grow * glow[i].max(1.0).sqrt());
                    let flare = layers.flares[s.group as usize % layers.flares.len()].clone();
                    let _ = window.paint_image(bounds, Bounds::centered_at(p, size(d, d)), Corners::default(), flare, 0, grey);
                } else {
                    let d = px(3.5 + s.size * 0.12);
                    window.paint_quad(fill(Bounds::centered_at(p, size(d, d)), color.opacity(0.9)).corner_radii(d / 2.));
                }
            }
        }
    }
    if let Some(layers) = nebula.as_ref().filter(|_| galaxy_look) {
        // Repères des constellations : une lueur dans un anneau.
        for (g, hub) in hubs.iter().enumerate() {
            let d = px(22.);
            window.paint_quad(
                fill(Bounds::centered_at(*hub, size(d, d)), seen(bake::hsla(bake::SKY)).opacity(0.85))
                    .corner_radii(d / 2.)
                    .border_widths(px(1.))
                    .border_color(colors[g].opacity(0.55)),
            );
            let flare = layers.flares[g % layers.flares.len()].clone();
            let _ = window.paint_image(bounds, Bounds::centered_at(*hub, size(px(20.), px(20.))), Corners::default(), flare, 0, grey);
        }
    }

    // Repères : étoile choisie, puis survolée.
    for (index, color) in [(selected, theme.accent), (hover, gpui::white().opacity(0.55))] {
        if let Some(i) = index {
            let d = px(24.);
            window.paint_quad(outline(Bounds::centered_at(screen[i as usize], size(d, d)), color, BorderStyle::Solid).corner_radii(d / 2.));
        }
    }

    // Étiquettes des constellations : en Galaxie près de leur repère, tournées vers le centre ;
    // ailleurs au-dessus de leur amas.
    let ink = seen(gpui::rgb(0xf3e9f0).into());
    let muted: Hsla = seen(gpui::rgb(0xb7a6b6).into());
    // Par amas : somme des x, haut, nombre d’étoiles, nombre d’étoiles allumées.
    let mut clouds = vec![(0.0f32, f32::INFINITY, 0usize, 0usize); model.groups.len()];
    for (i, s) in model.stars[..model.note_count].iter().enumerate() {
        let c = &mut clouds[s.group as usize];
        c.0 += f32::from(screen[i].x);
        c.1 = c.1.min(f32::from(screen[i].y));
        c.2 += 1;
        c.3 += usize::from(glow[i] > 0.0);
    }
    for (g, group) in model.groups.iter().enumerate() {
        // Un amas que le filtre éteint entièrement perd son étiquette.
        if !galaxy_look && (clouds[g].2 == 0 || mask.is_some() && clouds[g].3 == 0) {
            continue;
        }
        let name: SharedString = group.name.clone().into();
        let meta: SharedString = format!("{} notes", group.count).into();
        let name_w = measure(&name, 12., font::UI, FontWeight::SEMIBOLD, window);
        let meta_w = measure(&meta, 10.5, font::MONO, FontWeight::NORMAL, window);
        let w = name_w.max(meta_w + px(10.)) + px(20.);
        let h = px(38.);
        let (x, y) = if galaxy_look {
            let toward_right = hubs[g].x < center.x;
            (if toward_right { hubs[g].x + px(18.) } else { hubs[g].x - px(18.) - w }, hubs[g].y - h / 2.)
        } else {
            let (sum, top, n, _) = clouds[g];
            let x = (px(sum / n as f32) - w / 2.).clamp(free.left() + px(8.), free.right() - w - px(8.));
            (x, (px(top) - h - px(14.)).max(bounds.top() + px(8.)))
        };
        let chip = Bounds::new(point(x, y), size(w, h));
        window.paint_quad(
            fill(chip, seen(bake::hsla(bake::SKY)).opacity(0.78))
                .corner_radii(px(8.))
                .border_widths(px(1.))
                .border_color(gpui::white().opacity(0.10)),
        );
        paint_label(Label { text: name, at: point(x + px(10.), chip.top() + px(4.)), size: 12., color: ink, family: font::UI, weight: FontWeight::SEMIBOLD }, window, cx);
        let dot = px(5.);
        window.paint_quad(fill(Bounds::centered_at(point(x + px(12.5), chip.top() + px(27.)), size(dot, dot)), colors[g]).corner_radii(dot / 2.));
        paint_label(Label { text: meta, at: point(x + px(20.), chip.top() + px(19.5)), size: 10.5, color: muted, family: font::MONO, weight: FontWeight::NORMAL }, window, cx);
    }

    // Titres : l’étoile survolée ou choisie, et tous les titres quand on s’approche assez.
    let all_titles = *titles_key || model.note_count <= 80 && camera.zoom >= 2.2;
    let near = highlight.as_ref().filter(|h| h.len() <= 24);
    // Par priorité : choisie, survolée, voisins directs, puis les autres ; un titre qui en
    // chevaucherait un déjà posé est omis.
    let mut wanted: Vec<(u8, usize)> = Vec::new();
    for (i, s) in model.stars[..model.note_count].iter().enumerate() {
        if s.note.is_none() || !bounds.contains(&screen[i]) {
            continue;
        }
        let rank = if Some(i as u32) == selected {
            0
        } else if Some(i as u32) == hover {
            1
        } else if glow[i] > 0.0 && near.is_some_and(|h| h.get(&(i as u32)) == Some(&1)) {
            2
        } else if all_titles && glow[i] > 0.0 {
            3
        } else {
            continue;
        };
        wanted.push((rank, i));
    }
    wanted.sort();
    let mut placed: Vec<Bounds<Pixels>> = Vec::new();
    for (rank, i) in wanted {
        let Some(n) = model.stars[i].note else { continue };
        let text = titles[n.0].clone();
        let w = measure(&text, 12., font::UI, FontWeight::MEDIUM, window);
        let at = point(screen[i].x + px(14.), screen[i].y - px(9.));
        let rect = Bounds::new(at, size(w, px(17.)));
        if rank > 1 && placed.iter().any(|r| r.intersects(&rect)) {
            continue;
        }
        placed.push(rect);
        let color = if rank <= 1 { ink } else { muted };
        paint_label(Label { text, at, size: 12., color, family: font::UI, weight: FontWeight::MEDIUM }, window, cx);
    }
    (screen, scale)
}

impl Render for Galaxy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.step_flight() {
            window.request_animation_frame();
        }
        let theme = cx.theme().clone();
        if self.nebula.is_none() && self.nebula_task.is_none() {
            let model = self.model.clone();
            let job = cx.background_executor().spawn(async move { nebula(&model) });
            self.nebula_task = Some(cx.spawn(async move |this, cx| {
                let layers = job.await;
                let _ = this.update(cx, |this, cx| {
                    this.nebula = Some(layers);
                    this.nebula_task = None;
                    cx.notify();
                });
            }));
        }
        let nebula = self.nebula.clone();
        let frame = Frame {
            positions: self.current_positions(),
            galaxy_look: self.projection == Projection::Galaxie && self.morph.is_none(),
            mask: self.mask.clone(),
            highlight: self.highlight.clone(),
            ambient: self.ambient.clone(),
            all_titles: self.all_titles,
            shown: (self.model.note_count as f32 * self.replay_progress()).ceil() as usize,
            model: self.model.clone(),
            titles: self.titles.clone(),
            nebula,
            camera: self.camera,
            hover: self.hover,
            selected: self.selected,
            edge_limit: self.edge_limit,
            inset_left: self.inset_left,
            theme: theme.clone(),
        };
        let this = cx.entity();
        div()
            .id("atlas-galaxie")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(if theme.is_grey() { bake::hsla(bake::SKY).grayscale() } else { bake::hsla(bake::SKY) })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_down))
            .on_mouse_move(cx.listener(Self::on_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_up))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_key_down(cx.listener(Self::on_key))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        let started = Instant::now();
                        let (screen, scale) = paint_frame(&frame, bounds, window, cx);
                        let ms = started.elapsed().as_secs_f32() * 1000.0;
                        this.update(cx, |galaxy, _| {
                            galaxy.screen = screen;
                            galaxy.last_scale = scale;
                            galaxy.last_paint_ms = ms;
                        });
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asterelle_core::demo;
    use gpui::{AppContext as _, TestAppContext};

    #[test]
    fn projection_centres_the_camera_and_flips_y() {
        let cam = Camera { x: 1.0, y: 2.0, zoom: 1.0 };
        let c = point(px(500.), px(300.));
        assert_eq!(cam.project([1.0, 2.0, 0.0], c, 40.0), c);
        let up = cam.project([1.0, 3.0, 0.0], c, 40.0);
        assert_eq!(up, point(px(500.), px(260.)));
    }

    #[test]
    fn pick_finds_the_nearest_star_within_reach() {
        let screen = [point(px(10.), px(10.)), point(px(30.), px(10.))];
        assert_eq!(pick(&screen, point(px(27.), px(12.)), 14.0), Some(1));
        assert_eq!(pick(&screen, point(px(200.), px(200.)), 14.0), None);
    }

    #[gpui::test]
    fn projections_morph_and_reseau_is_computed_in_the_background(cx: &mut TestAppContext) {
        let vault = demo::vault();
        let galaxy = cx.new(|cx| Galaxy::new(&vault, 0, cx));
        galaxy.update(cx, |g, cx| {
            g.reduced_motion = true;
            g.set_projection(Projection::Cerveau, cx);
        });
        galaxy.read_with(cx, |g, _| {
            assert_eq!(g.projection(), Projection::Cerveau);
            assert_eq!(g.positions(), g.model().brain.as_slice());
        });
        galaxy.update(cx, |g, cx| g.set_projection(Projection::Reseau, cx));
        // Tant que le calcul tourne, les étoiles restent où elles sont.
        galaxy.read_with(cx, |g, _| assert_eq!(g.positions(), g.model().brain.as_slice()));
        cx.run_until_parked();
        galaxy.read_with(cx, |g, _| {
            assert!(g.network_ready());
            assert!(g.positions().iter().all(|p| p[2] == 0.0));
            assert_ne!(g.positions(), g.model().brain.as_slice());
        });
        // Retour à la Galaxie : chaque étoile retrouve sa place d’origine.
        galaxy.update(cx, |g, cx| g.set_projection(Projection::Galaxie, cx));
        galaxy.read_with(cx, |g, _| {
            let home: Vec<[f32; 3]> = g.model().stars.iter().map(|s| s.pos).collect();
            assert_eq!(g.positions(), home.as_slice());
        });
    }

    #[gpui::test]
    fn filter_and_neighbourhood_dim_the_other_stars(cx: &mut TestAppContext) {
        let vault = demo::vault();
        let galaxy = cx.new(|cx| Galaxy::new(&vault, 0, cx));
        let keep: Vec<bool> = (0..vault.len()).map(|i| i % 3 == 0).collect();
        galaxy.update(cx, |g, cx| g.set_filter(Some(&keep), cx));
        galaxy.read_with(cx, |g, _| assert_eq!(g.filtered_count(), 16));
        galaxy.update(cx, |g, cx| {
            g.set_filter(None, cx);
            g.select_note(Some(NoteId(0)), cx);
        });
        // En Galaxie, pas de mise en avant du voisinage (rendu de la 0.8.2).
        galaxy.read_with(cx, |g, _| assert!(g.neighbourhood().is_empty()));
        galaxy.update(cx, |g, cx| g.set_projection(Projection::Univers, cx));
        galaxy.read_with(cx, |g, _| {
            let near = g.neighbourhood();
            assert_eq!(near[0], (NoteId(0), 0));
            let direct: std::collections::HashSet<NoteId> = vault.links(NoteId(0)).iter().chain(vault.backlinks(NoteId(0))).copied().collect();
            let ones: std::collections::HashSet<NoteId> = near.iter().filter(|(_, d)| *d == 1).map(|(n, _)| *n).collect();
            assert_eq!(ones, direct);
            assert!(near.iter().any(|(_, d)| *d == 2));
        });
    }

    #[gpui::test]
    fn keyboard_titles_centre_replay_and_arrows(cx: &mut TestAppContext) {
        let vault = demo::vault();
        cx.update(|cx| cx.set_global(asterelle_ui::theme::Theme::nuit()));
        let (galaxy, cx) = cx.add_window_view(|_, cx| {
            let mut g = Galaxy::new(&vault, 0, cx);
            g.reduced_motion = true;
            g
        });
        galaxy.update_in(cx, |g, w, cx| w.focus(&g.focus_handle, cx));
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.simulate_keystrokes("t");
        assert!(galaxy.read_with(cx, |g, _| g.all_titles));
        // Ctrl+T ne touche pas aux titres.
        cx.simulate_keystrokes("ctrl-t");
        assert!(galaxy.read_with(cx, |g, _| g.all_titles));
        // Flèche sans étoile choisie : celle du milieu ; puis la flèche droite va plus à droite.
        cx.simulate_keystrokes("right");
        let first = galaxy.read_with(cx, |g, _| g.selected_note()).expect("une étoile choisie");
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.simulate_keystrokes("right");
        let second = galaxy.read_with(cx, |g, _| g.selected_note()).unwrap();
        assert_ne!(first, second);
        // Sans rotation de caméra, l’écran et le monde vont dans le même sens.
        let world_x = |n: NoteId| galaxy.read_with(cx, |g, _| g.positions()[g.model().star_of[n.0] as usize][0]);
        let (x0, x1) = (world_x(first), world_x(second));
        assert!(x1 > x0, "la flèche droite va vers la droite : {x0:?} puis {x1:?} ({first:?} → {second:?})");
        // F centre la caméra sur l’étoile choisie.
        galaxy.update(cx, |g, cx| {
            g.camera = Camera::HOME;
            g.center(cx);
        });
        galaxy.read_with(cx, |g, _| {
            let p = g.positions()[g.model().star_of[second.0] as usize];
            assert_eq!((g.camera().x, g.camera().y), (p[0], p[1]));
        });
        // G avec mouvement réduit : rien ne disparaît.
        cx.simulate_keystrokes("g");
        assert_eq!(galaxy.read_with(cx, |g, _| g.replay_progress()), 1.0);
        galaxy.update(cx, |g, cx| {
            g.reduced_motion = false;
            g.replay(cx);
        });
        assert!(galaxy.read_with(cx, |g, _| g.replay_progress()) < 0.5);
    }

    #[gpui::test]
    fn selecting_a_note_moves_the_camera_and_emits(cx: &mut TestAppContext) {
        let vault = demo::vault();
        let galaxy = cx.new(|cx| Galaxy::new(&vault, 0, cx));
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = seen.clone();
        cx.update(|cx| {
            cx.subscribe(&galaxy, move |_, e: &GalaxyEvent, _| {
                if let GalaxyEvent::Selected(n) = e {
                    log.borrow_mut().push(*n);
                }
            })
            .detach();
        });
        let target = NoteId(3);
        galaxy.update(cx, |g, cx| g.select_note(Some(target), cx));
        galaxy.read_with(cx, |g, _| {
            let star = g.model().stars[g.model().star_of[3] as usize].pos;
            assert_eq!(g.selected_note(), Some(target));
            assert_eq!((g.camera().x, g.camera().y), (star[0], star[1]));
            assert!(g.camera().zoom >= SELECT_ZOOM);
        });
        assert_eq!(*seen.borrow(), vec![Some(target)]);
    }
}
