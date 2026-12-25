//! Accueil « Mon atelier » (fonction `sg` de la 0.8.2) : salutation, aujourd’hui,
//! actions rapides, activité, projets, tâches prioritaires, notes récentes, coworking,
//! musique et outils, rangés sur une grille de 12 colonnes. La disposition est gardée
//! sous la même clé que la 0.8.2 (`dashboard-layout-v1`) : ordre, visibilité, largeur.

use std::rc::Rc;
use std::sync::Arc;

use asterelle_core::Vault;
use asterelle_core::agenda as core_agenda;
use asterelle_studios::projects::{Project, Task, tasks};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use serde::Serialize;
use serde_json::Value;

use crate::{Shell, View};

pub const LAYOUT_KEY: &str = "dashboard-layout-v1";

/// `Vh` : identifiants et titres des blocs, dans l’ordre par défaut.
pub const WIDGETS: [(&str, &str); 10] = [
    ("welcome", "Mon atelier"),
    ("today", "Aujourd’hui"),
    ("start", "Actions rapides"),
    ("metrics", "Activité"),
    ("projects", "Mes projets"),
    ("priorities", "Tâches prioritaires"),
    ("recent", "Notes récentes"),
    ("team", "Coworking"),
    ("music", "Musique"),
    ("shortcuts", "Retrouver un outil"),
];

pub const SIZES: [(&str, &str); 3] = [("standard", "Par défaut"), ("wide", "Plus large"), ("narrow", "Plus étroit")];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Widget {
    pub id: String,
    pub hidden: bool,
    pub size: String,
}

pub fn title(id: &str) -> &'static str {
    WIDGETS.iter().find(|(k, _)| *k == id).map_or("", |(_, t)| t)
}

/// `Gh` : la disposition enregistrée, nettoyée, complétée par les blocs manquants.
pub fn layout(saved: Option<&Value>) -> Vec<Widget> {
    let mut out: Vec<Widget> = Vec::new();
    for e in saved.and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = e.get("id").and_then(Value::as_str) else { continue };
        if title(id).is_empty() || out.iter().any(|w| w.id == id) {
            continue;
        }
        let size = e.get("size").and_then(Value::as_str).filter(|s| SIZES.iter().any(|(k, _)| k == s)).unwrap_or("standard");
        out.push(Widget { id: id.into(), hidden: e.get("hidden") == Some(&Value::Bool(true)), size: size.into() });
    }
    for (id, _) in WIDGETS {
        if !out.iter().any(|w| w.id == id) {
            out.push(Widget { id: id.into(), hidden: false, size: "standard".into() });
        }
    }
    out
}

/// `Kh` : `hide`, `up`, `down`, une largeur, ou `reset` (tableau vide).
pub fn arrange(saved: Option<&Value>, id: &str, action: &str) -> Value {
    if action == "reset" {
        return Value::Array(Vec::new());
    }
    let mut list = layout(saved);
    let Some(i) = list.iter().position(|w| w.id == id) else { return saved.cloned().unwrap_or(Value::Array(Vec::new())) };
    if action == "hide" {
        list[i].hidden = !list[i].hidden;
    }
    if SIZES.iter().any(|(k, _)| *k == action) {
        list[i].size = action.into();
    }
    let o = match action {
        "up" => i.checked_sub(1),
        "down" if i + 1 < list.len() => Some(i + 1),
        _ => None,
    };
    if let Some(o) = o {
        list.swap(i, o);
    }
    serde_json::to_value(list).unwrap_or(Value::Array(Vec::new()))
}

/// Colonnes occupées sur 12, comme la feuille de style de la 0.8.2.
pub fn span(id: &str, size: &str, narrow_window: bool) -> usize {
    match size {
        "wide" => 12,
        _ if id == "welcome" || id == "projects" => 8,
        _ if id == "metrics" || id == "start" => 12,
        _ if narrow_window => 6,
        _ => 4,
    }
}

/// Range les blocs visibles en lignes de 12 colonnes.
pub fn rows(widgets: &[Widget], narrow_window: bool) -> Vec<Vec<(String, usize)>> {
    let mut out: Vec<Vec<(String, usize)>> = Vec::new();
    let mut used = 12;
    for w in widgets.iter().filter(|w| !w.hidden) {
        let s = span(&w.id, &w.size, narrow_window);
        if used + s > 12 {
            out.push(Vec::new());
            used = 0;
        }
        out.last_mut().expect("ligne").push((w.id.clone(), s));
        used += s;
    }
    out
}

/// `rg` : nombre au format français (espace fine insécable entre les milliers).
pub fn number_fr(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// `ig` : signe affiché sauf pour zéro.
pub fn signed(n: i64) -> String {
    match n {
        0 => "0".into(),
        n if n > 0 => format!("+{}", number_fr(n as usize)),
        n => format!("-{}", number_fr(n.unsigned_abs() as usize)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Metric {
    pub label: &'static str,
    pub total: usize,
    /// Éléments datés des 7 derniers jours.
    pub current: usize,
    /// Écart avec les 7 jours d’avant.
    pub change: i64,
}

/// `ag` : total, puis activité des 7 derniers jours comparée aux 7 précédents.
pub fn metric(label: &'static str, total: usize, days: impl IntoIterator<Item = i64>, today: i64) -> Metric {
    let mut counts = [0i64; 14];
    for d in days {
        let back = today - d;
        if (0..14).contains(&back) {
            counts[(13 - back) as usize] += 1;
        }
    }
    let recent: i64 = counts[7..].iter().sum();
    let before: i64 = counts[..7].iter().sum();
    Metric { label, total, current: recent as usize, change: recent - before }
}

/// Données calculées une fois par état du coffre et par jour.
pub struct Data {
    pub metrics: Vec<Metric>,
    /// Tâches ouvertes arrivées à échéance, de la plus ancienne à la plus récente.
    pub due: Vec<Task>,
    pub done: usize,
    pub total: usize,
    /// Chemin, titre et dossier des 4 dernières notes hors fiches de projet.
    pub recent: Vec<(String, String, String)>,
    /// Projet à reprendre (le plus récent encore actif).
    pub resume: Option<Project>,
}

pub type Cache = (Arc<Vault>, String, Rc<Data>);

fn today_days() -> i64 {
    let d = Local::now().date_naive();
    asterelle_core::date::days_from_civil(i64::from(d.year()), d.month(), i64::from(d.day()))
}

/// `de` : dossier d’une note, ou « Racine ».
pub fn folder_of(path: &str) -> String {
    path.rsplit_once('/').map_or_else(|| "Racine".to_owned(), |(f, _)| f.to_owned())
}

pub fn compute(vault: &Vault, today: &str, day: i64) -> Data {
    let notes = vault.notes();
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by(|&a, &b| notes[b].modified.cmp(&notes[a].modified).then_with(|| notes[a].path.cmp(&notes[b].path)));
    let projects: Vec<(usize, Project)> = order.iter().filter_map(|&i| Project::from_path(&notes[i].path).map(|p| (i, p))).collect();
    let all: Vec<(usize, Task)> = notes.iter().enumerate().flat_map(|(i, n)| tasks(&n.path, &n.text).into_iter().map(move |t| (i, t))).collect();
    let done: Vec<&(usize, Task)> = all.iter().filter(|(_, t)| t.done).collect();
    let edges: Vec<(usize, usize)> = vault.edges().map(|(a, b)| (a.0, b.0)).collect();
    let metrics = vec![
        metric("Projets", projects.len(), projects.iter().map(|(i, _)| notes[*i].modified), day),
        metric("Notes", notes.len(), notes.iter().map(|n| n.modified), day),
        metric("Liens", edges.len(), edges.iter().map(|&(a, b)| notes[a].modified.max(notes[b].modified)), day),
        metric("Tâches terminées", done.len(), done.iter().map(|(i, _)| notes[*i].modified), day),
    ];
    let mut due: Vec<Task> = all.iter().filter(|(_, t)| !t.done && t.due.as_deref().is_some_and(|d| d <= today)).map(|(_, t)| t.clone()).collect();
    due.sort_by(|a, b| a.due.cmp(&b.due));
    let recent = order
        .iter()
        .filter(|&&i| Project::from_path(&notes[i].path).is_none())
        .take(4)
        .map(|&i| (notes[i].path.clone(), notes[i].title.clone(), folder_of(&notes[i].path)))
        .collect();
    let resume = projects
        .iter()
        .find(|(i, _)| !asterelle_studios::projects::is_archived(&notes[*i].text))
        .map(|(_, p)| p.clone());
    Data { metrics, due, done: done.len(), total: all.len(), recent, resume }
}

/// État de l’accueil : panneau « Disposition » et projets tous affichés.
#[derive(Default)]
pub struct HomeState {
    pub arranging: bool,
    pub all_projects: bool,
    pub cache: std::cell::RefCell<Option<Cache>>,
}

const WEEKDAYS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const LETTERS: [&str; 7] = ["L", "M", "M", "J", "V", "S", "D"];
const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

impl Shell {
    pub(crate) fn home_layout(&self) -> Vec<Widget> {
        layout(self.kv.lock().unwrap().raw(LAYOUT_KEY))
    }

    /// Change la disposition et l’enregistre sous `dashboard-layout-v1`.
    pub fn arrange_home(&mut self, id: &str, action: &str, cx: &mut Context<Self>) {
        let mut kv = self.kv.lock().unwrap();
        let next = arrange(kv.raw(LAYOUT_KEY), id, action);
        let _ = kv.write(LAYOUT_KEY, next);
        drop(kv);
        cx.notify();
    }

    pub fn toggle_arranging(&mut self, cx: &mut Context<Self>) {
        self.home.arranging = !self.home.arranging;
        cx.notify();
    }

    pub(crate) fn home_data(&self) -> Rc<Data> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        if let Some((v, d, data)) = self.home.cache.borrow().as_ref()
            && Arc::ptr_eq(v, &self.vault)
            && *d == today
        {
            return data.clone();
        }
        let data = Rc::new(compute(&self.vault, &today, today_days()));
        *self.home.cache.borrow_mut() = Some((self.vault.clone(), today, data.clone()));
        data
    }

    fn open_agenda_day(&mut self, day: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(date) = core_agenda::parse_day(day) {
            self.agenda.jump(date);
        }
        self.go(View::Agenda, window, cx);
    }

    /// Salutation, nombre d’éléments à suivre et bouton « Disposition ».
    pub(crate) fn home_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let now = Local::now();
        let today = now.format("%Y-%m-%d").to_string();
        let attention = self.occurrences(&today, &today).len() + self.home_data().due.len();
        let date = format!("{} {} {}", WEEKDAYS[now.weekday().num_days_from_monday() as usize], now.day(), MONTHS[now.month0() as usize]);
        let greeting = if now.hour() < 5 || now.hour() >= 18 { "Bonsoir" } else { "Bonjour" };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(meta(date, cx))
                    .child(div().text_size(px(15.)).text_color(t.text_secondary).child(greeting)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .when(attention > 0, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space::S1)
                                .child(icon(Icon::Calendar, 16., t.text_secondary))
                                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!(
                                    "{} {}",
                                    number_fr(attention),
                                    if attention == 1 { "élément à suivre" } else { "éléments à suivre" }
                                ))),
                        )
                    })
                    .child(
                        button("accueil-disposition", "Disposition", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Settings, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_arranging(cx))),
                    ),
            )
            .into_any_element()
    }

    /// « Disposition de l’atelier » : visibilité, largeur et ordre de chaque bloc.
    pub(crate) fn home_arrange(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let list = self.home_layout();
        let n = list.len();
        let mut rows = div().flex().flex_col().gap(space::S1);
        for (i, w) in list.into_iter().enumerate() {
            let id = w.id.clone();
            let mut sizes = div().flex().gap(px(2.));
            for (k, label) in SIZES {
                let id = id.clone();
                let on = w.size == k;
                sizes = sizes.child(
                    button(SharedString::from(format!("taille-{}-{k}", w.id)), label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                        .aria_label(SharedString::from(format!("Largeur · {} · {label}", title(&w.id))))
                        .on_click(cx.listener(move |this, _, _, cx| this.arrange_home(&id, k, cx))),
                );
            }
            let (up, down, hide) = (id.clone(), id.clone(), id.clone());
            let visible = !w.hidden;
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S3)
                    .px(space::S3)
                    .py(space::S1)
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .child(
                        div()
                            .id(SharedString::from(format!("visible-{}", w.id)))
                            .role(Role::CheckBox)
                            .aria_selected(visible)
                            .aria_label(SharedString::from(title(&w.id)))
                            .tab_index(0)
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .cursor_pointer()
                            .child(icon(if visible { Icon::SquareCheck } else { Icon::Square }, 16., if visible { t.accent } else { t.text_muted }))
                            .child(div().text_size(px(14.)).text_color(if visible { t.text } else { t.text_muted }).child(title(&w.id)))
                            .on_click(cx.listener(move |this, _, _, cx| this.arrange_home(&hide, "hide", cx))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .child(sizes)
                            .child(
                                button(SharedString::from(format!("monter-{}", w.id)), "Monter", ButtonKind::Ghost, cx)
                                    .when(i == 0, |b| b.opacity(0.4))
                                    .on_click(cx.listener(move |this, _, _, cx| this.arrange_home(&up, "up", cx))),
                            )
                            .child(
                                button(SharedString::from(format!("descendre-{}", w.id)), "Descendre", ButtonKind::Ghost, cx)
                                    .when(i + 1 == n, |b| b.opacity(0.4))
                                    .on_click(cx.listener(move |this, _, _, cx| this.arrange_home(&down, "down", cx))),
                            ),
                    ),
            );
        }
        div()
            .id("disposition")
            .p(space::S5)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(card_title(Icon::SlidersHorizontal, "Disposition de l’atelier", cx))
            .child(rows)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(space::S2)
                    .child(button("disposition-reset", "Rétablir la disposition", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.arrange_home("", "reset", cx))))
                    .child(button("disposition-ok", "Terminer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.toggle_arranging(cx)))),
            )
            .into_any_element()
    }

    fn widget_card(&self, id: &'static str, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme();
        div().id(id).size_full().p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
    }

    fn row_button(&self, id: impl Into<gpui::ElementId>, ic: Icon, title: String, detail: String, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let hover = t.raised;
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .flex()
            .items_center()
            .gap(space::S3)
            .px(space::S2)
            .py(space::S2)
            .rounded(radius::CONTROL)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(icon(ic, 16., t.text_secondary))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(14.)).text_color(t.text).whitespace_nowrap().overflow_hidden().text_ellipsis().child(title))
                    .when(!detail.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(t.text_muted).whitespace_nowrap().overflow_hidden().text_ellipsis().child(detail))),
            )
    }

    fn inline_action(&self, id: &'static str, label: &'static str, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        button(id, label, ButtonKind::Ghost, cx).child(icon(Icon::ChevronRight, 16., t.text_secondary))
    }

    /// `eg` : la semaine, les rendez-vous et échéances du jour, les deux suivants.
    pub(crate) fn widget_today(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let now = Local::now();
        let today = now.date_naive();
        let key = core_agenda::day_key(today);
        let clock = format!("{:02}:{:02}", now.hour(), now.minute());
        let mut events = self.occurrences(&key, &key);
        events.sort_by(|a, b| a.time.cmp(&b.time));
        let next = events.iter().position(|e| e.time.is_empty() || e.time >= clock);
        let due: Vec<Task> = self.home_data().due.iter().filter(|t| t.due.as_deref() == Some(key.as_str())).cloned().collect();
        let monday = today - Duration::days(i64::from(today.weekday().num_days_from_monday()));
        let mut week = div().flex().gap(space::S1);
        for i in 0..7 {
            let day: NaiveDate = monday + Duration::days(i);
            let k = core_agenda::day_key(day);
            let on = day == today;
            let target = k.clone();
            week = week.child(
                div()
                    .id(("jour-semaine", i as usize))
                    .role(Role::Button)
                    .aria_label(SharedString::from(crate::agenda::day_title(&k)))
                    .when(on, |d| d.aria_selected(true))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .py(space::S1)
                    .rounded(radius::CONTROL)
                    .cursor_pointer()
                    .when(on, |d| d.bg(t.raised).border_1().border_color(t.accent))
                    .child(div().text_size(px(11.)).text_color(t.text_muted).child(LETTERS[i as usize]))
                    .child(div().text_size(px(14.)).text_color(if on { t.text } else { t.text_secondary }).child(day.day().to_string()))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_agenda_day(&target, w, cx))),
            );
        }
        let mut items: Vec<AnyElement> = Vec::new();
        for (i, e) in events.iter().enumerate() {
            let k = key.clone();
            let row = self
                .row_button(("aujourdhui-rdv", i), Icon::Clock, e.title.clone(), if e.time.is_empty() { "Journée".into() } else { e.time.clone() }, cx)
                .when(next == Some(i), |d| d.child(div().text_size(px(12.)).text_color(t.accent).child(tr("Prochain", cx))))
                .on_click(cx.listener(move |this, _, w, cx| this.open_agenda_day(&k, w, cx)));
            items.push(row.into_any_element());
        }
        for (i, task) in due.iter().enumerate() {
            let path = task.path.clone();
            items.push(
                self.row_button(("aujourdhui-tache", i), Icon::Check, task.label.clone(), "À faire aujourd’hui".into(), cx)
                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx)))
                    .into_any_element(),
            );
        }
        let empty = items.is_empty();
        items.truncate(3);
        let upcoming: Vec<core_agenda::Event> = {
            let from = core_agenda::day_key(today + Duration::days(1));
            let to = core_agenda::day_key(today + Duration::days(90));
            self.occurrences(&from, &to).into_iter().take(2).collect()
        };
        let head = div()
            .flex()
            .items_start()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(card_title(Icon::Calendar, "Aujourd’hui", cx))
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(WEEKDAYS[today.weekday().num_days_from_monday() as usize])),
            )
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(36.)).text_color(t.text).child(today.day().to_string()))
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(MONTHS[today.month0() as usize])),
            );
        let today_key = key.clone();
        self.widget_card("bloc-aujourdhui", cx)
            .child(head)
            .child(week)
            .child(div().flex().flex_col().gap(px(2.)).children(items).when(empty, |d| {
                d.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucun rendez-vous ni échéance", cx))).child(
                    div().flex().child(
                        button("aujourdhui-ajouter", "Ajouter un rendez-vous", ButtonKind::Ghost, cx)
                            .child(icon(Icon::Plus, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(move |this, _, w, cx| this.open_form(crate::forms::Kind::Event { existing: None, day: today_key.clone() }, w, cx))),
                    ),
                )
            }))
            .when(!upcoming.is_empty(), |d| {
                let mut list = div().flex().flex_col().gap(px(2.)).child(div().text_size(px(12.)).text_color(t.text_muted).child(tr("Prochains rendez-vous", cx)));
                for (i, e) in upcoming.iter().enumerate() {
                    let day = e.day.clone();
                    let detail = if e.time.is_empty() { crate::agenda::day_title(&e.day) } else { format!("{} · {}", crate::agenda::day_title(&e.day), e.time) };
                    list = list.child(
                        self.row_button(("prochain-rdv", i), Icon::Calendar, e.title.clone(), detail, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.open_agenda_day(&day, w, cx))),
                    );
                }
                d.child(list)
            })
            .child(div().flex().child(self.inline_action("voir-agenda", "Voir mon agenda", cx).on_click(cx.listener(|this, _, w, cx| this.go(View::Agenda, w, cx)))))
            .into_any_element()
    }

    /// « Commencer » : les quatre actions rapides de la 0.8.2.
    pub(crate) fn widget_start(&self, cx: &mut Context<Self>) -> AnyElement {
        use asterelle_studios::projects::Template;
        let t = cx.theme().clone();
        let tile = |id: &'static str, ic: Icon, label: &'static str, cx: &Context<Self>| {
            let hover = t.raised;
            div()
                .id(id)
                .role(Role::Button)
                .tab_index(0)
                .flex_1()
                .min_w(px(180.))
                .flex()
                .items_center()
                .gap(space::S3)
                .p(space::S3)
                .rounded(radius::CONTROL)
                .border_1()
                .border_color(t.hairline)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(icon(ic, 18., t.text_secondary))
                .child(div().flex_1().text_size(px(14.)).text_color(t.text).child(label))
                .child(icon(Icon::ChevronRight, 16., cx.theme().text_muted))
        };
        self.widget_card("bloc-commencer", cx)
            .child(card_title(Icon::Lightbulb, "Commencer", cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(tile("commencer-note", Icon::FilePlus, "Écrire une note", cx).on_click(cx.listener(|this, _, w, cx| this.open_form(crate::forms::Kind::NewNote, w, cx))))
                    .child(tile("commencer-roblox", Icon::Play, "Créer sur Roblox", cx).on_click(cx.listener(|this, _, w, cx| {
                        this.open_form(crate::forms::Kind::NewProject { template: Some(Template::Roblox) }, w, cx)
                    })))
                    .child(tile("commencer-cours", Icon::BookOpen, "Réviser un cours", cx).on_click(cx.listener(|this, _, _, cx| {
                        this.projets.family = 2;
                        cx.notify();
                    })))
                    .child(tile("commencer-journee", Icon::Calendar, "Organiser ma journée", cx).on_click(cx.listener(|this, _, w, cx| {
                        this.agenda = crate::agenda::AgendaState::today();
                        this.go(View::Agenda, w, cx)
                    }))),
            )
            .into_any_element()
    }

    /// « Activité » : quatre chiffres et leur écart sur 7 jours.
    pub(crate) fn widget_metrics(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let data = self.home_data();
        let mut line = div().flex().flex_wrap().gap(space::S3);
        for m in &data.metrics {
            line = line.child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .p(space::S4)
                    .rounded(radius::CARD)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(m.label))
                    .child(div().font_family(font::DISPLAY).text_size(px(30.)).line_height(px(36.)).text_color(t.text).child(number_fr(m.total)))
                    .child(
                        div()
                            .flex()
                            .gap(space::S1)
                            .text_size(px(12.))
                            .child(div().text_color(if m.change > 0 { t.accent } else { t.text_secondary }).child(signed(m.change)))
                            .child(div().text_color(t.text_muted).child(tr("sur 7 jours", cx))),
                    ),
            );
        }
        div().id("bloc-activite").aria_label(tr("Activité de l’atelier", cx)).child(line).into_any_element()
    }

    /// « Tâches prioritaires » : quatre échéances passées et la part de tâches finies.
    pub(crate) fn widget_priorities(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let data = self.home_data();
        let mut list = div().flex().flex_col().gap(px(2.));
        for (i, task) in data.due.iter().take(4).enumerate() {
            let path = task.path.clone();
            list = list.child(
                self.row_button(("prioritaire", i), Icon::Check, task.label.clone(), crate::agenda::day_title(task.due.as_deref().unwrap_or("")), cx)
                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
            );
        }
        if data.due.is_empty() {
            list = list.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucune tâche arrivée à échéance", cx)));
        }
        let ratio = if data.total == 0 { None } else { Some(((data.done as f64 / data.total as f64) * 100.).round() as usize) };
        self.widget_card("bloc-prioritaires", cx)
            .child(card_title(Icon::ListChecks, "Tâches prioritaires", cx))
            .child(list)
            .when_some(ratio, |d, r| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!("{} sur {} tâches terminées", data.done, data.total)))
                                .child(meta(format!("{r} %"), cx)),
                        )
                        .child(div().h(px(4.)).rounded(px(2.)).bg(t.raised).child(div().h_full().w(gpui::relative(r as f32 / 100.)).rounded(px(2.)).bg(t.accent))),
                )
            })
            .into_any_element()
    }

    /// « Notes récentes » : quatre notes hors fiches de projet.
    pub(crate) fn widget_recent(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let data = self.home_data();
        let mut list = div().flex().flex_col().gap(px(2.));
        for (i, (path, title, folder)) in data.recent.iter().enumerate() {
            let p = path.clone();
            list = list.child(self.row_button(("recente", i), Icon::File, title.clone(), folder.clone(), cx).on_click(cx.listener(move |this, _, w, cx| this.open_path(&p, w, cx))));
        }
        if data.recent.is_empty() {
            list = list.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Tes dernières notes apparaîtront ici", cx)));
        }
        self.widget_card("bloc-recentes", cx)
            .child(card_title(Icon::NotebookPen, "Notes récentes", cx))
            .child(list)
            .child(div().flex().child(self.inline_action("ouvrir-notes", "Ouvrir les notes", cx).on_click(cx.listener(|this, _, w, cx| this.go(View::Notes, w, cx)))))
            .into_any_element()
    }

    /// « Coworking » : la mission en cours, s’il y en a une.
    pub(crate) fn widget_team(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let active = self.coworking.as_ref().is_some_and(|c| c.read(cx).is_busy());
        self.widget_card("bloc-coworking", cx)
            .child(card_title(Icon::Terminal, "Coworking", cx))
            .child(div().text_size(px(14.)).text_color(t.text_secondary).child(if active { "1 agent actif" } else { "Aucun agent actif." }))
            .child(div().flex().child(self.inline_action("ouvrir-coworking", "Ouvrir le coworking", cx).on_click(cx.listener(|this, _, _, cx| this.open_coworking(cx)))))
            .into_any_element()
    }

    /// « Musique » : le favori en cours d’écoute ou les services pris en charge.
    pub(crate) fn widget_music(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let playing = self.music.playing.as_ref().and_then(|url| self.music.items.iter().find(|f| &f.link.url == url)).map(|f| f.title.clone());
        let line = playing.map_or_else(|| "Spotify, Apple Music et Deezer".to_owned(), |title| format!("Lecteur chargé · {title}"));
        self.widget_card("bloc-musique", cx)
            .child(card_title(Icon::Music, "Musique", cx))
            .child(div().text_size(px(14.)).text_color(t.text_secondary).child(line))
            .child(div().flex().child(self.inline_action("ouvrir-musique", "Ouvrir le lecteur", cx).on_click(cx.listener(|this, _, w, cx| this.run(crate::palette::Command::Music, w, cx)))))
            .into_any_element()
    }

    /// « Retrouver un outil ».
    pub(crate) fn widget_shortcuts(&self, cx: &mut Context<Self>) -> AnyElement {
        use crate::palette::Command;
        let tools: [(&'static str, Icon, &'static str, Command); 4] = [
            ("outil-idee", Icon::Inbox, "Noter une idée", Command::Capture),
            ("outil-liens", Icon::Orbit, "Explorer mes liens", Command::Go(View::Atlas)),
            ("outil-coworking", Icon::Terminal, "Ouvrir le coworking", Command::Coworking),
            ("outil-invitation", Icon::Link, "Ouvrir une invitation", Command::Invitation),
        ];
        let mut list = div().flex().flex_col().gap(px(2.));
        for (id, ic, label, command) in tools {
            list = list.child(
                self.row_button(id, ic, label.into(), String::new(), cx)
                    .aria_label(label)
                    .on_click(cx.listener(move |this, _, w, cx| this.run(command.clone(), w, cx))),
            );
        }
        self.widget_card("bloc-outils", cx).child(card_title(Icon::Hammer, "Retrouver un outil", cx)).child(list).into_any_element()
    }

    /// Projet à reprendre (bouton « Reprendre … » du bloc d’accueil).
    pub(crate) fn home_resume(&self) -> Option<Project> {
        self.home_data().resume.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn layout_is_cleaned_and_arranged_like_0_8_2() {
        let saved = json!([{"id": "music", "hidden": true, "size": "wide"}, {"id": "music"}, {"id": "inconnu"}, null, {"id": "today", "size": "énorme", "hidden": "oui"}]);
        let l = layout(Some(&saved));
        assert_eq!(l.len(), 10);
        assert_eq!((l[0].id.as_str(), l[0].hidden, l[0].size.as_str()), ("music", true, "wide"));
        assert_eq!((l[1].id.as_str(), l[1].hidden, l[1].size.as_str()), ("today", false, "standard"));
        assert_eq!(l[2].id, "welcome");
        assert_eq!(layout(None).iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), WIDGETS.map(|w| w.0));

        let up = arrange(None, "today", "up");
        assert_eq!(up[0]["id"], "today");
        assert_eq!(up[0].as_object().unwrap().keys().collect::<Vec<_>>(), ["id", "hidden", "size"]);
        assert_eq!(arrange(Some(&up), "today", "up"), up, "le premier ne monte plus");
        let hidden = arrange(Some(&up), "music", "hide");
        assert!(layout(Some(&hidden)).iter().find(|w| w.id == "music").unwrap().hidden);
        let wide = arrange(Some(&hidden), "recent", "wide");
        assert_eq!(layout(Some(&wide)).iter().find(|w| w.id == "recent").unwrap().size, "wide");
        let down = arrange(None, "shortcuts", "down");
        assert_eq!(layout(Some(&down)).last().unwrap().id, "shortcuts");
        assert_eq!(arrange(Some(&wide), "", "reset"), json!([]));
    }

    #[test]
    fn widgets_fill_rows_of_twelve_columns() {
        let wide = rows(&layout(None), false);
        let spans: Vec<Vec<usize>> = wide.iter().map(|r| r.iter().map(|(_, s)| *s).collect()).collect();
        assert_eq!(spans, [vec![8, 4], vec![12], vec![12], vec![8, 4], vec![4, 4, 4], vec![4]]);
        assert_eq!(wide[4].iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["recent", "team", "music"]);
        let narrow = rows(&layout(None), true);
        assert_eq!(narrow.iter().map(|r| r.iter().map(|(_, s)| *s).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec![8], vec![6], vec![12], vec![12], vec![8], vec![6, 6], vec![6, 6], vec![6]]);
    }

    #[test]
    fn metrics_compare_two_weeks() {
        let m = metric("Notes", 1234, [100, 100, 99, 94, 93, 92, 80], 100);
        assert_eq!((m.current, m.change), (4, 2));
        assert_eq!(number_fr(1234), "1\u{202f}234");
        assert_eq!((signed(3), signed(0), signed(-2)), ("+3".to_owned(), "0".to_owned(), "-2".to_owned()));
        assert_eq!(folder_of("Projets/Jeux/Idées.md"), "Projets/Jeux");
        assert_eq!(folder_of("Accueil.md"), "Racine");
    }
}
