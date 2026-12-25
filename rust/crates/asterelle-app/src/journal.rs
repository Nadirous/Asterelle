//! Journal (fonction `Ea` de la 0.8.2) : Matin (énergie, priorité) et Soir
//! (ce qui s’est bien passé, ce que j’emporte), cinq humeurs nommées, jours
//! consécutifs, humeur des 30 derniers jours et mode « Se concentrer ». Les
//! réponses vont dans le bloc « Journal Asterelle » de la note du jour.

use std::collections::HashMap;

use asterelle_core::agenda as core_agenda;
use asterelle_core::journal::{QUESTIONS, day_path, get_journal, write_journal};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon_button, meta};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};
use serde_json::{Map, Value};

use crate::actions::Op;
use crate::agenda::day_title;
use crate::{DOCK_ZONE, Shell, TOP_BAR};

/// `Sa` : humeurs et leurs couleurs.
pub const MOODS: [(&str, u32); 5] = [("Difficile", 0xb76f89), ("Basse", 0xc78d8c), ("Stable", 0xc2a883), ("Bonne", 0x9dbb9c), ("Excellente", 0x89d1b3)];
pub const SAVED: &str = "Journal enregistré dans la note du jour.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Morning,
    Evening,
}

impl Phase {
    /// Questions montrées : énergie et priorité le matin, bilan et demain le soir.
    pub fn fields(self) -> [&'static str; 2] {
        match self {
            Phase::Morning => ["energy", "focus"],
            Phase::Evening => ["good", "tomorrow"],
        }
    }
}

pub struct JournalState {
    pub day: String,
    pub phase: Phase,
    /// Éditeurs des quatre réponses, créés à l’ouverture du jour.
    pub answers: Vec<Entity<TextEditor>>,
    pub mood: u8,
    /// Mode « Se concentrer » : barre du haut et dock masqués.
    pub focus: bool,
    /// Modifications non enregistrées par jour (`journalEdits`).
    pub edits: HashMap<String, Map<String, Value>>,
    /// Jour dont les réponses sont chargées dans les éditeurs.
    loaded: Option<String>,
}

impl JournalState {
    /// Relit les réponses au prochain dessin (coffre changé) ; les brouillons tombent avec le coffre.
    pub fn reset(&mut self) {
        self.loaded = None;
        self.edits.clear();
    }

    pub fn today() -> Self {
        Self {
            day: core_agenda::day_key(chrono::Local::now().date_naive()),
            phase: Phase::Morning,
            answers: Vec::new(),
            mood: 0,
            focus: false,
            edits: HashMap::new(),
            loaded: None,
        }
    }
}

/// Une réponse ou une humeur compte comme un jour (`m`).
pub fn counts(record: &Map<String, Value>) -> bool {
    let mood = match record.get("mood") {
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Bool(b)) => *b,
        _ => false,
    };
    mood || QUESTIONS.iter().any(|(id, _)| record.get(*id).and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty()))
}

/// Jours consécutifs : depuis aujourd’hui, ou hier si aujourd’hui est vide.
pub fn streak(today: &str, filled: impl Fn(&str) -> bool, limit: usize) -> usize {
    let mut day = today.to_owned();
    if !filled(&day) {
        day = core_agenda::shift_day(&day, -1);
    }
    let mut n = 0;
    while filled(&day) && n <= limit {
        n += 1;
        day = core_agenda::shift_day(&day, -1);
    }
    n
}

fn mood_of(record: &Map<String, Value>) -> u8 {
    record.get("mood").and_then(|m| m.as_u64().or_else(|| m.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0).min(5) as u8
}

impl Shell {
    /// Chemin de la note du jour, selon les réglages Obsidian du coffre.
    pub(crate) fn journal_path(&self, day: &str) -> String {
        day_path(day, self.daily.as_ref())
    }

    fn journal_note(&self, path: &str) -> Option<usize> {
        self.vault.notes().iter().position(|n| n.path.eq_ignore_ascii_case(path))
    }

    fn journal_record(&self, day: &str) -> Map<String, Value> {
        self.journal_note(&self.journal_path(day)).map(|i| get_journal(&self.vault.notes()[i].text)).unwrap_or_default()
    }

    /// Garde les réponses changées du jour affiché avant d’en ouvrir un autre.
    fn stash_journal(&mut self, cx: &mut Context<Self>) {
        let Some(day) = self.journal.loaded.clone() else { return };
        if self.journal.answers.len() != QUESTIONS.len() {
            return;
        }
        let saved = self.journal_record(&day);
        let changed: Vec<(String, Value)> = QUESTIONS
            .iter()
            .zip(&self.journal.answers)
            .map(|((id, _), editor)| ((*id).to_owned(), editor.read(cx).text().to_owned()))
            .filter(|(id, text)| text != saved.get(id).and_then(Value::as_str).unwrap_or(""))
            .map(|(id, text)| (id, Value::String(text)))
            .collect();
        if !changed.is_empty() {
            self.journal.edits.entry(day).or_default().extend(changed);
        }
    }

    /// Remplit les éditeurs : réponses enregistrées, puis modifications en cours.
    fn load_journal(&mut self, cx: &mut Context<Self>) {
        let day = self.journal.day.clone();
        if self.journal.loaded.as_deref() == Some(day.as_str()) && self.journal.answers.len() == QUESTIONS.len() {
            return;
        }
        let mut record = self.journal_record(&day);
        if let Some(edits) = self.journal.edits.get(&day) {
            record.extend(edits.clone());
        }
        self.journal.answers = QUESTIONS
            .iter()
            .map(|(id, _)| {
                let text = record.get(*id).and_then(Value::as_str).unwrap_or("").to_owned();
                cx.new(|cx| TextEditor::new(text, cx).placeholder("Quelques mots suffisent"))
            })
            .collect();
        self.journal.mood = mood_of(&record);
        self.journal.loaded = Some(day);
    }

    pub(crate) fn journal_shift(&mut self, by: i64, cx: &mut Context<Self>) {
        let day = core_agenda::shift_day(&self.journal.day, by);
        self.journal_date(&day, cx);
    }

    pub fn journal_date(&mut self, day: &str, cx: &mut Context<Self>) {
        self.stash_journal(cx);
        self.journal.day = day.to_owned();
        self.journal.loaded = None;
        cx.notify();
    }

    pub fn journal_phase(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.journal.phase = phase;
        cx.notify();
    }

    pub fn journal_mood(&mut self, mood: u8, cx: &mut Context<Self>) {
        self.journal.mood = mood;
        self.journal.edits.entry(self.journal.day.clone()).or_default().insert("mood".into(), Value::from(mood));
        cx.notify();
    }

    pub fn toggle_journal_focus(&mut self, cx: &mut Context<Self>) {
        self.journal.focus = !self.journal.focus;
        cx.notify();
    }

    /// Écrit le bloc du journal dans la note du jour (créée au besoin, `# AAAA-MM-JJ`).
    pub(crate) fn save_journal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let day = self.journal.day.clone();
        let path = self.journal_path(&day);
        let existing = self.journal_note(&path);
        let base = existing.map(|i| self.vault.notes()[i].text.clone()).unwrap_or_else(|| format!("# {day}\n"));
        // `{...at(i), ...journalEdits[jour], ...formulaire, mood}`
        let mut record = get_journal(&base);
        let shown = self.journal.phase.fields();
        let saved = self.journal_record(&day);
        let mut edits = self.journal.edits.get(&day).cloned().unwrap_or_default();
        for ((id, _), editor) in QUESTIONS.iter().zip(&self.journal.answers) {
            let text = editor.read(cx).text().to_owned();
            if !shown.contains(id) && text != saved.get(*id).and_then(Value::as_str).unwrap_or("") {
                edits.insert((*id).into(), Value::String(text));
            }
        }
        edits.remove("mood");
        record.extend(edits);
        for ((id, _), editor) in QUESTIONS.iter().zip(&self.journal.answers) {
            if shown.contains(id) {
                record.insert((*id).into(), Value::String(editor.read(cx).text().to_owned()));
            }
        }
        record.insert("mood".into(), Value::from(self.journal.mood));
        let text = write_journal(&base, &record);
        self.journal.edits.remove(&day);
        if self.store.is_none() && existing.is_some() {
            let i = existing.unwrap_or_default();
            self.replace_note_text(asterelle_core::NoteId(i), text);
            self.notice = Some(crate::Notice { text: SAVED.into(), problem: false });
            cx.notify();
            return;
        }
        let expected = existing.map(|i| self.revs.get(i).cloned().unwrap_or_default());
        self.apply_op(Op::Write { path, text, expected }, None, SAVED, window, cx);
    }

    /// Jours consécutifs et humeurs des 30 derniers jours (enregistrées).
    pub fn journal_overview(&self) -> (usize, Vec<(String, u8)>) {
        let today = core_agenda::day_key(chrono::Local::now().date_naive());
        let filled = |d: &str| counts(&self.journal_record(d));
        let n = streak(&today, filled, self.vault.notes().len());
        let start = core_agenda::shift_day(&today, -29);
        let bars = (0..30)
            .map(|i| {
                let d = core_agenda::shift_day(&start, i);
                let mood = mood_of(&self.journal_record(&d));
                (d, mood)
            })
            .collect();
        (n, bars)
    }

    pub(crate) fn render_journal(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load_journal(cx);
        let t = cx.theme().clone();
        let day = self.journal.day.clone();
        let path = self.journal_path(&day);
        let exists = self.journal_note(&path).is_some();
        let phase = self.journal.phase;

        let mut segmented = div().flex().gap(space::S1).p(px(4.)).rounded(radius::CONTROL).bg(t.raised);
        for (i, (p, label)) in [(Phase::Morning, "Matin"), (Phase::Evening, "Soir")].into_iter().enumerate() {
            segmented = segmented.child(
                button(("journal-moment", i), label, if phase == p { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.journal_phase(p, cx))),
            );
        }
        let mut moods = div().flex().flex_wrap().gap(space::S2);
        for (i, (name, _)) in MOODS.iter().enumerate() {
            let m = i as u8 + 1;
            let selected = self.journal.mood == m;
            moods = moods.child(
                button(("humeur", i), *name, if selected { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .role(Role::RadioButton)
                    .when(selected, |b| b.border_color(t.accent))
                    .on_click(cx.listener(move |this, _, _, cx| this.journal_mood(m, cx))),
            );
        }
        let mut questions = div().flex().flex_col().gap(space::S5);
        for ((id, q), editor) in QUESTIONS.iter().zip(self.journal.answers.clone()) {
            if phase.fields().contains(id) {
                questions = questions.child(field(*q, div().min_h(px(72.)).child(editor), cx));
            }
        }

        let focus = self.journal.focus;
        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Mon journal", cx)))
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(day_title(&day)))
                    .child(meta(path.clone(), cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .child(icon_button("jour-precedent", Icon::ChevronLeft, "Jour précédent", cx).on_click(cx.listener(|this, _, _, cx| this.journal_shift(-1, cx))))
                    .child(button("journal-aujourdhui", "Aujourd’hui", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                        let today = core_agenda::day_key(chrono::Local::now().date_naive());
                        this.journal_date(&today, cx);
                    })))
                    .child(icon_button("jour-suivant", Icon::ChevronRight, "Jour suivant", cx).on_click(cx.listener(|this, _, _, cx| this.journal_shift(1, cx))))
                    .child(
                        button("journal-concentration", if focus { "Quitter la concentration" } else { "Se concentrer" }, ButtonKind::Secondary, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_journal_focus(cx))),
                    ),
            );

        let sheet = div()
            .id("journal-page")
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .rounded(radius::PANEL)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .child(
                div()
                    .id("journal-defilement")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(space::S8)
                    .py(space::S6)
                    .flex()
                    .flex_col()
                    .gap(space::S6)
                    .child(div().flex().child(segmented))
                    .child(div().flex().flex_col().gap(space::S2).child(div().text_size(px(15.)).text_color(t.text).child(tr("Comment te sens-tu ?", cx))).child(moods))
                    .child(questions),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(72.))
                    .px(space::S8)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .border_t_1()
                    .border_color(t.hairline)
                    .child(button("journal-enregistrer", "Enregistrer dans la note du jour", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.save_journal(w, cx))))
                    .when(exists, |d| {
                        d.child(button("journal-note", "Ouvrir la note", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| {
                            let path = this.journal_path(&this.journal.day.clone());
                            this.open_path(&path, w, cx);
                        })))
                    }),
            );

        let (n, bars) = self.journal_overview();
        let card = || div().p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3);
        let mut strip = div().flex().gap(px(3.)).h(px(56.)).items_end();
        for (i, (d, mood)) in bars.into_iter().enumerate() {
            let label: SharedString = match mood {
                0 => day_title(&d).into(),
                m => format!("{} · {}", day_title(&d), MOODS[m as usize - 1].0).into(),
            };
            let color = if mood == 0 { t.raised } else { rgb(MOODS[mood as usize - 1].1).into() };
            let key = d.clone();
            strip = strip.child(
                div()
                    .id(("humeur-jour", i))
                    .role(Role::Button)
                    .aria_label(label)
                    .tab_index(0)
                    .flex_1()
                    .h(px(if mood == 0 { 12. } else { 16. + mood as f32 * 8. }))
                    .rounded(px(3.))
                    .bg(color)
                    .cursor_pointer()
                    .when(d == day, |s| s.border_1().border_color(t.text))
                    .focus_visible(|s| s.border_1().border_color(t.accent))
                    .on_click(cx.listener(move |this, _, _, cx| this.journal_date(&key, cx))),
            );
        }
        let aside = div()
            .w(px(320.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(
                card()
                    .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Jours consécutifs", cx)))
                    .child(div().font_family(font::MONO).text_size(px(40.)).line_height(px(44.)).text_color(t.text).child(n.to_string()))
                    .child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Une réponse ou une humeur compte comme un jour", cx))),
            )
            .child(card().child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Humeur · 30 derniers jours", cx))).child(strip));

        let body = div().flex_1().min_h(px(0.)).flex().gap(space::S4).child(sheet).when(!focus, |d| d.child(aside));
        let column = div().w_full().max_w(px(if focus { 790. } else { 1120. })).h_full().flex().flex_col().gap(space::S5).child(header).child(body);
        let (top, bottom) = if focus { (24., 24.) } else { (TOP_BAR + 16., DOCK_ZONE) };
        div().id("journal").size_full().pt(px(top)).pb(px(bottom)).px(space::S6).flex().justify_center().child(column)
    }

    /// Le mode concentration masque la barre du haut et le dock.
    pub(crate) fn journal_focused(&self) -> bool {
        self.journal.focus && self.view == crate::View::Journal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_streak_counts_answers_or_moods_like_0_8_2() {
        let rec = |v: Value| v.as_object().cloned().unwrap();
        assert!(counts(&rec(json!({"mood": 3}))));
        assert!(counts(&rec(json!({"good": "Un bon cours"}))));
        assert!(!counts(&rec(json!({"good": "   ", "mood": 0}))));
        let filled = ["2026-12-19", "2026-12-18", "2026-12-17", "2026-12-15"];
        let f = |d: &str| filled.contains(&d);
        assert_eq!(streak("2026-12-20", f, 100), 3, "aujourd’hui vide : la série part d’hier");
        assert_eq!(streak("2026-12-19", f, 100), 3);
        assert_eq!(streak("2026-12-16", f, 100), 1, "hier compte quand aujourd’hui est vide");
        assert_eq!(streak("2026-12-14", f, 100), 0);
        assert_eq!(Phase::Evening.fields(), ["good", "tomorrow"]);
    }
}
