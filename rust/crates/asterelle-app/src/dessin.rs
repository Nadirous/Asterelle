//! Atelier de dessin d’un projet « Dessin » : toiles de `<projet>/Toiles/`, pinceau et gomme,
//! calques, annuler et rétablir. Le journal de gestes est celui de la 0.8.2.

use std::cell::Cell;
use std::rc::Rc;

use asterelle_studios::drawing::{self, Brush, Drawing, PALETTE, Scene};
use asterelle_studios::projects::Project;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Bounds, Context, FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement,
    PathBuilder, Pixels, Role, StatefulInteractiveElement, Styled, Window, canvas, div, point, px, rgb,
};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::forms::Kind;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Papier de la toile : les traits de gomme le reprennent.
const PAPER: u32 = 0xfffdf8;
const UNREADABLE: &str = "Cette toile ne peut pas être lue. Le fichier du coffre est conservé.";
pub const SIZES: [(f64, &str); 3] = [(4., "Fin"), (14., "Moyen"), (36., "Large")];

pub(crate) struct DrawingState {
    pub project: String,
    pub selected: Option<String>,
    pub brush: Brush,
    pub layer: Option<String>,
    /// Trait en cours, en pixels de la toile.
    pub live: Option<Vec<(f64, f64)>>,
    /// Une écriture de la toile est en cours.
    pub busy: bool,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    scale: Rc<Cell<f32>>,
    pub focus: FocusHandle,
}

fn hsla(color: u32, opacity: f64) -> Hsla {
    let mut c: Hsla = rgb(color).into();
    c.a = opacity as f32;
    c
}

fn color_of(v: &Value) -> u32 {
    v.as_str().and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()).unwrap_or(0)
}

/// Peint un trait (ou un point) à l’échelle de la vue.
fn paint_stroke(window: &mut Window, origin: gpui::Point<Pixels>, scale: f32, points: &[(f64, f64)], size: f64, color: Hsla) {
    let at = |(x, y): (f64, f64)| point(origin.x + px(x as f32 * scale), origin.y + px(y as f32 * scale));
    let width = (size as f32 * scale).max(1.);
    if points.len() == 1 {
        let c = at(points[0]);
        let b = Bounds::centered_at(c, gpui::size(px(width), px(width)));
        window.paint_quad(gpui::fill(b, color).corner_radii(px(width / 2.)));
        return;
    }
    let mut builder = PathBuilder::stroke(px(width));
    if let gpui::PathStyle::Stroke(o) = &mut builder.style {
        o.line_cap = gpui::LineCap::Round;
        o.line_join = gpui::LineJoin::Round;
    }
    builder.move_to(at(points[0]));
    for p in &points[1..] {
        builder.line_to(at(*p));
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn stroke_points(e: &Value) -> Vec<(f64, f64)> {
    e.get("points")
        .and_then(Value::as_array)
        .map(|p| p.iter().filter_map(|pt| Some((pt.get(0)?.as_f64()?, pt.get(1)?.as_f64()?))).collect())
        .unwrap_or_default()
}

impl Shell {
    pub fn project_drawings(&self, project: &Project) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .vault
            .notes()
            .iter()
            .filter(|n| drawing::is_drawing_note(&project.folder, &n.path, &n.text))
            .map(|n| (n.path.clone(), n.title.clone()))
            .collect();
        out.sort_by_key(|a| a.1.to_lowercase());
        out
    }

    pub fn open_drawing(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.drawing = Some(DrawingState {
            project: project.to_owned(),
            selected: None,
            brush: Brush { erase: false, kind: "round", color: PALETTE[0], size: 14., opacity: 1., symmetry: "none", axis: 0.5 },
            layer: None,
            live: None,
            busy: false,
            bounds: Rc::new(Cell::new(None)),
            scale: Rc::new(Cell::new(1.)),
            focus: cx.focus_handle(),
        });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_drawing(&mut self, cx: &mut Context<Self>) {
        self.projets.drawing = None;
        cx.notify();
    }

    pub fn select_drawing(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            s.selected = Some(path.to_owned());
            s.layer = None;
            s.live = None;
        }
        cx.notify();
    }

    /// Toile choisie : chemin, texte de la note et toile lue (`None` si illisible).
    pub fn current_drawing(&self) -> Option<(String, String, Option<Drawing>)> {
        let s = self.projets.drawing.as_ref()?;
        let project = Project::from_path(&s.project)?;
        let list = self.project_drawings(&project);
        let path = s.selected.clone().filter(|p| list.iter().any(|l| l.0 == *p)).or_else(|| list.first().map(|l| l.0.clone()))?;
        let note = self.vault.notes().iter().find(|n| n.path == path)?;
        Some((path, note.text.clone(), Drawing::parse(&note.text)))
    }

    /// Calque où dessiner : celui choisi s’il existe encore, sinon le dernier.
    fn active_layer(&self, scene: &Scene) -> Option<drawing::Layer> {
        let s = self.projets.drawing.as_ref()?;
        s.layer.as_ref().and_then(|id| scene.layers.iter().find(|l| l.id == *id)).or(scene.layers.last()).cloned()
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
            Err(e) => self.notice = Some(Notice { text: e.into(), problem: true }),
        }
        cx.notify();
    }

    /// Écrit la toile modifiée (`commit`), sans jamais écraser une version plus récente.
    fn commit_drawing(
        &mut self,
        change: impl FnOnce(&mut Drawing) -> Result<(), &'static str>,
        done: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.projets.drawing.as_ref().is_none_or(|s| s.busy) {
            return;
        }
        let Some((path, text, Some(mut d))) = self.current_drawing() else {
            self.notice = Some(Notice { text: UNREADABLE.into(), problem: true });
            cx.notify();
            return;
        };
        if let Err(e) = change(&mut d) {
            self.notice = Some(Notice { text: e.into(), problem: true });
            cx.notify();
            return;
        }
        let next = d.write_into(&text);
        if next.len() > 4_000_000 {
            self.notice = Some(Notice { text: "Cette toile a atteint la taille maximale du coffre.".into(), problem: true });
            cx.notify();
            return;
        }
        let Some(id) = self.note_at(&path) else { return };
        let expected = Some(self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(s) = self.projets.drawing.as_mut() {
            s.busy = true;
        }
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(s) = this.projets.drawing.as_mut() {
                s.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: next, expected }, None, done, Some(release), window, cx);
    }

    /// Ajoute un trait en pixels de la toile sur le calque actif.
    pub fn draw_stroke(&mut self, points: &[(f64, f64)], window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, d)) = self.current_drawing() else { return };
        let Some(d) = d else {
            self.notice = Some(Notice { text: UNREADABLE.into(), problem: true });
            cx.notify();
            return;
        };
        let scene = d.scene(d.cursor);
        let Some(layer) = self.active_layer(&scene) else { return };
        let Some(s) = self.projets.drawing.as_ref() else { return };
        if !layer.visible || layer.opacity == 0. || !scene.group_visible(&layer.group) {
            self.notice = Some(Notice { text: "Choisis un calque visible et disponible.".into(), problem: true });
            cx.notify();
            return;
        }
        if s.brush.erase && layer.alpha_lock {
            self.notice = Some(Notice { text: "Désactive le verrouillage de transparence avant de gommer.".into(), problem: true });
            cx.notify();
            return;
        }
        let (w, h) = (d.width as f64, d.height as f64);
        let pts: Vec<(f64, f64)> = points.iter().map(|(x, y)| (x.clamp(0., w), y.clamp(0., h))).collect();
        if pts.is_empty() {
            return;
        }
        let edit = drawing::stroke(&layer.id, &s.brush, layer.alpha_lock, &pts);
        let erase = s.brush.erase;
        self.commit_drawing(move |d| d.push(edit), if erase { "Gomme" } else { "Trait" }, window, cx);
    }

    /// Couleur et taille du pinceau (passe en pinceau si la gomme était choisie).
    pub fn set_drawing_brush(&mut self, color: u32, size: f64, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            s.brush = Brush { erase: false, color, size: size.clamp(1., 180.), opacity: 1., ..s.brush.clone() };
        }
        cx.notify();
    }

    pub fn undo_drawing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_drawing(
            |d| {
                if !d.can_undo() {
                    return Err("Rien à annuler");
                }
                d.cursor -= 1;
                Ok(())
            },
            "Geste annulé",
            window,
            cx,
        );
    }

    pub fn redo_drawing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_drawing(
            |d| {
                if !d.can_redo() {
                    return Err("Rien à rétablir");
                }
                d.cursor += 1;
                Ok(())
            },
            "Geste rétabli",
            window,
            cx,
        );
    }

    pub fn add_drawing_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, Some(d))) = self.current_drawing() else { return };
        let n = d.scene(d.cursor).layers.len() + 1;
        let id = format!("calque-{}", &asterelle_studios::levels::fresh_id()[..8]);
        if let Some(s) = self.projets.drawing.as_mut() {
            s.layer = Some(id.clone());
        }
        self.commit_drawing(move |d| d.push(drawing::Layer::new(&id, &format!("Calque {n}"), drawing::GROUP).edit()), "Calque ajouté", window, cx);
    }

    pub fn toggle_drawing_layer(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, Some(d))) = self.current_drawing() else { return };
        let Some(mut layer) = d.scene(d.cursor).layers.into_iter().find(|l| l.id == id) else { return };
        layer.visible = !layer.visible;
        let edit = layer.edit();
        self.commit_drawing(move |d| d.push(edit), "Calque modifié", window, cx);
    }

    fn drawing_point(&self, position: gpui::Point<Pixels>) -> Option<(f64, f64)> {
        let s = self.projets.drawing.as_ref()?;
        let b = s.bounds.get()?;
        let scale = s.scale.get().max(0.01);
        Some((f64::from(f32::from(position.x - b.origin.x) / scale), f64::from(f32::from(position.y - b.origin.y) / scale)))
    }

    pub(crate) fn render_drawing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(project) = self.projets.drawing.as_ref().and_then(|s| Project::from_path(&s.project)) else {
            return div().into_any_element();
        };
        let list = self.project_drawings(&project);
        let current = self.current_drawing();
        let selected = current.as_ref().map(|c| c.0.clone());
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .on_click(cx.listener(|this, _, _, cx| this.close_drawing(cx)));
        let readable = current.as_ref().and_then(|c| c.2.clone());
        let mut actions = div().flex().gap(space::S2);
        if let Some(d) = &readable {
            let (undo, redo) = (d.can_undo(), d.can_redo());
            actions = actions
                .child(
                    button("annuler-geste", "Annuler", ButtonKind::Ghost, cx)
                        .when(!undo, |b| b.opacity(0.5).cursor_default())
                        .when(undo, |b| b.on_click(cx.listener(|this, _, w, cx| this.undo_drawing(w, cx)))),
                )
                .child(
                    button("retablir-geste", "Rétablir", ButtonKind::Ghost, cx)
                        .when(!redo, |b| b.opacity(0.5).cursor_default())
                        .when(redo, |b| b.on_click(cx.listener(|this, _, w, cx| this.redo_drawing(w, cx)))),
                );
        }
        actions = actions.child(
            button("nouvelle-toile", "Nouvelle toile", ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.open_form(Kind::NewDrawing, w, cx))),
        );
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child("Atelier de dessin"))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(actions);
        let mut tabs = div().flex().flex_wrap().gap(space::S2);
        for (i, (path, title)) in list.iter().enumerate() {
            let chosen = selected.as_deref() == Some(path.as_str());
            let path = path.clone();
            tabs = tabs.child(
                button(("toile", i), title.clone(), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(chosen)
                    .on_click(cx.listener(move |this, _, _, cx| this.select_drawing(&path, cx))),
            );
        }
        let page = div()
            .id("atelier-dessin")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back))
            .child(header)
            .child(tabs);
        let Some(d) = readable else {
            let text = if current.is_some() { UNREADABLE } else { "Crée une toile pour commencer à dessiner." };
            return page.child(div().text_size(px(15.)).text_color(t.text_secondary).child(text)).into_any_element();
        };
        let viewport = window.viewport_size();
        let side = 260.;
        let avail_w = f32::from(viewport.width) - 48. - side - 16.;
        let avail_h = (f32::from(viewport.height) - TOP_BAR - 16. - DOCK_ZONE - 230.).max(160.);
        let scale = (avail_w / d.width as f32).min(avail_h / d.height as f32).min(1.);
        let scene = d.scene(d.cursor);
        let panel = self.drawing_panel(&d, &scene, cx);
        let board = self.drawing_board(&d, scene, scale, cx);
        page.child(div().flex().items_start().gap(space::S4).child(div().w(px(side)).flex_none().child(panel)).child(board)).into_any_element()
    }

    fn drawing_panel(&self, d: &Drawing, scene: &Scene, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.drawing.as_ref().expect("atelier ouvert");
        let erase = s.brush.erase;
        let tools = div()
            .flex()
            .gap(space::S1)
            .child(button("pinceau", "Pinceau", if erase { ButtonKind::Ghost } else { ButtonKind::Secondary }, cx).aria_selected(!erase).on_click(cx.listener(
                |this, _, _, cx| {
                    if let Some(s) = this.projets.drawing.as_mut() {
                        s.brush.erase = false;
                    }
                    cx.notify();
                },
            )))
            .child(button("gomme", "Gomme", if erase { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(erase).on_click(cx.listener(
                |this, _, _, cx| {
                    if let Some(s) = this.projets.drawing.as_mut() {
                        s.brush.erase = true;
                    }
                    cx.notify();
                },
            )));
        let mut swatches = div().flex().flex_wrap().gap(space::S2);
        for (i, c) in PALETTE.into_iter().enumerate() {
            let chosen = s.brush.color == c && !erase;
            swatches = swatches.child(
                div()
                    .id(("couleur", i))
                    .role(Role::RadioButton)
                    .aria_label(format!("Couleur #{c:06x}"))
                    .aria_selected(chosen)
                    .tab_index(0)
                    .size(px(28.))
                    .rounded(px(14.))
                    .bg(rgb(c))
                    .border_2()
                    .border_color(if chosen { t.accent } else { t.hairline_strong })
                    .cursor_pointer()
                    .focus_visible(|s| s.border_color(t.accent))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.drawing.as_mut() {
                            s.brush.color = c;
                            s.brush.erase = false;
                        }
                        cx.notify();
                    })),
            );
        }
        let mut sizes = div().flex().gap(space::S1);
        for (i, (size, label)) in SIZES.into_iter().enumerate() {
            let chosen = s.brush.size == size;
            sizes =
                sizes.child(button(("taille", i), label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(chosen).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.drawing.as_mut() {
                            s.brush.size = size;
                        }
                        cx.notify();
                    }),
                ));
        }
        let active = self.active_layer(scene).map(|l| l.id);
        let mut layers = div().flex().flex_col().gap(px(2.));
        for (i, l) in scene.layers.iter().rev().enumerate() {
            let chosen = active.as_deref() == Some(l.id.as_str());
            let (pick, flip) = (l.id.clone(), l.id.clone());
            let hover = t.raised;
            layers = layers.child(
                div()
                    .id(("calque-toile", i))
                    .h(px(32.))
                    .px(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::ROW)
                    .when(chosen, |d| d.bg(t.raised))
                    .when(!chosen, |d| d.hover(move |s| s.bg(hover)))
                    .child(
                        div()
                            .id(("visible", i))
                            .role(Role::CheckBox)
                            .aria_label(format!("Afficher le calque {}", l.name))
                            .aria_toggled(if l.visible { gpui::Toggled::True } else { gpui::Toggled::False })
                            .tab_index(0)
                            .cursor_pointer()
                            .child(icon(if l.visible { Icon::SquareCheck } else { Icon::Square }, 16., t.text_secondary))
                            .on_click(cx.listener(move |this, _, w, cx| this.toggle_drawing_layer(&flip, w, cx))),
                    )
                    .child(
                        div()
                            .id(("choisir-calque", i))
                            .role(Role::Button)
                            .aria_label(format!("Dessiner sur {}", l.name))
                            .aria_selected(chosen)
                            .tab_index(0)
                            .flex_1()
                            .cursor_pointer()
                            .text_size(px(14.))
                            .text_color(if chosen { t.text } else { t.text_secondary })
                            .child(l.name.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(s) = this.projets.drawing.as_mut() {
                                    s.layer = Some(pick.clone());
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        let last = if d.cursor == 0 { "Toile vierge".to_owned() } else { drawing::label(&d.edits[d.cursor - 1]) };
        div()
            .id("outils-dessin")
            .p(space::S4)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(meta(format!("{} × {} px · {} ppp", d.width, d.height, d.dpi), cx))
            .child(tools)
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Couleur"))
            .child(swatches)
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Taille de la brosse"))
            .child(sizes)
            .child(div().flex().items_center().justify_between().child(div().text_size(px(13.)).text_color(t.text_secondary).child("Calques")).child(
                button("ajouter-calque", "Ajouter un calque", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.add_drawing_layer(w, cx))),
            ))
            .child(layers)
            .child(meta(format!("{} / {} · {last}", d.cursor, d.edits.len()), cx))
    }

    fn drawing_board(&self, d: &Drawing, scene: Scene, scale: f32, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.drawing.as_ref().expect("atelier ouvert");
        s.scale.set(scale);
        let bounds_cell = s.bounds.clone();
        let live = s.live.clone().map(|p| (p, s.brush.clone()));
        let (w, h) = (d.width as f32 * scale, d.height as f32 * scale);
        let art = canvas(
            move |bounds, _, _| {
                bounds_cell.set(Some(bounds));
            },
            move |bounds, _, window, _| {
                for layer in scene.layers.iter().filter(|l| l.visible && scene.group_visible(&l.group)) {
                    for e in &layer.strokes {
                        if e.get("type").and_then(Value::as_str) != Some("stroke") {
                            continue;
                        }
                        let erase = e.get("tool").and_then(Value::as_str) == Some("erase");
                        let color = if erase { PAPER } else { color_of(&e["color"]) };
                        let opacity = e["opacity"].as_f64().unwrap_or(1.) * layer.opacity;
                        paint_stroke(
                            window,
                            bounds.origin,
                            scale,
                            &stroke_points(e),
                            e["size"].as_f64().unwrap_or(1.),
                            hsla(color, if erase { 1. } else { opacity }),
                        );
                    }
                }
                if let Some((points, brush)) = &live {
                    let color = if brush.erase { PAPER } else { brush.color };
                    paint_stroke(window, bounds.origin, scale, points, brush.size, hsla(color, brush.opacity));
                }
            },
        )
        .size_full();
        let focus = s.focus.clone();
        div()
            .id("toile")
            .role(Role::Group)
            .aria_label("Toile, dessine avec la souris ou le stylet")
            .track_focus(&focus)
            .w(px(w))
            .h(px(h))
            .flex_none()
            .rounded(px(4.))
            .overflow_hidden()
            .bg(rgb(PAPER))
            .border_1()
            .border_color(t.hairline_strong)
            .cursor_crosshair()
            .child(art)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    if let Some(p) = this.drawing_point(e.position)
                        && let Some(s) = this.projets.drawing.as_mut()
                        && !s.busy
                    {
                        s.live = Some(vec![p]);
                        w.focus(&s.focus, cx);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if !e.dragging() {
                    return;
                }
                let Some(p) = this.drawing_point(e.position) else { return };
                if let Some(points) = this.projets.drawing.as_mut().and_then(|s| s.live.as_mut()) {
                    let last = *points.last().expect("au moins un point");
                    if ((p.0 - last.0).powi(2) + (p.1 - last.1).powi(2)).sqrt() >= 0.24 {
                        points.push(p);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, w, cx| {
                    if let Some(points) = this.projets.drawing.as_mut().and_then(|s| s.live.take()) {
                        this.draw_stroke(&points, w, cx);
                    }
                }),
            )
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let k = &e.keystroke;
                if !(k.modifiers.control || k.modifiers.platform) {
                    return;
                }
                match k.key.as_str() {
                    "z" if k.modifiers.shift => this.redo_drawing(w, cx),
                    "z" => this.undo_drawing(w, cx),
                    "y" => this.redo_drawing(w, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
    }
}
