//! « Tableau des tâches » d’un projet (classe `ox` de la 0.8.2) : quatre colonnes tirées des cases à
//! cocher des notes du projet, limites par colonne, chronomètre avec pause, temps de travail cumulé
//! gardé dans la ligne de la tâche, et routines du jour cochées dans le profil.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use asterelle_studios::projects::Project;
use asterelle_studios::taskboard::{self as tb, Card};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::actions::Op;
use crate::forms::Kind;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct BoardState {
    pub project: String,
    /// `task-board:["coffre","projet"]` comme la 0.8.2.
    key: String,
    pub limits: [u32; 4],
    pub pause: u32,
    pub routines: [Vec<String>; 2],
    /// Routines cochées aujourd’hui (`["first","texte"]`).
    pub checked: BTreeSet<String>,
    day: String,
}

/// Séance chronométrée : elle survit au changement de projet, comme dans la 0.8.2.
pub(crate) struct Session {
    key: String,
    pub path: String,
    pub project: String,
    pub label: String,
    pub id: String,
    start: Option<Instant>,
    worked: Duration,
    until: Option<Instant>,
}

impl Session {
    fn measure(&self) -> Duration {
        self.worked + self.start.map_or(Duration::ZERO, |s| s.elapsed())
    }
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn new_id() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// Action d’un bouton − ou + des réglages du tableau.
type Step = Box<dyn Fn(&mut Shell, &mut Context<Shell>)>;

fn column_label(key: &str) -> &'static str {
    tb::COLUMNS.iter().find(|(k, _)| *k == key).map_or("", |(_, l)| l)
}

impl Shell {
    fn board_key(&self, project: &str) -> String {
        format!("task-board:{}", serde_json::to_string(&[self.vault_key.as_str(), project]).unwrap_or_default())
    }

    pub fn open_task_board(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.board_key(project);
        let (limits, pause, routines) = {
            let kv = self.kv.lock().unwrap();
            let raw = |suffix: &str| kv.raw(&format!("{key}{suffix}")).cloned().unwrap_or(Value::Null);
            (tb::limits(&raw(":limits")), tb::break_minutes(&raw(":break")), tb::routines(&raw(":routine-list")))
        };
        self.projets.open = Some(project.to_owned());
        self.projets.board = Some(BoardState { project: project.to_owned(), key, limits, pause, routines, checked: BTreeSet::new(), day: String::new() });
        self.load_routine_day();
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_task_board(&mut self, cx: &mut Context<Self>) {
        self.projets.board = None;
        cx.notify();
    }

    fn load_routine_day(&mut self) {
        let day = today();
        let Some(b) = self.projets.board.as_mut() else { return };
        if b.day == day {
            return;
        }
        let list: Vec<String> = self.kv.lock().unwrap().read(&format!("{}:routines:{day}", b.key)).unwrap_or_default();
        b.checked = list.into_iter().collect();
        b.day = day;
    }

    fn board_write(&mut self, suffix: String, value: Value) {
        let Some(b) = self.projets.board.as_ref() else { return };
        let key = format!("{}{suffix}", b.key);
        if let Err(e) = self.kv.lock().unwrap().write(&key, value) {
            self.notice = Some(Notice { text: format!("Réglage non enregistré : {e}").into(), problem: true });
        }
    }

    /// Cases des notes du projet, dans l’ordre du coffre.
    pub fn board_cards(&self) -> Vec<Card> {
        let Some(project) = self.projets.board.as_ref().and_then(|b| Project::from_path(&b.project)) else { return Vec::new() };
        self.vault.notes().iter().filter(|n| project.contains(&n.path)).flat_map(|n| tb::cards(&n.path, &n.text)).collect()
    }

    /// Nombre de cases par colonne.
    pub fn board_counts(&self) -> [usize; 4] {
        let cards = self.board_cards();
        tb::COLUMNS.map(|(k, _)| cards.iter().filter(|c| c.column == k).count())
    }

    /// Abandonne la séance en cours sans l’enregistrer (outils de capture).
    pub fn drop_board_session(&mut self, cx: &mut Context<Self>) {
        self.projets.session = None;
        cx.notify();
    }

    pub fn board_session(&self) -> Option<(String, bool)> {
        self.projets.session.as_ref().map(|s| (s.label.clone(), s.start.is_some()))
    }

    pub(crate) fn rewrite_task(&mut self, path: &str, text: String, done: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let expected = self.vault.notes().iter().position(|n| n.path == path).and_then(|i| self.revs.get(i).cloned());
        self.apply_op(Op::Write { path: path.to_owned(), text, expected }, None, done, window, cx);
    }

    fn card_text(&self, card: &Card) -> Option<String> {
        self.vault.notes().iter().find(|n| n.path == card.task.path).map(|n| n.text.clone())
    }

    pub fn move_board_card(&mut self, path: &str, line: usize, column: &str, window: &mut Window, cx: &mut Context<Self>) {
        let cards = self.board_cards();
        let Some(card) = cards.iter().find(|c| c.task.path == path && c.task.line == line) else { return };
        if card.column == column {
            return;
        }
        let Some(b) = self.projets.board.as_ref() else { return };
        let i = tb::COLUMNS.iter().position(|(k, _)| *k == column).unwrap_or(0);
        if b.limits[i] > 0 && cards.iter().filter(|c| c.column == column).count() >= b.limits[i] as usize {
            self.notice = Some(Notice { text: format!("La colonne « {} » a atteint sa limite.", column_label(column)).into(), problem: true });
            cx.notify();
            return;
        }
        let Some(text) = self.card_text(card) else { return };
        match tb::move_to(&text, line, column) {
            Ok(next) => self.rewrite_task(path, next, "Tâche déplacée", window, cx),
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    pub fn start_board_timer(&mut self, path: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.session.is_some() {
            self.notice = Some(Notice { text: "Enregistre la séance en cours avant de lancer un autre chrono.".into(), problem: true });
            cx.notify();
            return;
        }
        let cards = self.board_cards();
        let Some(card) = cards.iter().find(|c| c.task.path == path && c.task.line == line).filter(|c| !c.task.done) else { return };
        let Some(b) = self.projets.board.as_ref() else { return };
        let Some(project) = Project::from_path(&b.project) else { return };
        let id = card.meta.id.clone().unwrap_or_else(new_id);
        let key = b.key.clone();
        if card.meta.id.is_none()
            && let Some(text) = self.card_text(card)
            && let Ok(next) = tb::with_id(&text, line, &id)
        {
            self.rewrite_task(path, next, "Chrono lancé", window, cx);
        }
        self.projets.session = Some(Session {
            key,
            path: project.path.clone(),
            project: project.title.clone(),
            label: card.task.label.clone(),
            id,
            start: Some(Instant::now()),
            worked: Duration::ZERO,
            until: None,
        });
        self.tick_board(cx);
        cx.notify();
    }

    /// Rafraîchit le chrono quatre fois par seconde tant qu’une séance existe.
    fn tick_board(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let alive = this
                    .update(cx, |this, cx| {
                        if this.projets.session.is_none() {
                            return false;
                        }
                        if this.projets.board.is_some() {
                            this.load_routine_day();
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn pause_board_timer(&mut self, cx: &mut Context<Self>) {
        let pause = self.projets.board.as_ref().map_or(5, |b| b.pause);
        if let Some(s) = self.projets.session.as_mut() {
            s.worked = s.measure();
            s.start = None;
            s.until = Some(Instant::now() + Duration::from_secs(u64::from(pause) * 60));
        }
        cx.notify();
    }

    pub fn resume_board_timer(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.session.as_mut() {
            s.start = Some(Instant::now());
            s.until = None;
        }
        cx.notify();
    }

    pub fn finish_board_timer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.session.as_ref() else { return };
        let seconds = s.measure().as_secs();
        let cards = self.board_cards();
        let Some(card) = cards.iter().find(|c| c.meta.id.as_deref() == Some(s.id.as_str())) else {
            self.notice = Some(Notice { text: "Retrouve cette tâche dans le projet de la séance.".into(), problem: true });
            cx.notify();
            return;
        };
        let Some(text) = self.card_text(card) else { return };
        match tb::add_worked(&text, card.task.line, seconds) {
            Ok(next) => {
                let path = card.task.path.clone();
                self.projets.session = None;
                self.rewrite_task(&path, next, "Temps de travail enregistré.", window, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    pub fn set_board_limit(&mut self, column: usize, delta: i32, cx: &mut Context<Self>) {
        let Some(b) = self.projets.board.as_mut() else { return };
        b.limits[column] = (b.limits[column] as i32 + delta).clamp(0, 100) as u32;
        let value = serde_json::json!(tb::COLUMNS.iter().zip(b.limits).map(|((k, _), n)| ((*k).to_owned(), Value::from(n))).collect::<serde_json::Map<_, _>>());
        self.board_write(":limits".into(), value);
        cx.notify();
    }

    pub fn set_board_pause(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(b) = self.projets.board.as_mut() else { return };
        b.pause = (b.pause as i32 + delta).clamp(1, 60) as u32;
        let pause = b.pause;
        self.board_write(":break".into(), pause.into());
        cx.notify();
    }

    pub fn toggle_routine(&mut self, list: usize, item: &str, cx: &mut Context<Self>) {
        self.load_routine_day();
        let Some(b) = self.projets.board.as_mut() else { return };
        let id = serde_json::to_string(&[tb::ROUTINES[list].0, item]).unwrap_or_default();
        if !b.checked.remove(&id) {
            b.checked.insert(id);
        }
        let (day, list) = (b.day.clone(), b.checked.iter().cloned().collect::<Vec<_>>());
        self.board_write(format!(":routines:{day}"), list.into());
        cx.notify();
    }

    pub fn ask_routines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.projets.board.as_ref() else { return };
        let values = b.routines.clone().map(|l| l.join(" ; "));
        self.open_form(Kind::Routines { values }, window, cx);
    }

    pub(crate) fn save_routines(&mut self, lists: [String; 2], cx: &mut Context<Self>) {
        let Some(b) = self.projets.board.as_mut() else { return };
        b.routines = lists.map(|t| tb::clean_routine(&t.replace(';', "\n")));
        let value = serde_json::json!({ "first": b.routines[0], "last": b.routines[1] });
        self.board_write(":routine-list".into(), value);
        if self.notice.as_ref().is_none_or(|n| !n.problem) {
            self.notice = Some(Notice { text: "Routines enregistrées.".into(), problem: false });
        }
        cx.notify();
    }

    pub(crate) fn render_task_board(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.load_routine_day();
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_task_board(cx)));
        let page =
            div().id("tableau-taches").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(b) = self.projets.board.as_ref() else { return div().into_any_element() };
        let Some(project) = Project::from_path(&b.project) else { return page.child(div().flex().child(back)).into_any_element() };
        let (limits, pause, routines, checked, key) = (b.limits, b.pause, b.routines.clone(), b.checked.clone(), b.key.clone());
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Tableau des tâches", cx));
        let add = {
            let fiche = project.path.clone();
            button("ajouter-tache-tableau", "Ajouter une tâche", ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(move |this, _, w, cx| this.open_form(Kind::AddTask { path: fiche.clone() }, w, cx)))
        };
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S3)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)))
            .child(add);
        let mut out = page.child(div().flex().child(back)).child(header);

        if let Some(s) = self.projets.session.as_ref() {
            let time = tb::clock(s.measure().as_secs());
            let status = match (s.start, s.until) {
                (Some(_), _) => String::new(),
                (None, Some(until)) => {
                    let left = until.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64;
                    if left > 0 { format!("Pause · {}", tb::clock(left)) } else { "Pause terminée".into() }
                }
                (None, None) => "Pause terminée".into(),
            };
            let mut actions = div().flex().flex_wrap().gap(space::S2);
            actions = if s.start.is_some() {
                actions.child(
                    button("prendre-pause", "Prendre une pause", ButtonKind::Secondary, cx)
                        .child(icon(Icon::Pause, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, _, cx| this.pause_board_timer(cx))),
                )
            } else {
                actions.child(
                    button("reprendre-travail", "Reprendre le travail", ButtonKind::Secondary, cx)
                        .child(icon(Icon::Play, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, _, cx| this.resume_board_timer(cx))),
                )
            };
            actions = if s.key == key {
                actions.child(
                    button("enregistrer-seance", "Enregistrer la séance", ButtonKind::Primary, cx)
                        .on_click(cx.listener(|this, _, w, cx| this.finish_board_timer(w, cx))),
                )
            } else {
                let path = s.path.clone();
                actions.child(button("projet-seance", "Ouvrir le projet de la séance", ButtonKind::Secondary, cx).on_click(cx.listener(
                    move |this, _, w, cx| {
                        let path = path.clone();
                        this.close_task_board(cx);
                        this.open_task_board(&path, w, cx);
                    },
                )))
            };
            out = out.child(
                div()
                    .id("chrono-tache")
                    .p(space::S5)
                    .rounded(radius::CARD)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(space::S4)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(s.label.clone()))
                            .child(meta(s.project.clone(), cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(space::S3)
                            .child(div().font_family(font::MONO).text_size(px(28.)).text_color(t.text).child(time))
                            .when(!status.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.text_secondary).child(status))),
                    )
                    .child(actions),
            );
        }

        let cards = self.board_cards();
        let mut columns = div().flex().flex_wrap().gap(space::S3).items_start();
        let mut n = 0usize;
        for (ci, (col, label)) in tb::COLUMNS.iter().enumerate() {
            let rows: Vec<&Card> = cards.iter().filter(|c| c.column == *col).collect();
            let limit = limits[ci];
            let count = if limit > 0 { format!("{} / {limit}", rows.len()) } else { rows.len().to_string() };
            let mut column = div()
                .id(("colonne", ci))
                .flex_1()
                .min_w(px(220.))
                .p(space::S4)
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
                        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(*label))
                        .child(meta(count, cx)),
                );
            if limit > 0 && rows.len() >= limit as usize {
                column = column.child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Limite atteinte", cx)));
            }
            if rows.is_empty() {
                column = column.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucune tâche", cx)));
            }
            for card in rows {
                let mut moves = div().flex().flex_wrap().gap(space::S1);
                for (target, target_label) in tb::COLUMNS {
                    let here = target == card.column;
                    let (path, line) = (card.task.path.clone(), card.task.line);
                    let mut chip = div()
                        .id(("deplacer", n))
                        .px(space::S2)
                        .h(px(24.))
                        .flex()
                        .items_center()
                        .rounded(radius::CONTROL)
                        .text_size(px(12.))
                        .aria_label(format!("Déplacer {} vers {target_label}", card.task.label))
                        .child(target_label);
                    chip = if here {
                        chip.bg(t.raised).text_color(t.text).border_1().border_color(t.hairline_strong)
                    } else {
                        let hover = t.text;
                        chip.text_color(t.text_muted)
                            .cursor_pointer()
                            .hover(move |s| s.text_color(hover))
                            .on_click(cx.listener(move |this, _, w, cx| this.move_board_card(&path, line, target, w, cx)))
                    };
                    moves = moves.child(chip);
                    n += 1;
                }
                let mut item = div()
                    .p(space::S3)
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(card.task.label.clone()));
                if let Some(due) = &card.task.due {
                    item = item.child(meta(crate::projets::due_label(due), cx));
                }
                if card.worked > 0 {
                    item = item.child(meta(format!("{} de travail cumulé", tb::clock(card.worked)), cx));
                }
                item = item.child(moves);
                if !card.task.done {
                    let (path, line) = (card.task.path.clone(), card.task.line);
                    item = item.child(
                        div().flex().child(
                            button(("chronometrer", n), "Chronométrer", ButtonKind::Ghost, cx)
                                .child(icon(Icon::Clock, 16., t.text_secondary))
                                .flex_row_reverse()
                                .on_click(cx.listener(move |this, _, w, cx| this.start_board_timer(&path, line, w, cx))),
                        ),
                    );
                }
                column = column.child(item);
            }
            columns = columns.child(column);
        }
        out = out.child(columns);

        let stepper = |id: usize, label: String, value: String, cx: &mut Context<Self>, minus: Step, plus: Step| {
            div().flex().flex_col().gap(space::S1).child(div().text_size(px(13.)).text_color(t.text_secondary).child(label.clone())).child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(
                        button(("moins", id), "−", ButtonKind::Secondary, cx)
                            .aria_label(format!("Baisser {label}"))
                            .on_click(cx.listener(move |this, _, _, cx| minus(this, cx))),
                    )
                    .child(div().w(px(36.)).flex().justify_center().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(value))
                    .child(
                        button(("plus", id), "+", ButtonKind::Secondary, cx)
                            .aria_label(format!("Monter {label}"))
                            .on_click(cx.listener(move |this, _, _, cx| plus(this, cx))),
                    ),
            )
        };
        let mut options = div().flex().flex_wrap().gap(space::S5);
        for (ci, (_, label)) in tb::COLUMNS.iter().enumerate() {
            options = options.child(stepper(
                ci,
                format!("Limite · {label}"),
                limits[ci].to_string(),
                cx,
                Box::new(move |this, cx| this.set_board_limit(ci, -1, cx)),
                Box::new(move |this, cx| this.set_board_limit(ci, 1, cx)),
            ));
        }
        options = options.child(stepper(
            9,
            "Pause (minutes)".into(),
            pause.to_string(),
            cx,
            Box::new(|this, cx| this.set_board_pause(-1, cx)),
            Box::new(|this, cx| this.set_board_pause(1, cx)),
        ));
        out = out.child(
            div()
                .id("limites-colonnes")
                .p(space::S5)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(card_title(Icon::SlidersHorizontal, "Limites des colonnes et durée de pause", cx))
                .child(options)
                .child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Une limite de 0 laisse la colonne ouverte", cx))),
        );

        let mut lists = div().flex().flex_wrap().gap(space::S6);
        let mut r = 0usize;
        for (li, (list, title, _)) in tb::ROUTINES.iter().enumerate() {
            let mut col = div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .min_w(px(260.))
                .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(*title));
            if routines[li].is_empty() {
                col = col.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucune étape", cx)));
            }
            for item in &routines[li] {
                let on = checked.contains(&serde_json::to_string(&[*list, item.as_str()]).unwrap_or_default());
                let label = item.clone();
                col = col.child(
                    div()
                        .id(("routine", r))
                        .aria_label(item.clone())
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .h(px(32.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_routine(li, &label, cx)))
                        .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent } else { t.text_muted }))
                        .child(div().text_size(px(14.)).text_color(if on { t.text_secondary } else { t.text }).child(item.clone())),
                );
                r += 1;
            }
            lists = lists.child(col);
        }
        out = out.child(
            div()
                .id("routines-jour")
                .p(space::S5)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(
                    div().flex().items_center().justify_between().child(card_title(Icon::ListChecks, "Routines du jour", cx)).child(
                        button("personnaliser-routines", "Personnaliser les listes", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.ask_routines(w, cx))),
                    ),
                )
                .child(lists),
        );
        out.into_any_element()
    }
}
