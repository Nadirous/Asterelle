//! Curseur horizontal commun aux ateliers : souris, flèches et valeur annoncée aux lecteurs d’écran.

use std::cell::Cell;
use std::rc::Rc;

use asterelle_ui::langue::tr;
use asterelle_ui::theme::ActiveTheme;
use asterelle_ui::theme::{font, space};
use gpui::{
    Bounds, Context, Div, ElementId, InteractiveElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, canvas, div, px,
};

use crate::Shell;

/// Place de la glissière à l’écran, mesurée au rendu.
pub(crate) type Place = Rc<Cell<Option<Bounds<Pixels>>>>;

#[derive(Clone, Copy)]
pub(crate) struct Range {
    pub min: f64,
    pub max: f64,
    /// Pas des flèches du clavier.
    pub step: f64,
}

pub(crate) fn slider<F>(id: impl Into<ElementId>, label: &'static str, value: f64, range: Range, place: &Place, set: F, cx: &mut Context<Shell>) -> Stateful<Div>
where
    F: Fn(&mut Shell, f64, &mut Context<Shell>) + Clone + 'static,
{
    let t = cx.theme().clone();
    let Range { min, max, step } = range;
    let ratio = ((value - min) / (max - min)).clamp(0., 1.) as f32;
    let (cell, read) = (place.clone(), place.clone());
    let keys = set.clone();
    let seek = move |this: &mut Shell, x: Pixels, cx: &mut Context<Shell>| {
        if let Some(b) = read.get() {
            let f = (f64::from(x - b.origin.x) / f64::from(b.size.width).max(1.)).clamp(0., 1.);
            set(this, min + f * (max - min), cx);
        }
    };
    let drag = seek.clone();
    div()
        .id(id)
        .role(Role::Slider)
        .aria_label(tr(label, cx))
        .aria_numeric_value(value)
        .aria_min_numeric_value(min)
        .aria_max_numeric_value(max)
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
        .on_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
            let k = match e.keystroke.key.as_str() {
                "left" | "down" => -step,
                "right" | "up" => step,
                _ => return,
            };
            keys(this, (value + k).clamp(min, max), cx);
            cx.stop_propagation();
        }))
}

/// Curseur avec son nom à gauche et sa valeur à droite.
pub(crate) fn labelled(label: &'static str, shown: impl Into<SharedString>, bar: Stateful<Div>, cx: &gpui::App) -> Div {
    let t = cx.theme();
    div()
        .flex()
        .items_center()
        .gap(space::S3)
        .child(div().w(px(168.)).flex_none().text_size(px(13.)).text_color(t.text_secondary).child(tr(label, cx)))
        .child(bar)
        .child(div().w(px(56.)).flex_none().text_right().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(shown.into()))
}
