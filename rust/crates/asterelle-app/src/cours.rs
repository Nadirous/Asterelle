//! « Réviser ce cours » : cartes mémoire d’une note, depuis la note ou l’agenda.

use asterelle_studios::course::{self, Flash, PROGRESS_KEY, Progress};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon_button, meta};
use asterelle_ui::markdown;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role, StatefulInteractiveElement, Styled, Window, div, px, relative};

use crate::{Notice, Shell};

pub struct CourseReview {
    pub path: String,
    pub title: String,
    pub all: Vec<Flash>,
    pub queue: Vec<Flash>,
    pub index: usize,
    pub known: usize,
    pub missed: Vec<Flash>,
    /// Entraînement libre : les échéances ne bougent pas.
    pub practice: bool,
    pub shown: bool,
    focus: FocusHandle,
}

impl CourseReview {
    fn restart(&mut self, queue: Vec<Flash>) {
        self.queue = queue;
        self.missed.clear();
        (self.index, self.known, self.practice, self.shown) = (0, 0, true, false);
    }
}

impl Shell {
    pub(crate) fn course_progress(&self) -> Progress {
        self.kv.lock().unwrap().read(PROGRESS_KEY).unwrap_or_default()
    }

    /// Ouvre la séance d’un cours. `day` : jour de l’agenda d’où elle est lancée.
    pub fn open_course(&mut self, path: &str, day: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.note_at(path) else {
            self.notice = Some(Notice { text: "Ce cours n’est plus disponible".into(), problem: true });
            return cx.notify();
        };
        let today = asterelle_core::agenda::day_key(self.clock.date);
        let all = course::cards(path, &self.vault.note(note).text, &self.course_progress());
        if all.is_empty() {
            self.notice = Some(Notice { text: "Ce cours n’a plus de cartes mémoire".into(), problem: true });
            return cx.notify();
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.course = Some(CourseReview {
            path: path.to_owned(),
            title: course::title(path),
            queue: course::queue(&all, day, &today),
            all,
            index: 0,
            known: 0,
            missed: Vec::new(),
            practice: day.is_some_and(|d| d > today.as_str()),
            shown: false,
            focus,
        });
        cx.notify();
    }

    pub fn close_course(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.course = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn show_course_answer(&mut self, cx: &mut Context<Self>) {
        if let Some(c) = self.course.as_mut() {
            c.shown = true;
        }
        cx.notify();
    }

    /// « Je savais » ou « À revoir » : l’échéance part tout de suite dans le profil.
    pub fn rate_course(&mut self, known: bool, cx: &mut Context<Self>) {
        let today = asterelle_core::agenda::day_key(self.clock.date);
        let Some(c) = self.course.as_mut().filter(|c| c.shown) else { return };
        let Some(card) = c.queue.get(c.index).cloned() else { return };
        if known {
            c.known += 1;
        } else {
            c.missed.push(card.clone());
        }
        c.index += 1;
        c.shown = false;
        if !c.practice {
            let next = course::rate(card.interval, known, &today);
            if let Some(kept) = c.all.iter_mut().find(|x| x.id == card.id) {
                (kept.due, kept.interval) = (next.due, next.interval);
            }
            // Seules les cartes encore présentes gardent une échéance.
            let kept = c.all.iter().filter(|x| !x.due.is_empty()).map(|x| (x.id.clone(), course::Due { due: x.due.clone(), interval: x.interval })).collect();
            let path = c.path.clone();
            let mut progress = self.course_progress();
            progress.insert(path, kept);
            if self.kv.lock().unwrap().write(PROGRESS_KEY, progress).is_err() {
                self.notice = Some(Notice { text: "La séance continue. Les échéances n’ont pas pu être enregistrées.".into(), problem: true });
            }
        }
        cx.notify();
    }

    fn course_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(c) = self.course.as_ref() else { return false };
        let done = c.index >= c.queue.len();
        match key {
            "escape" => self.close_course(window, cx),
            "space" if !done && !c.shown => self.show_course_answer(cx),
            "1" if c.shown => self.rate_course(false, cx),
            "2" if c.shown => self.rate_course(true, cx),
            _ => return false,
        }
        true
    }

    pub(crate) fn render_course(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.theme().clone();
        let viewport = self.probe.borrow().viewport;
        let c = self.course.as_ref()?;
        let total = c.queue.len();
        let body = if let Some(card) = c.queue.get(c.index) {
            div()
                .flex()
                .flex_col()
                .gap(space::S4)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .child(meta(format!("Carte {} sur {total}", c.index + 1), cx))
                        .child(
                            div()
                                .id("cours-progression")
                                .h(px(4.))
                                .rounded(px(2.))
                                .bg(t.raised)
                                .role(Role::ProgressIndicator)
                                .aria_label(tr("Progression des révisions", cx))
                                .child(div().h_full().rounded(px(2.)).bg(t.accent).w(relative(c.index as f32 / total.max(1) as f32))),
                        ),
                )
                .when(c.practice, |d| {
                    d.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Entraînement libre, les rappels programmés sont conservés", cx)))
                })
                .child(div().font_family(font::DISPLAY).text_size(px(24.)).line_height(px(32.)).text_color(t.text).child(card.label.clone()))
                .map(|d| {
                    if c.shown {
                        d.child(
                            div()
                                .id("cours-reponse")
                                .max_h(px(320.))
                                .overflow_y_scroll()
                                .p(space::S4)
                                .rounded(radius::CARD)
                                .bg(t.card)
                                .border_1()
                                .border_color(t.hairline)
                                .child(markdown::render_note("cours-reponse-texte", &card.answer, None, None, cx)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(space::S2)
                                .child(button("cours-revoir", "À revoir", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.rate_course(false, cx))))
                                .child(button("cours-su", "Je savais", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.rate_course(true, cx)))),
                        )
                    } else {
                        d.child(
                            div()
                                .flex()
                                .child(button("cours-voir", "Voir la réponse", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.show_course_answer(cx)))),
                        )
                    }
                })
        } else {
            let (heading, text) = if total > 0 {
                ("Séance terminée", format!("{} {} sur {total}", c.known, if c.known <= 1 { "carte retenue" } else { "cartes retenues" }))
            } else {
                ("Tu es à jour", "Les prochaines cartes à revoir apparaîtront dans ton agenda".to_owned())
            };
            div()
                .flex()
                .flex_col()
                .gap(space::S4)
                .child(div().font_family(font::DISPLAY).text_size(px(24.)).line_height(px(32.)).text_color(t.text).child(heading))
                .child(div().text_size(px(15.)).text_color(t.text_secondary).child(text))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::S2)
                        .child(button("cours-fermer", "Terminer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.close_course(w, cx))))
                        .when(!c.missed.is_empty(), |d| {
                            d.child(button("cours-oubliees", "Revoir les cartes oubliées", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| {
                                if let Some(c) = this.course.as_mut() {
                                    let missed = c.missed.clone();
                                    c.restart(missed);
                                }
                                cx.notify();
                            })))
                        })
                        .child(button("cours-relire", "Relire toutes les cartes", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                            if let Some(c) = this.course.as_mut() {
                                let all = c.all.clone();
                                c.restart(all);
                            }
                            cx.notify();
                        }))),
                )
        };
        Some(
            div()
                .id("cours-voile")
                .absolute()
                .inset_0()
                .bg(t.scrim)
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(|this, _, w, cx| this.close_course(w, cx)))
                .child(
                    div()
                        .id("cours-feuille")
                        .track_focus(&c.focus)
                        .role(Role::Dialog)
                        .aria_label(format!("Réviser {}", c.title))
                        .w(px(600.).min(viewport.width - px(48.)))
                        .max_h(viewport.height - px(80.))
                        .p(space::S6)
                        .rounded(radius::PANEL)
                        .border_1()
                        .border_color(t.hairline_strong)
                        .bg(t.page)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(space::S5)
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                            if this.course_key(&e.keystroke.key, w, cx) {
                                cx.stop_propagation();
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(space::S4)
                                .child(div().min_w_0().truncate().text_size(px(15.)).text_color(t.text_secondary).child(c.title.clone()))
                                .child(icon_button("cours-croix", Icon::X, "Fermer", cx).on_click(cx.listener(|this, _, w, cx| this.close_course(w, cx)))),
                        )
                        .child(body),
                )
                .into_any_element(),
        )
    }
}
