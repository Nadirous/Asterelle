//! Actions sur le coffre et feuilles de formulaire : créer, renommer, mettre à la
//! corbeille, capturer, rendez-vous. Les écritures passent par le `Store` en
//! arrière-plan ; un coffre en mémoire est modifié directement.

use std::sync::Arc;

use asterelle_core::agenda::Event;
use asterelle_core::disk::Saved;
use asterelle_core::{Note, NoteId, Vault};
use asterelle_ui::scene;
use asterelle_ui::theme::{ActiveTheme, radius};
use gpui::prelude::FluentBuilder;
use gpui::{AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px};

use crate::forms::{self, Form, FormEvent, Kind, Submit};

/// Suite d’une écriture : le shell et si elle a réussi.
pub(crate) type AfterOp = Box<dyn FnOnce(&mut Shell, bool, &mut Context<Shell>)>;
use crate::{Notice, Shell, catalog};

/// Opération sur un fichier du coffre.
pub(crate) enum Op {
    /// Écrit un texte ; `expected` vaut `None` pour une création.
    Write { path: String, text: String, expected: Option<String> },
    Move { from: String, to: String, rev: String },
    Trash { path: String, rev: String },
    /// Fichier du projet qui n’est pas une note.
    TrashFile { path: String },
    TrashProject { path: String, rev: String },
    Import { main: String, notes: Vec<(String, String)> },
}

/// Dossier des captures et des réponses gardées.
pub(crate) const INBOX: &str = "Boîte de réception";

impl Shell {
    pub fn open_form(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        self.duo_open = false;
        let form = cx.new(|cx| Form::new(kind, cx));
        self.form_subscription = Some(cx.subscribe_in(&form, window, Self::on_form));
        self.form = Some(form);
        cx.notify();
    }

    /// Fermeture du formulaire pour les outils de capture.
    pub fn close_form_public(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_form(window, cx);
    }

    /// Remplace les rendez-vous du coffre (captures, import).
    pub fn kv_write_events(&mut self, events: Vec<Event>) -> anyhow::Result<()> {
        self.kv.lock().unwrap().write(&format!("events:{}", self.vault_key), events)
    }

    /// Affiche un jour précis dans l’agenda et le journal.
    pub fn show_agenda_day(&mut self, year: i32, month: u32, day: u32) {
        if let Some(date) = chrono::NaiveDate::from_ymd_opt(year, month, day) {
            self.agenda.jump(date);
            self.journal.day = asterelle_core::agenda::day_key(date);
            self.journal.reset();
        }
    }

    pub(crate) fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form = None;
        self.form_subscription = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn on_form(&mut self, _: &Entity<Form>, event: &FormEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FormEvent::Close => self.close_form(window, cx),
            FormEvent::FindSlots => self.find_slots(cx),
            FormEvent::Submit(submit) => {
                let submit = submit.clone();
                self.close_form(window, cx);
                self.run_submit(submit, window, cx);
            }
        }
    }

    pub fn run_submit(&mut self, submit: Submit, window: &mut Window, cx: &mut Context<Self>) {
        match submit {
            Submit::NewNote { folder, title } => {
                let path = asterelle_core::store::free_path(&self.vault, &folder, &title);
                let text = format!("# {title}\n\n");
                self.apply_op(Op::Write { path: path.clone(), text, expected: None }, Some(path), "Note créée", window, cx);
            }
            Submit::Rename { note, to } => {
                let from = self.vault.note(note).path.clone();
                let rev = self.revs.get(note.0).cloned().unwrap_or_default();
                self.apply_op(Op::Move { from, to: to.clone(), rev }, Some(to), "Note déplacée", window, cx);
            }
            Submit::ClaudeResult { folder, title, reply } => {
                let path = asterelle_core::store::free_path(&self.vault, &folder, &title);
                let name = path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".md").to_owned();
                self.coworking_open = false;
                let write = Op::Write { path: path.clone(), text: format!("# {name}\n\n{reply}\n"), expected: None };
                self.apply_op(write, Some(path), "Réponse enregistrée dans le coffre", window, cx);
            }
            Submit::ProjectFiles(act) => self.project_files_act(act, window, cx),
            Submit::Trash { note } => {
                let path = self.vault.note(note).path.clone();
                let rev = self.revs.get(note.0).cloned().unwrap_or_default();
                self.apply_op(Op::Trash { path, rev }, None, "Note mise à la corbeille", window, cx);
            }
            Submit::RobloxPlace { label, place } => self.add_roblox_place(&label, &place, window, cx),
            Submit::Routines { lists } => self.save_routines(lists, cx),
            Submit::Forecast { book } => self.save_forecast(*book, window, cx),
            Submit::Budget { base, book, on } => self.save_budget(*base, *book, on, window, cx),
            Submit::BudgetSimulation { movements } => self.simulate_budget(movements, cx),
            Submit::Stock { base, book } => self.save_stock(*base, *book, window, cx),
            Submit::Homework { base, book, op, id } => self.save_homework(*base, *book, op, id, window, cx),
            Submit::Task { source, text, created } => self.save_task(*source, text, created, window, cx),
            Submit::TaskSlot { source, day, time, slot } => self.reserve_slot(*source, day, time, slot, window, cx),
            Submit::Drawing { base, outcome } => self.save_drawing_outcome(&base, outcome, window, cx),
            Submit::Study { base, outcome } => self.save_study_outcome(&base, outcome, window, cx),
            s @ Submit::Level { .. } => self.run_level_submit(s, cx),
            s @ Submit::Scene { .. } => self.submit_scene(s, window, cx),
            Submit::Layout { base, outcome } => self.save_layout(*base, *outcome, window, cx),
            Submit::LayoutPair { title, body } => self.set_layout_pair(title, body, cx),
            Submit::Finance { base, data, active } => self.save_finance(*base, *data, active, window, cx),
            Submit::Venture { base, data, active, done } => self.save_venture(*base, *data, active, done, window, cx),
            Submit::Team { base, book, active, check } => self.save_team(*base, *book, active, check, window, cx),
            Submit::Tables(edit) => self.change_tables(*edit, window, cx),
            Submit::Article { title, text } => self.keep_article(&title, text, window, cx),
            Submit::Share { title, role, expires, host } => self.create_invitation(title, role, expires, host, cx),
            Submit::FinancePreview { base, entries, duplicates } => self.preview_finance(*base, entries, duplicates, window, cx),
            Submit::Version { name, kind } => self.create_version(&name, &kind, cx),
            Submit::VersionRestore => self.restore_versions(cx),
            Submit::Capture { text } => {
                let stamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true).replace([':', '.'], "-");
                let rules = self.capture_rules();
                let folder = asterelle_studios::inbox::folder(&rules, &text);
                let path = format!("{folder}/Capture {stamp}.md");
                let body = format!("# Capture rapide\n\n{text}\n");
                let done = if folder == INBOX { "Idée ajoutée à la boîte de réception".to_owned() } else { format!("Idée ajoutée à {folder}") };
                self.apply_op(Op::Write { path, text: body, expected: None }, None, done, window, cx);
            }
            Submit::Event(event) => self.save_event(*event, cx),
            Submit::DeleteEvent(id) => {
                let base = id.split('|').next().unwrap_or("").to_owned();
                match self.events().into_iter().find(|e| e.id == base) {
                    Some(e) if self.prefs.values["confirmDelete"] == serde_json::json!(true) => {
                        self.open_form(crate::forms::Kind::EventDelete { id, title: e.title }, window, cx)
                    }
                    _ => self.delete_event(&id, cx),
                }
            }
            Submit::DeleteEventNow(id) => self.delete_event(&id, cx),
            Submit::PrefText { target, text } => self.submit_pref_text(&target, text, cx),
            Submit::Backup { passphrase, hours } => self.configure_backup(passphrase, hours, window, cx),
            Submit::Restore { passphrase } => self.restore_backup(passphrase, window, cx),
            Submit::StudyCard { id, card } => self.save_study_card(id, &card, window, cx),
            Submit::NewLevel { title, width, height, starter } => self.create_level(&title, width, height, starter, window, cx),
            Submit::NewDrawing { title, width, height, dpi } => self.create_drawing(&title, width, height, dpi, window, cx),
            Submit::Montage { track, id, item, remove } => self.save_montage_item(track, id, item, remove, window, cx),
            Submit::Shoot { part, id, sheet } => self.save_shoot_item(part, id, sheet.map(|s| *s), window, cx),
            Submit::MontageExport { chapters, duration } => self.run_montage_export(chapters, duration, cx),
            Submit::GameTest { sheet, fields } => self.save_game_test(sheet, fields, window, cx),
            Submit::Carnet { collection, fields } => self.save_carnet(collection, fields, window, cx),
            Submit::Business { op, fields } => self.save_business(op, fields, window, cx),
            Submit::BusinessReport { limits, questions } => self.run_business_report(limits, questions, cx),
            Submit::Portfolio { op, id, values, picks, remove } => self.save_portfolio(op, id, (values, picks), remove, window, cx),
            Submit::NewProject { title, template } => self.create_project(&title, template, window, cx),
            Submit::AddTask { path, title, due } => self.add_project_task(&path, &title, due.as_deref(), window, cx),
            Submit::StepsReview { path, source, steps } => {
                let rev = self.note_at(&path).and_then(|n| self.revs.get(n.0).cloned());
                self.open_form(Kind::StepsReview { path, rev, source, steps }, window, cx);
            }
            Submit::Steps { path, steps, rev } => {
                let now = self.note_at(&path).and_then(|n| self.revs.get(n.0).cloned());
                if rev != now || self.drafts.get(&path).is_some() {
                    self.notice = Some(Notice { text: "La fiche du projet a changé. Relis la consigne dans le projet à jour.".into(), problem: true });
                    cx.notify();
                    return;
                }
                self.add_project_steps(&path, &steps, window, cx)
            }
        }
    }

    /// Exécute une opération ; à la fin, recharge le coffre et ouvre `open` s’il est donné.
    pub(crate) fn apply_op(&mut self, op: Op, open: Option<String>, done: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        self.apply_op_then(op, open, done, None, window, cx);
    }

    /// Comme `apply_op`, puis `then(réussi)` une fois l’écriture finie (et le coffre relu).
    pub(crate) fn apply_op_then(&mut self, op: Op, open: Option<String>, done: impl Into<SharedString>, then: Option<AfterOp>, window: &mut Window, cx: &mut Context<Self>) {
        let done: SharedString = done.into();
        let Some(store) = self.store.clone() else {
            let result = self.apply_in_memory(op);
            let ok = result.is_ok();
            match result {
                Ok(()) => {
                    // Un enregistrement silencieux (`done` vide) n’affiche pas de bulle vide.
                    self.notice = (!done.is_empty()).then(|| Notice { text: done.clone(), problem: false });
                    if let Some(path) = open {
                        self.open_path(&path, window, cx);
                    }
                }
                Err(e) => self.notice = Some(Notice { text: e.into(), problem: true }),
            }
            if let Some(then) = then {
                then(self, ok, cx);
            }
            cx.notify();
            return;
        };
        let task = cx.background_spawn(async move {
            let outcome = match op {
                Op::Write { path, text, expected } => store.save(&path, &text, expected.as_deref()).map(|s| match s {
                    Saved::Written { .. } => None,
                    Saved::Conflict { backup } => Some(format!("Un fichier porte déjà ce nom. Ton texte est gardé : {}", backup.display())),
                }),
                Op::Move { from, to, rev } => store.relocate(&from, &to, &rev).map(|_| None),
                Op::Trash { path, rev } => store.trash(&path, &rev).map(|_| None),
                Op::TrashFile { path } => store.trash_file(&path).map(|_| None),
                Op::TrashProject { path, rev } => store.trash_project(&path, &rev).map(|_| None),
                Op::Import { main, notes } => store.import_project(&main, &notes).map(|_| None),
            };
            let loaded = store.refresh().ok().flatten().map(|l| (catalog(&l.vault), l));
            (outcome, loaded)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (outcome, loaded) = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some((catalog, loaded)) = loaded {
                    this.apply(loaded, catalog, cx);
                }
                let ok = matches!(outcome, Ok(None));
                this.notice = match outcome {
                    Ok(None) => {
                        if let Some(path) = open {
                            this.open_path(&path, window, cx);
                        }
                        (!done.is_empty()).then(|| Notice { text: done.clone(), problem: false })
                    }
                    Ok(Some(problem)) => Some(Notice { text: problem.into(), problem: true }),
                    Err(e) => Some(Notice { text: e.to_string().into(), problem: true }),
                };
                if let Some(then) = then {
                    then(this, ok, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_in_memory(&mut self, op: Op) -> Result<(), String> {
        let mut notes: Vec<Note> = self.vault.notes().to_vec();
        let find = |notes: &[Note], p: &str| notes.iter().position(|n| n.path.to_lowercase() == p.to_lowercase());
        match op {
            Op::Write { path, text, expected } => match (find(&notes, &path), expected) {
                (Some(_), None) => return Err("Une note porte déjà ce nom".into()),
                (Some(i), Some(_)) => notes[i] = Note::new(path, text, notes[i].modified),
                (None, _) => notes.push(Note::new(path, text, today())),
            },
            Op::Move { from, to, .. } => {
                if find(&notes, &to).is_some() {
                    return Err("Une note occupe déjà ce chemin".into());
                }
                let i = find(&notes, &from).ok_or("Note introuvable")?;
                notes[i] = Note::new(to, notes[i].text.clone(), notes[i].modified);
            }
            Op::TrashProject { path, .. } => {
                let folder = path[..path.rfind('/').map_or(0, |i| i + 1)].to_owned();
                notes.retain(|n| !n.path.starts_with(&folder));
            }
            Op::Import { main, notes: added } => {
                let folder = main[..main.rfind('/').map_or(0, |i| i + 1)].to_lowercase();
                if notes.iter().any(|n| n.path.to_lowercase().starts_with(&folder)) {
                    return Err("Un projet porte déjà ce nom dans le coffre.".into());
                }
                notes.extend(added.into_iter().map(|(p, t)| Note::new(p, t, today())));
            }
            Op::Trash { path, .. } | Op::TrashFile { path } => {
                let i = find(&notes, &path).ok_or("Note introuvable")?;
                notes.remove(i);
            }
        }
        let current = self.vault.notes().get(self.note.0).map(|n| n.path.clone());
        self.vault = Arc::new(Vault::new(notes));
        self.catalog = catalog(&self.vault);
        self.note = current.and_then(|p| find(self.vault.notes(), &p)).map_or(NoteId(0), NoteId);
        let (vault, revs, store) = (self.vault.clone(), self.revs.clone(), self.store.clone());
        self.agents.sync(vault, revs, store, &self.vault_key);
        Ok(())
    }

    /// Ouvre une note par son chemin et passe en édition si elle vient d’être créée vide.
    pub fn open_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.vault.notes().iter().position(|n| n.path == path) {
            self.open_note(NoteId(i), window, cx);
            if self.vault.note(NoteId(i)).body().trim().is_empty() {
                self.start_editing(window, cx);
            }
        }
    }

    /// Coche ou décoche la n-ième case `- [ ]` d’une note.
    pub(crate) fn toggle_task(&mut self, note: NoteId, nth: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.vault.note(note).text.clone();
        let mut seen = 0;
        let mut out = String::with_capacity(text.len());
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let trimmed = line.trim_start();
            let indent = &line[..line.len() - trimmed.len()];
            let toggled = if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
                Some(format!("{indent}- [x] {rest}"))
            } else {
                trimmed.strip_prefix("- [x] ").or_else(|| trimmed.strip_prefix("- [X] ")).map(|rest| format!("{indent}- [ ] {rest}"))
            };
            match toggled {
                Some(t) if seen == nth => {
                    out.push_str(&t);
                    seen += 1;
                }
                Some(_) => {
                    out.push_str(line);
                    seen += 1;
                }
                None => out.push_str(line),
            }
        }
        let path = self.vault.note(note).path.clone();
        let expected = self.revs.get(note.0).cloned();
        if self.store.is_some() {
            self.apply_op(Op::Write { path, text: out, expected }, None, "Tâche mise à jour", window, cx);
        } else {
            self.replace_note_text(note, out);
            cx.notify();
        }
    }

    pub(crate) fn events(&self) -> Vec<Event> {
        self.kv.lock().unwrap().read(&format!("events:{}", self.vault_key)).unwrap_or_default()
    }

    fn write_events(&mut self, events: Vec<Event>, done: &'static str, cx: &mut Context<Self>) {
        let kv = self.kv.clone();
        let key = format!("events:{}", self.vault_key);
        let task = cx.background_spawn(async move { kv.lock().unwrap().write(&key, events) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: done.into(), problem: false },
                    Err(e) => Notice { text: format!("Agenda non enregistré : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn save_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let mut events = self.events();
        let base = event.id.split('|').next().unwrap_or("").to_owned();
        match events.iter_mut().find(|e| e.id == base) {
            Some(slot) => *slot = Event { id: base, ..event },
            None => events.push(event),
        }
        self.write_events(events, "Rendez-vous enregistré", cx);
    }

    pub(crate) fn delete_event(&mut self, id: &str, cx: &mut Context<Self>) {
        let base = id.split('|').next().unwrap_or("");
        let events: Vec<Event> = self.events().into_iter().filter(|e| e.id != base).collect();
        self.write_events(events, "Rendez-vous supprimé", cx);
    }

    /// Feuille d’un formulaire : verre sur la scène, surface pleine ailleurs.
    pub(crate) fn form_sheet(&self, form: Entity<Form>, over_scene: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let viewport = self.probe.borrow().viewport;
        let (w, h) = forms::size(&form.read(cx).kind);
        let width = px(w).min(viewport.width - px(48.));
        let height = px(h).min(viewport.height - px(80.));
        let focus = form.focus_handle(cx);
        div()
            .id("formulaire-voile")
            .absolute()
            .inset_0()
            .bg(t.scrim)
            .flex()
            .justify_center()
            .items_center()
            .on_click(cx.listener(|this, _, w, cx| this.close_form(w, cx)))
            .child(
                div()
                    .id("feuille-formulaire")
                    .key_context("Feuille")
                    .relative()
                    .w(width)
                    .h(height)
                    .rounded(radius::PANEL)
                    .border_1()
                    .border_color(t.hairline_strong)
                    .overflow_hidden()
                    .when(over_scene, |d| d.child(scene::frost_layer(&self.scene, radius::PANEL, t.glass_tint, cx)))
                    .when(!over_scene, |d| d.bg(t.page))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(div().absolute().inset_0().child(form))
                    .when(false, |d| d.track_focus(&focus)),
            )
    }
}

fn today() -> i64 {
    use chrono::Datelike;
    let now = chrono::Local::now();
    asterelle_core::date::days_from_civil(now.year() as i64, now.month(), now.day() as i64)
}
