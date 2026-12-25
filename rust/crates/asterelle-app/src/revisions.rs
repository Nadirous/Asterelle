//! « Cartes de révision » d’un projet de cours (vue `study` de la 0.8.2) : paquet de cartes,
//! séance du jour, entraînement ou QCM, réponse révélée puis évaluée, bilan de séance.
//! Les autres écrans (progrès, planning, paires, épreuve…) sont dans `revisions_outils`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use asterelle_studios::projects::Project;
use asterelle_studios::study::{self, Card, CardForm, Deck, RATINGS, Rating};
use asterelle_studios::study_tools::{self as tools, CONFIDENCE, MISTAKES, Media};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, meta};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, RenderImage, Role,
    StatefulInteractiveElement, Styled, Task, Window, div, img, px, relative,
};

use crate::actions::Op;
use crate::forms::Kind;
use crate::revisions_fiches::{self as fiches, Next, Outcome, Setting};
use crate::revisions_outils::Panel;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Carte évaluée pendant une séance.
#[derive(Clone, Debug, PartialEq)]
pub struct Result {
    pub id: String,
    pub question: String,
    pub chapter: String,
    pub rating: Rating,
    pub due: Option<String>,
    /// Temps mis avant de voir la réponse, en millisecondes.
    pub ms: u64,
    pub confidence: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub cards: Vec<Card>,
    pub index: usize,
    pub results: Vec<Result>,
    pub practice: bool,
    pub reverse: bool,
    pub revealed: bool,
    pub hints: usize,
    /// QCM : propositions mélangées de la carte (texte, explication, bonne réponse).
    pub quiz: bool,
    pub choices: Vec<(String, String, bool)>,
    /// Réponse tapée ou choisie, gardée à la révélation.
    pub answer: String,
    pub confidence: &'static str,
    pub mistake: &'static str,
    pub started: Instant,
    pub ms: u64,
    /// Fin de la séance si une durée est choisie.
    pub deadline: Option<Instant>,
}

impl Session {
    fn over(&self) -> bool {
        self.index >= self.cards.len()
    }

    /// Prépare la carte en cours (`prepareCard`).
    fn prepare(&mut self, now: Instant) {
        self.revealed = false;
        self.hints = 0;
        self.answer.clear();
        self.confidence = "";
        self.mistake = "";
        self.started = now;
        self.ms = 0;
        self.choices.clear();
        if let Some(card) = self.cards.get(self.index).filter(|_| self.quiz) {
            self.choices.push((card.answer().to_owned(), "Réponse de référence.".into(), true));
            self.choices.extend(card.choices().into_iter().map(|(l, r)| (l.to_owned(), r.to_owned(), false)));
            tools::shuffle(&mut self.choices, &mut tools::random);
        }
    }

    fn reveal(&mut self, now: Instant) {
        self.revealed = true;
        self.ms = now.duration_since(self.started).as_millis() as u64;
    }

    /// Temps restant en secondes, arrondi au-dessus.
    pub fn left(&self, now: Instant) -> Option<u64> {
        self.deadline.map(|d| d.saturating_duration_since(now).as_millis().div_ceil(1000) as u64)
    }
}

/// Paquet lu, gardé tant que le texte de la note ne change pas (une note peut porter des images).
type Read = RefCell<Option<(String, Option<Rc<Deck>>)>>;

pub(crate) struct StudyState {
    pub project: String,
    pub chapter: String,
    pub session: Option<Session>,
    pub reverse: bool,
    pub alternate: bool,
    pub shuffle: bool,
    /// Objectif de durée d’une séance, 0 pour ne pas compter.
    pub minutes: u32,
    pub panel: Panel,
    pub response: Entity<TextEditor>,
    pub clock: Option<Task<()>>,
    pub images: RefCell<HashMap<String, Option<Arc<RenderImage>>>>,
    read: Read,
    /// Une écriture du paquet est en cours : pas de nouvelle évaluation avant sa fin.
    pub busy: bool,
    pub today: String,
    pub focus: FocusHandle,
}

/// Paquet lu : chemin, révision attendue, texte, cartes (`None` si le fichier est illisible).
struct Loaded {
    path: String,
    exists: bool,
    text: String,
    deck: Option<Rc<Deck>>,
}

pub(crate) const BLOCKED: &str = "Résous le conflit dans le fichier de cartes avant de le modifier.";

fn today_iso() -> String {
    chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
}

impl Shell {
    pub fn open_study(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.study = Some(StudyState {
            project: project.to_owned(),
            chapter: String::new(),
            session: None,
            reverse: false,
            alternate: false,
            shuffle: false,
            minutes: 0,
            panel: Panel::Cards,
            response: cx.new(|cx| TextEditor::new("", cx).placeholder("Écris ce dont tu te souviens")),
            clock: None,
            images: Default::default(),
            read: Default::default(),
            busy: false,
            today: today_iso(),
            focus: cx.focus_handle(),
        });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_study(&mut self, cx: &mut Context<Self>) {
        self.projets.study = None;
        cx.notify();
    }

    /// Fixe la date du jour (tests et captures).
    pub fn set_study_today(&mut self, today: &str) {
        if let Some(s) = self.projets.study.as_mut() {
            s.today = today.to_owned();
        }
    }

    fn study_deck(&self) -> Option<Loaded> {
        let s = self.projets.study.as_ref()?;
        let project = Project::from_path(&s.project)?;
        let path = study::deck_path(&project.folder);
        let note = self.vault.notes().iter().find(|n| n.path == path);
        Some(match note {
            Some(n) => {
                let mut read = s.read.borrow_mut();
                if read.as_ref().is_none_or(|r| r.0 != n.text) {
                    *read = Some((n.text.clone(), Deck::parse(&n.text).map(Rc::new)));
                }
                Loaded { path, exists: true, text: n.text.clone(), deck: read.as_ref().and_then(|r| r.1.clone()) }
            }
            None => Loaded { path, exists: false, text: study::EMPTY_TEXT.to_owned(), deck: Some(Rc::default()) },
        })
    }

    pub fn study_paquet(&self) -> Option<Rc<Deck>> {
        self.study_deck()?.deck
    }

    /// Cartes du chapitre choisi.
    pub(crate) fn study_active(&self) -> Vec<Card> {
        let chapter = self.projets.study.as_ref().map(|s| s.chapter.clone()).unwrap_or_default();
        let mut cards = self.study_cards();
        cards.retain(|c| chapter.is_empty() || c.chapter() == chapter);
        cards
    }

    /// Ouvre un formulaire de `revisions_fiches`.
    pub fn open_study_form(&mut self, op: &'static str, index: Option<usize>, file: Option<(String, String)>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.study.as_ref().filter(|s| !s.busy) else { return };
        let set = Setting { index, chapter: s.chapter.clone(), today: s.today.clone(), file };
        match self.study_paquet() {
            Some(deck) => self.open_form(fiches::form(op, set, &deck), window, cx),
            None => self.study_say(BLOCKED, cx),
        }
    }

    pub(crate) fn study_say(&mut self, text: impl Into<gpui::SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem: true });
        cx.notify();
    }

    /// Écrit le paquet rendu par un formulaire, puis montre la suite.
    pub(crate) fn save_study_outcome(&mut self, base: &Deck, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) {
        match self.study_paquet() {
            Some(now) if *now == *base => {}
            Some(_) => return self.study_say("Le paquet a changé pendant l’édition. Rouvre ce formulaire.", cx),
            None => return self.study_say(BLOCKED, cx),
        }
        let Outcome { deck, done, next } = outcome;
        let then: crate::actions::AfterOp = Box::new(move |this: &mut Shell, ok, cx| {
            if !ok {
                return;
            }
            if !done.is_empty() {
                this.notice = Some(Notice { text: done.into(), problem: false });
            }
            if let Some(s) = this.projets.study.as_mut() {
                match next {
                    Next::Schedule => s.panel = Panel::Schedule,
                    Next::Oral if !matches!(s.panel, Panel::Oral(_)) => s.panel = Panel::Oral(Default::default()),
                    _ => {}
                }
            }
            cx.notify();
        });
        self.save_deck(&deck, "", Some(then), window, cx);
    }

    /// Remet l’affichage à l’heure tant qu’un chronomètre tourne.
    pub(crate) fn start_study_clock(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let now = cx.background_executor().now();
                if !this.update(cx, |this, cx| this.tick_study(now, cx)).unwrap_or(false) {
                    break;
                }
            }
        });
        if let Some(s) = self.projets.study.as_mut() {
            s.clock = Some(task);
        }
    }

    fn tick_study(&mut self, now: Instant, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.projets.study.as_mut() else { return false };
        cx.notify();
        let busy = s.busy;
        match s.session.as_mut() {
            Some(session) if !session.over() && session.deadline.is_some() => {
                // À zéro, la séance s’arrête ; une écriture en cours se termine d’abord.
                if session.left(now) == Some(0) && !busy {
                    session.index = session.cards.len();
                    return false;
                }
                true
            }
            _ => s.panel.running(),
        }
    }

    /// Le paquet tel que le montre l’écran (pour les tests).
    pub fn study_cards(&self) -> Vec<Card> {
        self.study_paquet().map(|d| d.cards.clone()).unwrap_or_default()
    }

    pub fn study_session(&self) -> Option<&Session> {
        self.projets.study.as_ref()?.session.as_ref()
    }

    /// Écrit le paquet ; `then` reçoit la réussite une fois l’écriture finie.
    pub(crate) fn save_deck(&mut self, deck: &Deck, done: &'static str, then: Option<crate::actions::AfterOp>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(loaded) = self.study_deck() else { return };
        if let Some(s) = self.projets.study.as_mut() {
            s.busy = true;
        }
        let release: crate::actions::AfterOp = Box::new(move |this: &mut Shell, ok, cx| {
            if let Some(s) = this.projets.study.as_mut() {
                s.busy = false;
            }
            if let Some(then) = then {
                then(this, ok, cx);
            }
        });
        let text = deck.write_into(&loaded.text);
        if loaded.exists {
            let Some(id) = self.note_at(&loaded.path) else { return };
            let expected = Some(self.revs.get(id.0).cloned().unwrap_or_default());
            self.apply_op_then(Op::Write { path: loaded.path, text, expected }, None, done, Some(release), window, cx);
        } else {
            self.apply_op_then(Op::Write { path: loaded.path, text, expected: None }, None, done, Some(release), window, cx);
        }
    }

    pub fn new_study_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chapter = self.projets.study.as_ref().map(|s| s.chapter.clone()).unwrap_or_default();
        self.open_form(Kind::StudyCard { id: None, card: Box::new(CardForm { chapter, ..Default::default() }) }, window, cx);
    }

    pub fn edit_study_card(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(card) = self.study_cards().into_iter().find(|c| c.id() == id) {
            self.open_form(Kind::StudyCard { id: Some(id.to_owned()), card: Box::new(CardForm::of(&card)) }, window, cx);
        }
    }

    /// Enregistre une carte du formulaire (`saveForm`, « study-card »).
    pub(crate) fn save_study_card(&mut self, id: Option<String>, form: &CardForm, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.study.as_ref().is_some_and(|s| s.busy) {
            return;
        }
        let Some(loaded) = self.study_deck() else { return };
        let Some(mut deck) = loaded.deck.map(Rc::unwrap_or_clone) else {
            return self.study_say(BLOCKED, cx);
        };
        let input = match form.validate() {
            Ok(i) => i,
            Err(e) => return self.study_say(e, cx),
        };
        let today = self.projets.study.as_ref().map(|s| s.today.clone()).unwrap_or_else(today_iso);
        match id {
            Some(id) => {
                let Some(i) = deck.cards.iter().position(|c| c.id() == id) else {
                    return self.study_say(study::CARD_GONE, cx);
                };
                deck.cards[i] = study::make_card(&input, &today, Some(&deck.cards[i]), &id);
            }
            None => deck.cards.push(study::make_card(&input, &today, None, &asterelle_studios::levels::fresh_id())),
        }
        self.save_deck(&deck, "Carte enregistrée", None, window, cx);
    }

    /// « Réviser aujourd’hui » ou « S’entraîner ».
    pub fn start_study(&mut self, practice: bool, window: &mut Window, cx: &mut Context<Self>) {
        let cards = self.study_cards();
        let Some(s) = self.projets.study.as_ref() else { return };
        let mut random = tools::random;
        let mix: Option<&mut dyn FnMut() -> f64> = if s.shuffle { Some(&mut random) } else { None };
        let queue: Vec<Card> = study::queue_with(&cards, &s.today, &s.chapter, practice, mix, s.alternate).into_iter().cloned().collect();
        self.begin_study(queue, practice, false, window, cx);
    }

    /// « Lancer un QCM » : cartes qui ont au moins deux fausses réponses.
    pub fn start_quiz(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut cards = self.study_active();
        cards.retain(|c| !c.is_cloze() && c.choices().len() >= 2);
        self.begin_study(cards, true, true, window, cx);
    }

    fn begin_study(&mut self, cards: Vec<Card>, practice: bool, quiz: bool, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(s) = self.projets.study.as_mut().filter(|_| !cards.is_empty()) else { return };
        let deadline = (s.minutes > 0).then(|| now + Duration::from_secs(u64::from(s.minutes) * 60));
        let mut session = Session {
            cards,
            index: 0,
            results: Vec::new(),
            practice,
            reverse: s.reverse && !quiz,
            revealed: false,
            hints: 0,
            quiz,
            choices: Vec::new(),
            answer: String::new(),
            confidence: "",
            mistake: "",
            started: now,
            ms: 0,
            deadline,
        };
        session.prepare(now);
        s.session = Some(session);
        s.panel = Panel::Cards;
        s.clock = None;
        s.response.update(cx, |e, cx| e.set_text("", cx));
        window.focus(&s.focus, cx);
        if deadline.is_some() {
            self.start_study_clock(cx);
        }
        cx.notify();
    }

    fn retry_study(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cards = self.study_cards();
        let Some(session) = self.study_session() else { return };
        let missed: Vec<&str> = session.results.iter().filter(|r| r.rating == Rating::Again).map(|r| r.id.as_str()).collect();
        let again: Vec<Card> = cards.iter().filter(|c| missed.contains(&c.id())).cloned().collect();
        if again.is_empty() {
            self.study_say("Les cartes de cette séance ne sont plus disponibles.", cx);
        } else {
            self.begin_study(again, true, false, window, cx);
        }
    }

    /// Bilan de la séance en Markdown et nom de fichier proposé.
    pub fn study_report(&self) -> Option<(String, String)> {
        let s = self.projets.study.as_ref()?;
        let title = Project::from_path(&s.project)?.title;
        let lines: Vec<tools::Line> = s
            .session
            .as_ref()?
            .results
            .iter()
            .map(|r| tools::Line { question: &r.question, chapter: &r.chapter, rating: r.rating, ms: r.ms, confidence: r.confidence, due: r.due.as_deref() })
            .collect();
        Some((format!("Bilan de révision — {title}.md"), tools::report(&title, &lines, &s.today)))
    }

    fn export_study_report(&mut self, cx: &mut Context<Self>) {
        let Some((name, text)) = self.study_report() else { return };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Bilan exporté".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub fn end_study(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.study.as_mut() {
            s.session = None;
            s.clock = None;
        }
        cx.notify();
    }

    pub fn reveal_study(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(s) = self.projets.study.as_mut() else { return };
        let typed = s.response.read(cx).text().trim().to_owned();
        if let Some(session) = s.session.as_mut().filter(|x| !x.over() && !x.revealed && !x.quiz) {
            session.answer = typed;
            session.reveal(now);
            cx.notify();
        }
    }

    /// Choisit une proposition du QCM, puis montre la référence.
    pub fn answer_quiz(&mut self, i: usize, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if let Some(session) = self.projets.study.as_mut().and_then(|s| s.session.as_mut()).filter(|x| x.quiz && !x.revealed)
            && let Some(choice) = session.choices.get(i)
        {
            session.answer = choice.0.clone();
            session.reveal(now);
            cx.notify();
        }
    }

    /// Carte suivante, champ de réponse vidé.
    fn next_study_card(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(s) = self.projets.study.as_mut() else { return };
        if let Some(session) = s.session.as_mut().filter(|x| !x.over()) {
            session.index += 1;
            session.prepare(now);
            s.response.update(cx, |e, cx| e.set_text("", cx));
            cx.notify();
        }
    }

    pub fn set_study_response(&mut self, text: &str, confidence: &'static str, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.study.as_mut() {
            s.response.update(cx, |e, cx| e.set_text(text, cx));
            if let Some(session) = s.session.as_mut() {
                session.confidence = confidence;
            }
        }
        cx.notify();
    }

    fn hint_study(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.projets.study.as_mut().and_then(|s| s.session.as_mut())
            && let Some(card) = session.cards.get(session.index)
            && session.hints < card.hints().len()
        {
            session.hints += 1;
            cx.notify();
        }
    }

    pub fn skip_study(&mut self, cx: &mut Context<Self>) {
        if self.projets.study.as_ref().is_some_and(|s| !s.busy) {
            self.next_study_card(cx);
        }
    }

    /// Évalue la carte révélée (`rate`) : échéance et historique écrits dans le paquet.
    pub fn rate_study(&mut self, rating: Rating, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.study.as_ref() else { return };
        let Some(session) = s.session.as_ref() else { return };
        if !session.revealed || s.busy {
            return;
        }
        let Some(card) = session.cards.get(session.index).cloned() else { return };
        let (practice, reverse, today) = (session.practice, session.reverse, s.today.clone());
        let mistake = Some(session.mistake).filter(|m| !m.is_empty());
        let (ms, confidence) = (session.ms, session.confidence);
        let Some(mut deck) = self.study_paquet().map(Rc::unwrap_or_clone) else {
            return self.study_say(BLOCKED, cx);
        };
        let mut result = Result { id: card.id().to_owned(), question: study::face(&card, reverse).question, chapter: card.chapter().to_owned(), rating, due: None, ms, confidence };
        deck.record(&card, &today, rating, mistake);
        if !practice {
            let current = deck.cards.iter().position(|c| c.id() == card.id());
            let same = current.is_some_and(|i| ["kind", "prompt", "answer", "due", "interval"].iter().all(|k| deck.cards[i].0.get(*k) == card.0.get(*k)));
            let Some(i) = current.filter(|_| same) else {
                return self.study_say(study::CARD_CHANGED, cx);
            };
            deck.cards[i] = study::rate(&deck.cards[i], rating, &deck.intervals, &today);
            result.due = Some(deck.cards[i].due().to_owned());
        }
        let advance: crate::actions::AfterOp = Box::new(move |this: &mut Shell, ok, cx| {
            if !ok {
                return;
            }
            if let Some(session) = this.projets.study.as_mut().and_then(|s| s.session.as_mut()) {
                session.results.push(result);
                this.next_study_card(cx);
            }
            cx.notify();
        });
        self.save_deck(&deck, "Évaluation enregistrée", Some(advance), window, cx);
    }

    pub(crate) fn study_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(session) = self.study_session() else { return false };
        if session.over() {
            return false;
        }
        let quiz = session.quiz;
        match (session.revealed, key) {
            (false, k) if quiz && k.parse::<usize>().is_ok_and(|n| (1..=session.choices.len()).contains(&n)) => {
                self.answer_quiz(k.parse::<usize>().unwrap_or(1) - 1, cx);
            }
            (false, "space" | "enter") if !quiz => self.reveal_study(cx),
            (true, "1") => self.rate_study(Rating::Again, window, cx),
            (true, "2" | "space" | "enter") => self.rate_study(Rating::Known, window, cx),
            (true, "3") => self.rate_study(Rating::Easy, window, cx),
            (_, "escape") => self.end_study(cx),
            _ => return false,
        }
        true
    }

    pub(crate) fn render_study(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(project) = self.projets.study.as_ref().and_then(|s| Project::from_path(&s.project)) else {
            return div().into_any_element();
        };
        let loaded = self.study_deck();
        let s = self.projets.study.as_ref().expect("révisions ouvertes");
        let at_home = s.session.is_none() && matches!(s.panel, Panel::Cards);
        let in_session = s.session.is_some();
        let readable = loaded.as_ref().is_some_and(|l| l.deck.is_some());

        let back = button("retour-projet", if at_home { "Revenir au projet" } else { "Revenir aux cartes" }, ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(move |this, _, _, cx| if at_home { this.close_study(cx) } else { this.close_study_panel(cx) }));
        let mut actions = div().flex().flex_wrap().justify_end().gap(space::S2);
        if readable && !in_session {
            actions = actions
                .child(
                    button("preparer-epreuve", "Préparer une épreuve", ButtonKind::Secondary, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.show_study_panel(Panel::Oral(Default::default()), cx))),
                )
                .child(
                    button("nouvelle-carte", "Nouvelle carte", ButtonKind::Primary, cx)
                        .child(icon(Icon::Plus, 16., t.on_accent))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, w, cx| this.new_study_card(w, cx))),
                );
        }
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Révisions", cx)))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(actions);
        let page = div()
            .id("revisions")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back))
            .child(header);
        let Some(Loaded { path, deck: Some(deck), .. }) = loaded else {
            let path = loaded.map(|l| l.path).unwrap_or_default();
            return page
                .child(
                    section("cartes-illisibles", cx)
                        .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Le fichier de cartes est illisible. Ouvre-le en Markdown pour vérifier son contenu.", cx)))
                        .child(div().flex().child(
                            button("ouvrir-fichier", "Ouvrir le fichier", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        )),
                )
                .into_any_element();
        };
        let content = match self.study_session().cloned() {
            Some(session) => self.session_view(&session, &deck, cx).into_any_element(),
            None => match self.study_panel_view(&deck, cx) {
                Some(panel) => panel,
                None => self.library_view(&deck, &path, cx).into_any_element(),
            },
        };
        let sidebar = self.study_sidebar(&deck, cx);
        page.child(div().flex().items_start().gap(space::S4).child(sidebar).child(div().flex_1().min_w(px(0.)).child(content))).into_any_element()
    }

    fn study_sidebar(&self, deck: &Deck, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.study.as_ref().expect("révisions ouvertes");
        let locked = s.session.is_some();
        let mut chapters = div().flex().flex_wrap().gap(space::S1);
        let all = std::iter::once(("", "Tous les chapitres")).chain(deck.chapters().into_iter().map(|c| (c, c)));
        for (i, (key, label)) in all.enumerate() {
            let chosen = s.chapter == key;
            let key = key.to_owned();
            chapters = chapters.child(button(("chapitre", i), label.to_owned(), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(chosen).when(
                !locked,
                |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.study.as_mut() {
                            s.chapter = key.clone();
                        }
                        cx.notify();
                    }))
                },
            ));
        }
        let shown: Vec<&Card> = deck.cards.iter().filter(|c| s.chapter.is_empty() || c.chapter() == s.chapter).collect();
        let due = deck.due_count(&s.today, &s.chapter);
        let can_start = due > 0 && !s.busy && !locked;
        let can_practice = !shown.is_empty() && !s.busy && !locked;
        let start = div()
            .flex()
            .flex_wrap()
            .gap(space::S2)
            .child(
                button("reviser", "Réviser aujourd’hui", if can_start { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                    .when(!can_start, |b| b.opacity(0.5).cursor_default())
                    .when(can_start, |b| b.on_click(cx.listener(|this, _, w, cx| this.start_study(false, w, cx)))),
            )
            .child(
                button("entrainer", "S’entraîner", ButtonKind::Ghost, cx)
                    .when(!can_practice, |b| b.opacity(0.5).cursor_default())
                    .when(can_practice, |b| b.on_click(cx.listener(|this, _, w, cx| this.start_study(true, w, cx)))),
            );
        let mut out = section("preparer-seance", cx)
            .w(px(300.))
            .flex_none()
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Chapitre", cx)))
            .child(chapters)
            .when(!study::due_line(due, shown.len()).is_empty(), |d| d.child(div().text_size(px(15.)).text_color(t.text).child(study::due_line(due, shown.len()))))
            .child(start);
        if locked {
            return out;
        }
        out = out.child(self.study_options(cx));
        let free = !s.busy;
        let qa = shown.iter().filter(|c| !c.is_cloze()).count();
        let quiz = shown.iter().any(|c| !c.is_cloze() && c.choices().len() >= 2);
        let late = shown.iter().any(|c| c.due() < s.today.as_str());
        let any = !deck.cards.is_empty();
        type Go = fn(&mut Shell, &mut Window, &mut Context<Shell>);
        /// Identifiant, nom, disponibilité et effet d’un bouton.
        type Row = (&'static str, &'static str, bool, Go);
        let groups: [(&str, Vec<Row>); 3] = [
            (
                "S’exercer autrement",
                vec![
                    ("qcm", "Lancer un QCM", quiz, |this, w, cx| this.start_quiz(w, cx)),
                    ("paires", "Associer par paires", qa >= 2, |this, _, cx| this.open_pairs(cx)),
                    ("rappel-libre", "Rappel libre", !shown.is_empty(), |this, w, cx| this.open_recall(w, cx)),
                ],
            ),
            (
                "Suivre mes révisions",
                vec![
                    ("progres", "Voir mes progrès", any, |this, _, cx| this.show_study_panel(Panel::Progress, cx)),
                    ("examen", "Planifier un examen", any, |this, w, cx| this.open_study_form("exam", None, None, w, cx)),
                    ("retard", "Répartir le retard", late, |this, w, cx| this.open_study_form("catch-up", None, None, w, cx)),
                    ("intervalles", "Intervalles", true, |this, w, cx| this.open_study_form("intervals", None, None, w, cx)),
                ],
            ),
            (
                "Ajouter des cartes",
                vec![
                    ("importer-cartes", "Importer des cartes", true, |this, w, cx| this.open_study_form("import", None, None, w, cx)),
                    ("cartes-image", "Cartes à image masquée", true, |this, w, cx| this.pick_study_file("mask", w, cx)),
                    ("carte-audio", "Carte audio", true, |this, w, cx| this.pick_study_file("audio", w, cx)),
                ],
            ),
        ];
        for (title, rows) in groups {
            let mut group = div().flex().flex_col().child(div().pb(space::S1).text_size(px(13.)).text_color(t.text_secondary).child(title));
            for (id, label, ready, go) in rows {
                let ready = ready && free;
                let hover = t.raised;
                group = group.child(
                    div()
                        .id(id)
                        .role(Role::Button)
                        .aria_label(label)
                        .h(px(32.))
                        .mx(px(-8.))
                        .px(space::S2)
                        .rounded(radius::ROW)
                        .flex()
                        .items_center()
                        .text_size(px(14.))
                        .text_color(if ready { t.text } else { t.text_muted })
                        .child(label)
                        .when(!ready, |d| d.opacity(0.6))
                        .when(ready, |d| {
                            d.tab_index(0)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .focus_visible(|s| s.border_1().border_color(t.accent))
                                .on_click(cx.listener(move |this, _, w, cx| go(this, w, cx)))
                        }),
                );
            }
            out = out.child(div().h(px(1.)).bg(t.hairline)).child(group);
        }
        out
    }

    fn study_options(&self, cx: &mut Context<Self>) -> gpui::Div {
        let t = cx.theme().clone();
        let s = self.projets.study.as_ref().expect("révisions ouvertes");
        let check = |id: &'static str, label: &'static str, on: bool, cx: &mut Context<Self>, flip: fn(&mut StudyState)| {
            div()
                .id(id)
                .role(Role::CheckBox)
                .aria_label(label)
                .aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
                .tab_index(0)
                .h(px(32.))
                .flex()
                .items_center()
                .gap(space::S2)
                .cursor_pointer()
                .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent } else { t.text_muted }))
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.projets.study.as_mut() {
                        flip(s);
                    }
                    cx.notify();
                }))
        };
        let step = |id: &'static str, sign: &'static str, name: &'static str, by: i32, cx: &mut Context<Self>| {
            button(id, sign, ButtonKind::Ghost, cx).aria_label(name).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.projets.study.as_mut() {
                    s.minutes = s.minutes.saturating_add_signed(by).min(180);
                }
                cx.notify();
            }))
        };
        let length = if s.minutes == 0 { "Sans limite".to_owned() } else { format!("{} min", s.minutes) };
        div()
            .flex()
            .flex_col()
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Options de séance", cx)))
            .child(
                div()
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .child(div().flex_1().text_size(px(14.)).text_color(t.text_secondary).child(tr("Durée", cx)))
                    .child(step("duree-moins", "−", "Cinq minutes de moins", -5, cx))
                    .child(div().w(px(80.)).flex().justify_center().child(meta(length, cx)))
                    .child(step("duree-plus", "+", "Cinq minutes de plus", 5, cx)),
            )
            .child(check("inverser", "Inverser les questions-réponses", s.reverse, cx, |s| s.reverse = !s.reverse))
            .child(check("melanger", "Mélanger les cartes", s.shuffle, cx, |s| s.shuffle = !s.shuffle))
            .child(check("alterner", "Alterner les chapitres", s.alternate, cx, |s| s.alternate = !s.alternate))
    }

    fn library_view(&self, deck: &Deck, _path: &str, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.study.as_ref().expect("révisions ouvertes");
        let mut list = section("cartes", cx).child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Cartes", cx)));
        if deck.cards.is_empty() {
            return list.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Crée une première carte pour commencer", cx)));
        }
        let hover = t.raised;
        for (i, card) in deck.cards.iter().filter(|c| s.chapter.is_empty() || c.chapter() == s.chapter).enumerate() {
            let id = card.id().to_owned();
            let when = if card.due() <= s.today.as_str() { "À revoir".to_owned() } else { crate::projets::due_label(card.due()) };
            list = list.child(
                div()
                    .id(("carte", i))
                    .role(Role::Button)
                    .aria_label(format!("Modifier la carte {}", study::face(card, false).question))
                    .tab_index(0)
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.border_1().border_color(t.accent))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(15.)).text_color(t.text).child(study::face(card, false).question))
                    .child(meta(format!("{} · {}", card.chapter(), when), cx))
                    .on_click(cx.listener(move |this, _, w, cx| this.edit_study_card(&id, w, cx))),
            );
        }
        list
    }

    fn session_view(&self, session: &Session, deck: &Deck, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.study.as_ref().expect("révisions ouvertes");
        let focus = s.focus.clone();
        let base = section("seance", cx).track_focus(&focus).on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
            // Pendant la saisie d’une réponse, seule la touche Échap commande la séance.
            let typing = this.projets.study.as_ref().is_some_and(|s| s.response.focus_handle(cx).is_focused(w));
            if (!typing || e.keystroke.key == "escape") && this.study_key(&e.keystroke.key, w, cx) {
                cx.stop_propagation();
            }
        }));
        if session.over() {
            return self.session_summary(base, session, cx);
        }
        let card = &session.cards[session.index];
        let f = study::face(card, session.reverse);
        let mode = if session.quiz {
            " · QCM"
        } else if session.practice {
            " · Entraînement"
        } else {
            ""
        };
        let top = format!("{} sur {} · {}{mode}", session.index + 1, session.cards.len(), card.chapter());
        let left = session.left(cx.background_executor().now()).map(|n| tools::clock(n as u32));
        let mut view = base
            .child(
                div().flex().items_center().justify_between().gap(space::S2).child(meta(top, cx)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::S1)
                        .children(left.map(|l| div().id("temps-restant").aria_label(format!("Temps restant {l}")).px(space::S2).child(meta(l, cx).text_color(t.text))))
                        .child(button("passer-carte", "Passer la carte", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.skip_study(cx))))
                        .child(button("quitter-seance", "Quitter la séance", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.end_study(cx)))),
                ),
            )
            .child(div().font_family(font::DISPLAY).text_size(px(26.)).line_height(px(34.)).text_color(t.text).child(f.question.clone()));
        view = view.children(self.card_media_view(card, deck, session.reverse, session.revealed, cx));
        if !card.context().is_empty() {
            view = view.child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("Exemple · {}", card.context())));
        }
        if !session.revealed {
            return if session.quiz { self.quiz_view(view, session, cx) } else { self.answer_view(view, session, card, cx) };
        }
        let mut reference = div()
            .p(space::S4)
            .rounded(radius::CONTROL)
            .bg(t.raised)
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Réponse de référence", cx)))
            .child(div().text_size(px(17.)).text_color(t.text).child(f.solution));
        if !session.answer.is_empty() {
            let same = study::same_answer(&session.answer, &f.comparison);
            reference = reference
                .child(div().pt(space::S2).text_size(px(13.)).text_color(t.text_secondary).child(tr("Ta réponse", cx)))
                .child(div().text_size(px(15.)).text_color(t.text).child(session.answer.clone()))
                .child(div().flex().items_center().gap(space::S2).children(same.then(|| icon(Icon::Check, 16., t.positive))).child(
                    div().text_size(px(13.)).text_color(if same { t.positive } else { t.text_secondary }).child(if same {
                        "Correspond à la référence"
                    } else {
                        "Compare avec la réponse de référence"
                    }),
                ));
        }
        view = view.child(reference);
        if session.quiz {
            let mut why = div().flex().flex_col().gap(space::S2);
            for (label, reason, right) in &session.choices {
                let reason = match (reason.as_str(), right) {
                    ("", true) => "Bonne réponse",
                    ("", false) => "À comparer à la réponse de référence",
                    (r, _) => r.trim_end_matches('.'),
                };
                why = why.child(
                    div().flex().items_start().gap(space::S2).child(div().w(px(16.)).pt(px(2.)).flex_none().children(right.then(|| icon(Icon::Check, 16., t.positive)))).child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w(px(0.))
                            .child(div().text_size(px(14.)).text_color(t.text).child(label.clone()))
                            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(reason.to_owned())),
                    ),
                );
            }
            view = view.child(why);
        }
        view = view.child(self.session_chips("Si j’ai fait une erreur", "erreur", &MISTAKES, session.mistake, cx, |s, k| s.mistake = k));
        let mut ratings = div().flex().gap(space::S3);
        for (i, r) in RATINGS.into_iter().enumerate() {
            let days = study::next_interval(card, r, &deck.intervals);
            let disabled = s.busy;
            ratings = ratings.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::S1)
                    .child(
                        button(("evaluer", i), r.label(), if r == Rating::Known { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                            .when(disabled, |b| b.opacity(0.5).cursor_default())
                            .when(!disabled, |b| b.on_click(cx.listener(move |this, _, w, cx| this.rate_study(r, w, cx)))),
                    )
                    .when(!session.practice, |d| d.child(meta(format!("{days} j"), cx))),
            );
        }
        view.child(ratings)
    }

    /// Pastilles facultatives d’une séance ; un second clic retire le choix.
    fn session_chips(
        &self,
        title: &'static str,
        id: &'static str,
        list: &'static [(&'static str, &'static str)],
        chosen: &'static str,
        cx: &mut Context<Self>,
        set: fn(&mut Session, &'static str),
    ) -> gpui::Div {
        let t = cx.theme().clone();
        let mut row = div().flex().items_center().flex_wrap().gap(space::S1).child(div().pr(space::S2).text_size(px(13.)).text_color(t.text_secondary).child(title));
        for (i, (key, label)) in list.iter().enumerate() {
            let on = *key == chosen;
            row = row.child(button((id, i), *label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(on).on_click(cx.listener(
                move |this, _, w, cx| {
                    if let Some(s) = this.projets.study.as_mut() {
                        if let Some(x) = s.session.as_mut() {
                            set(x, if on { "" } else { key });
                        }
                        window_focus(&s.focus, w, cx);
                    }
                    cx.notify();
                },
            )));
        }
        row
    }

    fn quiz_view(&self, view: gpui::Stateful<gpui::Div>, session: &Session, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let mut list = div().flex().flex_col().gap(space::S2);
        for (i, (label, ..)) in session.choices.iter().enumerate() {
            let hover = t.raised_hover;
            list = list.child(
                div()
                    .id(("proposition", i))
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .tab_index(0)
                    .min_h(px(44.))
                    .px(space::S4)
                    .py(space::S2)
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.hairline)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.border_color(t.accent))
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .child(meta(format!("{}", i + 1), cx))
                    .child(div().flex_1().min_w(px(0.)).text_size(px(15.)).text_color(t.text).child(label.clone()))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.answer_quiz(i, cx);
                        if let Some(s) = this.projets.study.as_ref() {
                            window_focus(&s.focus, w, cx);
                        }
                    })),
            );
        }
        view.child(list).child(meta(format!("Touches 1 à {} pour choisir", session.choices.len()), cx))
    }

    fn answer_view(&self, mut view: gpui::Stateful<gpui::Div>, session: &Session, card: &Card, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.study.as_ref().expect("révisions ouvertes");
        let hints = card.hints();
        for (i, h) in hints.iter().take(session.hints).enumerate() {
            view = view.child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("Indice {} · {h}", i + 1)));
        }
        view = view.child(field("Ta réponse (facultative)", s.response.clone(), cx));
        if study::cloze_parts(card.prompt()).iter().filter(|p| p.1).count() > 1 && card.is_cloze() {
            view = view.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Sépare les mots dans l’ordre avec un point-virgule", cx)));
        }
        let mut row = div().flex().gap(space::S2);
        if session.hints < hints.len() {
            row = row.child(button("voir-indice", "Voir un indice", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.hint_study(cx))));
        }
        row = row.child(button("voir-reponse", "Voir la réponse", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| {
            this.reveal_study(cx);
            if let Some(s) = this.projets.study.as_ref() {
                window_focus(&s.focus, w, cx);
            }
        })));
        view.child(self.session_chips("Confiance", "confiance", &CONFIDENCE, session.confidence, cx, |s, k| s.confidence = k))
            .child(row)
            .child(meta("Espace pour voir la réponse, puis 1, 2 ou 3 pour évaluer", cx))
    }

    fn session_summary(&self, base: gpui::Stateful<gpui::Div>, session: &Session, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let kept = session.results.iter().filter(|r| r.rating != Rating::Again).count();
        let missed = session.results.len() - kept;
        let n = session.results.len();
        let summary = format!("{n} {} · {kept} {} · {missed} à revoir", if n > 1 { "cartes évaluées" } else { "carte évaluée" }, if kept > 1 { "retenues" } else { "retenue" });
        let mut list = div().flex().flex_col().gap(space::S2);
        for r in &session.results {
            let mut line = format!("{} · {} · {} s", r.chapter, r.rating.label(), (r.ms + 500) / 1000);
            if let Some((_, c)) = CONFIDENCE.iter().find(|c| c.0 == r.confidence) {
                line += &format!(" · Confiance : {}", c.to_lowercase());
            }
            if let Some(d) = &r.due {
                line += &format!(" · Rappel {}", crate::projets::due_label(d));
            }
            list = list.child(div().flex().flex_col().child(div().text_size(px(15.)).text_color(t.text).child(r.question.clone())).child(meta(line, cx)));
        }
        let mut actions = div().flex().flex_wrap().gap(space::S2);
        if missed > 0 {
            actions = actions.child(button("reprendre-erreurs", "Reprendre les erreurs", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.retry_study(w, cx))));
        }
        actions = actions.child(button("revenir-cartes", "Revenir aux cartes", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.end_study(cx))));
        if n > 0 {
            actions = actions.child(
                button("exporter-bilan", "Exporter le bilan", ButtonKind::Ghost, cx)
                    .child(icon(Icon::Download, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.export_study_report(cx))),
            );
        }
        base.child(div().font_family(font::DISPLAY).text_size(px(26.)).text_color(t.text).child(tr("Bilan de séance", cx)))
            .child(div().text_size(px(14.)).text_color(t.text_secondary).child(summary))
            .child(list)
            .child(actions)
    }

    /// Schéma masqué ou bouton d’écoute de la carte (`nr`).
    fn card_media_view(&self, card: &Card, deck: &Deck, reverse: bool, revealed: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.theme().clone();
        let (media, data) = deck.card_media(card)?;
        match media {
            Media::Audio { .. } => {
                if reverse && !revealed {
                    return None;
                }
                let data = data.to_owned();
                Some(
                    div()
                        .flex()
                        .child(
                            button("ecouter-carte", "Écouter la prononciation", ButtonKind::Secondary, cx)
                                .child(icon(Icon::Play, 16., t.text))
                                .flex_row_reverse()
                                .on_click(cx.listener(move |this, _, _, cx| this.play_card_audio(&data, cx))),
                        )
                        .into_any_element(),
                )
            }
            Media::Mask { asset, region } => {
                let image = self.study_image(&asset, data)?;
                Some(masked_image(image, (!revealed).then_some(region), 640., 420., cx).into_any_element())
            }
        }
    }

    /// Image d’une carte prête à peindre, décodée une seule fois.
    pub(crate) fn study_image(&self, asset: &str, data: &str) -> Option<Arc<RenderImage>> {
        let s = self.projets.study.as_ref()?;
        s.images.borrow_mut().entry(asset.to_owned()).or_insert_with(|| crate::mise_en_page::render_image(data, 1.)).clone()
    }
}

fn window_focus(focus: &FocusHandle, window: &mut Window, cx: &mut Context<Shell>) {
    window.focus(focus, cx);
}

/// Schéma à sa taille (au plus `w` × `h`), avec la zone cachée s’il y en a une.
pub(crate) fn masked_image(image: Arc<RenderImage>, region: Option<[f64; 4]>, w: f32, h: f32, cx: &Context<Shell>) -> gpui::Div {
    let t = cx.theme();
    let size = image.size(0);
    let (iw, ih) = (size.width.0 as f32, size.height.0 as f32);
    let k = (w / iw).min(h / ih);
    let mut out = div().relative().w(px(iw * k)).h(px(ih * k)).rounded(radius::CONTROL).overflow_hidden().child(img(image).size_full());
    if let Some([x, y, rw, rh]) = region {
        let at = |v: f64| relative(v as f32 / 100.);
        out = out.child(div().absolute().left(at(x)).top(at(y)).w(at(rw)).h(at(rh)).rounded(px(4.)).bg(t.raised).border_2().border_color(t.accent));
    }
    out
}

pub(crate) fn section(id: &'static str, cx: &Context<Shell>) -> gpui::Stateful<gpui::Div> {
    let t = cx.theme();
    div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
}
