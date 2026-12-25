//! Espaces : chaque dossier de premier niveau du coffre est un espace, avec ses
//! notes récentes, ses tâches ouvertes et une entrée pour y créer une note.

use asterelle_core::NoteId;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, list_row, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px};

use crate::{DOCK_ZONE, Shell, TOP_BAR};

/// Espace d’une note : son dossier de premier niveau, ou « Racine ».
pub(crate) fn space_of(path: &str) -> &str {
    path.split_once('/').map_or("Racine", |(top, _)| top)
}

pub(crate) struct Space {
    pub name: String,
    pub notes: Vec<NoteId>,
    pub open_tasks: usize,
    pub modified: i64,
}

impl Shell {
    pub(crate) fn spaces(&self) -> Vec<Space> {
        let mut spaces: Vec<Space> = Vec::new();
        for (i, n) in self.vault.notes().iter().enumerate() {
            let name = space_of(&n.path);
            let space = match spaces.iter_mut().position(|s| s.name == name) {
                Some(p) => &mut spaces[p],
                None => {
                    spaces.push(Space { name: name.to_owned(), notes: Vec::new(), open_tasks: 0, modified: 0 });
                    spaces.last_mut().expect("espace ajouté")
                }
            };
            space.notes.push(NoteId(i));
            space.modified = space.modified.max(n.modified);
        }
        for task in self.vault.tasks().iter().filter(|t| !t.done) {
            let name = space_of(&self.vault.note(task.note).path);
            if let Some(s) = spaces.iter_mut().find(|s| s.name == name) {
                s.open_tasks += 1;
            }
        }
        for s in &mut spaces {
            s.notes.sort_by_key(|id| std::cmp::Reverse(self.vault.note(*id).modified));
        }
        spaces.sort_by_key(|s| std::cmp::Reverse(s.modified));
        spaces
    }

    pub(crate) fn render_espaces(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let width = f32::from(window.viewport_size().width) - 48.;
        let columns = ((width + 16.) / (340. + 16.)).floor().clamp(1., 4.) as usize;
        let card_w = (width - 16. * (columns as f32 - 1.)) / columns as f32;
        let spaces = self.spaces();
        let mut grid = div().flex().flex_wrap().gap(space::S4);
        for (si, s) in spaces.iter().enumerate() {
            let mut rows = div().flex().flex_col();
            for &id in s.notes.iter().take(4) {
                let n = self.vault.note(id);
                rows = rows.child(
                    list_row(SharedString::from(format!("espace-{si}-{}", id.0)), Icon::File, n.title.clone(), asterelle_core::date::day_label_fr(n.modified), false, cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.open_note(id, w, cx))),
                );
            }
            let folder = if s.name == "Racine" { String::new() } else { s.name.clone() };
            let summary = format!(
                "{} note{}{}",
                s.notes.len(),
                if s.notes.len() > 1 { "s" } else { "" },
                match s.open_tasks {
                    0 => String::new(),
                    1 => ", 1 tâche ouverte".into(),
                    n => format!(", {n} tâches ouvertes"),
                }
            );
            grid = grid.child(
                div()
                    .id(("espace", si))
                    .role(Role::Group)
                    .aria_label(SharedString::from(s.name.clone()))
                    .w(px(card_w))
                    .p(space::S5)
                    .rounded(radius::CARD)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(card_title(if s.name == "Racine" { Icon::House } else { Icon::Folder }, s.name.clone(), cx))
                            .child(meta(summary, cx)),
                    )
                    .child(rows)
                    .child(
                        div().flex().child(button(("espace-nouvelle", si), "Nouvelle note ici", ButtonKind::Ghost, cx).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.open_form(crate::forms::Kind::NewNote, w, cx);
                                if let Some(form) = this.form.clone() {
                                    let folder = folder.clone();
                                    form.update(cx, |f, cx| f.set_field(1, &folder, cx));
                                }
                            },
                        ))),
                    ),
            );
        }
        let count = spaces.len();
        div()
            .id("espaces")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S5)
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Espaces", cx)))
                    .child(meta(format!("{count} espace{} dans {}", if count > 1 { "s" } else { "" }, self.vault_name), cx)),
            )
            .child(div().id("espaces-grille").flex_1().min_h(px(0.)).overflow_y_scroll().child(grid))
    }
}

#[cfg(test)]
mod tests {
    use super::space_of;

    #[test]
    fn a_note_belongs_to_its_top_folder() {
        assert_eq!(space_of("Études/Optique/Lentilles.md"), "Études");
        assert_eq!(space_of("Accueil.md"), "Racine");
    }
}
