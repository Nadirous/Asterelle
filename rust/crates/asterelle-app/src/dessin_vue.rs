//! Écran de l’atelier de dessin : outils à gauche, toile au centre, calques à droite.

use std::rc::Rc;

use asterelle_studios::drawing::{self, BLENDS, BRUSHES, Layer, Scene};
use asterelle_studios::drawing_raster as raster;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, meta, segmented};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, Pixels, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div, px, relative, rgb, rgba,
};

use crate::dessin::{DrawingState, Live, Tool, UNREADABLE};
use crate::dessin_panneaux::Board;
use crate::dessin_toile::Place;
use crate::forms::Kind;
use crate::{DOCK_ZONE, Shell, TOP_BAR};

/// Largeurs des colonnes d’outils et de calques.
const TOOLS: f32 = 264.;
const LAYERS: f32 = 248.;
/// En dessous, les calques passent sous les outils.
const WIDE: f32 = 1200.;
const VANISHING: [u32; 3] = [0x703cc99a, 0x087eab9a, 0xa2471d9a];
const SYMMETRY: [(&str, &str); 3] = [("none", "Aucune"), ("vertical", "Axe vertical"), ("horizontal", "Axe horizontal")];

/// Curseur de l’atelier : ce qu’il montre, ses bornes et ce qu’il change.
pub(crate) struct Dial {
    pub slot: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub range: fn(&DrawingState) -> (f64, f64),
    pub get: fn(&DrawingState) -> f64,
    pub set: fn(&mut DrawingState, f64, &mut Context<Shell>),
}

fn percent(_: &DrawingState) -> (f64, f64) {
    (0., 100.)
}

fn lines(_: &DrawingState) -> (f64, f64) {
    (0., 40.)
}

fn vanishing(_: &DrawingState) -> (f64, f64) {
    (-100., 200.)
}

fn mesh(_: &DrawingState) -> (f64, f64) {
    (10., 90.)
}

fn recolor(s: &mut DrawingState, cx: &mut Context<Shell>) {
    if let Some(c) = crate::dessin::parse_hex(&raster::from_hsl(s.hsl)) {
        s.paint_with(c, cx);
    }
}

static DIALS: [Dial; 19] = [
    Dial { slot: "taille", label: "Taille de la brosse", unit: " px", range: |_| (1., 180.), get: |s| s.brush.size, set: |s, v, _| s.brush.size = v },
    Dial {
        slot: "opacite",
        label: "Opacité de la brosse",
        unit: " %",
        range: |_| (1., 100.),
        get: |s| (s.brush.opacity * 100.).round(),
        set: |s, v, _| s.brush.opacity = v / 100.,
    },
    Dial { slot: "stabilisation", label: "Stabilisation du trait", unit: " %", range: |_| (0., 95.), get: |s| s.smooth, set: |s, v, _| s.smooth = v },
    Dial {
        slot: "teinte",
        label: "Teinte",
        unit: "°",
        range: |_| (0., 360.),
        get: |s| s.hsl[0].round(),
        set: |s, v, cx| {
            s.hsl[0] = v;
            recolor(s, cx);
        },
    },
    Dial {
        slot: "saturation",
        label: "Saturation",
        unit: " %",
        range: percent,
        get: |s| (s.hsl[1] * 100.).round(),
        set: |s, v, cx| {
            s.hsl[1] = v / 100.;
            recolor(s, cx);
        },
    },
    Dial {
        slot: "clarte",
        label: "Clarté",
        unit: " %",
        range: percent,
        get: |s| (s.hsl[2] * 100.).round(),
        set: |s, v, cx| {
            s.hsl[2] = v / 100.;
            recolor(s, cx);
        },
    },
    Dial {
        slot: "maille-x",
        label: "Centre horizontal du maillage",
        unit: " %",
        range: mesh,
        get: |s| s.mesh.0,
        set: |s, v, _| {
            s.mesh.0 = v;
            s.mesh_on = true;
        },
    },
    Dial {
        slot: "maille-y",
        label: "Centre vertical du maillage",
        unit: " %",
        range: mesh,
        get: |s| s.mesh.1,
        set: |s, v, _| {
            s.mesh.1 = v;
            s.mesh_on = true;
        },
    },
    Dial { slot: "axe", label: "Position de l’axe", unit: " %", range: percent, get: |s| (s.brush.axis * 100.).round(), set: |s, v, _| s.brush.axis = v / 100. },
    Dial { slot: "colonnes", label: "Colonnes", unit: "", range: lines, get: |s| s.grid.0, set: |s, v, _| s.grid.0 = v },
    Dial { slot: "lignes", label: "Lignes", unit: "", range: lines, get: |s| s.grid.1, set: |s, v, _| s.grid.1 = v },
    Dial { slot: "rotation", label: "Rotation de la vue", unit: "°", range: |_| (-180., 180.), get: |s| s.look.angle, set: |s, v, _| s.look.angle = v },
    Dial { slot: "fuite-x", label: "Position horizontale", unit: " %", range: vanishing, get: |s| s.points[s.point][0], set: |s, v, _| s.points[s.point][0] = v },
    Dial { slot: "fuite-y", label: "Position verticale", unit: " %", range: vanishing, get: |s| s.points[s.point][1], set: |s, v, _| s.points[s.point][1] = v },
    Dial {
        slot: "opacite-calque",
        label: "Opacité du calque",
        unit: " %",
        range: percent,
        get: |s| s.opacity.unwrap_or_else(|| s.active().map_or(100., |l| (l.opacity * 100.).round())),
        set: |s, v, _| s.opacity = Some(v),
    },
    Dial {
        slot: "etape",
        label: "État à comparer",
        unit: "",
        range: |s| (0., s.work.as_ref().map_or(0, |w| w.drawing.edits.len()) as f64),
        get: |s| s.preview.unwrap_or_else(|| s.work.as_ref().map_or(0, |w| w.drawing.cursor)) as f64,
        set: |s, v, _| s.preview = Some(v as usize),
    },
    Dial {
        slot: "dose",
        label: "Dose du deuxième pigment",
        unit: " %",
        range: percent,
        get: |s| if let Board::Colors(p) = &s.board { p.dose } else { 0. },
        set: |s, v, _| {
            if let Board::Colors(p) = &mut s.board {
                p.dose = v;
            }
        },
    },
    Dial {
        slot: "tranches-colonnes",
        label: "Colonnes de tranches",
        unit: "",
        range: |_| (1., 8.),
        get: |s| if let Board::References(f) = &s.board { f.cuts.0 as f64 } else { 1. },
        set: |s, v, _| {
            if let Board::References(f) = &mut s.board {
                f.cuts.0 = v as i64;
            }
        },
    },
    Dial {
        slot: "tranches-lignes",
        label: "Lignes de tranches",
        unit: "",
        range: |_| (1., 8.),
        get: |s| if let Board::References(f) = &s.board { f.cuts.1 as f64 } else { 1. },
        set: |s, v, _| {
            if let Board::References(f) = &mut s.board {
                f.cuts.1 = v as i64;
            }
        },
    },
];

pub(crate) fn label(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(13.)).text_color(t.text_secondary).child(text.into())
}

fn rule(t: &Theme) -> Div {
    div().h(px(1.)).flex_none().bg(t.hairline)
}

/// Bouton d’un choix parmi plusieurs.
pub(crate) fn choice(id: impl Into<gpui::ElementId>, text: impl Into<SharedString>, on: bool, cx: &gpui::App) -> Stateful<Div> {
    button(id, text, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(on)
}

/// Bouton éteint tant que `ready` est faux.
pub(crate) fn when_ready(b: Stateful<Div>, ready: bool, go: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static, cx: &mut Context<Shell>) -> Stateful<Div> {
    if ready { b.on_click(cx.listener(move |this, _, w, cx| go(this, w, cx))) } else { b.opacity(0.5).cursor_default() }
}

/// Bouton qui donne une valeur à un réglage du calque.
fn layer_choice(b: Stateful<Div>, id: &str, change: fn(&mut Layer, &str), value: &str, cx: &mut Context<Shell>) -> Stateful<Div> {
    let (id, value) = (id.to_owned(), value.to_owned());
    b.on_click(cx.listener(move |this, _, w, cx| this.change_drawing_layer(&id, |l| change(l, &value), w, cx)))
}

fn column(id: &'static str, width: f32, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(width))
        .flex_none()
        .h_full()
        .overflow_y_scroll()
        .p(space::S4)
        .rounded(radius::CARD)
        .bg(t.card)
        .border_1()
        .border_color(t.hairline)
        .flex()
        .flex_col()
        .gap(space::S3)
}

impl Shell {
    fn dial_at(&mut self, slot: &'static str, x: Pixels, cx: &mut Context<Self>) {
        let Some(dial) = DIALS.iter().find(|d| d.slot == slot) else { return };
        let Some(s) = self.projets.drawing.as_mut() else { return };
        let Some(b) = s.tracks.borrow().get(slot).and_then(|c| c.get()) else { return };
        let (low, high) = (dial.range)(s);
        let f = (f64::from(x - b.origin.x) / f64::from(b.size.width).max(1.)).clamp(0., 1.);
        (dial.set)(s, (low + f * (high - low)).round(), cx);
        cx.notify();
    }

    /// Fin d’un réglage : seule l’opacité du calque s’écrit dans la toile.
    fn dial_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.drawing.as_mut() else { return };
        s.sliding = None;
        if let (Some(v), Some(id)) = (s.opacity.take(), s.active().map(|l| l.id.clone())) {
            self.change_drawing_layer(&id, |l| l.opacity = v / 100., window, cx);
        }
        cx.notify();
    }

    /// Règle un curseur à une valeur donnée, puis valide.
    pub fn set_drawing_dial(&mut self, slot: &str, value: f64, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some(dial), Some(s)) = (DIALS.iter().find(|d| d.slot == slot), self.projets.drawing.as_mut()) {
            let (low, high) = (dial.range)(s);
            (dial.set)(s, value.clamp(low, high), cx);
        }
        self.dial_done(window, cx);
    }

    pub(crate) fn drawing_dial(&self, slot: &'static str, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let (Some(s), Some(dial)) = (self.projets.drawing.as_ref(), DIALS.iter().find(|d| d.slot == slot)) else { return div() };
        let ((low, high), value) = ((dial.range)(s), (dial.get)(s));
        let ratio = if high > low { ((value - low) / (high - low)).clamp(0., 1.) as f32 } else { 0. };
        let cell = s.tracks.borrow_mut().entry(slot).or_default().clone();
        let shown = format!("{}{}", if value < 0. { format!("−{}", -value) } else { value.to_string() }, dial.unit);
        div().flex().flex_col().child(div().flex().items_center().justify_between().gap(space::S2).child(label(dial.label, &t)).child(meta(shown.clone(), cx))).child(
            div()
                .id(("curseur-dessin", DIALS.iter().position(|d| d.slot == slot).unwrap_or(0)))
                .role(Role::Slider)
                .aria_label(format!("{}, {shown}", dial.label))
                .tab_index(0)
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
                        .child(div().absolute().left_0().top_0().h_full().w(relative(ratio)).rounded(px(2.)).bg(t.text_secondary))
                        .child(div().absolute().top(px(-4.)).left(relative(ratio)).ml(px(-6.)).size(px(12.)).rounded_full().bg(t.text)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        if let Some(s) = this.projets.drawing.as_mut() {
                            s.sliding = Some(slot);
                        }
                        this.dial_at(slot, e.position.x, cx);
                    }),
                )
                .on_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                    let k = match e.keystroke.key.as_str() {
                        "left" | "down" => -1.,
                        "right" | "up" => 1.,
                        _ => return,
                    };
                    let step = if e.keystroke.modifiers.shift { 10. } else { 1. };
                    this.set_drawing_dial(slot, value + k * step, w, cx);
                    cx.stop_propagation();
                })),
        )
    }

    fn drawing_details(&self, key: &'static str, text: &'static str, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let open = self.projets.drawing.as_ref().is_some_and(|s| s.open.contains(key));
        let hover = t.raised;
        div().child(
            div()
                .id(key)
                .role(Role::Button)
                .aria_label(text)
                .aria_expanded(open)
                .tab_index(0)
                .h(px(32.))
                .mx(px(-8.))
                .px(space::S2)
                .flex()
                .items_center()
                .justify_between()
                .rounded(radius::ROW)
                .cursor_pointer()
                .text_size(px(14.))
                .text_color(t.text)
                .hover(move |s| s.bg(hover))
                .focus_visible(|s| s.bg(t.raised))
                .child(text)
                .child(icon(if open { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_drawing_section(key, cx))),
        )
    }

    /// Ouvre ou ferme une section repliée ; fermer l’historique arrête la comparaison.
    pub fn toggle_drawing_section(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            if !s.open.remove(key) {
                s.open.insert(key);
            } else if key == "historique-toile" {
                s.preview = None;
            }
        }
        cx.notify();
    }

    pub(crate) fn render_drawing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        self.load_drawing();
        let Some(project) = self.projets.drawing.as_ref().and_then(|s| Project::from_path(&s.project)) else {
            return div().into_any_element();
        };
        let list = self.project_drawings(&project);
        let ready = self.projets.drawing.as_ref().is_some_and(|s| s.work.is_some());
        let beside = self.projets.drawing.as_ref().is_some_and(|s| !matches!(s.board, Board::Canvas));
        let back = button("retour-projet", if beside { "Revenir à la toile" } else { "Revenir au projet" }, ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| match this.projets.drawing.as_mut() {
                Some(s) if !matches!(s.board, Board::Canvas) => {
                    s.board = Board::Canvas;
                    cx.notify();
                }
                _ => this.close_drawing(cx),
            }));
        let actions = div()
            .flex()
            .gap(space::S2)
            .when(ready && !beside, |d| {
                d.child(button("references", "Références et formats", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.open_references(cx))))
                    .child(button("exporter-png", "Exporter en PNG", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.open_drawing_form("export", None, w, cx))))
            })
            .child(
                button("nouvelle-toile", "Nouvelle toile", ButtonKind::Primary, cx)
                    .child(icon(Icon::Plus, 16., t.on_accent))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, w, cx| this.open_form(Kind::NewDrawing, w, cx))),
            );
        let title = match self.projets.drawing.as_ref().map(|s| &s.board) {
            Some(Board::Colors(_)) => "Atelier des couleurs",
            Some(Board::References(_)) => "Références et formats",
            _ => "Atelier de dessin",
        };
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
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(title))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(actions);
        let page = div()
            .id("atelier-dessin")
            .relative()
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, w, cx| this.drawing_drag(e, w, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, e: &MouseUpEvent, w, cx| this.drawing_drop(e.position, w, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, e: &MouseUpEvent, w, cx| this.drawing_drop(e.position, w, cx)))
            .child(div().flex().flex_none().child(back))
            .child(header.flex_none());
        if beside {
            let body = self.drawing_board_page(window, cx);
            return page.child(div().id("panneau-dessin").flex_1().min_h(px(0.)).overflow_y_scroll().child(body)).into_any_element();
        }
        let selected = self.projets.drawing.as_ref().and_then(|s| s.selected.clone());
        let mut tabs = div().flex().flex_wrap().gap(space::S2);
        for (i, (path, title)) in list.iter().enumerate() {
            let on = selected.as_deref() == Some(path.as_str());
            let path = path.clone();
            tabs = tabs.child(choice(("toile", i), title.clone(), on, cx).on_click(cx.listener(move |this, _, _, cx| this.select_drawing(&path, cx))));
        }
        if !ready {
            let text = if list.is_empty() { "Crée une toile pour commencer à dessiner" } else { UNREADABLE };
            return page.child(tabs).child(div().text_size(px(15.)).text_color(t.text_secondary).child(text)).into_any_element();
        }
        let (cursor, total) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()).map_or((0, 0), |w| (w.drawing.cursor, w.drawing.edits.len()));
        let bar = div().flex().flex_none().items_center().justify_between().gap(space::S4).child(tabs).child(
            div()
                .flex()
                .flex_none()
                .gap(space::S1)
                .child(when_ready(button("annuler-geste", "Annuler", ButtonKind::Ghost, cx), cursor > 0, |this, w, cx| this.undo_drawing(w, cx), cx))
                .child(when_ready(button("retablir-geste", "Rétablir", ButtonKind::Ghost, cx), cursor < total, |this, w, cx| this.redo_drawing(w, cx), cx)),
        );
        let view = window.viewport_size();
        let wide = f32::from(view.width) >= WIDE;
        let tools = self.drawing_tools(cx);
        let layers = self.drawing_layers(cx);
        let mut body = div().flex_1().min_h(px(0.)).flex().gap(space::S4);
        let taken = if wide {
            body = body.child(column("outils-dessin", TOOLS, &t).children(tools));
            TOOLS + LAYERS + 32.
        } else {
            body = body.child(column("outils-dessin", TOOLS, &t).children(tools).child(rule(&t)).children(layers.iter().map(|f| f(self, cx)).collect::<Vec<_>>()));
            TOOLS + 16.
        };
        let room = (f32::from(view.width) - 48. - taken, f32::from(view.height) - TOP_BAR - 16. - DOCK_ZONE - 178.);
        let work = self.drawing_work(room, cx);
        body = body.child(work);
        if wide {
            body = body.child(column("calques-dessin", LAYERS, &t).children(layers.iter().map(|f| f(self, cx)).collect::<Vec<_>>()));
        }
        let float = self.floating_reference(window, cx);
        page.child(bar).child(body).children(float).into_any_element()
    }

    fn drawing_drag(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.drawing.as_mut() else { return };
        let busy = s.live.is_some() || s.sliding.is_some() || s.float_drag.is_some();
        if !busy {
            return;
        }
        // Bouton relâché hors de la fenêtre : le geste s’arrête là.
        if e.pressed_button != Some(MouseButton::Left) {
            return self.drawing_drop(e.position, window, cx);
        }
        if let Some(slot) = s.sliding {
            self.dial_at(slot, e.position.x, cx);
        } else if let (Some(from), Some((_, at))) = (s.float_drag, s.float.as_mut()) {
            *at += e.position - from;
            s.float_drag = Some(e.position);
            cx.notify();
        } else {
            self.drawing_move(e.position, cx);
        }
    }

    fn drawing_drop(&mut self, at: gpui::Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.drawing.as_mut() else { return };
        s.float_drag = None;
        if s.sliding.is_some() {
            self.dial_done(window, cx);
        } else if s.live.is_some() {
            self.drawing_up(at, window, cx);
        }
    }

    fn drawing_tools(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.theme().clone();
        let Some(s) = self.projets.drawing.as_ref() else { return Vec::new() };
        let selected = s.work.as_ref().is_some_and(|w| w.drawing.selection.is_some());
        let at = match (s.tool, s.brush.erase) {
            (Tool::Lasso, _) => 2,
            (_, true) => 1,
            _ => 0,
        };
        let items = ["Pinceau", "Gomme", "Lasso"].into_iter().enumerate().map(|(i, name)| {
            let item = div().id(("outil", i)).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.projets.drawing.as_mut() {
                    s.tool = if i == 2 { Tool::Lasso } else { Tool::Brush };
                    s.brush.erase = i == 1;
                }
                cx.notify();
            }));
            (SharedString::from(name), item)
        });
        let items: Vec<_> = items.collect();
        let mut brushes = div().flex().flex_wrap().gap(space::S1);
        for (i, (key, name)) in BRUSHES.into_iter().enumerate() {
            brushes = brushes.child(choice(("brosse", i), name, s.brush.kind == key, cx).on_click(cx.listener(move |this, _, _, cx| {
                this.tune_drawing_brush(|b| b.kind = key, cx);
                if let Some(s) = this.projets.drawing.as_mut() {
                    s.look.sharp = matches!(key, "pixel" | "dither");
                }
            })));
        }
        let mut swatches = div().flex().flex_wrap().gap(space::S2);
        for (i, c) in s.palette().into_iter().enumerate() {
            swatches = swatches.child(swatch(("couleur", i), c, s.brush.color == c, &t).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.projets.drawing.as_mut() {
                    s.paint_with(c, cx);
                }
                cx.notify();
            })));
        }
        let color = div()
            .flex()
            .items_center()
            .gap(space::S2)
            .child(div().size(px(32.)).flex_none().rounded(radius::ROW).bg(rgb(s.brush.color)).border_1().border_color(t.hairline_strong))
            .child(input_box("code-couleur", "Code de la couleur", s.color.clone(), &t))
            .child(icon_button("garder-couleur", Icon::Plus, "Garder la couleur", cx).on_click(cx.listener(|this, _, _, cx| {
                if let Some(c) = this.projets.drawing.as_ref().map(|s| crate::dessin::hex(s.brush.color)) {
                    this.keep_drawing_colors(&[c], cx);
                }
            })));
        let mut out = vec![
            segmented("outils", items, at, cx).into_any_element(),
            label("Brosse", &t).into_any_element(),
            brushes.into_any_element(),
            label("Couleur", &t).into_any_element(),
            color.into_any_element(),
            swatches.into_any_element(),
            self.drawing_details("nuancer", "Nuancer la couleur", cx).into_any_element(),
        ];
        let open = |k: &str| s.open.contains(k);
        if open("nuancer") {
            out.extend(["teinte", "saturation", "clarte"].map(|k| self.drawing_dial(k, cx).into_any_element()));
        }
        out.push(
            div()
                .flex()
                .child(button("atelier-couleurs", "Atelier des couleurs", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.open_color_board(cx))))
                .into_any_element(),
        );
        out.push(rule(&t).into_any_element());
        out.extend(["taille", "opacite", "stabilisation"].map(|k| self.drawing_dial(k, cx).into_any_element()));
        out.push(rule(&t).into_any_element());
        out.push(self.drawing_details("selection-toile", "Sélection et maillage", cx).into_any_element());
        if open("selection-toile") {
            if !selected {
                out.push(label("Choisis Lasso puis trace le contour de la zone", &t).into_any_element());
            }
            let row = div()
                .flex()
                .flex_wrap()
                .gap(space::S1)
                .child(when_ready(button("miroir-x", "Copier en miroir horizontal", ButtonKind::Ghost, cx), selected, |this, w, cx| this.mirror_selection(true, w, cx), cx))
                .child(when_ready(button("miroir-y", "Copier en miroir vertical", ButtonKind::Ghost, cx), selected, |this, w, cx| this.mirror_selection(false, w, cx), cx))
                .child(when_ready(button("retirer-selection", "Retirer la sélection", ButtonKind::Ghost, cx), selected, |this, w, cx| this.clear_drawing_selection(w, cx), cx));
            out.push(row.into_any_element());
            if selected {
                out.extend(["maille-x", "maille-y"].map(|k| self.drawing_dial(k, cx).into_any_element()));
                out.push(
                    div()
                        .flex()
                        .child(
                            button("appliquer-maillage", "Appliquer le maillage", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.apply_drawing_mesh(w, cx))),
                        )
                        .into_any_element(),
                );
            }
        }
        out.push(self.drawing_details("reperes-toile", "Repères", cx).into_any_element());
        if open("reperes-toile") {
            let mut sides = div().flex().flex_wrap().gap(space::S1);
            for (i, (key, name)) in SYMMETRY.into_iter().enumerate() {
                sides = sides.child(
                    choice(("symetrie", i), name, s.brush.symmetry == key, cx).on_click(cx.listener(move |this, _, _, cx| this.tune_drawing_brush(|b| b.symmetry = key, cx))),
                );
            }
            out.extend([label("Symétrie", &t).into_any_element(), sides.into_any_element()]);
            if s.brush.symmetry != "none" {
                out.push(self.drawing_dial("axe", cx).into_any_element());
            }
            out.extend(["colonnes", "lignes", "rotation"].map(|k| self.drawing_dial(k, cx).into_any_element()));
            if s.look.angle != 0. {
                out.push(
                    div()
                        .flex()
                        .child(
                            button("toile-droite", "Remettre la toile droite", ButtonKind::Ghost, cx)
                                .on_click(cx.listener(|this, _, w, cx| this.set_drawing_dial("rotation", 0., w, cx))),
                        )
                        .into_any_element(),
                );
            }
            let mut counts = div().flex().flex_wrap().gap(space::S1);
            for (i, name) in ["Aucun", "Un point", "Deux points", "Trois points"].into_iter().enumerate() {
                counts = counts.child(choice(("fuites", i), name, s.vanishing == i, cx).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.projets.drawing.as_mut() {
                        s.vanishing = i;
                        s.point = s.point.min(i.saturating_sub(1));
                    }
                    cx.notify();
                })));
            }
            out.extend([label("Points de fuite", &t).into_any_element(), counts.into_any_element()]);
            if s.vanishing > 1 {
                let mut which = div().flex().items_center().gap(space::S1).child(label("Point à régler", &t));
                for i in 0..s.vanishing {
                    which = which.child(choice(("fuite", i), (i + 1).to_string(), s.point == i, cx).on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.drawing.as_mut() {
                            s.point = i;
                        }
                        cx.notify();
                    })));
                }
                out.push(which.into_any_element());
            }
            if s.vanishing > 0 {
                out.extend(["fuite-x", "fuite-y"].map(|k| self.drawing_dial(k, cx).into_any_element()));
            }
            out.push(
                check("voir-gris", "Voir en gris", s.look.grey, &t)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.projets.drawing.as_mut() {
                            s.look.grey = !s.look.grey;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        out
    }

    /// Morceaux de la colonne des calques, dessinés à la suite.
    fn drawing_layers(&self, _: &mut Context<Self>) -> [fn(&Self, &mut Context<Self>) -> Div; 3] {
        [Self::layer_list, Self::layer_settings, Self::group_list]
    }

    fn layer_list(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let Some((s, w)) = self.projets.drawing.as_ref().and_then(|s| Some((s, s.work.as_ref()?))) else { return div() };
        let active = s.active().map(|l| l.id.clone());
        let mut layers = div().flex().flex_col().gap(px(2.)).mx(px(-8.));
        for (i, l) in w.scene.layers.iter().rev().enumerate() {
            let on = active.as_deref() == Some(l.id.as_str());
            let (pick, flip) = (l.id.clone(), l.id.clone());
            let hover = t.raised;
            let group = w.scene.groups.iter().find(|g| g.id == l.group).map(|g| g.name.clone()).unwrap_or_default();
            layers = layers.child(
                div()
                    .id(("calque-toile", i))
                    .h(px(36.))
                    .px(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::ROW)
                    .when(on, |d| d.bg(t.raised))
                    .when(!on, |d| d.hover(move |s| s.bg(hover)))
                    .child(
                        eye(("visible", i), format!("Afficher le calque {}", l.name), l.visible, &t)
                            .on_click(cx.listener(move |this, _, w, cx| this.toggle_drawing_layer(&flip, w, cx))),
                    )
                    .child(
                        div()
                            .id(("choisir-calque", i))
                            .role(Role::Button)
                            .aria_label(format!("Dessiner sur {}", l.name))
                            .aria_selected(on)
                            .tab_index(0)
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(space::S2)
                            .cursor_pointer()
                            .rounded(px(4.))
                            .focus_visible(|s| s.border_1().border_color(t.accent))
                            .child(div().truncate().text_size(px(14.)).text_color(if on { t.text } else { t.text_secondary }).child(l.name.clone()))
                            .when(w.scene.groups.len() > 1, |d| d.child(div().flex_none().child(meta(group, cx))))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(s) = this.projets.drawing.as_mut() {
                                    s.layer = Some(pick.clone());
                                    s.opacity = None;
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(
                div().flex().items_center().justify_between().child(label("Calques", &t)).child(
                    icon_button("ajouter-calque", Icon::Plus, "Ajouter un calque", cx).on_click(cx.listener(|this, _, w, cx| this.open_drawing_form("new-layer", None, w, cx))),
                ),
            )
            .child(layers)
    }

    fn layer_settings(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let Some((l, w)) = self.projets.drawing.as_ref().and_then(|s| Some((s.active()?, s.work.as_ref()?))) else { return div() };
        let at = w.scene.layers.iter().position(|x| x.id == l.id).unwrap_or(0);
        let mut blends = div().flex().flex_wrap().gap(space::S1);
        for (i, (key, name)) in BLENDS.into_iter().enumerate() {
            blends = blends.child(layer_choice(choice(("fusion", i), name, l.blend == key, cx), &l.id, |l, v| v.clone_into(&mut l.blend), key, cx));
        }
        let below = &w.scene.layers[..at];
        let clip = below.iter().find(|b| b.id == l.clip).map_or("", |b| b.id.as_str());
        let mut masks = div().flex().flex_wrap().gap(space::S1);
        for (i, (id, name)) in std::iter::once(("", "Aucun")).chain(below.iter().map(|b| (b.id.as_str(), b.name.as_str()))).enumerate() {
            masks = masks.child(layer_choice(choice(("ecretage", i), name.to_owned(), clip == id, cx), &l.id, |l, v| v.clone_into(&mut l.clip), id, cx));
        }
        let lock = l.id.clone();
        div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S1)
                    .child(when_ready(
                        button("monter-calque", "Monter", ButtonKind::Ghost, cx),
                        at + 1 < w.scene.layers.len(),
                        |this, w, cx| this.shift_drawing_layer(1, w, cx),
                        cx,
                    ))
                    .child(when_ready(button("descendre-calque", "Descendre", ButtonKind::Ghost, cx), at > 0, |this, w, cx| this.shift_drawing_layer(-1, w, cx), cx)),
            )
            .child(self.drawing_dial("opacite-calque", cx))
            .child(label("Fusion", &t))
            .child(blends)
            .when(at > 0, |d| d.child(label("Masque d’écrêtage", &t)).child(masks))
            .child(check("verrou-calque", "Verrouiller la transparence", l.alpha_lock, &t).on_click(cx.listener(move |this, _, w, cx| {
                this.change_drawing_layer(&lock, |l| l.alpha_lock = !l.alpha_lock, w, cx);
            })))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S1)
                    .child(
                        button("ranger-calque", "Renommer ou ranger", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.open_drawing_form("edit-layer", None, w, cx))),
                    )
                    .child(when_ready(
                        button("retirer-calque", "Retirer le calque", ButtonKind::Ghost, cx),
                        w.scene.layers.len() > 1,
                        |this, w, cx| this.shift_drawing_layer(0, w, cx),
                        cx,
                    )),
            )
            .child(rule(&t))
    }

    fn group_list(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let Some(w) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()) else { return div() };
        let mut groups = div().flex().flex_col();
        for (i, g) in w.scene.groups.iter().enumerate() {
            let id = g.id.clone();
            groups = groups.child(
                div()
                    .h(px(36.))
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(
                        eye(("groupe-visible", i), format!("Afficher le groupe {}", g.name), g.visible, &t)
                            .on_click(cx.listener(move |this, _, w, cx| this.toggle_drawing_group(&id, w, cx))),
                    )
                    .child(div().truncate().text_size(px(14.)).text_color(t.text_secondary).child(g.name.clone())),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(
                div().flex().items_center().justify_between().child(label("Groupes", &t)).child(
                    icon_button("ajouter-groupe", Icon::Plus, "Ajouter un groupe", cx).on_click(cx.listener(|this, _, w, cx| this.open_drawing_form("new-group", None, w, cx))),
                ),
            )
            .child(groups)
    }

    /// Toile, comparaison et historique, dans la place `room`.
    fn drawing_work(&mut self, room: (f32, f32), cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        if let Some(s) = self.projets.drawing.as_mut()
            && let (Some(at), Some(w)) = (s.preview, &s.work)
            && s.before_scene.as_ref().is_none_or(|b| (b.0, b.1) != (w.rev, at))
        {
            s.before_scene = Some((w.rev, at, Rc::new(w.drawing.scene(at))));
        }
        let Some((s, w)) = self.projets.drawing.as_ref().and_then(|s| Some((s, s.work.as_ref()?))) else { return div() };
        let opened = s.open.contains("historique-toile");
        let compared = s.preview.and(s.before_scene.as_ref());
        let step = s.preview.unwrap_or(w.drawing.cursor).min(w.drawing.edits.len());
        let name = if step == 0 { "Toile vierge".to_owned() } else { drawing::label(&w.drawing.edits[step - 1]) };
        let below = 44. + if opened { 100. } else { 0. } + if compared.is_some() { 24. } else { 0. };
        let half = if compared.is_some() { (room.0 - 16.) / 2. } else { room.0 };
        // La toile garde 16 px de marge dans son cadre.
        let (fw, fh) = ((half - 34.).max(80.), (room.1 - below - 34.).max(80.));
        let k = (fw / w.scene.width as f32).min(fh / w.scene.height as f32);
        let size = (w.scene.width as f32 * k, w.scene.height as f32 * k);
        let frame = |child: AnyElement| {
            div()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .rounded(radius::CARD)
                .bg(t.deep)
                .border_1()
                .border_color(t.hairline)
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(child)
        };
        let titled = |name: &'static str, child: Div| div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S1).child(label(name, &t)).child(child);
        let board = frame(self.drawing_sheet(size, cx).into_any_element());
        let boards = match compared {
            None => div().flex_1().min_h(px(0.)).flex().child(board),
            Some((rev, at, scene)) => {
                let (art, scene, look) = (s.before.clone(), scene.clone(), s.look);
                let key = rev << 24 | *at as u64;
                let sheet = div().w(px(size.0)).h(px(size.1)).child(
                    canvas(
                        |_, _, _| {},
                        move |b, _, window, _| {
                            art.borrow_mut().paint(&scene, key, look, b, window);
                        },
                    )
                    .size_full(),
                );
                div().flex_1().min_h(px(0.)).flex().gap(space::S4).child(titled("Toile actuelle", board)).child(titled("État précédent", frame(sheet.into_any_element())))
            }
        };
        let status = format!("{step} / {} · {name}", w.drawing.edits.len());
        let mut history = div().flex().flex_col().flex_none().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(space::S4)
                .child(self.drawing_details("historique-toile", "Historique", cx).pl(space::S2))
                .child(meta(format!("{} × {} px · {} ppp", w.drawing.width, w.drawing.height, w.drawing.dpi), cx)),
        );
        if opened {
            let (moved, comparing) = (step != w.drawing.cursor, s.preview.is_some());
            history = history.child(
                div().px(space::S2).flex().flex_col().gap(space::S1).child(self.drawing_dial("etape", cx)).child(
                    div().flex().items_center().justify_between().gap(space::S2).child(meta(status, cx)).child(
                        div()
                            .flex()
                            .gap(space::S1)
                            .child(when_ready(
                                button("fermer-comparaison", "Fermer la comparaison", ButtonKind::Ghost, cx),
                                comparing,
                                |this, _, cx| this.compare_drawing(None, cx),
                                cx,
                            ))
                            .child(when_ready(
                                button("revenir-etat", "Revenir à cet état", ButtonKind::Secondary, cx),
                                moved,
                                move |this, w, cx| this.seek_drawing(step, "", w, cx),
                                cx,
                            )),
                    ),
                ),
            );
        }
        div().flex_1().min_w(px(0.)).h_full().flex().flex_col().gap(space::S2).child(boards).child(history)
    }

    /// Montre une étape passée à côté de la toile.
    pub fn compare_drawing(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            s.preview = at;
            if at.is_some() {
                s.open.insert("historique-toile");
            }
        }
        cx.notify();
    }

    fn drawing_sheet(&self, (w, h): (f32, f32), cx: &mut Context<Self>) -> Stateful<Div> {
        let Some((s, work)) = self.projets.drawing.as_ref().and_then(|s| Some((s, s.work.as_ref()?))) else { return div().id("toile") };
        let (art, scene, rev, look) = (s.art.clone(), work.scene.clone(), work.rev, s.look);
        let guides = Guides {
            grid: (s.grid.0 as usize, s.grid.1 as usize),
            vanishing: s.points[..s.vanishing].to_vec(),
            selection: match &s.live {
                Some(Live::Lasso { points, .. }) => points.clone(),
                _ => work.drawing.selection.clone().unwrap_or_default(),
            },
            mesh: s.mesh_on.then_some((s.mesh.0 / 100., s.mesh.1 / 100.)),
            axis: match s.brush.symmetry {
                "vertical" => Some((false, s.brush.axis)),
                "horizontal" => Some((true, s.brush.axis)),
                _ => None,
            },
        };
        let focus = s.focus.clone();
        div()
            .id("toile")
            .role(Role::Group)
            .aria_label(tr("Toile, dessine avec la souris ou le stylet", cx))
            .track_focus(&focus)
            .w(px(w))
            .h(px(h))
            .flex_none()
            .cursor_crosshair()
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, _| {
                        let place = art.borrow_mut().paint(&scene, rev, look, b, window);
                        if let Some(p) = place {
                            guides.paint(&scene, p, window);
                        }
                    },
                )
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, w, cx| this.drawing_down(e.position, w, cx)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let k = &e.keystroke;
                match k.key.as_str() {
                    "escape" if this.projets.drawing.as_ref().is_some_and(|s| s.live.is_some()) => this.cancel_stroke(cx),
                    "z" | "y" if !(k.modifiers.control || k.modifiers.platform) => return,
                    "z" if k.modifiers.shift => this.redo_drawing(w, cx),
                    "z" => this.undo_drawing(w, cx),
                    "y" => this.redo_drawing(w, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
    }
}

/// Champ d’une ligne sans libellé visible.
pub(crate) fn input_box(id: &'static str, name: &'static str, input: gpui::Entity<asterelle_ui::editor::TextEditor>, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(name)
        .flex_1()
        .min_w(px(0.))
        .h(px(32.))
        .px(space::S2)
        .flex()
        .items_center()
        .rounded(radius::ROW)
        .bg(t.raised)
        .border_1()
        .border_color(t.hairline)
        .font_family(font::MONO)
        .text_size(px(13.))
        .child(input)
}

pub(crate) fn swatch(id: impl Into<gpui::ElementId>, color: u32, on: bool, t: &Theme) -> Stateful<Div> {
    let accent = t.accent;
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(format!("Couleur {}", crate::dessin::hex(color)))
        .aria_selected(on)
        .tab_index(0)
        .size(px(24.))
        .rounded(px(12.))
        .bg(rgb(color))
        .border_2()
        .border_color(if on { t.accent } else { t.hairline_strong })
        .cursor_pointer()
        .focus_visible(move |s| s.border_color(accent))
}

fn eye(id: impl Into<gpui::ElementId>, name: String, on: bool, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(name)
        .aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
        .tab_index(0)
        .flex_none()
        .cursor_pointer()
        .rounded(px(4.))
        .focus_visible(|s| s.bg(t.raised_hover))
        .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., t.text_secondary))
}

pub(crate) fn check(id: &'static str, text: &'static str, on: bool, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(text)
        .aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
        .tab_index(0)
        .h(px(32.))
        .flex()
        .items_center()
        .gap(space::S2)
        .cursor_pointer()
        .rounded(radius::ROW)
        .focus_visible(|s| s.bg(t.raised))
        .text_size(px(14.))
        .text_color(t.text_secondary)
        .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., t.text_secondary))
        .child(text)
}

/// Repères peints par-dessus la toile, jamais enregistrés dans l’image.
struct Guides {
    grid: (usize, usize),
    vanishing: Vec<[f64; 2]>,
    selection: Vec<[f64; 2]>,
    mesh: Option<(f64, f64)>,
    axis: Option<(bool, f64)>,
}

impl Guides {
    fn paint(&self, scene: &Scene, place: Place, window: &mut Window) {
        let (w, h) = (scene.width as f64, scene.height as f64);
        let line = |window: &mut Window, list: &[([f64; 2], [f64; 2])], width: f32, dash: &[Pixels], color: gpui::Rgba| {
            let mut b = PathBuilder::stroke(px(width));
            if !dash.is_empty() {
                b = b.dash_array(dash);
            }
            let mut any = false;
            for (from, to) in list.iter().filter_map(|(a, b)| place.clip(*a, *b)) {
                b.move_to(place.at(from));
                b.line_to(place.at(to));
                any = true;
            }
            if let Some(path) = b.build().ok().filter(|_| any) {
                window.paint_path(path, color);
            }
        };
        let dot = |window: &mut Window, p: [f64; 2], r: f32, color: gpui::Rgba| {
            if (0. ..=w).contains(&p[0]) && (0. ..=h).contains(&p[1]) {
                window.paint_quad(gpui::fill(gpui::Bounds::centered_at(place.at(p), gpui::size(px(r * 2.), px(r * 2.))), color).corner_radii(px(r)));
            }
        };
        let ink = rgba(0x27283a65);
        let cols = (1..self.grid.0).map(|i| i as f64 * w / self.grid.0 as f64).map(|x| ([x, 0.], [x, h]));
        let rows = (1..self.grid.1).map(|i| i as f64 * h / self.grid.1 as f64).map(|y| ([0., y], [w, y]));
        line(window, &cols.chain(rows).collect::<Vec<_>>(), 1., &[], ink);
        for (i, p) in self.vanishing.iter().enumerate() {
            let (o, color) = ([p[0] * w / 100., p[1] * h / 100.], rgba(VANISHING[i % 3]));
            let far = w.hypot(h) * 4.;
            let rays = (0..20).map(|k| {
                let (s, c) = (f64::from(k) * std::f64::consts::PI / 20.).sin_cos();
                ([o[0] - c * far, o[1] - s * far], [o[0] + c * far, o[1] + s * far])
            });
            line(window, &rays.collect::<Vec<_>>(), 1., &[], color);
            dot(window, o, 4., color);
        }
        if let Some((across, at)) = self.axis {
            let axis = if across { ([0., h * at], [w, h * at]) } else { ([w * at, 0.], [w * at, h]) };
            line(window, &[axis], 1., &[px(6.), px(4.)], rgb(0x284d82));
        }
        let n = self.selection.len();
        if n < 3 {
            if let Some(p) = self.selection.first() {
                dot(window, *p, 3., rgb(0x5633a3));
            }
            return;
        }
        let mut fill = PathBuilder::fill();
        fill.add_polygon(&self.selection.iter().map(|p| place.at(*p)).collect::<Vec<_>>(), true);
        if let Ok(path) = fill.build() {
            window.paint_path(path, rgba(0xab8cef32));
        }
        let sides: Vec<_> = (0..n).map(|i| (self.selection[i], self.selection[(i + 1) % n])).collect();
        line(window, &sides, 2., &[], rgb(0x5633a3));
        if let (Some((x, y)), Some(f)) = (self.mesh, raster::frame(&self.selection)) {
            let m = raster::mesh(f.map(|v| v as f64), x, y);
            let edges = [(0, 1), (1, 2), (3, 4), (4, 5), (6, 7), (7, 8), (0, 3), (3, 6), (1, 4), (4, 7), (2, 5), (5, 8)].map(|(a, b)| (m[a], m[b]));
            line(window, &edges, 1., &[], rgb(0x284d82));
            dot(window, m[4], 5., rgb(0x284d82));
        }
    }
}
