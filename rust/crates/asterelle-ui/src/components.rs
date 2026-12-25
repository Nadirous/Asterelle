//! Composants partagés. Chaque écran (Bureau, Notes, Atlas, ateliers…) les réutilise
//! sans style à part.

use gpui::{
    App, Div, ElementId, FontWeight, Hsla, InteractiveElement, ParentElement, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Svg, div, px, svg,
};

use crate::assets::Icon;
use crate::langue::tr;
use crate::theme::{ActiveTheme, Mark, State, font, radius, space};

/// Icône Lucide en 16 ou 18 px, de la couleur du rôle de texte donné.
pub fn icon(icon: Icon, size: f32, color: Hsla) -> Svg {
    svg().path(icon.path()).size(px(size)).flex_none().text_color(color)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind {
    /// Action principale : l’accent pêche, une par écran.
    Primary,
    /// Surface relevée et filet.
    Secondary,
    /// Texte seul, pour les actions discrètes.
    Ghost,
}

/// Bouton de commande, 36 px (ou 32 en barre d’outils), rayon de contrôle.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: ButtonKind, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let label = tr(label, cx);
    let base = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .h(t.look.control)
        .px(space::S4)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(space::S2)
        .rounded(radius::CONTROL)
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .focus_visible(|s| s.border_2().border_color(t.accent))
        .child(label);
    match kind {
        ButtonKind::Primary => {
            let hover = t.accent.blend(Hsla { a: 0.12, ..gpui::white() });
            base.bg(t.accent).text_color(t.on_accent).hover(move |s| s.bg(hover))
        }
        ButtonKind::Secondary => {
            let hover = t.raised_hover;
            base.bg(t.raised).border_1().border_color(t.hairline_strong).text_color(t.text).hover(move |s| s.bg(hover))
        }
        ButtonKind::Ghost => {
            let hover = t.raised;
            base.text_color(t.text_secondary).hover(move |s| s.bg(hover))
        }
    }
}

/// Bouton carré à icône seule, 32 px, avec un libellé accessible obligatoire.
pub fn icon_button(id: impl Into<ElementId>, ic: Icon, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let hover = t.raised;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(tr(label, cx))
        .tab_index(0)
        .size(t.look.square)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .focus_visible(|s| s.border_2().border_color(t.accent))
        .child(icon(ic, 16., t.text_secondary))
}

/// Repère d’état : la forme choisie dans « Personnaliser Asterelle », pour ne pas dépendre de la couleur.
pub fn state_mark(state: State, color: Hsla, cx: &App) -> Div {
    let shape = cx.theme().look.marks[state as usize];
    let base = div().size(px(8.)).flex_none();
    match shape {
        Mark::Circle => base.rounded_full().bg(color),
        Mark::Square => base.rounded(px(1.)).bg(color),
        Mark::Diamond | Mark::Triangle => base.child(
            gpui::canvas(|_, _, _| (), move |b, _, window, _| {
                let (l, r, u, d, m) = (b.left(), b.right(), b.top(), b.bottom(), b.center());
                let mut path = gpui::PathBuilder::fill();
                path.move_to(gpui::point(m.x, u));
                if shape == Mark::Diamond {
                    path.line_to(gpui::point(r, m.y));
                    path.line_to(gpui::point(m.x, d));
                    path.line_to(gpui::point(l, m.y));
                } else {
                    path.line_to(gpui::point(r, d));
                    path.line_to(gpui::point(l, d));
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            })
            .size_full(),
        ),
    }
}

/// Touche de clavier, en chiffres tabulaires.
pub fn keycap(label: impl Into<SharedString>, cx: &App) -> Div {
    let t = cx.theme();
    div()
        .px(px(6.))
        .h(px(20.))
        .flex()
        .items_center()
        .rounded(radius::KEYCAP)
        .border_1()
        .border_color(t.hairline_strong)
        .bg(t.raised)
        .font_family(font::MONO)
        .text_size(px(11.))
        .text_color(t.text_muted)
        .child(label.into())
}

/// Métadonnée discrète en chiffres tabulaires (comptes, dates, versions).
pub fn meta(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = cx.theme();
    let text: SharedString = text.into();
    // Comptes, dates et versions ne sont pas des libellés.
    let text = if text.contains(|c: char| c.is_ascii_digit()) { text } else { tr(text, cx) };
    div().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(text)
}

/// Pastille d’action (Bureau) : surface relevée, icône et libellé.
pub fn chip(id: impl Into<ElementId>, ic: Icon, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let hover = t.raised_hover;
    let label = tr(label, cx);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .h(px(36.))
        .pl(space::S3)
        .pr(space::S4)
        .flex()
        .items_center()
        .gap(space::S2)
        .rounded(radius::CONTROL)
        .bg(t.raised.opacity(0.72))
        .border_1()
        .border_color(t.hairline_strong)
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .focus_visible(|s| s.border_color(t.accent))
        .child(icon(ic, 16., t.text_secondary))
        .child(label)
}

/// Sélecteur segmenté (projections de l’Atlas, onglets de feuille).
pub fn segmented<I>(id: &'static str, items: I, selected: usize, cx: &App) -> Div
where
    I: IntoIterator<Item = (SharedString, Stateful<Div>)>,
{
    let t = cx.theme();
    let _ = id;
    div()
        .flex()
        .p(px(4.))
        .gap(px(4.))
        .rounded(px(14.))
        .bg(t.raised.opacity(0.85))
        .border_1()
        .border_color(t.hairline)
        .children(items.into_iter().enumerate().map(move |(i, (label, item))| {
            let active = i == selected;
            let label = tr(label, cx);
            item.h(px(28.))
                .px(space::S3)
                .flex()
                .items_center()
                .rounded(px(10.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .role(Role::Tab)
                .aria_label(label.clone())
                .tab_index(0)
                .when_active(active, t)
                .child(label)
        }))
}

trait ActiveSegment {
    fn when_active(self, active: bool, t: &crate::Theme) -> Self;
}

impl ActiveSegment for Stateful<Div> {
    fn when_active(self, active: bool, t: &crate::Theme) -> Self {
        if active {
            self.bg(t.card).text_color(t.text).border_1().border_color(t.hairline_strong)
        } else {
            let hover = t.text;
            self.text_color(t.text_secondary).hover(move |s| s.text_color(hover))
        }
    }
}

/// Titre de section de carte : icône, libellé en casse de phrase.
pub fn card_title(ic: Icon, label: impl Into<SharedString>, cx: &App) -> Div {
    let t = cx.theme();
    div()
        .flex()
        .items_center()
        .gap(space::S2)
        .child(icon(ic, 16., t.text_secondary))
        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(tr(label, cx)))
}

/// Ligne de liste cliquable : 36 px, libellé et méta alignée à droite.
pub fn list_row(
    id: impl Into<ElementId>,
    ic: Icon,
    label: impl Into<SharedString>,
    trailing: impl Into<SharedString>,
    selected: bool,
    cx: &App,
) -> Stateful<Div> {
    let t = cx.theme();
    let hover = t.raised;
    let label: SharedString = label.into();
    let row = div()
        .id(id)
        .role(Role::ListItem)
        .aria_label(label.clone())
        .tab_index(0)
        .h(t.look.row)
        .px(space::S3)
        .flex()
        .items_center()
        .gap(space::S3)
        .rounded(radius::ROW)
        .cursor_pointer()
        .focus_visible(|s| s.border_1().border_color(t.accent))
        .child(icon(ic, 16., if selected { t.text } else { t.text_muted }))
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_size(px(14.))
                .text_color(if selected { t.text } else { t.text_secondary })
                .font_weight(if selected { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .child(label),
        )
        .child(div().text_size(px(12.)).text_color(t.text_muted).child(trailing.into()));
    if selected {
        row.bg(t.raised).border_1().border_color(t.hairline_strong)
    } else {
        row.hover(move |s| s.bg(hover))
    }
}

/// Champ de formulaire : libellé au-dessus, éditeur d’une ligne dans un cadre de contrôle.
pub fn field(label: impl Into<SharedString>, input: impl gpui::IntoElement, cx: &App) -> Div {
    let t = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr(label, cx)))
        .child(
            div()
                .min_h(px(40.))
                .px(space::S3)
                .py(space::S2)
                .flex()
                .items_center()
                .rounded(radius::CONTROL)
                .border_1()
                .border_color(t.hairline_strong)
                .bg(t.raised)
                .child(div().flex_1().child(input)),
        )
}

/// Titre et pied d’une feuille de formulaire : le pied reste visible, le contenu défile au-dessus.
pub fn sheet_layout(
    title: impl Into<SharedString>,
    body: impl gpui::IntoElement,
    actions: impl IntoIterator<Item = gpui::AnyElement>,
    cx: &App,
) -> Div {
    let t = cx.theme();
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .px(space::S6)
                .pt(space::S6)
                .pb(space::S4)
                .text_size(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text)
                .child(tr(title, cx)),
        )
        .child(div().id("feuille-contenu").flex_1().min_h(px(0.)).overflow_y_scroll().px(space::S6).pb(space::S4).child(body))
        .child(
            div()
                .flex_none()
                .h(px(72.))
                .px(space::S6)
                .flex()
                .items_center()
                .justify_end()
                .gap(space::S2)
                .border_t_1()
                .border_color(t.hairline)
                .children(actions),
        )
}
