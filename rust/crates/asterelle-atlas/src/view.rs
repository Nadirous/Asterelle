//! Vue Galaxie : caméra, sélection et rendu.
//!
//! Chaque étoile est un quad arrondi GPUI. Le moteur regroupe les quads en appels
//! instanciés, si bien que 10 000 notes et leur poussière passent en quelques appels GPU.

use std::sync::Arc;
use std::time::Instant;

use asterelle_core::{NoteId, Vault};
use asterelle_ui::theme::{ActiveTheme, Theme, font, motion};
use gpui::{
    Task, App, BorderStyle, Bounds, Context, Corners, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PathBuilder, Pixels, Point, Render, RenderImage, ScrollEvent, SharedString, Styled,
    TextAlign, TextRun, Window, canvas, div, fill, outline, point, px, size,
};

use crate::bake;
use crate::model::{GalaxyModel, Seeded, hub_angles, orbit_point};

pub enum GalaxyEvent {
    Selected(Option<NoteId>),
    Open(NoteId),
}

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
        }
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
        if let Some(s) = self.selected {
            let p = self.model.stars[s as usize].pos;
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

    /// Avance le vol de caméra ; vrai tant qu’il reste des images à dessiner.
    fn step_flight(&mut self) -> bool {
        let Some(f) = &self.flight else { return false };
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
    titles: Arc<Vec<SharedString>>,
    nebula: Option<Layers>,
    camera: Camera,
    hover: Option<u32>,
    selected: Option<u32>,
    edge_limit: usize,
    theme: Theme,
}

/// Paliers d’opacité des liens : un tracé GPU par couleur et par palier.
const EDGE_LEVELS: [f32; 3] = [0.30, 0.16, 0.08];

fn paint_frame(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> (Vec<Point<Pixels>>, f32) {
    let Frame { model, titles, nebula, camera, hover, selected, edge_limit, theme } = frame;
    let (camera, hover, selected) = (*camera, *hover, *selected);
    let center = bounds.center();
    let scale = camera.scale(bounds.size, model.extent);
    let project = |p: [f32; 3]| camera.project(p, center, scale);
    let colors: Vec<Hsla> = (0..model.groups.len().max(1)).map(|g| bake::hsla(bake::constellation(g))).collect();

    // Voiles et poussière : l’image suit la caméra, le GPU l’étire.
    let ext = model.extent * COVER;
    let image_bounds = Bounds::from_corners(project([-ext, ext / 1.6, 0.0]), project([ext, -ext / 1.6, 0.0]));
    if let Some(layers) = nebula {
        let _ = window.paint_image(bounds, image_bounds, Corners::default(), layers.background.clone(), 0, false);
    }

    // Orbite pointillée et ses graduations (`orbit()`), par paliers de lumière.
    let orbit = bake::hsla(bake::ORBIT);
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
    let hubs: Vec<Point<Pixels>> = hub_angles(&model.groups).into_iter().map(|a| project(orbit_point(a, 1.0))).collect();
    for (g, group) in model.groups.iter().enumerate() {
        let mut stem = PathBuilder::stroke(px(1.));
        stem.move_to(hubs[g]);
        stem.line_to(project(group.center));
        if let Ok(path) = stem.build() {
            window.paint_path(path, colors[g].opacity(0.35));
        }
    }

    let screen: Vec<Point<Pixels>> = model.stars[..model.note_count].iter().map(|s| project(s.pos)).collect();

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
        let arc = sa.group != sb.group;
        let touches = selected.is_some_and(|s| s == a || s == b);
        if !touches && !draw_all {
            continue;
        }
        let (pa, pb) = (screen[a as usize], screen[b as usize]);
        let builder = if touches {
            any_chosen = true;
            &mut chosen
        } else {
            let d = ((sa.pos[0] - sb.pos[0]).powi(2) + (sa.pos[1] - sb.pos[1]).powi(2)).sqrt();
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
    let baked = model.note_count > BAKE_ABOVE;
    let visible: Vec<usize> = (0..model.note_count).filter(|&i| bounds.contains(&screen[i])).collect();
    let as_sprites = !baked || visible.len() <= QUAD_BUDGET;
    if let Some(layers) = nebula {
        if !as_sprites && let Some(stars) = layers.stars.clone() {
            let _ = window.paint_image(bounds, image_bounds, Corners::default(), stars, 0, false);
        }
        if as_sprites {
            let grow = 0.85 + 0.15 * camera.zoom.clamp(1.0, 4.0);
            for &i in &visible {
                let (s, p) = (&model.stars[i], screen[i]);
                let d = px(s.size * NOTE_PT * grow);
                let flare = layers.flares[s.group as usize % layers.flares.len()].clone();
                let _ = window.paint_image(bounds, Bounds::centered_at(p, size(d, d)), Corners::default(), flare, 0, false);
            }
        }
        // Repères des constellations : une lueur dans un anneau.
        for (g, hub) in hubs.iter().enumerate() {
            let d = px(22.);
            window.paint_quad(
                fill(Bounds::centered_at(*hub, size(d, d)), bake::hsla(bake::SKY).opacity(0.85))
                    .corner_radii(d / 2.)
                    .border_widths(px(1.))
                    .border_color(colors[g].opacity(0.55)),
            );
            let flare = layers.flares[g % layers.flares.len()].clone();
            let _ = window.paint_image(bounds, Bounds::centered_at(*hub, size(px(20.), px(20.))), Corners::default(), flare, 0, false);
        }
    }

    // Repères : étoile choisie, puis survolée.
    for (index, color) in [(selected, theme.accent), (hover, gpui::white().opacity(0.55))] {
        if let Some(i) = index {
            let d = px(24.);
            window.paint_quad(outline(Bounds::centered_at(screen[i as usize], size(d, d)), color, BorderStyle::Solid).corner_radii(d / 2.));
        }
    }

    // Étiquettes des constellations, près de leur repère, tournées vers le centre.
    let ink = gpui::rgb(0xf3e9f0).into();
    let muted: Hsla = gpui::rgb(0xb7a6b6).into();
    for (g, group) in model.groups.iter().enumerate() {
        let name: SharedString = group.name.clone().into();
        let meta: SharedString = format!("{} notes", group.count).into();
        let name_w = measure(&name, 12., font::UI, FontWeight::SEMIBOLD, window);
        let meta_w = measure(&meta, 10.5, font::MONO, FontWeight::NORMAL, window);
        let w = name_w.max(meta_w + px(10.)) + px(20.);
        let h = px(38.);
        let toward_right = hubs[g].x < center.x;
        let x = if toward_right { hubs[g].x + px(18.) } else { hubs[g].x - px(18.) - w };
        let chip = Bounds::new(point(x, hubs[g].y - h / 2.), size(w, h));
        window.paint_quad(
            fill(chip, bake::hsla(bake::SKY).opacity(0.78))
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
    let all_titles = model.note_count <= 80 && camera.zoom >= 2.2;
    for (i, s) in model.stars[..model.note_count].iter().enumerate() {
        let emphasized = Some(i as u32) == hover || Some(i as u32) == selected;
        if let Some(n) = s.note
            && (emphasized || all_titles)
        {
            let at = point(screen[i].x + px(14.), screen[i].y - px(9.));
            let color = if emphasized { ink } else { muted };
            paint_label(Label { text: titles[n.0].clone(), at, size: 12., color, family: font::UI, weight: FontWeight::MEDIUM }, window, cx);
        }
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
            model: self.model.clone(),
            titles: self.titles.clone(),
            nebula,
            camera: self.camera,
            hover: self.hover,
            selected: self.selected,
            edge_limit: self.edge_limit,
            theme: theme.clone(),
        };
        let this = cx.entity();
        div()
            .id("atlas-galaxie")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(bake::hsla(bake::SKY))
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
