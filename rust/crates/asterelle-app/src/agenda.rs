//! Agenda : grille du mois à gauche, rendez-vous du jour choisi à droite.
//! Les rendez-vous restent au format de la 0.8.3 (clé `events:<coffre>`).

use asterelle_core::agenda::{self as core, Event};
use asterelle_studios::projects::{Task, tasks};
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use chrono::{Datelike, Duration, NaiveDate};
use gpui::prelude::FluentBuilder;
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px};

use crate::forms::Kind;
use crate::{DOCK_ZONE, Shell, TOP_BAR, section_label};

const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const WEEKDAYS: [&str; 7] = ["lun", "mar", "mer", "jeu", "ven", "sam", "dim"];

#[derive(Clone, Debug, PartialEq)]
pub struct AgendaState {
    /// Jour choisi, `AAAA-MM-JJ`.
    pub day: String,
    /// Premier jour du mois affiché.
    pub month: NaiveDate,
    /// Projet suivi (« Voir dans l’agenda ») : seules ses tâches datées sont montrées.
    pub project: Option<(String, String)>,
}

impl AgendaState {
    pub fn today() -> Self {
        Self::at(chrono::Local::now().date_naive())
    }

    pub fn at(date: NaiveDate) -> Self {
        Self { day: core::day_key(date), month: date.with_day(1).unwrap_or(date), project: None }
    }

    pub fn shift_month(&mut self, by: i32) {
        let total = self.month.year() * 12 + self.month.month0() as i32 + by;
        self.month = NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1).unwrap_or(self.month);
    }
}

pub(crate) fn month_title(month: NaiveDate) -> String {
    format!("{} {}", MONTHS[month.month0() as usize], month.year())
}

/// Titre long d’un jour : « mardi 15 décembre ».
pub(crate) fn day_title(key: &str) -> String {
    const DAYS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
    core::parse_day(key)
        .map(|d| format!("{} {} {}", DAYS[d.weekday().num_days_from_monday() as usize], d.day(), MONTHS[d.month0() as usize]))
        .unwrap_or_else(|| key.to_owned())
}

impl Shell {
    /// Occurrences entre deux jours inclus, dans le fuseau de l’ordinateur.
    pub(crate) fn occurrences(&self, from: &str, to: &str) -> Vec<Event> {
        core::events_between(&self.events(), from, to, &core::local_zone())
    }

    /// Tâches ouvertes datées du coffre (ou du projet suivi), entre deux jours inclus.
    pub fn due_tasks(&self, from: &str, to: &str) -> Vec<Task> {
        let folder = self.agenda.project.as_ref().map(|(f, _)| format!("{f}/"));
        let mut out: Vec<Task> = self
            .vault
            .notes()
            .iter()
            .filter(|n| folder.as_ref().is_none_or(|f| n.path.starts_with(f.as_str())))
            .filter(|n| n.text.contains("[ ]") && (n.text.contains('@') || n.text.contains('📅')))
            .flat_map(|n| tasks(&n.path, &n.text))
            .filter(|t| !t.done && t.due.as_deref().is_some_and(|d| d >= from && d <= to))
            .collect();
        out.sort_by(|a, b| a.due.cmp(&b.due).then_with(|| a.label.cmp(&b.label)));
        out
    }

    /// « Voir dans l’agenda » d’un projet : l’agenda ne montre plus que ses tâches.
    pub fn open_project_agenda(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = asterelle_studios::projects::Project::from_path(project) else { return };
        self.agenda.project = Some((p.folder, p.title));
        self.go(crate::View::Agenda, window, cx);
    }

    pub(crate) fn render_agenda(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let state = self.agenda.clone();
        let today = core::day_key(chrono::Local::now().date_naive());

        // Grille de six semaines commençant un lundi.
        let first = state.month;
        let start = first - Duration::days(first.weekday().num_days_from_monday() as i64);
        let end = start + Duration::days(41);
        let occurrences = self.occurrences(&core::day_key(start), &core::day_key(end));
        let month_tasks = self.due_tasks(&core::day_key(start), &core::day_key(end));
        let mut grid = div().flex().flex_col().gap(space::S1);
        grid = grid.child(div().flex().children(
            WEEKDAYS.iter().map(|d| div().flex_1().h(px(28.)).flex().items_center().justify_center().text_size(px(12.)).text_color(t.text_muted).child(*d)),
        ));
        for week in 0..6 {
            let mut row = div().flex().gap(space::S1);
            for wd in 0..7 {
                let date = start + Duration::days(week * 7 + wd);
                let key = core::day_key(date);
                let count = occurrences.iter().filter(|e| e.occurrence.as_deref().unwrap_or(&e.day) == key).count();
                let due = month_tasks.iter().filter(|t| t.due.as_deref() == Some(key.as_str())).count();
                let selected = key == state.day;
                let in_month = date.month() == first.month();
                let is_today = key == today;
                let hover = t.raised;
                let label: SharedString = format!(
                    "{} {}{}{}",
                    day_title(&key),
                    if count > 0 { format!(", {count} rendez-vous") } else { String::new() },
                    if due > 0 { format!(", {due} tâche{}", if due == 1 { "" } else { "s" }) } else { String::new() },
                    if is_today { ", aujourd’hui" } else { "" }
                )
                .into();
                let k = key.clone();
                row = row.child(
                    div()
                        .id(SharedString::from(format!("jour-{key}")))
                        .role(Role::Button)
                        .aria_label(label)
                        .tab_index(0)
                        .flex_1()
                        .h(px(56.))
                        .p(space::S2)
                        .flex()
                        .flex_col()
                        .justify_between()
                        .rounded(radius::ROW)
                        .cursor_pointer()
                        .when(selected, |d| d.bg(t.raised).border_1().border_color(t.hairline_strong))
                        .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                        .focus_visible(|s| s.border_1().border_color(t.accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.agenda.day = k.clone();
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_family(font::MONO)
                                .text_color(if is_today {
                                    t.accent_ink
                                } else if in_month {
                                    t.text
                                } else {
                                    t.text_muted
                                })
                                .when(is_today, |d| d.font_weight(FontWeight::SEMIBOLD))
                                .child(date.day().to_string()),
                        )
                        .when(count + due > 0, |d| {
                            d.child(
                                div().flex().gap(px(3.)).children((0..count.min(4)).map(|_| div().size(px(5.)).rounded_full().bg(t.text_secondary))).children(
                                    (0..due.min(4 - count.min(4))).map(|_| div().size(px(5.)).rounded_full().border_1().border_color(t.text_secondary)),
                                ),
                            )
                        }),
                );
            }
            grid = grid.child(row);
        }

        let month_pane = div()
            .id("agenda-mois")
            .w(px(520.))
            .flex_none()
            .h_full()
            .p(space::S6)
            .rounded(radius::PANEL)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_family(font::DISPLAY).text_size(px(24.)).text_color(t.text).child(month_title(first)))
                    .child(
                        div()
                            .flex()
                            .gap(space::S1)
                            .child(icon_button("mois-precedent", Icon::ChevronLeft, "Mois précédent", cx).on_click(cx.listener(|this, _, _, cx| {
                                this.agenda.shift_month(-1);
                                cx.notify();
                            })))
                            .child(button("aujourdhui", "Aujourd’hui", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                                this.agenda = AgendaState { project: this.agenda.project.take(), ..AgendaState::today() };
                                cx.notify();
                            })))
                            .child(icon_button("mois-suivant", Icon::ChevronRight, "Mois suivant", cx).on_click(cx.listener(|this, _, _, cx| {
                                this.agenda.shift_month(1);
                                cx.notify();
                            }))),
                    ),
            )
            .child(grid);

        // Rendez-vous du jour choisi.
        let all = self.events();
        let mut day_events = self.occurrences(&state.day, &state.day);
        day_events.sort_by_key(|e| core::time_minutes(&e.time).unwrap_or(0));
        let mut list = div().flex().flex_col().gap(space::S2);
        if day_events.is_empty() {
            list = list.child(div().py(space::S4).text_size(px(14.)).text_color(t.text_muted).child("Rien de prévu ce jour-là"));
        }
        for (i, e) in day_events.iter().enumerate() {
            let base = e.id.split('|').next().unwrap_or("").to_owned();
            let original = all.iter().find(|x| x.id == base).cloned().map(Box::new);
            let day = state.day.clone();
            let hover = t.raised;
            let label = core::time_label(e);
            row_event(&mut list, i, e, &label, hover, &t, cx, move |this, w, cx| {
                this.open_form(Kind::Event { existing: original.clone(), day: day.clone() }, w, cx)
            });
        }
        let day_tasks = self.due_tasks(&state.day, &state.day);
        let mut task_list = div().flex().flex_col().gap(space::S1);
        if day_tasks.is_empty() {
            task_list = task_list.child(div().py(space::S2).text_size(px(14.)).text_color(t.text_muted).child("Aucune tâche à faire ce jour."));
        }
        for (i, task) in day_tasks.iter().enumerate() {
            let path = task.path.clone();
            let hover = t.raised;
            task_list = task_list.child(
                div()
                    .id(("tache-du-jour", i))
                    .role(Role::Button)
                    .aria_label(task.label.clone())
                    .tab_index(0)
                    .h(px(36.))
                    .px(space::S3)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx)))
                    .child(icon(Icon::Square, 16., t.text_muted))
                    .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(14.)).text_color(t.text).child(task.label.clone())),
            );
        }
        let filter = state.project.clone().map(|(_, title)| {
            div().flex().items_center().gap(space::S2).child(meta(format!("Projet : {title}"), cx)).child(
                icon_button("quitter-filtre-projet", Icon::X, "Voir tout l’agenda", cx).on_click(cx.listener(|this, _, _, cx| {
                    this.agenda.project = None;
                    cx.notify();
                })),
            )
        });
        let day_for_new = state.day.clone();
        let day_pane = div()
            .id("agenda-jour")
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .p(space::S6)
            .rounded(radius::PANEL)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S4)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().font_family(font::DISPLAY).text_size(px(24.)).text_color(t.text).child(day_title(&state.day)))
                            .child(meta(format!("{} rendez-vous", day_events.len()), cx))
                            .children(filter),
                    )
                    .child(
                        button("nouveau-rdv", "Nouveau rendez-vous", ButtonKind::Primary, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.open_form(Kind::Event { existing: None, day: day_for_new.clone() }, w, cx))),
                    ),
            )
            .child(self.agenda_actions(cx))
            .child(section_label("Au programme", cx))
            .child(
                div()
                    .id("agenda-liste")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(space::S4)
                    .child(list)
                    .child(section_label("Tâches du jour", cx))
                    .child(task_list),
            );

        let right = match self.render_agenda_tool(cx) {
            Some(tool) => tool,
            None => day_pane.into_any_element(),
        };
        div().id("agenda").size_full().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().gap(space::S4).child(month_pane).child(right)
    }
}

#[allow(clippy::too_many_arguments)]
fn row_event(
    list: &mut gpui::Div,
    i: usize,
    e: &Event,
    time: &str,
    hover: gpui::Hsla,
    t: &asterelle_ui::Theme,
    cx: &mut Context<Shell>,
    open: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) {
    let title: SharedString = e.title.clone().into();
    let detail = [e.category.as_str(), if e.repeat.is_some() { "répété" } else { "" }].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
    let row = div()
        .id(("rdv", i))
        .role(Role::Button)
        .aria_label(SharedString::from(format!("{time}, {}", e.title)))
        .tab_index(0)
        .min_h(px(52.))
        .px(space::S3)
        .py(space::S2)
        .flex()
        .items_center()
        .gap(space::S4)
        .rounded(radius::ROW)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .focus_visible(|s| s.border_1().border_color(t.accent))
        .on_click(cx.listener(move |this, _, w, cx| open(this, w, cx)))
        .child(div().w(px(96.)).flex_none().text_size(px(13.)).font_family(font::MONO).text_color(t.text_secondary).child(time.to_owned()))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .child(div().text_size(px(15.)).text_color(t.text).child(title))
                .when(!detail.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(t.text_muted).child(detail))),
        )
        .child(icon(Icon::Pencil, 16., t.text_muted));
    *list = std::mem::replace(list, div()).child(row);
}
