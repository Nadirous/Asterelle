//! Vue Galaxie : caméra, sélection et rendu.
//!
//! Chaque étoile est un quad arrondi GPUI. Le moteur regroupe les quads en appels
//! instanciés, si bien que 10 000 notes et leur poussière passent en quelques appels GPU.

use std::sync::Arc;
use std::time::Instant;

use asterelle_core::{NoteId, Vault};
use asterelle_ui::Matter;
use asterelle_ui::theme::{ActiveTheme, Theme, font, motion};
use gpui::{
    Task, App, BorderStyle, Bounds, Context, Corners, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PathBuilder, Pixels, Point, Render, RenderImage, ScrollEvent, SharedString, Styled,
    TextAlign, TextRun, Window, canvas, div, fill, outline, point, px, size,
};
use tiny_skia::{FillRule, GradientStop, Paint, PathBuilder as SkPath, Pixmap, Point as SkPoint, RadialGradient, Rect, SpreadMode, Transform};

use crate::model::GalaxyModel;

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
        (w * 0.92).min(h * 1.7) / (2.0 * extent) * self.zoom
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
    nebula: Option<(Matter, Layers)>,
    nebula_task: Option<(Matter, Task<()>)>,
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
            self.fly_to(Camera { x: p[0], y: p[1], zoom: self.camera.zoom.max(1.8) });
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

/// Au-delà de ce nombre de notes, les étoiles sont cuites dans la texture et seules celles
/// visibles de près redeviennent des quads.
pub const BAKE_ABOVE: usize = 600;
/// Nombre maximal d’étoiles dessinées une à une.
pub const QUAD_BUDGET: usize = 2_000;

#[derive(Clone)]
struct Layers {
    /// Nébuleuses et poussière.
    background: Arc<RenderImage>,
    /// Étoiles des notes des grands coffres.
    stars: Option<Arc<RenderImage>>,
}

/// Nébuleuses, poussière et (gros coffres) étoiles des notes, en textures par thème.
/// Calculée sur l’exécuteur d’arrière-plan : le fil d’interface n’attend jamais.
fn nebula(model: &GalaxyModel, theme: &Theme) -> Layers {
    let baked = model.note_count > BAKE_ABOVE;
    let (w, h) = if baked { (2048u32, 1280u32) } else { (1024u32, 640u32) };
    let mut pixmap = Pixmap::new(w, h).expect("taille fixe");
    let ext = model.extent;
    let strength = if theme.matter == Matter::Nuit { 0.30 } else { 0.18 };
    for (g, group) in model.groups.iter().enumerate() {
        let c: gpui::Rgba = theme.constellations[g % 8].into();
        let cx = (group.center[0] / ext * 0.5 + 0.5) * w as f32;
        let cy = (0.5 - group.center[1] / (ext / 1.6) * 0.5) * h as f32;
        let rx = group.scale * 2.4 / ext * 0.5 * w as f32;
        let ry = rx * 0.7;
        let col = |a: f32| tiny_skia::Color::from_rgba(c.r, c.g, c.b, a).expect("couleur valide");
        let stops = vec![
            GradientStop::new(0.0, col(strength)),
            GradientStop::new(0.5, col(strength * 0.35)),
            GradientStop::new(1.0, col(0.0)),
        ];
        let tr = Transform::from_row(rx, 0.0, 0.0, ry, cx, cy);
        let shader = RadialGradient::new(SkPoint::zero(), 0.0, SkPoint::zero(), 1.0, stops, SpreadMode::Pad, tr);
        let oval = Rect::from_ltrb(cx - rx, cy - ry, cx + rx, cy + ry).and_then(SkPath::from_oval);
        if let (Some(shader), Some(oval)) = (shader, oval) {
            let paint = Paint { shader, anti_alias: true, ..Paint::default() };
            pixmap.fill_path(&oval, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    // Étoiles : un pixel de texture vaut environ un pixel d’écran au zoom 1 en 1920 px.
    let dark = theme.matter == Matter::Nuit;
    let white = if dark { gpui::white() } else { theme.text };
    let dust_colors: Vec<gpui::Rgba> = (0..8).map(|g| mix(theme.constellations[g], white, 0.5).into()).collect();
    let core_colors: Vec<gpui::Rgba> =
        (0..8).map(|g| (if dark { mix(theme.constellations[g], white, 0.55) } else { theme.constellations[g] }).into()).collect();
    let halo_colors: Vec<gpui::Rgba> = (0..8).map(|g| theme.constellations[g].into()).collect();
    let mut dot = |x: f32, y: f32, r: f32, c: gpui::Rgba, a: f32| {
        let (px_, py) = ((x / ext * 0.5 + 0.5) * w as f32, (0.5 - y / (ext / 1.6) * 0.5) * h as f32);
        if let Some(path) = SkPath::from_circle(px_, py, r.max(0.35)) {
            let mut paint = Paint::default();
            paint.set_color(tiny_skia::Color::from_rgba(c.r, c.g, c.b, (c.a * a).clamp(0.0, 1.0)).expect("couleur valide"));
            paint.anti_alias = true;
            pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    };
    for s in &model.stars[model.note_count..] {
        let alpha = s.brightness * if dark { 0.85 } else { 0.5 };
        dot(s.pos[0], s.pos[1], s.size * 0.5, dust_colors[s.group as usize % 8], alpha);
    }
    let background = asterelle_ui::scene::to_render_image(&pixmap);
    // Étoiles des notes dans une seconde texture, transparente, masquée quand on s’approche.
    let stars = baked.then(|| {
        let mut layer = Pixmap::new(w, h).expect("taille fixe");
        for s in &model.stars[..model.note_count] {
            let g = s.group as usize % 8;
            let (x, y) = ((s.pos[0] / ext * 0.5 + 0.5) * w as f32, (0.5 - s.pos[1] / (ext / 1.6) * 0.5) * h as f32);
            for (r, c, a) in [(s.size * 1.6, halo_colors[g], 0.16 * s.brightness), (s.size * 0.5, core_colors[g], 1.0)] {
                if let Some(path) = SkPath::from_circle(x, y, r.max(0.35)) {
                    let mut paint = Paint::default();
                    paint.set_color(tiny_skia::Color::from_rgba(c.r, c.g, c.b, (c.a * a).clamp(0.0, 1.0)).expect("couleur valide"));
                    paint.anti_alias = true;
                    layer.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
                }
            }
        }
        asterelle_ui::scene::to_render_image(&layer)
    });
    Layers { background, stars }
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b): (gpui::Rgba, gpui::Rgba) = (a.into(), b.into());
    let l = |x: f32, y: f32| x + (y - x) * t;
    gpui::Rgba { r: l(a.r, b.r), g: l(a.g, b.g), b: l(a.b, b.b), a: l(a.a, b.a) }.into()
}

struct Label {
    text: SharedString,
    at: Point<Pixels>,
    size: f32,
    color: Hsla,
    centered: bool,
}

fn paint_label(label: Label, window: &mut Window, cx: &mut App) {
    let mut f = gpui::font(font::UI);
    f.weight = FontWeight::MEDIUM;
    let run = TextRun { len: label.text.len(), font: f, color: label.color, background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(label.text, px(label.size), &[run], None);
    let x = if label.centered { label.at.x - line.width / 2. } else { label.at.x };
    let _ = line.paint(point(x, label.at.y), px(label.size * 1.4), TextAlign::Left, None, window, cx);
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

fn paint_frame(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> (Vec<Point<Pixels>>, f32) {
    let Frame { model, titles, nebula, camera, hover, selected, edge_limit, theme } = frame;
    let (camera, hover, selected) = (*camera, *hover, *selected);
    let dark = theme.matter == Matter::Nuit;
    let center = bounds.center();
    let scale = camera.scale(bounds.size, model.extent);
    let project = |p: [f32; 3]| camera.project(p, center, scale);

    // Nébuleuses : l’image suit la caméra, le GPU l’étire.
    let ext = model.extent;
    let image_bounds = Bounds::from_corners(project([-ext, ext / 1.6, 0.0]), project([ext, -ext / 1.6, 0.0]));
    if let Some(layers) = nebula {
        let _ = window.paint_image(bounds, image_bounds, Corners::default(), layers.background.clone(), 0, false);
    }

    let screen: Vec<Point<Pixels>> = model.stars[..model.note_count].iter().map(|s| project(s.pos)).collect();

    // Liens : un seul tracé pour tous, un second pour ceux de l’étoile choisie.
    let draw_all = model.edges.len() <= *edge_limit;
    let mut all = PathBuilder::stroke(px(1.));
    let mut chosen = PathBuilder::stroke(px(1.5));
    let (mut any_all, mut any_chosen) = (false, false);
    for &(a, b) in &model.edges {
        let touches = selected.is_some_and(|s| s == a || s == b);
        if touches {
            chosen.move_to(screen[a as usize]);
            chosen.line_to(screen[b as usize]);
            any_chosen = true;
        } else if draw_all {
            all.move_to(screen[a as usize]);
            all.line_to(screen[b as usize]);
            any_all = true;
        }
    }
    if any_all && let Ok(path) = all.build() {
        window.paint_path(path, theme.text.opacity(if dark { 0.09 } else { 0.13 }));
    }
    if any_chosen && let Ok(path) = chosen.build() {
        window.paint_path(path, theme.accent.opacity(0.75));
    }

    // La poussière est dans la texture. Étoiles des notes : quads (halo puis cœur) pour les
    // petits coffres ; pour les grands, seulement de près, quand peu d’étoiles sont visibles.
    let white = if dark { gpui::white() } else { theme.text };
    let halo_colors: [Hsla; 8] = std::array::from_fn(|g| theme.constellations[g]);
    let core_colors: [Hsla; 8] = std::array::from_fn(|g| if dark { mix(theme.constellations[g], white, 0.55) } else { theme.constellations[g] });
    let baked = model.note_count > BAKE_ABOVE;
    let visible: Vec<usize> = (0..model.note_count).filter(|&i| bounds.contains(&screen[i])).collect();
    let as_quads = !baked || visible.len() <= QUAD_BUDGET;
    if !as_quads && let Some(stars) = nebula.as_ref().and_then(|l| l.stars.clone()) {
        let _ = window.paint_image(bounds, image_bounds, Corners::default(), stars, 0, false);
    }
    if as_quads {
        let grow = 0.8 + 0.25 * camera.zoom.min(4.0);
        for &i in &visible {
            let (s, p) = (&model.stars[i], screen[i]);
            let g = s.group as usize % 8;
            let r = s.size * grow;
            // Deux halos superposés : une lueur qui s’éteint, pas un disque à bord net.
            for (k, a) in [(3.0, 0.05), (1.9, 0.09)] {
                let halo = px(r * k);
                window.paint_quad(fill(Bounds::centered_at(p, size(halo, halo)), halo_colors[g].opacity(a * s.brightness)).corner_radii(halo / 2.));
            }
            window.paint_quad(fill(Bounds::centered_at(p, size(px(r), px(r))), core_colors[g]).corner_radii(px(r / 2.)));
        }
    }

    // Repères : étoile choisie, puis survolée.
    for (index, color) in [(selected, theme.accent), (hover, theme.text.opacity(0.55))] {
        if let Some(i) = index {
            let d = px(22.);
            window.paint_quad(outline(Bounds::centered_at(screen[i as usize], size(d, d)), color, BorderStyle::Solid).corner_radii(d / 2.));
        }
    }

    // Étiquettes : familles, puis titres.
    for g in &model.groups {
        let at = project([g.center[0], g.center[1] + g.scale * 1.25, g.center[2]]);
        paint_label(Label { text: g.name.clone().into(), at, size: 13., color: theme.text_secondary, centered: true }, window, cx);
    }
    let all_titles = model.note_count <= 80 && camera.zoom >= 1.6;
    for (i, s) in model.stars[..model.note_count].iter().enumerate() {
        let emphasized = Some(i as u32) == hover || Some(i as u32) == selected;
        if let Some(n) = s.note
            && (emphasized || all_titles)
        {
            let at = point(screen[i].x + px(12.), screen[i].y - px(9.));
            let color = if emphasized { theme.text } else { theme.text_muted };
            paint_label(Label { text: titles[n.0].clone(), at, size: 12., color, centered: false }, window, cx);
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
        let nebula = match &self.nebula {
            Some((matter, image)) if *matter == theme.matter => Some(image.clone()),
            _ => {
                if self.nebula_task.as_ref().is_none_or(|(m, _)| *m != theme.matter) {
                    let (model, job_theme, matter) = (self.model.clone(), theme.clone(), theme.matter);
                    let job = cx.background_executor().spawn(async move { nebula(&model, &job_theme) });
                    let task = cx.spawn(async move |this, cx| {
                        let image = job.await;
                        let _ = this.update(cx, |this, cx| {
                            this.nebula = Some((matter, image));
                            this.nebula_task = None;
                            cx.notify();
                        });
                    });
                    self.nebula_task = Some((matter, task));
                }
                // L’ancienne texture reste affichée pendant le calcul de la nouvelle.
                self.nebula.as_ref().map(|(_, image)| image.clone())
            }
        };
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
            .bg(theme.deep)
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
            assert!(g.camera().zoom >= 1.8);
        });
        assert_eq!(*seen.borrow(), vec![Some(target)]);
    }
}
