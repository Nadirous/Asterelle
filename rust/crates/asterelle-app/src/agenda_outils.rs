//! Outils de l’agenda de la 0.8.2 : « Importer un agenda » (`Ng.importer`),
//! « Emploi du temps » (`Ng.timetable`), « Minuteur » (`Ln`), « Relier Google
//! Agenda » (`bv`) et « Exporter les rendez-vous (.ics) ».

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use asterelle_agents::calendar::{CalendarOAuth, Credentials, Endpoints, Status};
use asterelle_core::agenda::{self as core, Event, Imported};
use asterelle_core::profile::Settings;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use chrono::{Datelike, Duration, NaiveDate};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::minuteur::{self, Focus};
use crate::reglages::Secrets;
use crate::{Notice, Shell, View};

pub const ICS_NAME: &str = "Rendez-vous Asterelle.ics";
pub const EXPORTED: &str = "Rendez-vous exportés.";
pub const NOTHING: &str = "Ajoute un rendez-vous avant d’exporter l’agenda.";
pub const TOO_BIG: &str = "Choisis un fichier ou un texte ICS de moins de 2 Mo.";
pub const WAITING: &str = "En attente de l’autorisation dans le navigateur…";
pub const INTERRUPTED: &str = "Autorisation interrompue.";
pub const NO_STORAGE: &str = "Le stockage sécurisé est indisponible pour cette liaison.";
pub const NO_STORAGE_SAVE: &str = "Le stockage sécurisé est indisponible.";
pub const BAD_CONFIG: &str = "Choisis la configuration OAuth JSON du client pour ordinateur.";
pub const CHANGED: &str = "Le coffre actif a changé.";
pub const SETTINGS_KEY: &str = "calendarOAuth";

const DAYS: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
const MONTHS: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];

/// `Mg` : « lun. 14 déc. » (`Intl.DateTimeFormat('fr', {weekday, day, month: 'short'})`).
pub fn short_day(d: NaiveDate) -> String {
    format!("{} {} {}", DAYS[d.weekday().num_days_from_monday() as usize], d.day(), MONTHS[d.month0() as usize])
}

/// Lundi de la semaine du jour donné.
pub fn monday(day: &str) -> NaiveDate {
    let d = core::parse_day(day).unwrap_or_else(|| chrono::Local::now().date_naive());
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

pub struct ImportState {
    pub editor: Entity<TextEditor>,
    /// Texte vérifié : l’import ne part que s’il n’a pas changé depuis.
    pub checked: Option<String>,
    pub preview: Option<Imported>,
    pub status: String,
}

pub struct GoogleState {
    pub status: Status,
    pub available: bool,
    pub events: Vec<Event>,
    pub listed: bool,
    pub line: String,
    pub busy: bool,
    pub day: String,
    pub key: String,
    /// Page de consentement ouverte dans le navigateur.
    pub opened: String,
}

pub enum Tool {
    Import(ImportState),
    Week { start: NaiveDate, filter: String },
    Clock { title: Entity<TextEditor>, minutes: Entity<TextEditor> },
    Google(GoogleState),
    Tasks(crate::taches::TaskList),
}

/// Liaison Google gardée dans les réglages, protégée par le système (`settings.calendarOAuth`).
pub fn calendar_client(ends: Endpoints, settings: Option<Arc<Mutex<Settings>>>, secrets: Secrets) -> CalendarOAuth {
    let read_settings = settings.clone();
    let read = move || -> Option<Credentials> {
        let settings = read_settings.as_ref()?;
        if !(secrets.available)() {
            return None;
        }
        let stored = settings.lock().ok()?.values.get(SETTINGS_KEY)?.as_str()?.to_owned();
        let plain = (secrets.unprotect)(&stored).ok()?;
        serde_json::from_slice(&plain).ok()
    };
    let save = move |value: Option<&Credentials>| -> Result<(), String> {
        let Some(settings) = settings.as_ref() else {
            return if value.is_some() { Err(NO_STORAGE_SAVE.into()) } else { Ok(()) };
        };
        let mut s = settings.lock().map_err(|_| NO_STORAGE_SAVE.to_string())?;
        match value {
            Some(v) => {
                if !(secrets.available)() {
                    return Err(NO_STORAGE_SAVE.into());
                }
                let protected = (secrets.protect)(serde_json::to_string(v).unwrap_or_default().as_bytes()).map_err(|e| e.to_string())?;
                s.values.insert(SETTINGS_KEY.into(), Value::String(protected));
            }
            None => {
                s.values.remove(SETTINGS_KEY);
            }
        }
        s.persist().map_err(|e| e.to_string())
    };
    CalendarOAuth::new(ends, Box::new(read), Box::new(save))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl Shell {
    fn agenda_notice(&mut self, text: impl Into<String>, problem: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into().into(), problem });
        cx.notify();
    }

    /// Écrit l’agenda tout de suite : un second import lit déjà les rendez-vous ajoutés.
    fn store_events(&mut self, events: Vec<Event>, done: Option<&str>, cx: &mut Context<Self>) {
        match self.kv_write_events(events) {
            Ok(()) => {
                if let Some(done) = done {
                    self.agenda_notice(done, false, cx);
                }
            }
            Err(e) => self.agenda_notice(format!("Agenda non enregistré : {e}"), true, cx),
        }
        cx.notify();
    }

    pub fn agenda_tool_ref(&self) -> Option<&Tool> {
        self.agenda_tool.as_ref()
    }

    pub fn close_agenda_tool(&mut self, cx: &mut Context<Self>) {
        self.agenda_tool = None;
        cx.notify();
    }

    // Exporter ---------------------------------------------------------------

    pub fn export_calendar(&mut self, cx: &mut Context<Self>) {
        if self.events().is_empty() {
            return self.agenda_notice(NOTHING, false, cx);
        }
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(ICS_NAME));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                let _ = this.update(cx, |this, cx| this.export_calendar_to(path, cx));
            }
        })
        .detach();
    }

    pub fn export_calendar_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let events = self.events();
        if events.is_empty() {
            return self.agenda_notice(NOTHING, false, cx);
        }
        match std::fs::write(&path, core::calendar_file(&events, chrono::Utc::now())) {
            Ok(()) => self.agenda_notice(EXPORTED, false, cx),
            Err(e) => self.agenda_notice(format!("Export impossible : {e}"), true, cx),
        }
    }

    // Importer ---------------------------------------------------------------

    pub fn open_calendar_import(&mut self, cx: &mut Context<Self>) {
        let editor = cx.new(|cx| TextEditor::new("", cx).placeholder("Colle ici le contenu ICS"));
        self.agenda_tool = Some(Tool::Import(ImportState { editor, checked: None, preview: None, status: String::new() }));
        cx.notify();
    }

    pub fn choose_calendar_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Importer un agenda".into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = answer.await
                && !paths.is_empty()
            {
                let path = paths.remove(0);
                let _ = this.update(cx, |this, cx| this.load_calendar_file(path, cx));
            }
        })
        .detach();
    }

    /// Fichier d’agenda de 2 Mo au plus, versé dans la zone de texte.
    pub fn load_calendar_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let text = std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= 2_000_000).and_then(|_| std::fs::read(&path).ok());
        let Some(Tool::Import(st)) = self.agenda_tool.as_mut() else { return };
        match text {
            Some(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                st.editor.update(cx, |e, cx| e.set_text(text, cx));
                st.checked = None;
                st.preview = None;
                st.status.clear();
            }
            None => st.status = TOO_BIG.into(),
        }
        cx.notify();
    }

    /// « Vérifier le fichier » puis, sur le même texte, « Importer les rendez-vous ».
    pub fn submit_calendar_import(&mut self, cx: &mut Context<Self>) {
        let events = self.events();
        let Some(Tool::Import(st)) = self.agenda_tool.as_mut() else { return };
        let text = st.editor.read(cx).text().trim().to_owned();
        if text.len() > 2_000_000 {
            st.status = TOO_BIG.into();
            return cx.notify();
        }
        let confirmed = st.checked.as_deref() == Some(text.as_str()) && st.preview.as_ref().is_some_and(|p| !p.entries.is_empty());
        match core::read_calendar(&text, &events, crate::forms::uuid_like_counter()) {
            Err(e) => {
                st.status = e.to_string();
                st.preview = None;
                st.checked = None;
            }
            Ok(found) if confirmed => {
                let first = found.entries.first().cloned();
                let mut all = events;
                all.extend(found.entries);
                self.agenda_tool = None;
                self.store_events(all, Some("Rendez-vous importés"), cx);
                if let Some(e) = first {
                    self.select_agenda_day(&e);
                }
            }
            Ok(found) => {
                st.status.clear();
                st.checked = (!found.entries.is_empty()).then_some(text);
                st.preview = Some(found);
            }
        }
        cx.notify();
    }

    /// `finish` : le jour de la première occurrence devient le jour choisi.
    fn select_agenda_day(&mut self, e: &Event) {
        let shown = core::events_between(std::slice::from_ref(e), &core::shift_day(&e.day, -1), &core::shift_day(&e.day, 1), &core::local_zone());
        let day = shown.first().map(|s| s.occurrence.clone().unwrap_or_else(|| s.day.clone())).unwrap_or_else(|| e.day.clone());
        if let Some(d) = core::parse_day(&day) {
            self.agenda.day = day;
            self.agenda.month = d.with_day(1).unwrap_or(d);
        }
    }

    // Emploi du temps --------------------------------------------------------

    pub fn open_timetable(&mut self, cx: &mut Context<Self>) {
        self.agenda_tool = Some(Tool::Week { start: monday(&self.agenda.day), filter: String::new() });
        cx.notify();
    }

    pub fn shift_timetable(&mut self, by: i64, cx: &mut Context<Self>) {
        if let Some(Tool::Week { start, .. }) = self.agenda_tool.as_mut() {
            *start += Duration::days(by);
        }
        cx.notify();
    }

    pub fn filter_timetable(&mut self, category: &str, cx: &mut Context<Self>) {
        if let Some(Tool::Week { filter, .. }) = self.agenda_tool.as_mut() {
            *filter = category.to_owned();
        }
        cx.notify();
    }

    /// Rendez-vous de la semaine et catégories, comme `timetable`.
    pub fn timetable(&self, start: NaiveDate) -> (Vec<Event>, Vec<String>) {
        let end = start + Duration::days(6);
        let rows = core::events_between(&self.events(), &core::day_key(start), &core::day_key(end), &core::local_zone());
        let mut cats: Vec<String> = rows.iter().map(category).collect();
        cats.sort_by(|a, b| asterelle_studios::budget::collate(a, b));
        cats.dedup();
        (rows, cats)
    }

    // Minuteur ---------------------------------------------------------------

    fn vault_value(&self) -> Value {
        Value::String(self.vault_key.clone())
    }

    pub fn open_focus_clock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let suggested = self.vault.note(self.note).title.clone();
        let title = cx.new(|cx| TextEditor::new(suggested, cx).single_line("Ex. Réviser mon cours"));
        let minutes = cx.new(|cx| TextEditor::new("25", cx).single_line("25"));
        self.agenda_tool = Some(Tool::Clock { title, minutes });
        if self.view != View::Agenda {
            self.go(View::Agenda, window, cx);
        }
        cx.notify();
    }

    pub fn start_focus(&mut self, cx: &mut Context<Self>) {
        let Some(Tool::Clock { title, minutes }) = self.agenda_tool.as_ref() else { return };
        let (title, minutes) = (title.read(cx).text().to_owned(), minutes.read(cx).text().to_owned());
        let vault = self.vault_value();
        if self.focus.start(&title, &minutes, vault, self.focus_now()) {
            self.save_focus(cx);
            self.watch_focus(cx);
        }
        cx.notify();
    }

    pub fn toggle_focus(&mut self, cx: &mut Context<Self>) {
        let now = self.focus_now();
        self.focus.toggle(now);
        self.save_focus(cx);
        self.watch_focus(cx);
        cx.notify();
    }

    pub fn stop_focus(&mut self, cx: &mut Context<Self>) {
        self.focus.stop();
        self.save_focus(cx);
        cx.notify();
    }

    /// Horloge du minuteur ; les tests la fixent.
    pub fn focus_now(&self) -> i64 {
        self.focus_clock.unwrap_or_else(now_ms)
    }

    pub fn set_focus_clock(&mut self, ms: i64, cx: &mut Context<Self>) {
        self.focus_clock = Some(ms);
        self.tick_focus(cx);
    }

    pub fn tick_focus(&mut self, cx: &mut Context<Self>) {
        if let Some(title) = self.focus.tick(self.focus_now()) {
            self.save_focus(cx);
            self.agenda_notice(format!("Session terminée · {title}"), false, cx);
        }
        cx.notify();
    }

    fn save_focus(&mut self, cx: &mut Context<Self>) {
        let value = serde_json::to_value(&self.focus).unwrap_or(Value::Null);
        if self.kv.lock().unwrap().write(minuteur::KEY, value).is_err() {
            self.agenda_notice(minuteur::SAVE_FAILED, true, cx);
        }
    }

    pub(crate) fn load_focus(&mut self) {
        let raw = self.kv.lock().unwrap().raw(minuteur::KEY).cloned();
        self.focus = Focus::read(raw.as_ref());
    }

    /// Rafraîchit le décompte tant qu’une session tourne.
    pub(crate) fn watch_focus(&mut self, cx: &mut Context<Self>) {
        if !self.focus.running() || self.focus_watching || self.focus_clock.is_some() {
            return;
        }
        self.focus_watching = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(450)).await;
                let go_on = this.update(cx, |this, cx| {
                    this.tick_focus(cx);
                    let running = this.focus.running();
                    if !running {
                        this.focus_watching = false;
                    }
                    running
                });
                if !go_on.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    // Google Agenda ----------------------------------------------------------

    pub fn calendar_available(&self) -> bool {
        self.profile.is_some() && (self.secrets.available)()
    }

    pub fn open_calendar_link(&mut self, cx: &mut Context<Self>) {
        let status = self.calendar.status();
        let (day, key, available) = (self.agenda.day.clone(), self.vault_key.clone(), self.calendar_available());
        let line = status.failure.clone();
        self.agenda_tool = Some(Tool::Google(GoogleState { status, available, events: Vec::new(), listed: false, line, busy: false, day, key, opened: String::new() }));
        cx.notify();
    }

    fn google(&mut self) -> Option<&mut GoogleState> {
        match self.agenda_tool.as_mut() {
            Some(Tool::Google(g)) => Some(g),
            _ => None,
        }
    }

    pub fn choose_calendar_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.calendar_available() {
            if let Some(g) = self.google() {
                g.line = NO_STORAGE.into();
            }
            return cx.notify();
        }
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choisir la configuration Google OAuth pour ordinateur".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = answer.await
                && !paths.is_empty()
            {
                let path = paths.remove(0);
                let _ = this.update(cx, |this, cx| this.connect_calendar_file(path, cx));
            }
        })
        .detach();
    }

    pub fn connect_calendar_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let config = std::fs::symlink_metadata(&path)
            .ok()
            .filter(|m| m.is_file() && m.len() <= 32_000)
            .and_then(|_| std::fs::read_to_string(&path).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok());
        match config {
            Some(config) => self.connect_calendar(config, cx),
            None => {
                if let Some(g) = self.google() {
                    g.line = BAD_CONFIG.into();
                }
                cx.notify();
            }
        }
    }

    /// `calendar-oauth:start` puis l’attente du navigateur (`watch`).
    pub fn connect_calendar(&mut self, config: Value, cx: &mut Context<Self>) {
        if !self.calendar_available() {
            if let Some(g) = self.google() {
                g.line = NO_STORAGE.into();
            }
            return cx.notify();
        }
        let mut opened = String::new();
        let result = self.calendar.approve(&config, |url| {
            opened = url.to_owned();
            Ok(())
        });
        match result {
            Ok(status) => {
                if !opened.is_empty() && !cfg!(test) {
                    cx.open_url(&opened);
                }
                if let Some(g) = self.google() {
                    g.status = status;
                    g.line = WAITING.into();
                    g.opened = opened;
                }
                self.watch_calendar(cx);
            }
            Err(e) => {
                if let Some(g) = self.google() {
                    g.line = e;
                }
            }
        }
        cx.notify();
    }

    fn watch_calendar(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(1100)).await;
                let go_on = this.update(cx, |this, cx| this.calendar_poll(cx));
                if !go_on.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Un tour de `watch` ; rend vrai tant qu’il faut encore attendre.
    pub fn calendar_poll(&mut self, cx: &mut Context<Self>) -> bool {
        let status = self.calendar.status();
        let Some(g) = self.google() else { return false };
        if status.linked {
            self.open_calendar_link(cx);
            return false;
        }
        if !status.connecting {
            g.line = if status.failure.is_empty() { INTERRUPTED.into() } else { status.failure.clone() };
            g.status = status;
            cx.notify();
            return false;
        }
        true
    }

    pub fn list_calendar_events(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let calendar = self.calendar.clone();
        let Some(g) = self.google() else { return };
        if g.busy {
            return;
        }
        g.busy = true;
        let day = g.day.clone();
        let task = cx.background_spawn(async move { calendar.list(&day) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| this.show_calendar_events(result, cx));
        })
        .detach();
        cx.notify();
    }

    pub fn show_calendar_events(&mut self, result: Result<Vec<Value>, String>, cx: &mut Context<Self>) {
        let Some(g) = self.google() else { return };
        g.busy = false;
        match result {
            Ok(rows) => {
                let events: Vec<Event> = rows.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
                g.events = core::events_between(&events, "1900-01-01", "2199-12-31", &core::local_zone());
                g.listed = true;
            }
            Err(e) => g.line = e,
        }
        cx.notify();
    }

    /// « Importer les événements dans le coffre » : les UID déjà présents sont ignorés.
    pub fn commit_calendar_events(&mut self, cx: &mut Context<Self>) {
        let key = self.vault_key.clone();
        let mut all = self.events();
        let Some(g) = self.google() else { return };
        if g.key != key {
            g.line = CHANGED.into();
            return cx.notify();
        }
        let mut seen: std::collections::HashSet<String> = all.iter().map(|e| e.uid.clone()).collect();
        let mut added = 0;
        let mut next = crate::forms::uuid_like_counter();
        for e in g.events.clone() {
            if seen.contains(&e.uid) {
                continue;
            }
            seen.insert(e.uid.clone());
            if let Ok(entry) = core::calendar_entry(Event { id: next(), occurrence: None, original_time: None, ..e }) {
                all.push(entry);
                added += 1;
            }
        }
        g.line = format!("{added} événements importés.");
        self.store_events(all, None, cx);
    }

    pub fn disconnect_calendar(&mut self, cx: &mut Context<Self>) {
        match self.calendar.disconnect() {
            Ok(()) => self.open_calendar_link(cx),
            Err(e) => {
                if let Some(g) = self.google() {
                    g.line = e;
                }
                cx.notify();
            }
        }
    }

    // Rendu ------------------------------------------------------------------

    /// Bandeau des actions sous l’en-tête du jour.
    pub(crate) fn agenda_actions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_events = !self.events().is_empty();
        div()
            .flex()
            .flex_wrap()
            .gap(space::S2)
            .child(button("agenda-taches", "Tâches du coffre", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.open_task_list(cx))))
            .child(button("agenda-semaine", "Emploi du temps", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.open_timetable(cx))))
            .child(button("agenda-minuteur", "Minuteur", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.open_focus_clock(w, cx))))
            .child(button("agenda-importer", "Importer un agenda", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.open_calendar_import(cx))))
            .child(button("agenda-google", "Relier Google Agenda", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.open_calendar_link(cx))))
            .when(has_events, |d| {
                d.child(button("agenda-exporter", "Exporter les rendez-vous (.ics)", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export_calendar(cx))))
            })
    }

    pub(crate) fn render_agenda_tool(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.theme().clone();
        let tasks = matches!(self.agenda_tool, Some(Tool::Tasks(_))).then(|| self.tasks_body(cx));
        let tool = self.agenda_tool.as_ref()?;
        let (title, body): (&str, AnyElement) = match tool {
            Tool::Import(st) => ("Importer un agenda ICS", self.import_body(st, cx)),
            Tool::Week { start, filter } => ("Emploi du temps", self.week_body(*start, filter, cx)),
            Tool::Clock { title, minutes } => (minuteur::TITLE, self.clock_body(title.clone(), minutes.clone(), cx)),
            Tool::Google(g) => ("Relier Google Agenda", self.google_body(g, cx)),
            Tool::Tasks(_) => ("Tâches du coffre", tasks?),
        };
        let close = button("agenda-outil-fermer", "Revenir au jour", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_agenda_tool(cx)));
        Some(
            div()
                .id("agenda-outil")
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
                .child(div().flex().child(close))
                .child(div().font_family(font::DISPLAY).text_size(px(24.)).line_height(px(30.)).text_color(t.text).child(title))
                .child(div().id("agenda-outil-contenu").flex_1().min_h(px(0.)).overflow_y_scroll().child(body))
                .into_any_element(),
        )
    }

    fn import_body(&self, st: &ImportState, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let ready = st.checked.is_some();
        let mut col = div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(
                div()
                    .flex()
                    .child(button("ics-fichier", "Choisir un fichier .ics", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.choose_calendar_file(w, cx)))),
            )
            .child(field("Ou colle le contenu ICS", div().min_h(px(160.)).child(st.editor.clone()), cx));
        if let Some(p) = &st.preview {
            let mut list = div().flex().flex_col().gap(space::S1);
            for e in p.entries.iter().take(8) {
                list = list.child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!("{} · {}", e.day, e.title)));
            }
            col = col
                .child(div().text_size(px(14.)).text_color(t.text).child(format!(
                    "{} nouveaux rendez-vous · {} doublons · {} lignes de rendez-vous ignorées",
                    p.entries.len(),
                    p.duplicates,
                    p.skipped
                )))
                .child(list);
        }
        col.when(!st.status.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.text).child(st.status.clone())))
            .child(
                div().flex().child(
                    button("ics-valider", if ready { "Importer les rendez-vous" } else { "Vérifier le fichier" }, ButtonKind::Primary, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.submit_calendar_import(cx))),
                ),
            )
            .into_any_element()
    }

    fn week_body(&self, start: NaiveDate, filter: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let (rows, cats) = self.timetable(start);
        let end = start + Duration::days(6);
        let nav = div()
            .flex()
            .items_center()
            .gap(space::S2)
            .child(button("semaine-precedente", "Semaine précédente", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.shift_timetable(-7, cx))))
            .child(div().text_size(px(14.)).text_color(t.text).child(format!("{} – {}", short_day(start), short_day(end))))
            .child(button("semaine-suivante", "Semaine suivante", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.shift_timetable(7, cx))));
        let mut chips = div().flex().flex_wrap().gap(space::S1).child(
            button("categorie-toutes", "Toutes les catégories", if filter.is_empty() { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                .on_click(cx.listener(|this, _, _, cx| this.filter_timetable("", cx))),
        );
        for (i, c) in cats.iter().enumerate() {
            let value = c.clone();
            chips = chips.child(
                button(("categorie", i), c.clone(), if filter == c { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.filter_timetable(&value, cx))),
            );
        }
        let mut days = div().flex().flex_col().gap(space::S2);
        for n in 0..7 {
            let d = start + Duration::days(n);
            let key = core::day_key(d);
            let mut list = div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S1);
            let mut any = false;
            for e in rows.iter().filter(|e| e.day == key && (filter.is_empty() || category(e) == filter)) {
                any = true;
                list = list.child(
                    div()
                        .flex()
                        .flex_col()
                        .px(space::S3)
                        .py(space::S2)
                        .rounded(radius::CONTROL)
                        .bg(t.raised)
                        .child(div().text_size(px(14.)).text_color(t.text).child(e.title.clone()))
                        .child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("{} · {}", core::time_label(e), category(e)))),
                );
            }
            if !any {
                list = list.child(div().h(px(36.)).flex().items_center().text_size(px(13.)).text_color(t.text_muted).child(tr("Rien de prévu", cx)));
            }
            days = days.child(
                div()
                    .flex()
                    .gap(space::S4)
                    .py(space::S2)
                    .border_b_1()
                    .border_color(t.hairline)
                    .child(div().w(px(112.)).flex_none().pt(space::S2).font_family(font::MONO).text_size(px(13.)).text_color(t.text_secondary).child(short_day(d)))
                    .child(list),
            );
        }
        div().flex().flex_col().gap(space::S4).child(nav).child(chips).child(days).into_any_element()
    }

    fn clock_body(&self, title: Entity<TextEditor>, minutes: Entity<TextEditor>, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut col = div().flex().flex_col().gap(space::S4).max_w(px(560.));
        if let Some(a) = &self.focus.active {
            let left = minuteur::label(self.focus.remaining(self.focus_now()));
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .p(space::S5)
                    .rounded(radius::CARD)
                    .bg(t.raised)
                    .child(div().text_size(px(16.)).text_color(t.text).child(a.title.clone()))
                    .child(div().font_family(font::MONO).text_size(px(48.)).line_height(px(56.)).text_color(t.text).child(left))
                    .child(
                        div()
                            .flex()
                            .gap(space::S2)
                            .child(
                                button("minuteur-pause", if a.end.is_some() { "Mettre en pause" } else { "Reprendre" }, ButtonKind::Primary, cx)
                                    .on_click(cx.listener(|this, _, _, cx| this.toggle_focus(cx))),
                            )
                            .child(button("minuteur-arreter", "Arrêter la session", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.stop_focus(cx)))),
                    ),
            );
        } else {
            col = col
                .child(field("Sur quoi veux-tu travailler ?", title, cx))
                .child(field("Durée en minutes", minutes, cx))
                .child(div().flex().child(button("minuteur-demarrer", "Démarrer le minuteur", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.start_focus(cx)))));
        }
        let vault = self.vault_value();
        let done = self.focus.recent(&vault);
        if !done.is_empty() {
            let mut list = div().flex().flex_col().gap(space::S1).child(crate::section_label("Sessions terminées", cx));
            for d in done {
                let day = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(d.finished)
                    .map(|x| crate::agenda::day_title(&core::day_key(x.with_timezone(&chrono::Local).date_naive())))
                    .unwrap_or_default();
                list = list.child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!("{} · {} min · {}", d.title, d.duration / minuteur::MINUTE, day)));
            }
            col = col.child(list);
        }
        col.into_any_element()
    }

    fn google_body(&self, g: &GoogleState, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let small = |s: &str| div().text_size(px(14.)).line_height(px(22.)).text_color(t.text_secondary).child(s.to_owned());
        let mut col = div().flex().flex_col().gap(space::S3).max_w(px(640.)).child(small("L’accès en lecture se renouvelle lorsque tu consultes ton agenda depuis Asterelle"));
        if g.status.linked {
            col = col.child(small("Google Agenda est relié")).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(
                        button("google-evenements", "Voir les événements du mois", ButtonKind::Primary, cx)
                            .when(g.busy, |b| b.opacity(0.5))
                            .on_click(cx.listener(|this, _, w, cx| this.list_calendar_events(w, cx))),
                    )
                    .child(button("google-deconnecter", "Déconnecter Google Agenda", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.disconnect_calendar(cx)))),
            );
        } else {
            col = col.child(small("Choisis le fichier JSON d’un client OAuth Google de type Application de bureau, puis autorise la lecture dans ton navigateur"));
            col = if g.available {
                col.child(div().flex().child(
                    button("google-config", "Choisir la configuration OAuth", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.choose_calendar_config(w, cx))),
                ))
            } else {
                col.child(small("Le coffre de clés du système est indisponible"))
            };
        }
        if g.listed {
            if g.events.is_empty() {
                col = col.child(small("Aucun événement dans cette période"));
            } else {
                let mut list = div().flex().flex_col().gap(space::S1);
                for e in &g.events {
                    list = list.child(div().text_size(px(13.)).text_color(t.text).child(format!("{} · {} · {}", e.day, e.time, e.title)));
                }
                col = col.child(list).child(
                    div().flex().child(
                        button("google-importer", "Importer les événements dans le coffre", ButtonKind::Secondary, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.commit_calendar_events(cx))),
                    ),
                );
            }
        }
        col.when(!g.line.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.text).child(g.line.clone()))).into_any_element()
    }
}

/// Catégorie affichée (« Sans catégorie » si vide).
pub fn category(e: &Event) -> String {
    if e.category.is_empty() { "Sans catégorie".into() } else { e.category.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_shown_like_intl_fr_short() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        assert_eq!(short_day(d), "lun. 14 déc.");
        assert_eq!(short_day(NaiveDate::from_ymd_opt(2027, 2, 7).unwrap()), "dim. 7 févr.");
        assert_eq!(monday("2026-12-20"), d);
        assert_eq!(monday("2026-12-14"), d);
    }
}
