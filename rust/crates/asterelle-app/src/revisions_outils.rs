//! Écrans des révisions à côté des cartes : progrès, planning avant l’examen, rappel libre,
//! paires, préparation d’une épreuve (oral, jury, temps par exercice) et schéma à masquer.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use asterelle_studios::study::{self, Card, Deck};
use asterelle_studios::study_tools::{self as tools, MAX_ZONES};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, icon_button, meta};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Bounds, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement,
    PathPromptOptions, Pixels, Point, RenderImage, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Window, canvas, div, px, relative,
};

use crate::Shell;
use crate::revisions::{masked_image, section};
use crate::revisions_fiches::{Next, Outcome};

const DAYS: usize = 35;
const RECALLED: usize = 40;

/// Rubriques de « Préparer une épreuve » (`Kn`, `qn`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Parts,
    Questions,
    Exercises,
}

impl Tab {
    const ALL: [(Tab, &'static str, &'static str, &'static str); 3] = [
        (Tab::Parts, "Simulation d’oral", "Ajouter un passage", "parts"),
        (Tab::Questions, "Questions du jury", "Préparer une question", "questions"),
        (Tab::Exercises, "Temps par exercice", "Ajouter un exercice", "exercises"),
    ];
}

/// Association par paires : question active, réponses mélangées, choix de chaque question.
pub struct Pairs {
    pub cards: Vec<Card>,
    pub order: Vec<usize>,
    pub picks: Vec<Option<usize>>,
    pub at: usize,
    pub checked: bool,
}

/// Chronomètre d’un passage d’oral.
pub struct Rehearsal {
    pub index: usize,
    pub spent: Duration,
    pub since: Option<Instant>,
    pub note: Entity<TextEditor>,
}

impl Rehearsal {
    pub fn elapsed(&self, now: Instant) -> Duration {
        self.spent + self.since.map_or(Duration::ZERO, |s| now.duration_since(s))
    }
}

/// Cartes à image masquée en préparation.
pub struct Mask {
    pub name: String,
    pub data: String,
    pub image: Arc<RenderImage>,
    pub zones: Vec<(String, [f64; 4])>,
    pub chapter: Entity<TextEditor>,
    pub prompt: Entity<TextEditor>,
    pub answer: Entity<TextEditor>,
    /// Gauche, haut, largeur, hauteur, en pourcentages.
    pub axes: [Entity<TextEditor>; 4],
    drag: Option<(f64, f64)>,
    frame: Rc<Cell<Option<Bounds<Pixels>>>>,
    error: Option<SharedString>,
    _watch: Vec<Subscription>,
}

impl Mask {
    pub fn region(&self, cx: &gpui::App) -> Option<[f64; 4]> {
        let mut out = [0.; 4];
        for (o, e) in out.iter_mut().zip(&self.axes) {
            *o = e.read(cx).text().trim().replace(',', ".").parse().ok()?;
        }
        tools::region(out)
    }

    /// Position du pointeur sur le schéma, en pourcentages bornés.
    fn at(&self, p: Point<Pixels>) -> Option<(f64, f64)> {
        let b = self.frame.get()?;
        let part = |v: Pixels, from: Pixels, len: Pixels| (f64::from(f32::from(v - from) / f32::from(len)) * 100.).clamp(0., 100.);
        Some((part(p.x, b.origin.x, b.size.width), part(p.y, b.origin.y, b.size.height)))
    }
}

/// Ce que montre la colonne principale hors séance.
#[derive(Default)]
pub enum Panel {
    #[default]
    Cards,
    Progress,
    Schedule,
    Recall {
        text: Entity<TextEditor>,
        shown: bool,
    },
    Pairs(Pairs),
    Oral(Tab),
    Rehearsal(Rehearsal),
    Mask(Box<Mask>),
}

impl Panel {
    pub fn running(&self) -> bool {
        matches!(self, Panel::Rehearsal(r) if r.since.is_some())
    }
}

fn title(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().font_family(font::DISPLAY).text_size(px(26.)).line_height(px(34.)).text_color(t.text).child(text.into())
}

fn quiet(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(14.)).text_color(t.text_secondary).child(text.into())
}

/// Barre fine : part remplie, sur fond relevé.
fn meter(part: f32, over: bool, t: &Theme) -> Div {
    div().h(px(4.)).rounded(px(2.)).bg(t.raised).child(div().h_full().rounded(px(2.)).w(relative(part.clamp(0., 1.))).bg(if over { t.negative } else { t.accent }))
}

impl Shell {
    pub(crate) fn show_study_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.study.as_mut() {
            s.panel = panel;
            s.clock = None;
        }
        cx.notify();
    }

    /// Ouvre un écran par son nom, pour les tests et les captures.
    pub fn open_study_panel(&mut self, name: &str, cx: &mut Context<Self>) {
        let panel = match name {
            "progress" => Panel::Progress,
            "schedule" => Panel::Schedule,
            "parts" => Panel::Oral(Tab::Parts),
            "questions" => Panel::Oral(Tab::Questions),
            "exercises" => Panel::Oral(Tab::Exercises),
            _ => Panel::Cards,
        };
        self.show_study_panel(panel, cx);
    }

    /// Ferme la séance ou l’écran ouvert ; un chronomètre revient à l’épreuve.
    pub(crate) fn close_study_panel(&mut self, cx: &mut Context<Self>) {
        self.end_study(cx);
        let back = match self.projets.study.as_ref().map(|s| &s.panel) {
            Some(Panel::Rehearsal(_)) => Panel::Oral(Tab::Parts),
            _ => Panel::Cards,
        };
        self.show_study_panel(back, cx);
    }

    pub fn study_panel(&self) -> Option<&Panel> {
        self.projets.study.as_ref().map(|s| &s.panel)
    }

    // Rappel libre et paires.

    pub fn open_recall(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.new(|cx| TextEditor::new("", cx).placeholder("Notions, formules, exemples…"));
        window.focus(&gpui::Focusable::focus_handle(text.read(cx), cx), cx);
        self.show_study_panel(Panel::Recall { text, shown: false }, cx);
    }

    pub fn show_recall_cards(&mut self, cx: &mut Context<Self>) {
        if let Some(Panel::Recall { shown, .. }) = self.projets.study.as_mut().map(|s| &mut s.panel) {
            *shown = !*shown;
        }
        cx.notify();
    }

    pub fn open_pairs(&mut self, cx: &mut Context<Self>) {
        let chapter = self.projets.study.as_ref().map(|s| s.chapter.clone()).unwrap_or_default();
        match tools::pairs(&self.study_cards(), &chapter, &mut tools::random) {
            Ok(cards) => {
                let mut order: Vec<usize> = (0..cards.len()).collect();
                tools::shuffle(&mut order, &mut tools::random);
                let picks = vec![None; cards.len()];
                self.show_study_panel(Panel::Pairs(Pairs { cards, order, picks, at: 0, checked: false }), cx);
            }
            Err(e) => self.study_say(e, cx),
        }
    }

    /// Relie la question active à une réponse, puis passe à la prochaine question libre.
    pub fn pick_pair(&mut self, answer: usize, cx: &mut Context<Self>) {
        if let Some(Panel::Pairs(p)) = self.projets.study.as_mut().map(|s| &mut s.panel) {
            p.checked = false;
            for x in &mut p.picks {
                if *x == Some(answer) {
                    *x = None;
                }
            }
            p.picks[p.at] = Some(answer);
            let n = p.picks.len();
            p.at = (1..n).map(|k| (p.at + k) % n).find(|i| p.picks[*i].is_none()).unwrap_or(p.at);
        }
        cx.notify();
    }

    pub fn check_pairs(&mut self, cx: &mut Context<Self>) {
        if let Some(Panel::Pairs(p)) = self.projets.study.as_mut().map(|s| &mut s.panel) {
            p.checked = true;
        }
        cx.notify();
    }

    // Fichiers joints.

    /// Demande un schéma ou une prononciation, puis ouvre l’écran qui en fait des cartes.
    pub(crate) fn pick_study_file(&mut self, op: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = if op == "mask" { "Choisir un schéma" } else { "Choisir une prononciation" };
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(prompt.into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| this.load_study_file(op, &path, window, cx));
        })
        .detach();
    }

    pub fn load_study_file(&mut self, op: &'static str, path: &std::path::Path, window: &mut Window, cx: &mut Context<Self>) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // Les fichiers trop lourds sont refusés avant d’être lus.
        let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= 12_000_000);
        let bytes = if small { std::fs::read(path).unwrap_or_default() } else { Vec::new() };
        if op == "audio" {
            match tools::prepare_audio(&name, &bytes) {
                Ok(data) => self.open_study_form("audio", None, Some((name, data)), window, cx),
                Err(e) => self.study_say(e, cx),
            }
            return;
        }
        let made = tools::prepare_image(&bytes).and_then(|data| crate::mise_en_page::render_image(&data, 1.).map(|i| (data, i)).ok_or("L’image est illisible."));
        let (data, image) = match made {
            Ok(m) => m,
            Err(e) => return self.study_say(e, cx),
        };
        let chapter = self.projets.study.as_ref().map(|s| s.chapter.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "Général".into());
        let mut line = |text: &str, hint: &'static str| {
            let text = text.to_owned();
            cx.new(|cx| TextEditor::new(text, cx).single_line(hint))
        };
        let (chapter, prompt, answer) = (line(&chapter, "Général"), line("Que cache cette zone ?", ""), line("", "Nom de la zone"));
        let axes = ["20", "20", "25", "20"].map(|v| line(v, "0 à 100"));
        let watch = axes.iter().map(|e| cx.subscribe(e, |_, _, _: &Changed, cx| cx.notify())).collect();
        let mask = Mask { name, data, image, zones: vec![], chapter, prompt, answer, axes, drag: None, frame: Rc::default(), error: None, _watch: watch };
        self.show_study_panel(Panel::Mask(Box::new(mask)), cx);
    }

    fn mask(&mut self) -> Option<&mut Mask> {
        match self.projets.study.as_mut().map(|s| &mut s.panel) {
            Some(Panel::Mask(m)) => Some(m),
            _ => None,
        }
    }

    fn drag_mask(&mut self, p: Point<Pixels>, start: bool, cx: &mut Context<Self>) {
        let Some(m) = self.mask() else { return };
        let Some((x, y)) = m.at(p) else { return };
        if start {
            m.drag = Some((x, y));
            return;
        }
        let Some((ax, ay)) = m.drag else { return };
        let r = [ax.min(x), ay.min(y), (ax - x).abs(), (ay - y).abs()];
        for (e, v) in m.axes.clone().iter().zip(r) {
            e.update(cx, |e, cx| e.set_text(format!("{:.2}", (v * 100.).floor() / 100.), cx));
        }
        cx.notify();
    }

    /// Pose la zone sans la souris (tests et captures).
    pub fn set_mask_zone(&mut self, r: [f64; 4], answer: &str, cx: &mut Context<Self>) {
        let Some(m) = self.mask() else { return };
        let (axes, name) = (m.axes.clone(), m.answer.clone());
        for (e, v) in axes.iter().zip(r) {
            e.update(cx, |e, cx| e.set_text(v.to_string(), cx));
        }
        name.update(cx, |e, cx| e.set_text(answer, cx));
        cx.notify();
    }

    /// « Garder cette zone ».
    pub fn keep_mask_zone(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.mask() else { return };
        let answer = m.answer.read(cx).text().trim().to_owned();
        match m.region(cx).filter(|_| !answer.is_empty() && m.zones.len() < MAX_ZONES) {
            Some(r) => {
                m.zones.push((answer, r));
                m.error = None;
                m.answer.clone().update(cx, |e, cx| e.set_text("", cx));
            }
            None => m.error = Some("Choisis une zone et une réponse. Tu peux garder jusqu’à 12 zones.".into()),
        }
        cx.notify();
    }

    /// « Créer les cartes du schéma ».
    pub fn create_mask_cards(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(base), Some(today)) = (self.study_paquet(), self.projets.study.as_ref().filter(|s| !s.busy).map(|s| s.today.clone())) else { return };
        let Some(m) = self.mask() else { return };
        let mut deck = (*base).clone();
        let zones: Vec<(String, Option<[f64; 4]>)> = m.zones.iter().map(|(a, r)| (a.clone(), Some(*r))).collect();
        let (chapter, prompt) = (m.chapter.read(cx).text().to_owned(), m.prompt.read(cx).text().to_owned());
        match tools::add_media_cards(&mut deck, m.data.clone(), &chapter, &prompt, &zones, &today) {
            Ok(n) => {
                let done = if n > 1 { format!("{n} cartes créées") } else { "Carte créée".into() };
                self.show_study_panel(Panel::Cards, cx);
                self.save_study_outcome(&base, Outcome { deck: Box::new(deck), done, next: Next::Stay }, window, cx);
            }
            Err(e) => {
                m.error = Some(e.into());
                cx.notify();
            }
        }
    }

    /// Lit la prononciation, ou la confie au lecteur du système.
    pub(crate) fn play_card_audio(&mut self, data: &str, cx: &mut Context<Self>) {
        let Some((mime, bytes)) = tools::data_bytes(data) else { return };
        let ext = match mime {
            "audio/wav" => "wav",
            "audio/mpeg" => "mp3",
            "audio/ogg" => "ogg",
            "audio/mp4" => "m4a",
            "audio/webm" => "webm",
            _ => "aac",
        };
        // Un nom par contenu : réécouter ne réécrit pas un fichier déjà ouvert par le lecteur.
        let print = asterelle_core::disk::revision(&bytes);
        let path = std::env::temp_dir().join(format!("asterelle-prononciation-{}.{ext}", &print[..print.len().min(16)]));
        let ready = std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64);
        if !ready && std::fs::write(&path, bytes).is_err() {
            return self.study_say("La prononciation n’a pas pu être lue.", cx);
        }
        let file = path.clone();
        let heard = cx.background_spawn(async move { crate::son::play(&file) });
        cx.spawn(async move |this, cx| {
            if !heard.await {
                let _ = this.update(cx, |_, cx| cx.open_with_system(&path));
            }
        })
        .detach();
    }

    // Préparation d’une épreuve.

    pub fn open_rehearsal(&mut self, index: usize, cx: &mut Context<Self>) {
        let note = self.study_paquet().and_then(|d| d.oral.as_ref()?.parts.get(index).map(|p| p.note.clone()));
        let Some(note) = note else { return };
        let note = cx.new(|cx| TextEditor::new(note, cx).placeholder("Ce que tu changerais au prochain essai"));
        self.show_study_panel(Panel::Rehearsal(Rehearsal { index, spent: Duration::ZERO, since: None, note }), cx);
    }

    /// Démarre, met en pause ou remet à zéro le chronomètre.
    pub fn rehearse(&mut self, action: &str, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(Panel::Rehearsal(r)) = self.projets.study.as_mut().map(|s| &mut s.panel) else { return };
        match action {
            "start" if r.since.is_none() => {
                r.since = Some(now);
                self.start_study_clock(cx);
            }
            "pause" => {
                r.spent = r.elapsed(now);
                r.since = None;
            }
            "reset" => (r.spent, r.since) = (Duration::ZERO, None),
            _ => {}
        }
        cx.notify();
    }

    /// « Garder cet essai » : temps réel et note écrits dans le passage.
    pub fn keep_rehearsal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(base) = self.study_paquet() else { return };
        let Some(Panel::Rehearsal(r)) = self.projets.study.as_mut().map(|s| &mut s.panel) else { return };
        let spent = r.elapsed(now);
        if spent < Duration::from_secs(1) {
            return;
        }
        (r.spent, r.since) = (spent, None);
        let (index, note) = (r.index, r.note.read(cx).text().to_owned());
        let mut deck = (*base).clone();
        if let Some(p) = deck.oral.as_mut().and_then(|o| o.parts.get_mut(index)) {
            p.actual = spent.as_secs().min(36_000) as u32;
            p.note = note;
        }
        deck.oral = deck.oral.map(|o| tools::Oral::read(&o.to_json()));
        self.save_study_outcome(&base, Outcome { deck: Box::new(deck), done: "Essai gardé".into(), next: Next::Oral }, window, cx);
    }

    // Affichage.

    pub(crate) fn study_panel_view(&self, deck: &Deck, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = self.projets.study.as_ref()?;
        let view = match &s.panel {
            Panel::Cards => return None,
            Panel::Progress => progress_view(deck, cx),
            Panel::Schedule => schedule_view(deck, &s.today, cx),
            Panel::Recall { text, shown } => self.recall_view(text, *shown, cx),
            Panel::Pairs(p) => pairs_view(p, cx),
            Panel::Oral(tab) => oral_view(deck, *tab, cx),
            Panel::Rehearsal(r) => rehearsal_view(deck, r, cx),
            Panel::Mask(m) => mask_view(m, cx),
        };
        Some(view.into_any_element())
    }

    fn recall_view(&self, text: &Entity<TextEditor>, shown: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let chapter = self.projets.study.as_ref().map(|s| s.chapter.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "les chapitres du paquet".into());
        let label = if shown { "Cacher les cartes" } else { "Comparer avec les cartes" };
        let mut view = section("rappel", cx)
            .child(title("Rappel libre", &t))
            .child(quiet(format!("Écris ce dont tu te souviens sur {chapter}, puis compare avec les repères du cours."), &t))
            .child(field("Ce qui me revient", div().min_h(px(120.)).child(text.clone()), cx))
            .child(div().flex().child(button("comparer-cartes", label, ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.show_recall_cards(cx)))));
        if shown {
            for card in self.study_active().iter().take(RECALLED) {
                let f = study::face(card, false);
                view = view.child(div().flex().flex_col().gap(px(2.)).child(div().text_size(px(15.)).text_color(t.text).child(f.question)).child(quiet(f.solution, &t)));
            }
        }
        view
    }
}

fn cell(width: f32, child: impl IntoElement) -> Div {
    div().w(px(width)).flex_none().child(child)
}

fn progress_view(deck: &Deck, cx: &mut Context<Shell>) -> Stateful<Div> {
    let t = cx.theme().clone();
    let (chapters, days) = tools::progress(deck);
    let head = |text: &'static str, w: f32| cell(w, div().flex().justify_end().text_size(px(13.)).text_color(t.text_secondary).child(text));
    let mut table = div().flex().flex_col().child(
        div()
            .h(px(32.))
            .flex()
            .items_center()
            .gap(space::S4)
            .child(div().flex_1().text_size(px(13.)).text_color(t.text_secondary).child(tr("Chapitre", cx)))
            .child(cell(180., div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Déjà révisées", cx))))
            .child(head("Oublis", 72.))
            .child(head("Confusions", 88.)),
    );
    let count = |n: usize, w: f32, cx: &mut Context<Shell>| cell(w, div().flex().justify_end().child(meta(n.to_string(), cx).when(n > 0, |d| d.text_color(t.text))));
    for (name, c) in &chapters {
        table = table.child(
            div()
                .min_h(px(40.))
                .border_t_1()
                .border_color(t.hairline)
                .flex()
                .items_center()
                .gap(space::S4)
                .child(div().flex_1().min_w(px(0.)).text_size(px(15.)).text_color(t.text).child(name.clone()))
                .child(cell(
                    180.,
                    div()
                        .flex()
                        .items_center()
                        .gap(space::S3)
                        .child(div().flex_1().child(meter(c.recalled as f32 / c.cards.max(1) as f32, false, &t)))
                        .child(meta(format!("{}/{}", c.recalled, c.cards), cx)),
                ))
                .child(count(c.forgot, 72., cx))
                .child(count(c.confused, 88., cx)),
        );
    }
    let mut trend = div().flex().flex_col();
    for (day, ok, missed) in &days[days.len().saturating_sub(DAYS)..] {
        trend = trend.child(
            div()
                .h(px(32.))
                .flex()
                .items_center()
                .gap(space::S4)
                .child(cell(112., div().text_size(px(14.)).text_color(t.text_secondary).child(crate::devoirs::date(day))))
                .child(div().flex_1().child(meter(*ok as f32 / (ok + missed).max(1) as f32, false, &t)))
                .child(cell(200., div().flex().justify_end().child(meta(format!("{ok} {} · {missed} à revoir", if *ok > 1 { "retenues" } else { "retenue" }), cx)))),
        );
    }
    let sub = |text: &'static str| div().pt(space::S3).text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(text);
    section("progres-revisions", cx)
        .child(title("Progression des révisions", &t))
        .child(sub("Couverture et erreurs par chapitre"))
        .child(table)
        .child(sub("Évolution par jour"))
        .child(if days.is_empty() { quiet("Aucune séance enregistrée", &t) } else { trend })
}

fn schedule_view(deck: &Deck, today: &str, cx: &mut Context<Shell>) -> Stateful<Div> {
    let t = cx.theme().clone();
    let base = section("planning-examen", cx).child(title("Planning avant l’examen", &t));
    let Some((date, daily)) = deck.exam() else { return base.child(quiet("Aucun examen prévu", &t)) };
    let (days, rest) = tools::exam_plan(&deck.cards, deck.history.as_deref().unwrap_or_default(), date, daily, today);
    let mut list = div().flex().flex_col();
    for (day, cards) in &days {
        list = list.child(
            div()
                .min_h(px(40.))
                .py(space::S2)
                .border_t_1()
                .border_color(t.hairline)
                .flex()
                .items_center()
                .gap(space::S4)
                .child(cell(112., div().text_size(px(14.)).text_color(t.text).child(crate::devoirs::date(day))))
                .child(div().flex_1().min_w(px(0.)).child(quiet(tools::chapter_counts(cards), &t))),
        );
    }
    let over = match rest.len() {
        0 => None,
        1 => Some("1 carte dépasse la capacité disponible".to_owned()),
        n => Some(format!("{n} cartes dépassent la capacité disponible")),
    };
    base.child(quiet(format!("Examen le {} · {daily} {}", crate::devoirs::date(date), if daily > 1 { "cartes par jour" } else { "carte par jour" }), &t))
        .child(list)
        .children(over.map(|o| div().text_size(px(14.)).text_color(t.negative).child(o)))
        .child(div().flex().child(
            button("modifier-examen", "Modifier l’examen", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.open_study_form("exam", None, None, w, cx))),
        ))
}

fn pairs_view(p: &Pairs, cx: &mut Context<Shell>) -> Stateful<Div> {
    let t = cx.theme().clone();
    let mut left = div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S2).child(quiet("Questions", &t));
    let good = p.picks.iter().enumerate().filter(|(i, x)| **x == Some(*i)).count();
    let row = |id: (&'static str, usize), active: bool, cx: &mut Context<Shell>| {
        let hover = cx.theme().raised_hover;
        div()
            .id(id)
            .role(Role::Button)
            .aria_selected(active)
            .tab_index(0)
            .min_h(px(44.))
            .px(space::S3)
            .py(space::S2)
            .rounded(radius::CONTROL)
            .bg(cx.theme().raised)
            .border_1()
            .border_color(if active { cx.theme().accent } else { cx.theme().hairline })
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .focus_visible(|s| s.border_color(t.accent))
            .flex()
            .items_center()
            .gap(space::S3)
    };
    for (i, card) in p.cards.iter().enumerate() {
        let linked = p.picks[i].map(|a| p.cards[a].answer().to_owned());
        let right = p.picks[i] == Some(i);
        left = left.child(
            row(("question-paire", i), p.at == i, cx)
                .aria_label(card.prompt().to_owned())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Panel::Pairs(p)) = this.projets.study.as_mut().map(|s| &mut s.panel) {
                        p.at = i;
                    }
                    cx.notify();
                }))
                .child(div().flex_1().min_w(px(0.)).flex().flex_col().child(div().text_size(px(14.)).text_color(t.text).child(card.prompt().to_owned())).child(match linked {
                    Some(a) => quiet(a, &t).text_size(px(13.)),
                    None => div().text_size(px(13.)).text_color(t.text_muted).child(tr("À associer", cx)),
                }))
                .when(p.checked, |d| {
                    d.child(div().text_size(px(13.)).text_color(if right { t.positive } else { t.negative }).child(if right { "Bonne paire" } else { "À revoir" }))
                }),
        );
    }
    let mut answers = div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S2).child(quiet("Réponses", &t));
    for (k, &a) in p.order.iter().enumerate() {
        let used = p.picks.contains(&Some(a));
        let label = p.cards[a].answer().to_owned();
        answers = answers.child(
            row(("reponse-paire", k), false, cx)
                .aria_label(label.clone())
                .on_click(cx.listener(move |this, _, _, cx| this.pick_pair(a, cx)))
                .child(div().flex_1().min_w(px(0.)).text_size(px(14.)).text_color(if used { t.text_muted } else { t.text }).child(label)),
        );
    }
    let n = p.cards.len();
    section("paires-revisions", cx)
        .child(title("Associer par paires", &t))
        .child(quiet("Choisis une question, puis sa réponse", &t))
        .child(div().flex().items_start().gap(space::S4).child(left).child(answers))
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::S3)
                .child(button("verifier-paires", "Vérifier mes paires", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.check_pairs(cx))))
                .child(button("autres-paires", "Mélanger à nouveau", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.open_pairs(cx))))
                .when(p.checked, |d| d.child(quiet(format!("{good} {} sur {n}", if good > 1 { "bonnes paires" } else { "bonne paire" }), &t))),
        )
}

fn oral_view(deck: &Deck, tab: Tab, cx: &mut Context<Shell>) -> Stateful<Div> {
    let t = cx.theme().clone();
    let oral = deck.oral.clone().unwrap_or_default();
    let (_, _, add, op) = Tab::ALL.into_iter().find(|x| x.0 == tab).unwrap_or(Tab::ALL[0]);
    let tabs: Vec<_> = Tab::ALL
        .into_iter()
        .enumerate()
        .map(|(i, (k, label, ..))| {
            button(("rubrique-epreuve", i), label, if k == tab { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                .role(Role::Tab)
                .aria_selected(k == tab)
                .on_click(cx.listener(move |this, _, _, cx| this.show_study_panel(Panel::Oral(k), cx)))
        })
        .collect();
    let mut view = section("epreuve", cx).child(title("Préparer une épreuve", &t)).child(div().flex().flex_wrap().gap(space::S1).children(tabs));
    if tab == Tab::Exercises {
        let limit = if oral.limit == 0 { "Durée de l’épreuve non indiquée".to_owned() } else { format!("Épreuve de {} min", oral.limit) };
        view =
            view.child(div().flex().items_center().justify_between().gap(space::S3).child(div().text_size(px(15.)).text_color(t.text).child(limit)).child(
                button("duree-epreuve", "Changer la durée", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.open_study_form("limit", None, None, w, cx))),
            ))
            .when(oral.limit > 0, |d| d.child(meter(oral.planned() as f32 / oral.limit as f32, oral.planned() > oral.limit, &t)))
            .child(meta(oral.budget_line(), cx));
    }
    type Line = (String, String, Option<String>, String);
    let lines: Vec<Line> = match tab {
        Tab::Parts => oral
            .parts
            .iter()
            .map(|p| {
                let real = if p.actual > 0 { format!(" · Réel {}", tools::clock(p.actual)) } else { String::new() };
                let over = (p.actual > p.seconds).then(|| format!("{} à raccourcir", tools::clock(p.actual - p.seconds)));
                (p.title.clone(), format!("Prévu {}{real}", tools::clock(p.seconds)), over, p.note.clone())
            })
            .collect(),
        Tab::Questions => oral.questions.iter().map(|q| (q.title.clone(), if q.ready { "Réponse prête" } else { "À préparer" }.to_owned(), None, q.answer.clone())).collect(),
        Tab::Exercises => oral.exercises.iter().map(|x| (x.title.clone(), format!("{} min", x.minutes), None, x.priority.clone())).collect(),
    };
    let mut list = div().flex().flex_col();
    for (i, (name, line, over, text)) in lines.into_iter().enumerate() {
        list = list.child(
            div()
                .py(space::S3)
                .border_t_1()
                .border_color(t.hairline)
                .flex()
                .items_start()
                .gap(space::S3)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .child(div().text_size(px(15.)).text_color(t.text).child(name.clone()))
                        .child(div().flex().gap(space::S3).child(meta(line, cx)).children(over.map(|o| meta(o, cx).text_color(t.negative))))
                        .when(!text.is_empty(), |d| d.child(quiet(text, &t))),
                )
                .when(tab == Tab::Parts, |d| {
                    d.child(
                        button(("chronometrer", i), "Chronométrer", ButtonKind::Secondary, cx)
                            .aria_label(format!("Chronométrer {name}"))
                            .on_click(cx.listener(move |this, _, _, cx| this.open_rehearsal(i, cx))),
                    )
                })
                .child(icon_button(("modifier-epreuve", i), Icon::Pencil, format!("Modifier {name}"), cx).on_click(cx.listener(move |this, _, w, cx| {
                    this.open_study_form(op, Some(i), None, w, cx);
                }))),
        );
    }
    view.child(list).child(
        div().flex().child(
            button("ajouter-epreuve", add, ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(move |this, _, w, cx| this.open_study_form(op, None, None, w, cx))),
        ),
    )
}

fn rehearsal_view(deck: &Deck, r: &Rehearsal, cx: &mut Context<Shell>) -> Stateful<Div> {
    let t = cx.theme().clone();
    let Some(p) = deck.oral.as_ref().and_then(|o| o.parts.get(r.index)) else { return section("chrono", cx).child(quiet("Ce passage a été retiré", &t)) };
    let spent = r.elapsed(cx.background_executor().now());
    let seconds = spent.as_secs() as u32;
    let late = seconds >= p.seconds;
    let running = r.since.is_some();
    let act = |id: &'static str, label: &'static str, action: &'static str, kind: ButtonKind, on: bool, cx: &mut Context<Shell>| {
        button(id, label, kind, cx).when(!on, |b| b.opacity(0.5).cursor_default()).when(on, |b| b.on_click(cx.listener(move |this, _, _, cx| this.rehearse(action, cx))))
    };
    let start = if running {
        act("pause-chrono", "Mettre en pause", "pause", ButtonKind::Secondary, true, cx)
    } else {
        act("demarrer-chrono", if seconds > 0 { "Reprendre" } else { "Démarrer" }, "start", ButtonKind::Primary, true, cx)
    };
    let keep = spent >= Duration::from_secs(1);
    section("chrono", cx)
        .child(title(p.title.clone(), &t))
        .child(meta(format!("Objectif · {}", tools::clock(p.seconds)), cx))
        .child(
            div()
                .id("temps-ecoule")
                .aria_label(format!("Temps écoulé {}", tools::clock(seconds)))
                .font_family(font::MONO)
                .text_size(px(64.))
                .line_height(px(72.))
                .text_color(if late { t.negative } else { t.text })
                .child(tools::clock(seconds)),
        )
        .child(meter(seconds as f32 / p.seconds.max(1) as f32, late, &t))
        .child(div().flex().gap(space::S2).child(start).child(act("zero-chrono", "Repartir de zéro", "reset", ButtonKind::Ghost, seconds > 0, cx)))
        .child(field("Note de répétition", r.note.clone(), cx))
        .child(
            div().flex().child(
                button("garder-essai", "Garder cet essai", if keep && !running { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                    .when(!keep, |b| b.opacity(0.5).cursor_default())
                    .when(keep, |b| b.on_click(cx.listener(|this, _, w, cx| this.keep_rehearsal(w, cx)))),
            ),
        )
}

fn mask_view(m: &Mask, cx: &mut Context<Shell>) -> Stateful<Div> {
    let t = cx.theme().clone();
    let frame = m.frame.clone();
    let picture = masked_image(m.image.clone(), m.region(cx), 560., 420., cx)
        .id("schema")
        .cursor_crosshair()
        .child(canvas(move |b, _, _| frame.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
        .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.drag_mask(e.position, true, cx)))
        .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
            if e.pressed_button == Some(MouseButton::Left) {
                this.drag_mask(e.position, false, cx);
            }
        }));
    let axes: Vec<_> = ["Gauche (%)", "Haut (%)", "Largeur (%)", "Hauteur (%)"].into_iter().zip(&m.axes).map(|(l, e)| field(l, e.clone(), cx).flex_1().min_w(px(0.))).collect();
    let mut zones = div().flex().flex_col();
    for (i, (name, r)) in m.zones.iter().enumerate() {
        zones = zones.child(
            div()
                .h(px(36.))
                .flex()
                .items_center()
                .gap(space::S3)
                .child(div().flex_1().min_w(px(0.)).text_size(px(14.)).text_color(t.text).child(name.clone()))
                .child(meta(format!("{} %, {} %", r[0], r[1]), cx))
                .child(icon_button(("retirer-zone", i), Icon::Trash, format!("Retirer {name}"), cx).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(m) = this.mask() {
                        m.zones.remove(i);
                    }
                    cx.notify();
                }))),
        );
    }
    let ready = !m.zones.is_empty();
    section("schema-masque", cx)
        .child(title("Cartes à image masquée", &t))
        .child(meta(m.name.clone(), cx))
        .child(
            div()
                .flex()
                .gap(space::S3)
                .child(field("Chapitre", m.chapter.clone(), cx).flex_1().min_w(px(0.)))
                .child(field("Question sur le schéma", m.prompt.clone(), cx).flex_1().min_w(px(0.))),
        )
        .child(picture)
        .child(quiet("Fais glisser sur le schéma ou écris les coordonnées, puis nomme la zone", &t))
        .child(div().flex().gap(space::S3).children(axes))
        .child(
            div()
                .flex()
                .items_end()
                .gap(space::S3)
                .child(field("Réponse pour cette zone", m.answer.clone(), cx).flex_1().min_w(px(0.)))
                .child(button("garder-zone", "Garder cette zone", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.keep_mask_zone(cx)))),
        )
        .child(zones)
        .children(m.error.clone().map(|e| div().text_size(px(13.)).text_color(t.negative).child(e)))
        .child(
            div().flex().child(
                button("creer-cartes-schema", "Créer les cartes du schéma", if ready { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.create_mask_cards(w, cx))),
            ),
        )
}
