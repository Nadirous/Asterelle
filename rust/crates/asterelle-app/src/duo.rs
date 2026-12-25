//! Feuille Mode Duo : Claude Code et Codex répondent séparément à la même demande.
//!
//! Portage de `natif/os/renderer/missions.mjs` sur le bureau de `asterelle-agents` :
//! rien ne part sans confirmation, la confirmation montre le texte exact qui part (extraits
//! choisis, jamais le coffre entier), la consultation s’arrête seule après trois minutes et peut
//! être arrêtée, le budget Éco est affiché comme une estimation. Les réponses restent jusqu’à
//! « Garder » ou « Effacer », même si la feuille est fermée.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use asterelle_agents::jobs::{Agent, Desk, Envelope, Event, Outcome, SourceRef};
use asterelle_agents::memory::{Memory, Packet, dossier, report, title};
use asterelle_core::NoteId;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, meta};
use asterelle_ui::markdown::{self, LinkHandler};
use asterelle_ui::star::working_star;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::AppContext as _;
use gpui::{
    Context, EventEmitter, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement,
    Styled, Task, Window, div, px,
};

/// Plafond Éco par consultation, en dollars.
pub const BUDGET_ECO: f32 = 0.25;
/// Arrêt automatique.
pub const TIMEOUT: Duration = asterelle_agents::jobs::DEADLINE;

/// Ce que le Duo examine : une demande et ses sources (six au plus).
#[derive(Clone, Debug, PartialEq)]
pub struct Subject {
    pub goal: String,
    pub paths: Vec<String>,
    /// Note à laquelle « Garder » ajoute la relecture ; sinon une note de réponse est créée.
    pub note: Option<NoteId>,
    pub label: String,
}

pub const REVIEW_GOAL: &str = "Relis cette note : dis ce qui tient, ce qui manque et ce que je pourrais ajouter";

impl Subject {
    pub fn note(id: NoteId, path: &str, title: &str) -> Self {
        Self { goal: REVIEW_GOAL.into(), paths: vec![path.into()], note: Some(id), label: format!("Note « {title} »") }
    }

    pub fn question(q: &str) -> Self {
        Self { goal: q.into(), paths: Vec::new(), note: None, label: format!("Question « {q} »") }
    }

    pub fn sources(paths: Vec<String>, goal: String) -> Self {
        let label = paths.iter().map(|p| title(p)).collect::<Vec<_>>().join(", ");
        Self { goal, paths, note: None, label }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub agent: Agent,
    pub id: String,
    pub phase: &'static str,
    pub running: bool,
    pub text: Option<String>,
    pub error: Option<String>,
    pub cost: Option<f64>,
    pub tokens: Option<u64>,
}

fn phase_label(phase: &str) -> &'static str {
    match phase {
        "queued" => "Préparation",
        "checking" => "Vérification des sources",
        "starting" => "Démarrage du client",
        "thinking" => "Demande en cours",
        "done" => "Réponse reçue",
        "failed" => "À vérifier",
        "cancelled" => "Interrompu",
        "stopping" => "Arrêt demandé",
        _ => "",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Ready,
    Confirming(Packet),
    /// Consultations en cours ou terminées, en attente de Garder ou Effacer.
    Jobs(Packet),
    Kept,
}

pub enum DuoEvent {
    Close,
    OpenNote(String),
    /// « Garder » : ajouter à la note, ou créer une note de réponse si `note` est vide.
    Keep { note: Option<NoteId>, markdown: String, title: String },
}

pub struct Duo {
    desk: Arc<Desk>,
    memory: Arc<Memory>,
    key: String,
    pub subject: Option<Subject>,
    pub stage: Stage,
    pub jobs: Vec<Job>,
    pub error: Option<String>,
    /// Les vrais clients bloquent jusqu’à trois minutes : chacun sur son propre fil.
    own_threads: bool,
    pub simulated: bool,
    session: u64,
    work: Vec<Task<()>>,
}

impl EventEmitter<DuoEvent> for Duo {}

/// Estimation Éco : environ 3,5 caractères par jeton, réponse de 700 jetons, tarif Haiku.
pub fn estimate_cost(chars: usize) -> f32 {
    let input = chars as f32 / 3.5;
    input * 1.0e-6 + 700.0 * 5.0e-6
}

fn dollars(v: f32) -> String {
    format!("{:.2} $", v).replace('.', ",")
}

fn new_id(agent: Agent, session: u64) -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{}-{session}-{nanos:x}", if agent == Agent::Claude { "claude" } else { "codex" })
}

impl Duo {
    pub fn new(desk: Arc<Desk>, memory: Arc<Memory>, key: String, simulated: bool) -> Self {
        Self {
            desk,
            memory,
            key,
            subject: None,
            stage: Stage::Ready,
            jobs: Vec::new(),
            error: None,
            own_threads: !simulated,
            simulated,
            session: 0,
            work: Vec::new(),
        }
    }

    fn holding(&self) -> bool {
        matches!(self.stage, Stage::Jobs(_))
    }

    /// Change de sujet. Des réponses non tranchées restent affichées : rien ne se perd.
    pub fn set_subject(&mut self, subject: Subject, memory: Arc<Memory>, key: String, cx: &mut Context<Self>) {
        if self.holding() {
            return;
        }
        self.memory = memory;
        self.key = key;
        self.subject = Some(subject);
        self.stage = Stage::Ready;
        self.error = None;
        cx.notify();
    }

    /// Prépare le texte exact qui partira et le montre avant tout envoi.
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &self.subject else { return };
        match dossier(&self.memory, &s.paths, &s.goal, &self.key, &HashSet::new()) {
            Ok(packet) => {
                self.stage = Stage::Confirming(packet);
                self.error = None;
            }
            Err(e) => self.error = Some(e.into()),
        }
        cx.notify();
    }

    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        if let Stage::Ready = self.stage {
            self.ask(cx);
        }
        let Stage::Confirming(packet) = self.stage.clone() else { return };
        self.session += 1;
        let session = self.session;
        self.jobs = [Agent::Claude, Agent::Codex]
            .into_iter()
            .map(|agent| Job { agent, id: new_id(agent, session), phase: "queued", running: true, text: None, error: None, cost: None, tokens: None })
            .collect();
        self.stage = Stage::Jobs(packet.clone());
        self.work.clear();
        for job in self.jobs.clone() {
            let envelope = Envelope {
                id: job.id.clone(),
                key: packet.vault_key.clone(),
                agent: if job.agent == Agent::Claude { "claude" } else { "codex" }.into(),
                goal: packet.goal.clone(),
                refs: packet.sources.iter().map(|s| SourceRef { path: s.path.clone(), rev: s.rev.clone() }).collect(),
                reviewed: packet.prompt.clone(),
            };
            let desk = self.desk.clone();
            let outcome: Task<Outcome> = if self.own_threads {
                let (tx, rx) = futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(desk.consult(&envelope));
                });
                cx.background_spawn(async move { rx.await.unwrap_or(Outcome::Error("La liaison avec le client a été interrompue".into())) })
            } else {
                cx.background_spawn(async move { desk.consult(&envelope) })
            };
            let id = job.id.clone();
            self.work.push(cx.spawn(async move |this, cx| {
                let outcome = outcome.await;
                let _ = this.update(cx, |this, cx| {
                    if this.session != session {
                        return;
                    }
                    if let Some(job) = this.jobs.iter_mut().find(|j| j.id == id) {
                        job.running = false;
                        match outcome {
                            Outcome::Answer(a) => {
                                job.phase = "done";
                                job.text = Some(a.text);
                                job.cost = a.cost;
                                job.tokens = a.tokens;
                            }
                            Outcome::Error(e) => {
                                job.phase = "failed";
                                job.error = Some(e);
                            }
                            Outcome::Cancelled => job.phase = "cancelled",
                        }
                    }
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    /// Phase envoyée par le bureau pendant une consultation.
    pub fn on_event(&mut self, event: &Event, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == event.id && j.agent == event.agent && j.running && j.phase != "stopping") {
            job.phase = event.phase;
            cx.notify();
        }
    }

    pub fn running(&self) -> bool {
        self.jobs.iter().any(|j| j.running)
    }

    /// Arrête les consultations en cours. Les réponses déjà reçues restent.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        for job in self.jobs.iter_mut().filter(|j| j.running) {
            if self.desk.stop(&job.id) {
                job.phase = "stopping";
            }
        }
        cx.notify();
    }

    pub fn keep(&mut self, cx: &mut Context<Self>) {
        let Stage::Jobs(packet) = &self.stage else { return };
        if self.running() {
            return;
        }
        let answers: Vec<(String, String)> = self.jobs.iter().filter_map(|j| j.text.clone().map(|t| (j.agent.name().to_owned(), t))).collect();
        if answers.is_empty() {
            return;
        }
        let note = self.subject.as_ref().and_then(|s| s.note);
        let markdown = match note {
            Some(_) => {
                let mut md = String::from("\n\n## Relecture Duo\n");
                for (agent, text) in &answers {
                    md.push_str(&format!("\n### {agent}\n\n{}\n", text.trim()));
                }
                md
            }
            None => report(packet, &answers, &chrono::Local::now().format("%d/%m/%Y %H:%M").to_string()),
        };
        let heading: String = packet.goal.chars().take(60).collect();
        cx.emit(DuoEvent::Keep { note, markdown, title: heading });
        self.stage = Stage::Kept;
        self.jobs.clear();
        cx.notify();
    }

    /// Efface les réponses (ou annule la confirmation). Une consultation en cours est arrêtée.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        for job in self.jobs.iter().filter(|j| j.running) {
            self.desk.stop(&job.id);
        }
        self.session += 1;
        self.work.clear();
        self.jobs.clear();
        self.stage = Stage::Ready;
        cx.notify();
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
        let subject_label = self.subject.as_ref().map(|s| s.label.clone()).unwrap_or_else(|| "Aucune note choisie".into());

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
                    .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(tr("Mode Duo", cx)))
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Claude Code et Codex répondent séparément à la même demande", cx))),
            )
            .when(self.simulated, |d| d.child(meta("Clients simulés", cx)))
            .child(icon_button("duo-fermer", Icon::X, "Fermer", cx).on_click(cx.listener(|_, _, _, cx| cx.emit(DuoEvent::Close))));

        let card = || div().p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline);
        let body = match &self.stage {
            Stage::Jobs(_) => div()
                .flex()
                .gap(space::S4)
                .children(self.jobs.iter().enumerate().map(|(i, j)| {
                    let mut c = card()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(space::S3)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space::S2)
                                .child(icon(if j.agent == Agent::Claude { Icon::Bot } else { Icon::Terminal }, 16., t.text_secondary))
                                .child(div().flex_1().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(j.agent.name()))
                                .child(meta(phase_label(j.phase), cx)),
                        );
                    if j.running {
                        c = c.child(
                            div()
                                .h(px(120.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(working_star(["duo-travail-0", "duo-travail-1"][i.min(1)], 20., t.accent, false)),
                        );
                    }
                    if let Some(e) = &j.error {
                        c = c.child(div().text_size(px(14.)).text_color(t.text).child(e.clone()));
                    }
                    if let Some(text) = &j.text {
                        c = c.child(markdown::render(SharedString::from(format!("duo-{i}")), text, Some(on_link.clone()), cx));
                        let mut line = Vec::new();
                        if let Some(cost) = j.cost {
                            line.push(format!("{} USD", format!("{cost:.4}").replace('.', ",")));
                        }
                        if let Some(n) = j.tokens {
                            line.push(format!("{n} jetons en sortie"));
                        }
                        if !line.is_empty() {
                            c = c.child(meta(line.join(" · "), cx));
                        }
                    }
                    c
                }))
                .into_any_element(),
            Stage::Kept => div()
                .flex()
                .items_center()
                .gap(space::S2)
                .text_size(px(15.))
                .text_color(t.text)
                .child(icon(Icon::CircleCheck, 18., t.positive))
                .child(tr("Réponses gardées dans tes notes", cx))
                .into_any_element(),
            Stage::Confirming(packet) => div()
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!(
                    "Ce qui part, mot pour mot : {} extrait{} · {} caractères",
                    packet.sources.len(),
                    if packet.sources.len() > 1 { "s" } else { "" },
                    packet.prompt.chars().count()
                )))
                .child(
                    card()
                        .font_family(font::MONO)
                        .text_size(px(12.))
                        .text_color(t.text)
                        .children(packet.prompt.split('\n').map(|l| div().min_h(px(16.)).child(l.to_owned()))),
                )
                .into_any_element(),
            Stage::Ready => {
                let s = self.subject.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Ta demande", cx)))
                    .child(card().text_size(px(15.)).text_color(t.text).child(s.as_ref().map(|s| s.goal.clone()).unwrap_or_else(|| "Ouvre une note puis lance le Mode Duo".into())))
                    .when_some(s.filter(|s| !s.paths.is_empty()), |d, s| {
                        d.child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!("Sources ({})", s.paths.len()))).child(
                            div().flex().flex_wrap().gap(space::S2).children(s.paths.iter().map(|p| {
                                div()
                                    .h(px(28.))
                                    .px(space::S3)
                                    .flex()
                                    .items_center()
                                    .gap(space::S2)
                                    .rounded(radius::ROW)
                                    .bg(t.raised)
                                    .border_1()
                                    .border_color(t.hairline)
                                    .text_size(px(13.))
                                    .child(icon(Icon::File, 16., t.text_muted))
                                    .child(title(p))
                            })),
                        )
                    })
                    .into_any_element()
            }
        };

        let packet_chars = match &self.stage {
            Stage::Confirming(p) | Stage::Jobs(p) => p.prompt.chars().count(),
            _ => 0,
        };
        let estimate = format!("Claude Code : profil Éco, un tour, estimation {} sur {} · Codex : quota de ton compte", dollars(estimate_cost(packet_chars)), dollars(BUDGET_ECO));
        let left = match &self.stage {
            _ if self.error.is_some() => div().text_size(px(14.)).text_color(t.text).child(self.error.clone().unwrap_or_default()),
            Stage::Confirming(_) => div().flex().flex_col().child(div().text_size(px(14.)).text_color(t.text).child(tr("Envoyer ce texte aux deux agents ?", cx))).child(meta(estimate, cx)),
            Stage::Jobs(_) if self.running() => div().child(meta("S’arrête seule après 3 min", cx)),
            Stage::Jobs(_) => div().child(meta("Rien n’est ajouté à tes notes sans Garder", cx)),
            _ => div()
                .flex()
                .flex_col()
                .child(div().text_size(px(13.)).text_color(t.text_secondary).overflow_hidden().text_ellipsis().whitespace_nowrap().child(subject_label))
                .child(meta("Extraits choisis seulement, jamais le coffre entier", cx)),
        };
        let answered = self.jobs.iter().any(|j| j.text.is_some());
        let actions = match &self.stage {
            Stage::Ready => div().child(
                button("duo-relire", "Vérifier le contenu", ButtonKind::Primary, cx)
                    .when(self.subject.is_none(), |b| b.opacity(0.5))
                    .on_click(cx.listener(|this, _, _, cx| this.ask(cx))),
            ),
            Stage::Confirming(_) => div()
                .flex()
                .gap(space::S2)
                .child(button("duo-annuler", "Modifier", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.clear(cx))))
                .child(button("duo-envoyer", "Envoyer aux deux agents", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.confirm(cx)))),
            Stage::Jobs(_) if self.running() => div().child(button("duo-arreter", "Arrêter", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.stop(cx)))),
            Stage::Jobs(_) => div()
                .flex()
                .gap(space::S2)
                .child(button("duo-effacer", "Effacer", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.clear(cx))))
                .when(answered, |d| d.child(button("duo-garder", "Garder dans mes notes", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.keep(cx))))),
            Stage::Kept => div().child(button("duo-nouvelle", "Nouvelle demande", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.clear(cx)))),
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
            .child(div().id("duo-contenu").flex_1().min_h(px(0.)).overflow_y_scroll().px(space::S6).py(space::S5).child(body))
            .child(div().debug_selector(|| "duo-pied".into()).child(footer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{AgentsState, Clients, build_memory};
    use asterelle_core::{Note, Vault};
    use gpui::TestAppContext;

    fn setup(cx: &mut TestAppContext) -> (gpui::Entity<Duo>, AgentsState) {
        let vault = Arc::new(Vault::new(vec![Note::new("Optique.md", "# Optique\n\nUne source. Deux miroirs.", 1)]));
        let revs = vec!["r1".to_owned()];
        let memory = Arc::new(build_memory(&vault, &revs));
        let state = AgentsState::new(vault, revs, None, "coffre".into(), Clients::Simulated);
        let desk = state.desk.clone();
        let duo = cx.new(|cx| {
            let mut d = Duo::new(desk, memory.clone(), "coffre".into(), true);
            d.set_subject(Subject::note(NoteId(0), "Optique.md", "Optique"), memory, "coffre".into(), cx);
            d
        });
        (duo, state)
    }

    #[gpui::test]
    fn the_exact_text_is_shown_before_anything_is_sent_and_answers_stay(cx: &mut TestAppContext) {
        let (duo, _state) = setup(cx);
        duo.update(cx, |d, cx| {
            d.ask(cx);
            let Stage::Confirming(p) = &d.stage else { panic!("confirmation attendue") };
            assert!(p.prompt.contains("Une source. Deux miroirs") && p.prompt.contains(REVIEW_GOAL));
            assert!(d.jobs.is_empty(), "rien n’est parti");
            d.confirm(cx);
            assert_eq!(d.jobs.len(), 2);
        });
        cx.run_until_parked();
        duo.update(cx, |d, cx| {
            assert!(d.jobs.iter().all(|j| j.phase == "done" && j.text.as_deref().is_some_and(|t| t.contains("Une source reçue"))));
            // Choisir une autre note ne fait pas disparaître des réponses non tranchées.
            let memory = d.memory.clone();
            d.set_subject(Subject::question("autre"), memory, "coffre".into(), cx);
            assert!(matches!(d.stage, Stage::Jobs(_)));
        });
    }

    #[gpui::test]
    fn keeping_hands_the_review_to_the_note_and_clear_stops(cx: &mut TestAppContext) {
        let (duo, _state) = setup(cx);
        let kept = std::rc::Rc::new(std::cell::RefCell::new(None));
        let log = kept.clone();
        cx.update(|cx| {
            cx.subscribe(&duo, move |_, e: &DuoEvent, _| {
                if let DuoEvent::Keep { note, markdown, .. } = e {
                    *log.borrow_mut() = Some((*note, markdown.clone()));
                }
            })
            .detach();
        });
        duo.update(cx, |d, cx| {
            d.confirm(cx);
            d.clear(cx);
            assert_eq!(d.stage, Stage::Ready);
        });
        cx.run_until_parked();
        duo.update(cx, |d, cx| {
            assert!(d.jobs.is_empty(), "une consultation effacée ne revient pas");
            d.confirm(cx);
        });
        cx.run_until_parked();
        duo.update(cx, |d, cx| d.keep(cx));
        let (id, md) = kept.borrow().clone().expect("relecture gardée");
        assert_eq!(id, Some(NoteId(0)));
        assert!(md.contains("## Relecture Duo") && md.contains("### Codex"));
    }

    #[test]
    fn eco_estimate_stays_under_budget_for_a_long_request() {
        assert!(estimate_cost(10_000) < BUDGET_ECO);
        assert_eq!(dollars(0.0312), "0,03 $");
    }
}
