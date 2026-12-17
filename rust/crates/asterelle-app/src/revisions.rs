//! « Cartes de révision » d’un projet de cours (vue `study` de la 0.8.2) : paquet de cartes,
//! séance du jour ou entraînement, réponse révélée puis évaluée, bilan de séance.

use asterelle_studios::projects::Project;
use asterelle_studios::study::{self, Card, CardForm, Deck, RATINGS, Rating};
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role, StatefulInteractiveElement, Styled,
    Window, div, px,
};

use crate::actions::Op;
use crate::forms::Kind;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Carte évaluée pendant une séance.
#[derive(Clone, Debug, PartialEq)]
pub struct Result {
    pub id: String,
    pub question: String,
    pub chapter: String,
    pub rating: Rating,
    pub due: Option<String>,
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
}

pub(crate) struct StudyState {
    pub project: String,
    pub chapter: String,
    pub session: Option<Session>,
    pub reverse: bool,
    pub alternate: bool,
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
    deck: Option<Deck>,
}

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
            Some(n) => Loaded { path, exists: true, text: n.text.clone(), deck: Deck::parse(&n.text) },
            None => Loaded { path, exists: false, text: study::EMPTY_TEXT.to_owned(), deck: Some(Deck::default()) },
        })
    }

    /// Le paquet tel que le montre l’écran (pour les tests).
    pub fn study_cards(&self) -> Vec<Card> {
        self.study_deck().and_then(|l| l.deck).map(|d| d.cards).unwrap_or_default()
    }

    pub fn study_session(&self) -> Option<&Session> {
        self.projets.study.as_ref()?.session.as_ref()
    }

    /// Écrit le paquet ; `then` reçoit la réussite une fois l’écriture finie.
    fn save_deck(&mut self, deck: &Deck, done: &'static str, then: Option<crate::actions::AfterOp>, window: &mut Window, cx: &mut Context<Self>) {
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
        let refuse = |this: &mut Self, text: &'static str, cx: &mut Context<Self>| {
            this.notice = Some(Notice { text: text.into(), problem: true });
            cx.notify();
        };
        if self.projets.study.as_ref().is_some_and(|s| s.busy) {
            return;
        }
        let Some(loaded) = self.study_deck() else { return };
        let Some(mut deck) = loaded.deck else {
            return refuse(self, "Résous le conflit dans le fichier de cartes avant de le modifier.", cx);
        };
        let input = match form.validate() {
            Ok(i) => i,
            Err(e) => return refuse(self, e, cx),
        };
        let today = self.projets.study.as_ref().map(|s| s.today.clone()).unwrap_or_else(today_iso);
        match id {
            Some(id) => {
                let Some(i) = deck.cards.iter().position(|c| c.id() == id) else {
                    return refuse(self, study::CARD_GONE, cx);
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
        let Some(s) = self.projets.study.as_mut() else { return };
        let queue: Vec<Card> = study::queue(&cards, &s.today, &s.chapter, practice, s.alternate).into_iter().cloned().collect();
        if queue.is_empty() {
            return;
        }
        s.session = Some(Session { cards: queue, index: 0, results: Vec::new(), practice, reverse: s.reverse, revealed: false, hints: 0 });
        window.focus(&s.focus, cx);
        cx.notify();
    }

    fn retry_study(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cards = self.study_cards();
        let Some(s) = self.projets.study.as_mut() else { return };
        let Some(session) = s.session.as_ref() else { return };
        let missed: Vec<&str> = session.results.iter().filter(|r| r.rating == Rating::Again).map(|r| r.id.as_str()).collect();
        let again: Vec<Card> = cards.iter().filter(|c| missed.contains(&c.id())).cloned().collect();
        if again.is_empty() {
            self.notice = Some(Notice { text: "Les cartes de cette séance ne sont plus disponibles.".into(), problem: true });
        } else {
            s.session = Some(Session { cards: again, index: 0, results: Vec::new(), practice: true, reverse: s.reverse, revealed: false, hints: 0 });
            window.focus(&s.focus, cx);
        }
        cx.notify();
    }

    pub fn end_study(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.study.as_mut() {
            s.session = None;
        }
        cx.notify();
    }

    pub fn reveal_study(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.projets.study.as_mut().and_then(|s| s.session.as_mut())
            && session.index < session.cards.len()
        {
            session.revealed = true;
            cx.notify();
        }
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
        if let Some(session) = self.projets.study.as_mut().and_then(|s| s.session.as_mut())
            && session.index < session.cards.len()
        {
            session.index += 1;
            session.revealed = false;
            session.hints = 0;
            cx.notify();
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
        let Some(Loaded { deck: Some(mut deck), .. }) = self.study_deck() else {
            self.notice = Some(Notice { text: "Résous le conflit dans le fichier de cartes avant de le modifier.".into(), problem: true });
            cx.notify();
            return;
        };
        let mut result = Result {
            id: card.id().to_owned(),
            question: study::face(&card, reverse).question,
            chapter: card.chapter().to_owned(),
            rating,
            due: None,
        };
        deck.record(&card, &today, rating, None);
        if !practice {
            let current = deck.cards.iter().position(|c| c.id() == card.id());
            let same = current.is_some_and(|i| ["kind", "prompt", "answer", "due", "interval"].iter().all(|k| deck.cards[i].0.get(*k) == card.0.get(*k)));
            let Some(i) = current.filter(|_| same) else {
                self.notice = Some(Notice { text: study::CARD_CHANGED.into(), problem: true });
                cx.notify();
                return;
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
                session.index += 1;
                session.revealed = false;
                session.hints = 0;
            }
            cx.notify();
        });
        self.save_deck(&deck, "Évaluation enregistrée", Some(advance), window, cx);
    }

    fn study_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(session) = self.study_session() else { return false };
        if session.index >= session.cards.len() {
            return false;
        }
        match (session.revealed, key) {
            (false, "space" | "enter") => self.reveal_study(cx),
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
        let in_session = s.session.is_some();
        let readable = loaded.as_ref().is_some_and(|l| l.deck.is_some());

        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .on_click(cx.listener(|this, _, _, cx| this.close_study(cx)));
        let mut actions = div().flex().gap(space::S2);
        if readable && !in_session {
            actions = actions.child(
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
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child("Révisions"))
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
                        .child(div().text_size(px(14.)).text_color(t.text_secondary).child("Le fichier de cartes est illisible. Ouvre-le en Markdown pour vérifier son contenu."))
                        .child(div().flex().child(
                            button("ouvrir-fichier", "Ouvrir le fichier", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        )),
                )
                .into_any_element();
        };
        let content = match self.study_session().cloned() {
            Some(session) => self.session_view(&session, &deck, cx).into_any_element(),
            None => self.library_view(&deck, &path, cx).into_any_element(),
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
            chapters = chapters.child(
                button(("chapitre", i), label.to_owned(), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(chosen)
                    .when(!locked, |b| {
                        b.on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(s) = this.projets.study.as_mut() {
                                s.chapter = key.clone();
                            }
                            cx.notify();
                        }))
                    }),
            );
        }
        let due = deck.due_count(&s.today, &s.chapter);
        let shown = deck.cards.iter().filter(|c| s.chapter.is_empty() || c.chapter() == s.chapter).count();
        let can_start = due > 0 && !s.busy && !locked;
        let mut start = div().flex().flex_wrap().gap(space::S2).child(
            button("reviser", "Réviser aujourd’hui", if can_start { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                .when(!can_start, |b| b.opacity(0.5).cursor_default())
                .when(can_start, |b| b.on_click(cx.listener(|this, _, w, cx| this.start_study(false, w, cx)))),
        );
        let can_practice = shown > 0 && !s.busy && !locked;
        start = start.child(
            button("entrainer", "S’entraîner", ButtonKind::Ghost, cx)
                .when(!can_practice, |b| b.opacity(0.5).cursor_default())
                .when(can_practice, |b| b.on_click(cx.listener(|this, _, w, cx| this.start_study(true, w, cx)))),
        );
        let option = |id: &'static str, label: &'static str, on: bool, cx: &mut Context<Self>, flip: fn(&mut StudyState)| {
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
        section("preparer-seance", cx)
            .w(px(300.))
            .flex_none()
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Chapitre"))
            .child(chapters)
            .when(!study::due_line(due, shown).is_empty(), |d| d.child(div().text_size(px(15.)).text_color(t.text).child(study::due_line(due, shown))))
            .child(start)
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Options de séance"))
            .child(option("inverser", "Inverser les questions-réponses", s.reverse, cx, |s| s.reverse = !s.reverse))
            .child(option("alterner", "Alterner les chapitres", s.alternate, cx, |s| s.alternate = !s.alternate))
    }

    fn library_view(&self, deck: &Deck, _path: &str, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.study.as_ref().expect("révisions ouvertes");
        let mut list = section("cartes", cx).child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child("Cartes"));
        if deck.cards.is_empty() {
            return list.child(div().text_size(px(14.)).text_color(t.text_muted).child("Crée une première carte pour commencer."));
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
            if this.study_key(&e.keystroke.key, w, cx) {
                cx.stop_propagation();
            }
        }));
        if session.index >= session.cards.len() {
            let kept = session.results.iter().filter(|r| r.rating != Rating::Again).count();
            let missed = session.results.len() - kept;
            let n = session.results.len();
            let summary = format!(
                "{n} {} · {kept} {} · {missed} à revoir",
                if n > 1 { "cartes évaluées" } else { "carte évaluée" },
                if kept > 1 { "retenues" } else { "retenue" }
            );
            let mut list = div().flex().flex_col().gap(space::S2);
            for r in &session.results {
                let due = r.due.as_deref().map(|d| format!(" · Rappel {}", crate::projets::due_label(d))).unwrap_or_default();
                list = list.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(15.)).text_color(t.text).child(r.question.clone()))
                        .child(meta(format!("{} · {}{due}", r.chapter, r.rating.label()), cx)),
                );
            }
            let mut actions = div().flex().gap(space::S2);
            if missed > 0 {
                actions = actions.child(button("reprendre-erreurs", "Reprendre les erreurs", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.retry_study(w, cx))));
            }
            actions = actions.child(button("revenir-cartes", "Revenir aux cartes", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.end_study(cx))));
            return base
                .child(div().font_family(font::DISPLAY).text_size(px(26.)).text_color(t.text).child("Bilan de séance"))
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(summary))
                .child(list)
                .child(actions);
        }
        let card = &session.cards[session.index];
        let f = study::face(card, session.reverse);
        let top = format!("{} sur {} · {}{}", session.index + 1, session.cards.len(), card.chapter(), if session.practice { " · Entraînement" } else { "" });
        let mut view = base
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S2)
                    .child(meta(top, cx))
                    .child(
                        div()
                            .flex()
                            .gap(space::S1)
                            .child(button("passer-carte", "Passer la carte", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.skip_study(cx))))
                            .child(button("quitter-seance", "Quitter la séance", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.end_study(cx)))),
                    ),
            )
            .child(div().font_family(font::DISPLAY).text_size(px(26.)).line_height(px(34.)).text_color(t.text).child(f.question.clone()));
        if !card.context().is_empty() {
            view = view.child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("Exemple · {}", card.context())));
        }
        if !session.revealed {
            let hints = card.hints();
            for (i, h) in hints.iter().take(session.hints).enumerate() {
                view = view.child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("Indice {} · {h}", i + 1)));
            }
            let mut row = div().flex().gap(space::S2);
            if session.hints < hints.len() {
                row = row.child(button("voir-indice", "Voir un indice", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.hint_study(cx))));
            }
            row = row.child(button("voir-reponse", "Voir la réponse", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.reveal_study(cx))));
            return view.child(row).child(meta("Espace pour voir la réponse, puis 1, 2 ou 3 pour évaluer", cx));
        }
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
        view.child(
            div()
                .p(space::S4)
                .rounded(radius::CONTROL)
                .bg(t.raised)
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Réponse de référence"))
                .child(div().text_size(px(17.)).text_color(t.text).child(f.solution)),
        )
        .child(ratings)
    }
}

fn section(id: &'static str, cx: &Context<Shell>) -> gpui::Stateful<gpui::Div> {
    let t = cx.theme();
    div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
}
