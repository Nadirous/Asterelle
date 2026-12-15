//! Journal : quatre questions et l’humeur du jour, écrites dans la note du jour
//! (bloc « Journal Asterelle » au format de la 0.8.3).

use asterelle_core::agenda as core_agenda;
use asterelle_core::journal::{QUESTIONS, day_path, get_journal, write_journal};
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon_button, meta};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::actions::Op;
use crate::agenda::day_title;
use crate::{DOCK_ZONE, Shell, TOP_BAR};

pub struct JournalState {
    pub day: String,
    /// Éditeurs des quatre réponses, créés à l’ouverture du jour.
    pub answers: Vec<Entity<TextEditor>>,
    pub mood: u8,
    /// Jour dont les réponses sont chargées dans les éditeurs.
    loaded: Option<String>,
}

impl JournalState {
    /// Relit les réponses au prochain dessin (coffre changé).
    pub fn reset(&mut self) {
        self.loaded = None;
    }

    pub fn today() -> Self {
        Self { day: core_agenda::day_key(chrono::Local::now().date_naive()), answers: Vec::new(), mood: 0, loaded: None }
    }
}

impl Shell {
    /// Chemin de la note du jour, selon les réglages Obsidian du coffre.
    pub(crate) fn journal_path(&self, day: &str) -> String {
        day_path(day, self.daily.as_ref())
    }

    fn journal_note(&self, path: &str) -> Option<usize> {
        self.vault.notes().iter().position(|n| n.path.eq_ignore_ascii_case(path))
    }

    /// Remplit les éditeurs avec les réponses enregistrées du jour.
    fn load_journal(&mut self, cx: &mut Context<Self>) {
        let day = self.journal.day.clone();
        if self.journal.loaded.as_deref() == Some(day.as_str()) && self.journal.answers.len() == QUESTIONS.len() {
            return;
        }
        let path = self.journal_path(&day);
        let record = self.journal_note(&path).map(|i| get_journal(&self.vault.notes()[i].text)).unwrap_or_default();
        self.journal.answers = QUESTIONS
            .iter()
            .map(|(id, _)| {
                let text = record.get(*id).and_then(Value::as_str).unwrap_or("").to_owned();
                cx.new(|cx| TextEditor::new(text, cx).single_line("Quelques mots suffisent"))
            })
            .collect();
        self.journal.mood = record.get("mood").and_then(|m| m.as_u64().or_else(|| m.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0).min(5) as u8;
        self.journal.loaded = Some(day);
    }

    pub(crate) fn journal_shift(&mut self, by: i64, cx: &mut Context<Self>) {
        self.journal.day = core_agenda::shift_day(&self.journal.day, by);
        self.journal.loaded = None;
        cx.notify();
    }

    /// Écrit le bloc du journal dans la note du jour (créée au besoin).
    pub(crate) fn save_journal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let day = self.journal.day.clone();
        let path = self.journal_path(&day);
        let existing = self.journal_note(&path);
        let mut record = existing.map(|i| get_journal(&self.vault.notes()[i].text)).unwrap_or_default();
        for ((id, _), editor) in QUESTIONS.iter().zip(&self.journal.answers) {
            record.insert((*id).into(), Value::String(editor.read(cx).text().trim().to_owned()));
        }
        record.insert("mood".into(), Value::from(self.journal.mood));
        record.insert("date".into(), Value::String(day.clone()));
        let (text, expected, target) = match existing {
            Some(i) => {
                let note = &self.vault.notes()[i];
                (write_journal(&note.text, &record), self.revs.get(i).cloned().or(Some(String::new())), note.path.clone())
            }
            None => (write_journal(&format!("# {}\n\n", day_title(&day)), &record), None, path),
        };
        if self.store.is_none() && existing.is_some() {
            let i = existing.unwrap_or_default();
            self.replace_note_text(asterelle_core::NoteId(i), text);
            self.notice = Some(crate::Notice { text: "Journal enregistré".into(), problem: false });
            cx.notify();
            return;
        }
        self.apply_op(Op::Write { path: target, text, expected }, None, "Journal enregistré", window, cx);
    }

    pub(crate) fn render_journal(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load_journal(cx);
        let t = cx.theme().clone();
        let day = self.journal.day.clone();
        let path = self.journal_path(&day);
        let exists = self.journal_note(&path).is_some();

        let mut questions = div().flex().flex_col().gap(space::S5);
        for ((_, q), editor) in QUESTIONS.iter().zip(self.journal.answers.clone()) {
            questions = questions.child(field(*q, editor, cx));
        }
        let mut moods = div().flex().gap(space::S2);
        for m in 1..=5u8 {
            let selected = self.journal.mood == m;
            let hover = t.raised_hover;
            moods = moods.child(
                div()
                    .id(("humeur", m as usize))
                    .role(Role::RadioButton)
                    .aria_label(SharedString::from(format!("Humeur {m} sur 5")))
                    .tab_index(0)
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(if selected { t.accent } else { t.hairline_strong })
                    .bg(if selected { t.raised } else { t.card })
                    .text_size(px(14.))
                    .font_family(font::MONO)
                    .text_color(if selected { t.accent_ink } else { t.text_secondary })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.border_color(t.accent))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.journal.mood = if this.journal.mood == m { 0 } else { m };
                        cx.notify();
                    }))
                    .child(m.to_string()),
            );
        }

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(day_title(&day)))
                    .child(meta(if exists { format!("Écrit dans {path}") } else { format!("Sera créé : {path}") }, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .child(icon_button("jour-precedent", Icon::ChevronLeft, "Jour précédent", cx).on_click(cx.listener(|this, _, _, cx| this.journal_shift(-1, cx))))
                    .child(button("journal-aujourdhui", "Aujourd’hui", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                        this.journal = crate::journal::JournalState::today();
                        cx.notify();
                    })))
                    .child(icon_button("jour-suivant", Icon::ChevronRight, "Jour suivant", cx).on_click(cx.listener(|this, _, _, cx| this.journal_shift(1, cx)))),
            );

        let page = div()
            .id("journal-page")
            .w_full()
            .max_w(px(760.))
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
                    .id("journal-defilement")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(space::S10)
                    .pb(space::S8)
                    .flex()
                    .flex_col()
                    .gap(space::S6)
                    .child(questions)
                    .child(div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child("Humeur")).child(moods)),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(72.))
                    .px(space::S10)
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(space::S2)
                    .border_t_1()
                    .border_color(t.hairline)
                    .when(exists, |d| {
                        d.child(button("journal-note", "Ouvrir la note", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| {
                            let path = this.journal_path(&this.journal.day.clone());
                            this.open_path(&path, w, cx);
                        })))
                    })
                    .child(button("journal-enregistrer", "Enregistrer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.save_journal(w, cx)))),
            );

        div().id("journal").size_full().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().justify_center().child(page)
    }
}
