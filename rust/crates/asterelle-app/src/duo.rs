//! Feuille Mode Duo : deux assistants relisent la même note.
//!
//! Garde-fous repris de la 0.8.3 : rien ne part sans confirmation, l’envoi indique ce
//! qui part (texte entier ou résumé annoncé comme tel), la relecture s’arrête seule après
//! trois minutes et peut être arrêtée, le budget Éco est affiché comme une estimation.
//! Les réponses restent jusqu’à « Garder » ou « Effacer », même si la feuille est fermée.
//!
//! Dans cette démo, les réponses sont des exemples écrits à l’avance et annoncés comme tels.

use std::time::Duration;

use asterelle_core::NoteId;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, meta};
use asterelle_ui::markdown::{self, LinkHandler};
use asterelle_ui::star::working_star;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, EventEmitter, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Task, Window, div, px,
};

/// Plafond Éco par relecture, en dollars.
pub const BUDGET_ECO: f32 = 0.25;
/// Arrêt automatique.
pub const TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Clone, Debug, PartialEq)]
pub enum Subject {
    Note { id: NoteId, title: String, text: String },
    Question(String),
}

impl Subject {
    fn label(&self) -> String {
        match self {
            Subject::Note { title, .. } => format!("Note « {title} »"),
            Subject::Question(q) => format!("Question « {q} »"),
        }
    }

    /// Ce qui part réellement : toujours le texte entier dans la démo.
    fn payload(&self) -> &str {
        match self {
            Subject::Note { text, .. } => text,
            Subject::Question(q) => q,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub agent: SharedString,
    pub markdown: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Ready,
    Confirming,
    Working,
    Results(Vec<Answer>),
    Kept,
}

pub enum DuoEvent {
    Close,
    OpenNote(String),
    /// « Garder » : ajouter la relecture à la note.
    Keep { note: NoteId, markdown: String },
}

pub struct Duo {
    pub subject: Option<Subject>,
    pub stage: Stage,
    work: Option<Task<()>>,
    /// Durée simulée d’une relecture (démo).
    pub demo_delay: Duration,
}

impl EventEmitter<DuoEvent> for Duo {}

/// Estimation Éco : environ 3,5 caractères par jeton, deux assistants, réponse de 700 jetons.
pub fn estimate_cost(chars: usize) -> f32 {
    let input = chars as f32 / 3.5;
    2.0 * (input * 3.0e-6 + 700.0 * 15.0e-6)
}

fn dollars(v: f32) -> String {
    format!("{:.2} $", v).replace('.', ",")
}

fn examples(subject: &Subject) -> Vec<Answer> {
    let (title, lead) = match subject {
        Subject::Note { title, text, .. } => {
            let lead = text.lines().find(|l| !l.trim().is_empty() && !l.starts_with('#') && !l.starts_with('-')).unwrap_or("");
            (title.clone(), lead.split(". ").next().unwrap_or("").trim_end_matches('.').to_owned())
        }
        Subject::Question(q) => (q.clone(), String::new()),
    };
    let lead = if lead.is_empty() { "l’idée de départ est posée".to_owned() } else { lead.to_lowercase() };
    vec![
        Answer {
            agent: "Claude Code".into(),
            markdown: format!(
                "**Ce qui tient**\n\n- L’idée centrale est claire : {lead}\n- Le lien vers [[Spectrométrie]] donne du contexte\n\n**À préciser**\n\n1. Note la distance exacte pour chaque mesure\n2. Termine par ce que tu en retiens pour *{title}*"
            ),
        },
        Answer {
            agent: "Codex".into(),
            markdown: format!(
                "**Relecture**\n\nLe texte se lit bien. Deux points :\n\n- une étape manque entre l’observation et la conclusion\n- un exemple chiffré rendrait *{title}* plus concret\n\n> Piste : commence par la question que tu te poses"
            ),
        },
    ]
}

impl Duo {
    pub fn new() -> Self {
        Self { subject: None, stage: Stage::Ready, work: None, demo_delay: Duration::from_millis(1400) }
    }

    /// Change de sujet. Des réponses non tranchées restent affichées : rien ne se perd.
    pub fn set_subject(&mut self, subject: Subject, cx: &mut Context<Self>) {
        if matches!(self.stage, Stage::Results(_) | Stage::Working) {
            return;
        }
        self.subject = Some(subject);
        self.stage = Stage::Ready;
        cx.notify();
    }

    pub fn ask(&mut self, cx: &mut Context<Self>) {
        if self.subject.is_some() {
            self.stage = Stage::Confirming;
            cx.notify();
        }
    }

    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(subject) = self.subject.clone() else { return };
        self.stage = Stage::Working;
        let delay = self.demo_delay.min(TIMEOUT);
        let timer = cx.background_executor().timer(delay);
        self.work = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                this.stage = Stage::Results(examples(&subject));
                this.work = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.work = None;
        self.stage = Stage::Ready;
        cx.notify();
    }

    pub fn keep(&mut self, cx: &mut Context<Self>) {
        if let (Stage::Results(answers), Some(Subject::Note { id, .. })) = (&self.stage, &self.subject) {
            let mut markdown = String::from("\n\n## Relecture Duo\n");
            for a in answers {
                markdown.push_str(&format!("\n### {}\n\n{}\n", a.agent, a.markdown));
            }
            cx.emit(DuoEvent::Keep { note: *id, markdown });
        }
        self.stage = Stage::Kept;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.stage = Stage::Ready;
        cx.notify();
    }
}

impl Default for Duo {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for Duo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let entity = cx.entity();
        let on_link: LinkHandler = std::rc::Rc::new(move |target: &str, _, cx| {
            if let Some(title) = target.strip_prefix("note:") {
                let title = title.to_owned();
                entity.update(cx, |_, cx| cx.emit(DuoEvent::OpenNote(title)));
            }
        });
        let chars = self.subject.as_ref().map_or(0, |s| s.payload().chars().count());
        let cost = estimate_cost(chars);
        let subject_label = self.subject.as_ref().map(Subject::label).unwrap_or_else(|| "Aucune note choisie".into());

        let header = div()
            .flex_none()
            .h(px(64.))
            .px(space::S6)
            .flex()
            .items_center()
            .gap(space::S3)
            .border_b_1()
            .border_color(t.hairline)
            .child(icon(Icon::Compare, 18., t.text_secondary))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child("Mode Duo"))
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Deux assistants relisent la même note")),
            )
            .child(icon_button("duo-fermer", Icon::X, "Fermer", cx).on_click(cx.listener(|_, _, _, cx| cx.emit(DuoEvent::Close))));

        let body = match &self.stage {
            Stage::Results(answers) => div()
                .flex()
                .gap(space::S4)
                .children(answers.iter().enumerate().map(|(i, a)| {
                    div()
                        .flex_1()
                        .min_w(px(0.))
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
                                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(a.agent.clone()))
                                .child(meta("Exemple", cx)),
                        )
                        .child(markdown::render(SharedString::from(format!("duo-{i}")), &a.markdown, Some(on_link.clone()), cx))
                }))
                .into_any_element(),
            Stage::Working => div()
                .h(px(160.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(space::S3)
                .child(working_star("duo-travail", 20., t.accent, false))
                .child(div().text_size(px(15.)).text_color(t.text).child("Relecture en cours"))
                .child(meta("S’arrête seule après 3 min", cx))
                .into_any_element(),
            Stage::Kept => div()
                .flex()
                .items_center()
                .gap(space::S2)
                .text_size(px(15.))
                .text_color(t.text)
                .child(icon(Icon::CircleCheck, 18., t.positive))
                .child("Relecture ajoutée à la note")
                .into_any_element(),
            Stage::Ready | Stage::Confirming => {
                let preview = match &self.subject {
                    Some(Subject::Note { text, .. }) => markdown::render("duo-apercu", text, Some(on_link.clone()), cx).into_any_element(),
                    Some(Subject::Question(q)) => div().text_size(px(15.)).text_color(t.text).child(q.clone()).into_any_element(),
                    None => div().text_color(t.text_secondary).child("Ouvre une note puis lance le Mode Duo").into_any_element(),
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Ce qui sera relu"))
                    .child(div().p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).child(preview))
                    .into_any_element()
            }
        };

        let left = match &self.stage {
            Stage::Confirming => div()
                .text_size(px(14.))
                .text_color(t.text)
                .child(format!("Envoyer le texte entier ({chars} caractères) aux deux assistants ?")),
            Stage::Working => div().flex().gap(space::S4).child(meta(format!("Estimation {} sur {}", dollars(cost), dollars(BUDGET_ECO)), cx)),
            _ => div()
                .flex()
                .flex_col()
                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!("{subject_label}, texte entier")))
                .child(meta(format!("Éco : estimation {} sur {}", dollars(cost), dollars(BUDGET_ECO)), cx)),
        };
        let actions = match &self.stage {
            Stage::Ready => div().child(
                button("duo-relire", "Faire relire", ButtonKind::Primary, cx)
                    .when(self.subject.is_none(), |b| b.opacity(0.5))
                    .on_click(cx.listener(|this, _, _, cx| this.ask(cx))),
            ),
            Stage::Confirming => div()
                .flex()
                .gap(space::S2)
                .child(button("duo-annuler", "Annuler", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.clear(cx))))
                .child(button("duo-envoyer", "Envoyer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.confirm(cx)))),
            Stage::Working => div().child(button("duo-arreter", "Arrêter", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.stop(cx)))),
            Stage::Results(_) => div()
                .flex()
                .gap(space::S2)
                .child(button("duo-effacer", "Effacer", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.clear(cx))))
                .child(button("duo-garder", "Garder", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.keep(cx)))),
            Stage::Kept => div().child(button("duo-nouvelle", "Nouvelle relecture", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.clear(cx)))),
        };
        let footer = div()
            .flex_none()
            .min_h(px(72.))
            .px(space::S6)
            .py(space::S3)
            .flex()
            .items_center()
            .justify_between()
            .gap(space::S4)
            .border_t_1()
            .border_color(t.hairline)
            .child(div().flex_1().min_w(px(0.)).child(left))
            .child(actions);

        div()
            .key_context("Feuille")
            .size_full()
            .flex()
            .flex_col()
            .font_family(font::UI)
            .child(header)
            .child(
                div()
                    .id("duo-contenu")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(space::S6)
                    .py(space::S5)
                    .child(body),
            )
            .child(div().debug_selector(|| "duo-pied".into()).child(footer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext as _, TestAppContext};

    fn note() -> Subject {
        Subject::Note { id: NoteId(1), title: "Optique".into(), text: "# Optique\n\nUne source. Deux miroirs.".into() }
    }

    #[gpui::test]
    fn nothing_is_sent_without_confirmation_and_results_stay(cx: &mut TestAppContext) {
        let duo = cx.new(|_| Duo::new());
        duo.update(cx, |d, cx| {
            d.set_subject(note(), cx);
            d.ask(cx);
            assert_eq!(d.stage, Stage::Confirming, "Faire relire demande d’abord confirmation");
            d.confirm(cx);
            assert_eq!(d.stage, Stage::Working);
        });
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        duo.update(cx, |d, cx| {
            assert!(matches!(d.stage, Stage::Results(ref a) if a.len() == 2));
            // Choisir une autre note ne fait pas disparaître des réponses non tranchées.
            d.set_subject(Subject::Question("autre".into()), cx);
            assert!(matches!(d.stage, Stage::Results(_)));
            assert_eq!(d.subject, Some(note()));
        });
    }

    #[gpui::test]
    fn keeping_hands_the_review_to_the_note_and_stop_cancels(cx: &mut TestAppContext) {
        let duo = cx.new(|_| Duo::new());
        let kept = std::rc::Rc::new(std::cell::RefCell::new(None));
        let log = kept.clone();
        cx.update(|cx| {
            cx.subscribe(&duo, move |_, e: &DuoEvent, _| {
                if let DuoEvent::Keep { note, markdown } = e {
                    *log.borrow_mut() = Some((*note, markdown.clone()));
                }
            })
            .detach();
        });
        duo.update(cx, |d, cx| {
            d.set_subject(note(), cx);
            d.confirm(cx);
            d.stop(cx);
            assert_eq!(d.stage, Stage::Ready);
        });
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        duo.update(cx, |d, cx| {
            assert_eq!(d.stage, Stage::Ready, "une relecture arrêtée ne revient pas");
            d.confirm(cx);
        });
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        duo.update(cx, |d, cx| d.keep(cx));
        let (id, md) = kept.borrow().clone().expect("relecture gardée");
        assert_eq!(id, NoteId(1));
        assert!(md.contains("## Relecture Duo") && md.contains("### Codex"));
    }

    #[test]
    fn eco_estimate_stays_under_budget_for_a_long_note() {
        assert!(estimate_cost(20_000) < BUDGET_ECO);
        assert_eq!(dollars(0.0312), "0,03 $");
    }
}
