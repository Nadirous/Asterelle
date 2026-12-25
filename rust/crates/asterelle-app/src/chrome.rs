//! Barre du haut, dock et lien d’évitement : les mêmes dans toutes les vues.

use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{icon, icon_button, keycap};
use asterelle_ui::scene;
use asterelle_ui::star::star;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use asterelle_ui::Matter;
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, StatefulInteractiveElement, Styled,
    SharedString, div, px,
};

use crate::{DOCK_ZONE, Shell, TOP_BAR, View, probe};

impl Shell {
    /// « Aller au contenu » : premier arrêt de tabulation, visible seulement au clavier.
    pub(crate) fn skip_link(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        div()
            .id("aller-au-contenu")
            .role(Role::Link)
            .aria_label(tr("Aller au contenu", cx))
            .tab_index(0)
            .absolute()
            .top(px(8.))
            .left(px(8.))
            .h(px(36.))
            .px(space::S4)
            .flex()
            .items_center()
            .rounded(radius::CONTROL)
            .bg(t.accent)
            .text_color(t.on_accent)
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .opacity(0.)
            .focus(|s| s.opacity(1.))
            .on_click(cx.listener(|this, _, window, cx| {
                window.focus(&this.content_focus, cx);
                cx.notify();
            }))
            // Entrée ou Espace au clavier, sans attendre le relâchement de la touche.
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, window, cx| {
                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    window.focus(&this.content_focus, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(tr("Aller au contenu", cx))
    }

    /// Message sous la barre du haut. Un problème reste jusqu’à ce qu’on le ferme.
    pub(crate) fn notice_pill(&self, notice: crate::Notice, over_scene: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let ink = if over_scene { t.over_scene() } else { t.clone() };
        div()
            .absolute()
            .top(px(TOP_BAR + 8.))
            .right(space::S6)
            .max_w(px(560.))
            .flex()
            .items_center()
            .gap(space::S2)
            .px(space::S3)
            .py(space::S2)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(ink.hairline_strong)
            .bg(if over_scene { ink.deep.opacity(0.86) } else { t.card })
            .text_size(px(13.))
            .text_color(if notice.problem { ink.negative } else { ink.text_secondary })
            .child(div().flex_1().child(short(&notice.text)))
            .child(
                icon_button("fermer-message", Icon::X, "Fermer le message", cx).on_click(cx.listener(|this, _, _, cx| {
                    this.notice = None;
                    cx.notify();
                })),
            )
    }

    pub(crate) fn top_bar(&self, over_scene: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let paper = t.matter == Matter::Papier;
        // Sur la scène (toujours nocturne), l’encre est celle du thème nuit, quel que soit le thème.
        let ink = if over_scene { t.over_scene() } else { t.clone() };
        let text = ink.text;
        let count = self.vault.len();
        let search_hover = t.raised_hover;
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(TOP_BAR))
            .px(space::S6)
            .flex()
            .items_center()
            .gap(space::S4)
            .when(!over_scene, |d| d.bg(t.page).border_b_1().border_color(t.hairline))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(star(16., t.accent))
                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(text).child("Asterelle")),
            )
            .child(div().w(px(1.)).h(px(20.)).bg(ink.hairline_strong))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(space::S2)
                    .child(div().text_size(px(14.)).text_color(ink.text_secondary).child(self.vault_name.clone()))
                    .child(div().font_family(font::MONO).text_size(px(12.)).text_color(ink.text_muted).child(format!("{count} notes"))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("barre-recherche")
                    .role(gpui::Role::Button)
                    .aria_label(tr("Rechercher", cx))
                    .tab_index(0)
                    .w(px(300.))
                    .h(px(36.))
                    .px(space::S3)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::CONTROL)
                    .bg(t.raised.opacity(if over_scene { 0.6 } else { 1.0 }))
                    .border_1()
                    .border_color(t.hairline)
                    .cursor_pointer()
                    .hover(move |s| s.bg(search_hover))
                    .focus_visible(|s| s.border_color(t.accent))
                    .on_click(cx.listener(|this, _, w, cx| this.open_palette("", w, cx)))
                    .child(icon(Icon::Search, 16., t.text_muted))
                    .child(div().flex_1().text_size(px(14.)).text_color(t.text_muted).child(tr("Rechercher", cx)))
                    .child(div().flex().gap(px(4.)).child(keycap("Ctrl", cx)).child(keycap("K", cx))),
            )
            .child(div().flex_1())
            .when_some(self.focus.active.as_ref(), |d, a| {
                // Pastille du minuteur (`trigger` de la 0.8.2) : visible tant qu’une session existe.
                let hover = ink.raised;
                let left = crate::minuteur::label(self.focus.remaining(self.focus_now()));
                let label = format!("Minuteur {} {left}", if a.end.is_some() { "en cours" } else { "en pause" });
                d.child(
                    div()
                        .id("minuteur-pastille")
                        .role(Role::Button)
                        .aria_label(label)
                        .tab_index(0)
                        .h(px(32.))
                        .px(space::S3)
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(space::S2)
                        .rounded(radius::CONTROL)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .focus_visible(|s| s.border_2().border_color(t.accent))
                        .child(icon(Icon::Clock, 16., ink.text_secondary))
                        .child(div().font_family(font::MONO).text_size(px(13.)).text_color(ink.text).child(left))
                        .on_click(cx.listener(|this, _, w, cx| this.open_focus_clock(w, cx))),
                )
            })
            .child({
                let hover = ink.raised;
                div()
                    .id("musique-bouton")
                    .debug_selector(|| "musique-bouton".into())
                    .role(Role::Button)
                    .aria_label(tr("Musique", cx))
                    .tab_index(0)
                    .size(px(32.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(radius::CONTROL)
                    .cursor_pointer()
                    .when(self.music.open, |d| d.bg(ink.raised))
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.border_2().border_color(t.accent))
                    .child(icon(Icon::Music, 16., ink.text_secondary))
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_music(w, cx)))
            })
            .child({
                // Même bouton qu’`icon_button`, avec l’encre de la surface qu’il recouvre.
                let hover = ink.raised;
                let (ic, label) = if paper { (Icon::Moon, "Thème nuit") } else { (Icon::Sun, "Thème papier") };
                div()
                    .id("theme")
                    .role(Role::Button)
                    .aria_label(label)
                    .tab_index(0)
                    .size(px(32.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(radius::CONTROL)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.border_2().border_color(t.accent))
                    .child(icon(ic, 16., ink.text_secondary))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx)))
            })
            .child({
                let hover = ink.raised;
                div()
                    .id("reglages-bouton")
                    .role(Role::Button)
                    .aria_label(tr("Réglages", cx))
                    .tab_index(0)
                    .size(px(32.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(radius::CONTROL)
                    .cursor_pointer()
                    .when(self.view == View::Reglages, |d| d.bg(ink.raised))
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.border_2().border_color(t.accent))
                    .child(icon(Icon::Settings, 16., ink.text_secondary))
                    .on_click(cx.listener(|this, _, w, cx| this.go(View::Reglages, w, cx)))
            })
            .child(
                div()
                    .font_family(font::MONO)
                    .text_size(px(13.))
                    .text_color(ink.text_secondary)
                    .child(self.clock.time.clone()),
            )
    }

    pub(crate) fn dock(&self, over_scene: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let compact = t.look.compact_dock;
        let sheet = self.duo_open || self.assistant_open || self.coworking_open;
        let item = |id: &'static str, ic: Icon, label: SharedString, active: bool| {
            let hover = t.raised;
            div()
                .id(id)
                .role(Role::Tab)
                .aria_label(label.clone())
                .tab_index(0)
                .w(px(if compact { 48. } else { 64. }))
                .h(px(48.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(4.))
                .rounded(px(12.))
                .cursor_pointer()
                .focus_visible(|s| s.border_1().border_color(t.accent))
                .when(active, |s| s.bg(t.raised).border_1().border_color(t.hairline_strong))
                .when(!active, |s| s.hover(move |s| s.bg(hover)))
                .child(icon(ic, 18., if active { t.text } else { t.text_secondary }))
                .when(!compact, |d| d.child(
                    div()
                        .max_w(px(60.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.))
                        .font_weight(if active { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                        .text_color(if active { t.text } else { t.text_secondary })
                        .child(tr(label, cx)),
                ))
        };
        let mut row = div().flex().items_center().gap(px(4.));
        let mut tabs = vec![("Bureau", Icon::House, SharedString::from("Bureau"), Some(View::Bureau))];
        for id in self.dock_spaces() {
            let (key, ic, view) = match id {
                "notes" => ("Notes", Icon::NotebookPen, Some(View::Notes)),
                "atlas" => ("Atlas", Icon::Orbit, Some(View::Atlas)),
                "agenda" => ("Agenda", Icon::Calendar, Some(View::Agenda)),
                "journal" => ("Journal", Icon::Journal, Some(View::Journal)),
                "coworking" => ("Coworking", Icon::Users, None),
                _ => ("Assistant", Icon::Bot, None),
            };
            tabs.push((key, ic, self.preference_title(id).into(), view));
        }
        tabs.push(("Espaces", Icon::Spaces, "Espaces".into(), Some(View::Espaces)));
        tabs.push(("Atelier", Icon::Hammer, "Atelier".into(), Some(View::Projets)));
        for (key, ic, label, view) in tabs {
            let active = match view {
                Some(v) => self.view == v && !sheet,
                None if key == "Coworking" => self.coworking_open,
                None => self.assistant_open,
            };
            row = row.child(item(key, ic, label, active).on_click(cx.listener(move |this, _, w, cx| match view {
                Some(v) => {
                    (this.assistant_open, this.coworking_open) = (false, false);
                    this.go_back_to(v, w, cx)
                }
                None if key == "Coworking" => this.open_coworking(cx),
                None => this.open_assistant(cx),
            })));
        }
        row = row
            .child(div().w(px(1.)).h(px(28.)).mx(space::S2).bg(t.hairline_strong))
            .child(item("Mode Duo", Icon::Compare, "Duo".into(), self.duo_open).on_click(cx.listener(|this, _, _, cx| this.open_duo(None, cx))))
            .child(item("Rechercher", Icon::Search, "Chercher".into(), self.palette.is_some()).on_click(cx.listener(|this, _, w, cx| this.open_palette("", w, cx))));

        let dock_bottom = (DOCK_ZONE - 64.) / 2.;
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(dock_bottom))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("dock")
                    .role(Role::TabList)
                    .relative()
                    .h(px(64.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(radius::DOCK)
                    .border_1()
                    .border_color(t.hairline_strong)
                    .when(over_scene, |d| d.child(scene::frost_layer(&self.scene, radius::DOCK, t.glass_tint, cx)))
                    .when(!over_scene, |d| d.bg(t.card).shadow_md())
                    .child(probe(&self.probe, |p, b| p.dock = b))
                    .child(row),
            )
    }
}

/// Message court sans point final ; un paragraphe de plusieurs phrases garde les siens.
pub(crate) fn short(text: &str) -> gpui::SharedString {
    match text.strip_suffix('.') {
        Some(t) if !t.ends_with('.') && ![". ", "? ", ": "].iter().any(|s| t.contains(s)) => t.to_owned().into(),
        _ => text.to_owned().into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_short_message_loses_its_final_stop() {
        assert_eq!(super::short("Grille importée."), "Grille importée");
        assert_eq!(super::short("Le cahier a changé. Rouvre le formulaire."), "Le cahier a changé. Rouvre le formulaire.");
        assert_eq!(super::short("Recherche en cours..."), "Recherche en cours...");
    }
}
