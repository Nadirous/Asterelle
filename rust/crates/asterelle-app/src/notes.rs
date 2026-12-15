//! Notes (liste et note ouverte) et Atlas.
//!
//! La note ouverte n’a que deux actions visibles, « Modifier » et « Lier » ; le reste est
//! dans « Plus ». Le lien d’évitement mène directement au texte.

use std::rc::Rc;

use asterelle_atlas::Galaxy;
use asterelle_core::NoteId;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, list_row, meta, segmented};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::markdown::{self, LinkHandler};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, Focusable, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::{DOCK_ZONE, Shell, TOP_BAR, View, probe, section_label};

impl Shell {
    pub(crate) fn start_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.vault.is_empty() {
            return;
        }
        let text = self.vault.note(self.note).text.clone();
        let editor = cx.new(|cx| TextEditor::new(text, cx));
        window.focus(&editor.focus_handle(cx), cx);
        self.editor = Some(editor);
        self.more_open = false;
        cx.notify();
    }

    fn finish_editing(&mut self, cx: &mut Context<Self>) {
        self.save_editing(cx);
        self.editor = None;
        cx.notify();
    }

    /// Ctrl+S : enregistre le texte en cours sans quitter l’édition.
    pub(crate) fn save_editing(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor.clone() {
            let text = editor.read(cx).text().to_owned();
            if self.vault.notes().get(self.note.0).is_some_and(|n| n.text != text) {
                self.persist(self.note, text, cx);
            }
        }
    }

    pub(crate) fn render_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.vault.is_empty() {
            return self.render_empty_vault(window, cx).into_any_element();
        }
        let t = cx.theme().clone();
        let vault = self.vault.clone();
        let current = self.note;

        // Liste : familles puis notes, dans l’ordre du coffre.
        let mut list = div().flex().flex_col();
        for folder in vault.folders() {
            list = list.child(div().pt(space::S5).pb(space::S2).px(space::S3).child(section_label(folder.to_owned(), cx)));
            for (i, n) in vault.notes().iter().enumerate().filter(|(_, n)| n.folder == folder) {
                let id = NoteId(i);
                let links = vault.links(id).len() + vault.backlinks(id).len();
                list = list.child(
                    list_row(("note", i), Icon::File, n.title.clone(), links.to_string(), id == current, cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.open_note(id, w, cx))),
                );
            }
        }
        let list_pane = div()
            .id("liste-notes")
            .role(Role::List)
            .w(px(280.))
            .flex_none()
            .h_full()
            .px(space::S3)
            .pb(space::S4)
            .overflow_y_scroll()
            .rounded(radius::PANEL)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .child(list);

        let note = vault.note(current);
        let editing = self.editor.clone();
        let entity = cx.entity();
        let on_link: LinkHandler = Rc::new(move |target: &str, window, cx| {
            if let Some(title) = target.strip_prefix("note:") {
                let title = title.to_owned();
                entity.update(cx, |this, cx| this.open_note_titled(&title, window, cx));
            }
        });
        let links = vault.links(current).len();
        let backlinks = vault.backlinks(current).to_vec();

        let actions = if editing.is_some() {
            div().flex().gap(space::S2).child(
                button("terminer", "Terminer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.finish_editing(cx))),
            )
        } else {
            div()
                .relative()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(button("modifier", "Modifier", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.start_editing(w, cx))))
                .child(button("lier", "Lier", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| {
                    this.go(View::Atlas, w, cx);
                    let note = this.note;
                    this.galaxy.update(cx, |g, cx| g.select_note(Some(note), cx));
                })))
                .child(icon_button("plus", Icon::Ellipsis, "Plus d’actions", cx).on_click(cx.listener(|this, _, _, cx| {
                    this.more_open = !this.more_open;
                    cx.notify();
                })))
                .when(self.more_open, |d| d.child(self.more_menu(cx)))
        };

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(space::S6)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .min_w(px(0.))
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(note.title.clone()))
                    .child(
                        div()
                            .flex()
                            .gap(space::S4)
                            .child(meta(note.folder.clone(), cx))
                            .child(meta(asterelle_core::date::long_fr(note.modified), cx))
                            .child(meta(format!("{links} liens, {} retours", backlinks.len()), cx)),
                    ),
            )
            .child(actions);

        let body = match &editing {
            Some(editor) => div().child(editor.clone()).into_any_element(),
            None => markdown::render("note-texte", note.body(), Some(on_link.clone()), cx).into_any_element(),
        };

        let back = (!backlinks.is_empty() && editing.is_none()).then(|| {
            div()
                .mt(space::S8)
                .pt(space::S5)
                .border_t_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(section_label("Liée depuis", cx))
                .child(div().flex().flex_wrap().gap(space::S2).children(backlinks.iter().map(|&id| {
                    let title = vault.note(id).title.clone();
                    let hover = t.raised_hover;
                    div()
                        .id(("retour", id.0))
                        .role(Role::Link)
                        .aria_label(SharedString::from(title.clone()))
                        .tab_index(0)
                        .h(px(28.))
                        .px(space::S3)
                        .flex()
                        .items_center()
                        .rounded(radius::ROW)
                        .bg(t.raised)
                        .text_size(px(13.))
                        .text_color(t.text_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .focus_visible(|s| s.border_1().border_color(t.accent))
                        .on_click(cx.listener(move |this, _, w, cx| this.open_note(id, w, cx)))
                        .child(title)
                })))
        });

        let note_pane = div()
            .id("note-ouverte")
            .relative()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .rounded(radius::PANEL)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .child(div().flex_none().px(space::S10).pt(space::S8).pb(space::S6).child(header))
            .child(
                div()
                    .id("note-defilement")
                    .relative()
                    .track_focus(&self.content_focus)
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(space::S10)
                    .pb(space::S10)
                    .child(probe(&self.probe, |p, b| p.note_body = b))
                    .child(div().max_w(px(720.)).child(body).children(back)),
            );

        div()
            .id("notes")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .gap(space::S4)
            .child(list_pane)
            .child(note_pane)
            .into_any_element()
    }

    /// Coffre sans aucune note : une seule action, en créer une.
    fn render_empty_vault(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        div()
            .id("notes-vide")
            .size_full()
            .pt(px(TOP_BAR))
            .pb(px(DOCK_ZONE))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::S4)
            .child(div().font_family(font::DISPLAY).text_size(px(28.)).text_color(t.text).child("Ton coffre est vide"))
            .child(div().text_size(px(15.)).text_color(t.text_secondary).child(format!("{} ne contient encore aucune note Markdown", self.vault_name)))
            .child(button("vide-nouvelle", "Nouvelle note", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| {
                this.open_form(crate::forms::Kind::NewNote, w, cx)
            })))
    }

    fn more_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let entry = |id: &'static str, ic: Icon, label: &'static str| {
            let hover = t.raised;
            div()
                .id(id)
                .role(Role::MenuItem)
                .aria_label(label)
                .tab_index(0)
                .h(px(36.))
                .px(space::S3)
                .flex()
                .items_center()
                .gap(space::S3)
                .rounded(radius::ROW)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .focus_visible(|s| s.border_1().border_color(t.accent))
                .child(icon(ic, 16., t.text_secondary))
                .child(div().text_size(px(14.)).text_color(t.text).child(label))
        };
        div()
            .id("menu-plus")
            .role(Role::Menu)
            .absolute()
            .top(px(44.))
            .right_0()
            .w(px(240.))
            .p(space::S1)
            .rounded(px(12.))
            .bg(t.raised)
            .border_1()
            .border_color(t.hairline_strong)
            .shadow_lg()
            .child(entry("plus-duo", Icon::Compare, "Faire relire en Mode Duo").on_click(cx.listener(|this, _, _, cx| {
                this.more_open = false;
                this.open_duo(None, cx);
            })))
            .child(entry("plus-atlas", Icon::Orbit, "Voir dans l’Atlas").on_click(cx.listener(|this, _, w, cx| {
                this.go(View::Atlas, w, cx);
                let note = this.note;
                this.galaxy.update(cx, |g, cx| g.select_note(Some(note), cx));
            })))
            .child(entry("plus-renommer", Icon::Pencil, "Renommer ou déplacer").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                let note = this.note;
                let path = this.vault.note(note).path.clone();
                this.open_form(crate::forms::Kind::Rename { note, path }, w, cx);
            })))
            .child(entry("plus-nouvelle", Icon::FilePlus, "Nouvelle note").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                this.open_form(crate::forms::Kind::NewNote, w, cx);
            })))
            .child(entry("plus-corbeille", Icon::Trash, "Mettre à la corbeille").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                let note = this.note;
                let title = this.vault.note(note).title.clone();
                this.open_form(crate::forms::Kind::Trash { note, title }, w, cx);
            })))
            .child(entry("plus-copier", Icon::Copy, "Copier le lien").on_click(cx.listener(|this, _, _, cx| {
                let title = this.vault.note(this.note).title.clone();
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("[[{title}]]")));
                this.more_open = false;
                cx.notify();
            })))
    }

    pub(crate) fn render_atlas(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let galaxy: gpui::Entity<Galaxy> = self.galaxy().clone();
        let g = galaxy.read(cx);
        let stars = g.model().stars.len();
        let paint_ms = g.last_paint_ms;
        let selected = if self.large_atlas { None } else { g.selected_note() };

        let switcher = segmented(
            "atlas-taille",
            [
                (
                    SharedString::from(format!("{} notes", self.vault.len())),
                    div().id("atlas-demo").on_click(cx.listener(|this, _, _, cx| this.set_large_atlas(false, cx))),
                ),
                (
                    SharedString::from("10\u{a0}000 notes"),
                    div().id("atlas-grand").on_click(cx.listener(|this, _, _, cx| this.set_large_atlas(true, cx))),
                ),
            ],
            usize::from(self.large_atlas),
            cx,
        );

        let info = div()
            .absolute()
            .top(px(TOP_BAR + 16.))
            .left(space::S6)
            .flex()
            .items_center()
            .gap(space::S4)
            .p(space::S1)
            .pr(space::S4)
            .rounded(radius::CARD)
            .bg(t.deep.opacity(0.78))
            .child(switcher)
            .child(meta(format!("{} étoiles, dessin {} ms", milliers(stars), format!("{paint_ms:.1}").replace('.', ",")), cx));

        let detail = selected.map(|id| {
            let n = self.vault.note(id);
            div()
                .absolute()
                .top(px(TOP_BAR + 16.))
                .right(space::S6)
                .w(px(320.))
                .p(space::S5)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(t.hairline_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(meta(n.folder.clone(), cx))
                .child(div().font_family(font::DISPLAY).text_size(px(24.)).line_height(px(30.)).text_color(t.text).child(n.title.clone()))
                .child(div().text_size(px(14.)).line_height(px(21.)).text_color(t.text_secondary).child(n.summary().to_owned()))
                .child(
                    div()
                        .flex()
                        .gap(space::S2)
                        .child(button("atlas-ouvrir", "Ouvrir", ButtonKind::Primary, cx).on_click(cx.listener(move |this, _, w, cx| this.open_note(id, w, cx))))
                        .child(button("atlas-duo", "Mode Duo", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| {
                            this.note = id;
                            this.open_duo(None, cx);
                        }))),
                )
        });

        let hint = div()
            .absolute()
            .left(space::S6)
            .bottom(px(DOCK_ZONE + 8.))
            .flex()
            .gap(space::S4)
            .py(space::S1)
            .px(space::S3)
            .rounded(radius::CONTROL)
            .bg(t.deep.opacity(0.78))
            .text_size(px(12.))
            .text_color(t.text_muted)
            .child("Molette pour zoomer, glisser pour se déplacer, double-clic pour ouvrir")
            .child(div().flex().items_center().gap(space::S1).child(icon(Icon::Enter, 14., t.text_muted)).child("ouvre l’étoile choisie"));

        div()
            .id("atlas")
            .relative()
            .size_full()
            .bg(t.deep)
            .child(div().absolute().inset_0().pt(px(TOP_BAR)).child(galaxy))
            .child(info)
            .children(detail)
            .child(hint)
            .font_weight(FontWeight::NORMAL)
    }
}

/// 14000 → « 14 000 » (espace insécable, à la française).
pub(crate) fn milliers(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn thousands_are_grouped_the_french_way() {
        assert_eq!(super::milliers(14000), "14\u{a0}000");
        assert_eq!(super::milliers(999), "999");
        assert_eq!(super::milliers(1_234_567), "1\u{a0}234\u{a0}567");
    }
}
