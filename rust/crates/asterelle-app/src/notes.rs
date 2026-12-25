//! Notes : liste et note ouverte.
//!
//! La note ouverte n’a que deux actions visibles, « Modifier » et « Lier » ; le reste est
//! dans « Plus ». Le lien d’évitement mène directement au texte.

use std::rc::Rc;

use asterelle_core::NoteId;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, list_row, meta};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::markdown::LinkHandler;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, Focusable, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::{DOCK_ZONE, Shell, TOP_BAR, View, probe, section_label};

impl Shell {
    pub(crate) fn start_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.vault.is_empty() {
            return;
        }
        let text = self.written_text(self.note);
        let editor = cx.new(|cx| TextEditor::new(text, cx));
        window.focus(&editor.focus_handle(cx), cx);
        self.begin_writing(&editor, cx);
        self.lecture.focus = false;
        self.editor = Some(editor);
        self.more_open = false;
        cx.notify();
    }

    pub fn finish_editing(&mut self, cx: &mut Context<Self>) {
        self.leave_editor(cx);
        cx.notify();
    }

    /// Ctrl+S : enregistre le texte en cours sans quitter l’édition.
    pub(crate) fn save_editing(&mut self, cx: &mut Context<Self>) {
        self.keep_writing(true, cx);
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
            .w(px(self.prefs.values["libraryWidth"].as_f64().unwrap_or(214.) as f32 + 66.))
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
            entity.update(cx, |this, cx| this.follow_link(target, window, cx));
        });
        let links = vault.links(current).len();
        let backlinks = vault.backlinks(current).to_vec();

        let actions = if editing.is_some() {
            div().flex().gap(space::S2).child(
                button("terminer", "Terminer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.finish_editing(cx))),
            )
        } else if self.reading_alone() {
            div().flex().child(button("lecture-quitter", "Quitter la lecture", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.set_reading_alone(false, cx))))
        } else {
            div()
                .relative()
                .flex()
                .items_center()
                .gap(space::S2)
                .when(note.text.contains("## Cartes mémoire") && !asterelle_studios::course::cards(&note.path, &note.text, &Default::default()).is_empty(), |d| {
                    let path = note.path.clone();
                    d.child(
                        button("reviser-cours", "Réviser ce cours", ButtonKind::Primary, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.open_course(&path, None, w, cx))),
                    )
                })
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
            None => {
                let written = asterelle_core::Note::new(note.path.clone(), self.written_text(current), note.modified);
                self.render_reading(written.body(), on_link.clone(), cx)
            }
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

        let alone = self.reading_alone();
        let margin = px(t.look.reading.margin + 16.);
        let measure = if editing.is_some() { px(720.) } else { t.look.reading.measure() };
        let banner = self.draft_banner(cx);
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
            .child(div().flex_none().px(margin).pt(space::S8).pb(space::S6).when(alone, |d| d.flex().justify_center()).child(div().w_full().when(alone, |d| d.max_w(measure)).child(header)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, _, cx| this.follow_pointer(e.position.y, cx)))
                    .child(div()
                    .id("note-defilement")
                    .relative()
                    .track_scroll(&self.lecture.scroll)
                    .size_full()
                    .track_focus(&self.content_focus)
                    .overflow_y_scroll()
                    .px(margin)
                    .pb(space::S10)
                    .child(probe(&self.probe, |p, b| p.note_body = b))
                    .child(div().max_w(measure).when(alone, |d| d.mx_auto()).children(banner).child(body).children(back)))
                    .children(self.guide_band(cx))
                    .children(self.listening_bar(cx)),
            );

        div()
            .id("notes")
            .size_full()
            .map(|d| if alone { d.p(space::S4) } else { d.pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6) })
            .flex()
            .when(self.prefs.values["librarySide"] == serde_json::json!("right"), |d| d.flex_row_reverse())
            .gap(space::S4)
            .when(!alone && self.library_open(), |d| d.child(list_pane))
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
            .child(div().font_family(font::DISPLAY).text_size(px(28.)).text_color(t.text).child(tr("Ton coffre est vide", cx)))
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
            .child(entry("plus-lire", Icon::Eye, "Lire sans distractions").on_click(cx.listener(|this, _, _, cx| this.set_reading_alone(true, cx))))
            .child(entry("plus-tache", Icon::SquareCheck, "Ajouter une tâche").on_click(cx.listener(|this, _, w, cx| {
                let excerpt = this.picked_text(cx);
                this.open_new_task(&excerpt, w, cx)
            })))
            .child(entry("plus-ecouter", Icon::Play, "Écouter la note").on_click(cx.listener(|this, _, _, cx| this.listen(true, cx))))
            .child(entry("plus-plan", Icon::Clock, "Planifier la lecture").on_click(cx.listener(|this, _, _, cx| this.plan_reading(true, cx))))
            .child({
                let open = self.library_open();
                entry("plus-liste", Icon::Panels, if open { "Masquer la liste" } else { "Afficher la liste" }).on_click(cx.listener(move |this, _, _, cx| {
                    this.more_open = false;
                    this.show_library(!open, cx);
                }))
            })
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
                if this.draft_blocks(cx) {
                    return;
                }
                let note = this.note;
                let path = this.vault.note(note).path.clone();
                this.open_form(crate::forms::Kind::Rename { note, path }, w, cx);
            })))
            .child(entry("plus-outils", Icon::SlidersHorizontal, "Outils de cette note").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                this.open_note_tools(None, w, cx);
            })))
            .child(entry("plus-manuscrit", Icon::Pencil, "Atelier du manuscrit").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                this.open_manuscript(w, cx);
            })))
            .child(entry("plus-documents", Icon::BookOpen, "Documents de référence").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                this.open_library(w, cx);
            })))
            .child(entry("plus-nouvelle", Icon::FilePlus, "Nouvelle note").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                this.open_form(crate::forms::Kind::NewNote, w, cx);
            })))
            .child(entry("plus-corbeille", Icon::Trash, "Mettre à la corbeille").on_click(cx.listener(|this, _, w, cx| {
                this.more_open = false;
                if this.draft_blocks(cx) {
                    return;
                }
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
}
