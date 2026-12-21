//! « Tâches du coffre » : toutes les cases à cocher des notes, leurs filtres, leur fiche, les
//! doublons probables et la réservation d’un créneau dans l’agenda.

use std::rc::Rc;
use std::sync::Arc;

use asterelle_core::Vault;
use asterelle_core::agenda::Event;
use asterelle_studios::planner::{self, Fields, Filters, Slot};
use asterelle_studios::taskboard::{self, Card, ENERGY};
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div, px};
use serde_json::{Value, json};

use crate::agenda_outils::Tool;
use crate::forms::{Choice, Kind};
use crate::{Notice, Shell, View, section_label};

/// Tâches affichées avant « Afficher la suite ».
const PAGE: usize = 120;
const GONE: &str = "Cette tâche n’est plus disponible";

pub struct TaskList {
    pub filters: Filters,
    pub folder: String,
    pub expanded: bool,
    pub compare: bool,
    limit: usize,
    minutes: Entity<TextEditor>,
    _typing: Subscription,
    /// Tâches relues seulement quand le coffre change.
    cache: Option<(Arc<Vault>, Rc<Vec<Card>>)>,
}

/// Feuille ouverte : la note et son texte à l’ouverture, la case visée.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub path: String,
    pub text: String,
    pub line: usize,
    /// Passage d’une note à l’origine d’une nouvelle tâche.
    pub excerpt: String,
}

fn choice(title: &str, options: Vec<(String, String)>, selected: &str) -> Choice {
    let selected = options.iter().position(|(k, _)| k == selected).unwrap_or(0);
    Choice { title: title.into(), options, selected }
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect()
}

fn value(key: &str, label: &str, value: impl Into<String>) -> (String, String, String, bool) {
    (key.into(), label.into(), value.into(), false)
}

/// Fiche d’une tâche : nouvelle (`card` vide) ou existante.
fn task_kind(source: Source, card: Option<&Card>) -> Kind {
    let excerpt = card.and_then(|c| c.meta.excerpt.clone()).unwrap_or_else(|| source.excerpt.clone());
    let (title, confirm) = match (card, excerpt.is_empty()) {
        (Some(_), _) => ("Modifier la tâche", "Enregistrer"),
        (None, true) => ("Ajouter une tâche", "Ajouter"),
        (None, false) => ("Créer une action liée", "Créer l’action"),
    };
    let mut energy = vec![(String::new(), "Non renseigné".to_owned())];
    energy.extend(pairs(&ENERGY));
    Kind::Planner {
        op: if card.is_some() { "edit" } else { "create" },
        title: title.into(),
        values: vec![
            value("title", "Tâche", card.map(|c| c.task.label.clone()).unwrap_or_default()),
            value("due", "Échéance, AAAA-MM-JJ", card.and_then(|c| c.task.real_due()).unwrap_or("")),
            value("minutes", "Estimation en minutes", card.and_then(|c| c.meta.minutes).map(|m| m.to_string()).unwrap_or_default()),
        ],
        choices: vec![("energy".into(), choice("Niveau d’énergie", energy, card.and_then(|c| c.meta.energy.as_deref()).unwrap_or("")))],
        toggles: vec![("clarify".into(), "Préciser la prochaine action".into(), card.is_some_and(Card::needs_clarity))],
        notes: if excerpt.is_empty() { Vec::new() } else { vec![format!("Passage d’origine : {excerpt}")] },
        confirm,
        source: Box::new(source),
        found: None,
    }
}

fn slot_kind(source: Source, card: &Card, day: &str) -> Kind {
    Kind::Planner {
        op: "slot",
        title: "Réserver du temps pour cette tâche".into(),
        values: vec![
            value("day", "Date du créneau, AAAA-MM-JJ", day),
            value("time", "Heure de début", "09:00"),
            value("duration", "Durée en minutes", card.meta.minutes.unwrap_or(30).to_string()),
            value("before", "Marge avant, en minutes", "0"),
            value("after", "Marge après, en minutes", "0"),
            value("from", "Chercher à partir de", "09:00"),
            value("to", "Chercher jusqu’à", "18:00"),
        ],
        choices: Vec::new(),
        toggles: Vec::new(),
        notes: vec![card.task.label.clone()],
        confirm: "Réserver le créneau",
        source: Box::new(source),
        found: None,
    }
}

impl Shell {
    fn task_filters_key(&self) -> String {
        format!("agenda-task-filters:{}", self.vault_key)
    }

    pub fn open_task_list(&mut self, cx: &mut Context<Self>) {
        let minutes = cx.new(|cx| TextEditor::new("", cx).single_line("Toutes"));
        let typing = cx.subscribe(&minutes, |this, editor, _: &Changed, cx| {
            let text = editor.read(cx).text().trim().to_owned();
            this.edit_task_list(|l| l.filters.minutes = text, cx);
        });
        self.agenda_tool = Some(Tool::Tasks(TaskList {
            filters: Filters::default(),
            folder: String::new(),
            expanded: false,
            compare: false,
            limit: PAGE,
            minutes,
            _typing: typing,
            cache: None,
        }));
        cx.notify();
    }

    pub fn task_list(&self) -> Option<&TaskList> {
        match self.agenda_tool.as_ref() {
            Some(Tool::Tasks(l)) => Some(l),
            _ => None,
        }
    }

    pub fn edit_task_list(&mut self, f: impl FnOnce(&mut TaskList), cx: &mut Context<Self>) {
        if let Some(Tool::Tasks(l)) = self.agenda_tool.as_mut() {
            f(l);
            l.limit = PAGE;
        }
        cx.notify();
    }

    fn set_task_filters(&mut self, folder: String, filters: Filters, cx: &mut Context<Self>) {
        let Some(minutes) = self.task_list().map(|l| l.minutes.clone()) else { return };
        minutes.update(cx, |e, cx| e.set_text(filters.minutes.clone(), cx));
        self.edit_task_list(|l| (l.folder, l.filters) = (folder, filters), cx);
    }

    pub fn save_task_filters(&mut self, cx: &mut Context<Self>) {
        let Some(l) = self.task_list() else { return };
        let kept = json!({ "folder": l.folder, "filters": Filters::clean(&json!(l.filters)) });
        let saved = self.kv.lock().unwrap().write(&self.task_filters_key(), kept);
        self.notice = Some(match saved {
            Ok(()) => Notice { text: "Filtres de tâches mémorisés".into(), problem: false },
            Err(e) => Notice { text: format!("Filtres non enregistrés : {e}").into(), problem: true },
        });
        cx.notify();
    }

    pub fn load_task_filters(&mut self, cx: &mut Context<Self>) {
        let Some(kept) = self.kv.lock().unwrap().read::<Value>(&self.task_filters_key()) else { return };
        self.set_task_filters(kept["folder"].as_str().unwrap_or("").to_owned(), Filters::clean(&kept["filters"]), cx);
    }

    /// Toutes les tâches du coffre ; l’analyse n’est refaite que si le coffre a changé.
    pub fn vault_tasks(&mut self) -> Rc<Vec<Card>> {
        let vault = self.vault.clone();
        if let Some((_, cards)) = self.task_list().and_then(|l| l.cache.as_ref()).filter(|(v, _)| Arc::ptr_eq(v, &vault)) {
            return cards.clone();
        }
        let cards: Rc<Vec<Card>> = Rc::new(vault.notes().iter().filter(|n| n.text.contains("] ")).flat_map(|n| taskboard::cards(&n.path, &n.text)).collect());
        if let Some(Tool::Tasks(l)) = self.agenda_tool.as_mut() {
            l.cache = Some((vault, cards.clone()));
        }
        cards
    }

    fn task_source(&self, path: &str, line: usize) -> Option<(Source, Card)> {
        let text = self.vault.notes().iter().find(|n| n.path == path)?.text.clone();
        let card = taskboard::cards(path, &text).into_iter().find(|c| c.task.line == line)?;
        Some((Source { path: path.to_owned(), text, line, excerpt: String::new() }, card))
    }

    fn task_problem(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem: true });
        cx.notify();
    }

    pub fn open_task_sheet(&mut self, path: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.task_source(path, line) {
            Some((source, card)) => self.open_form(task_kind(source, Some(&card)), window, cx),
            None => self.task_problem(GONE, cx),
        }
    }

    pub fn open_task_slot(&mut self, path: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.task_source(path, line) {
            Some((source, card)) => {
                let day = self.agenda.day.clone();
                self.open_form(slot_kind(source, &card, &day), window, cx)
            }
            None => self.task_problem(GONE, cx),
        }
    }

    /// Passage choisi dans l’éditeur de la note, vide hors édition.
    pub(crate) fn picked_text(&self, cx: &Context<Self>) -> String {
        self.editor.as_ref().map(|e| e.read(cx)).and_then(|e| e.text().get(e.selection()).map(str::to_owned)).unwrap_or_default()
    }

    /// « Ajouter une tâche » à la note ouverte ; le passage choisi l’accompagne.
    pub fn open_new_task(&mut self, excerpt: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.more_open = false;
        self.finish_editing(cx);
        let note = self.vault.note(self.note);
        let excerpt: String = excerpt.trim().chars().take(1200).collect();
        let source = Source { path: note.path.clone(), text: note.text.clone(), line: 0, excerpt };
        self.open_form(task_kind(source, None), window, cx);
    }

    pub fn toggle_vault_task(&mut self, path: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.task_source(path, line).and_then(|(s, _)| asterelle_studios::projects::toggle(&s.text, line));
        match next {
            Some(text) => self.rewrite_task(path, text, "Tâche mise à jour", window, cx),
            None => self.task_problem(GONE, cx),
        }
    }

    /// Une note modifiée pendant la saisie n’est jamais écrasée.
    fn task_unchanged(&mut self, source: &Source, cx: &mut Context<Self>) -> bool {
        let same = self.vault.notes().iter().any(|n| n.path == source.path && n.text == source.text);
        if !same {
            self.task_problem("La note a changé entre-temps, rouvre la tâche", cx);
        }
        same
    }

    pub(crate) fn save_task(&mut self, source: Source, text: String, created: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.task_unchanged(&source, cx) {
            self.rewrite_task(&source.path, text, if created { "Tâche ajoutée" } else { "Tâche mise à jour" }, window, cx);
        }
    }

    /// « Chercher les créneaux libres » de la feuille ouverte.
    pub fn find_slots(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.form.clone() else { return };
        let events = self.events();
        let zone = asterelle_core::agenda::local_zone();
        form.update(cx, |f, cx| f.find_slots(|day| asterelle_core::agenda::events_between(&events, day, day, &zone), cx));
    }

    /// Pose le rendez-vous puis lie la tâche ; le créneau est revérifié au dernier moment.
    pub(crate) fn reserve_slot(&mut self, source: Source, day: String, time: String, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        if !self.task_unchanged(&source, cx) {
            return;
        }
        if !planner::is_free(&self.occurrences(&day, &day), &day, &time, slot) {
            return self.task_problem(planner::BUSY.trim_end_matches('.'), cx);
        }
        let Some((_, card)) = self.task_source(&source.path, source.line) else { return self.task_problem(GONE, cx) };
        let id = card.meta.id.clone().unwrap_or_else(crate::forms::uuid_like);
        if card.meta.id.is_none() {
            match taskboard::with_id(&source.text, source.line, &id) {
                Ok(text) => self.rewrite_task(&source.path, text, "Créneau réservé", window, cx),
                Err(e) => return self.task_problem(e, cx),
            }
        }
        let mut event = Event { id: crate::forms::uuid_like(), title: card.task.label.clone(), day: day.clone(), time, duration: slot.duration, ..Event::default() };
        event.extra.insert("bufferBefore".into(), slot.buffer_before.into());
        event.extra.insert("bufferAfter".into(), slot.buffer_after.into());
        event.extra.insert("task".into(), json!({ "id": id, "path": source.path }));
        let mut events = self.events();
        events.push(event);
        if let Err(e) = self.kv_write_events(events) {
            return self.task_problem(format!("Agenda non enregistré : {e}"), cx);
        }
        self.notice = Some(Notice { text: "Créneau réservé".into(), problem: false });
        if let Some(date) = asterelle_core::agenda::parse_day(&day) {
            self.agenda.jump(date);
        }
        self.agenda_tool = None;
        self.go(View::Agenda, window, cx);
    }

    // Rendu ------------------------------------------------------------------

    pub(crate) fn tasks_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let all = self.vault_tasks();
        let kept = self.kv.lock().unwrap().read::<Value>(&self.task_filters_key()).is_some();
        let folders = planner::folders(self.vault.notes().iter().map(|n| n.path.as_str()));
        let Some(l) = self.task_list() else { return div().into_any_element() };
        let t = cx.theme().clone();
        let (filters, folder, expanded, compare, limit, minutes) = (l.filters.clone(), l.folder.clone(), l.expanded, l.compare, l.limit, l.minutes.clone());
        let cards: Vec<Card> = all.iter().filter(|c| planner::in_folder(&c.task.path, &folder)).cloned().collect();

        let status: Vec<_> = planner::STATUSES
            .iter()
            .map(|(key, label)| {
                let chosen = !compare && filters.status == *key;
                button(*key, *label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(chosen).on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_task_list(|l| (l.filters.status, l.compare) = ((*key).to_owned(), false), cx)
                }))
            })
            .collect();
        let head = div().flex().flex_wrap().gap(space::S1).children(status).child(
            button("taches-filtres", "Filtres et tri", if expanded { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                .aria_expanded(expanded)
                .on_click(cx.listener(|this, _, _, cx| this.edit_task_list(|l| l.expanded = !l.expanded, cx))),
        );

        let filter_pane = expanded.then(|| {
            let row = |title: &'static str, buttons: Vec<gpui::Stateful<gpui::Div>>| {
                div()
                    .flex()
                    .gap(space::S4)
                    .child(div().w(px(112.)).flex_none().pt(space::S2).text_size(px(13.)).text_color(t.text_secondary).child(title))
                    .child(div().id(title).flex_1().min_w(px(0.)).max_h(px(120.)).overflow_y_scroll().flex().flex_wrap().gap(space::S1).children(buttons))
            };
            let pick = |group: &'static str, options: Vec<(String, String)>, current: &str, set: fn(&mut TaskList, String)| -> Vec<_> {
                options
                    .into_iter()
                    .enumerate()
                    .map(|(i, (key, label))| {
                        let chosen = key == current;
                        button((group, i), label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(chosen).on_click(cx.listener(move |this, _, _, cx| {
                            let key = key.clone();
                            this.edit_task_list(|l| set(l, key), cx)
                        }))
                    })
                    .collect()
            };
            let mut places = vec![(String::new(), "Tous les dossiers".to_owned()), ("/".to_owned(), "À la racine".to_owned())];
            places.extend(folders.into_iter().map(|f| (f.clone(), f)));
            let mut energy = vec![(String::new(), "Tous les niveaux".to_owned())];
            energy.extend(pairs(&ENERGY));
            let places = pick("taches-dossier", places, &folder, |l, k| l.folder = k);
            let orders = pick("taches-ordre", pairs(&planner::ORDERS), &filters.order, |l, k| l.filters.order = k);
            let energy = pick("taches-energie", energy, &filters.energy, |l, k| l.filters.energy = k);
            div()
                .flex()
                .flex_col()
                .gap(space::S3)
                .p(space::S4)
                .rounded(radius::CARD)
                .bg(t.raised)
                .child(row("Dossier", places))
                .child(row("Regrouper par", orders))
                .child(row("Énergie", energy))
                .child(div().w(px(240.)).child(field("Durée maximale en minutes", minutes, cx)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::S2)
                        .child(button("taches-memoriser", "Mémoriser les filtres", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.save_task_filters(cx))))
                        .when(kept, |d| {
                            d.child(button("taches-reprendre", "Reprendre mes filtres", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.load_task_filters(cx))))
                        })
                        .child(
                            button("taches-reinitialiser", "Réinitialiser", ButtonKind::Ghost, cx)
                                .on_click(cx.listener(|this, _, _, cx| this.set_task_filters(String::new(), Filters::default(), cx))),
                        )
                        .child(
                            button("taches-proches", "Comparer les tâches proches", if compare { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                                .aria_selected(compare)
                                .on_click(cx.listener(|this, _, _, cx| this.edit_task_list(|l| l.compare = !l.compare, cx))),
                        ),
                )
        });

        let quiet = |text: &'static str| div().py(space::S4).text_size(px(14.)).line_height(px(20.)).text_color(t.text_muted).child(text);
        let mut list = div().flex().flex_col().gap(space::S5);
        if compare {
            let pairs = planner::similar(&cards);
            if pairs.is_empty() {
                list = list.child(quiet("Aucune paire de tâches proches dans ce dossier"));
            }
            for (i, (a, b)) in pairs.into_iter().enumerate() {
                let two: Vec<_> = [a, b].into_iter().enumerate().map(|(j, c)| self.vault_task_row(i * 2 + j, c, cx)).collect();
                list = list.child(div().p(space::S2).rounded(radius::CARD).border_1().border_color(t.hairline).children(two));
            }
        } else {
            let groups = filters.groups(&cards);
            let total: usize = groups.iter().map(|(_, g)| g.len()).sum();
            if total == 0 {
                list = list.child(quiet(if cards.is_empty() {
                    "Écris « - [ ] À faire » dans une note pour créer une tâche. Une date @AAAA-MM-JJ l’affiche dans le calendrier."
                } else {
                    "Aucune tâche pour ces filtres"
                }));
            }
            let mut i = 0;
            for (label, group) in groups {
                if i >= limit {
                    break;
                }
                let rows: Vec<_> = group.iter().take(limit - i).enumerate().map(|(j, c)| self.vault_task_row(i + j, c, cx)).collect();
                i += rows.len();
                list = list.child(
                    div().flex().flex_col().when(!label.is_empty(), |d| d.child(div().pb(space::S2).child(section_label(label, cx)))).children(rows),
                );
            }
            if total > limit {
                list = list.child(
                    div().flex().child(button("taches-suite", format!("Afficher la suite, {} tâches", total - limit), ButtonKind::Secondary, cx).on_click(cx.listener(
                        |this, _, _, cx| {
                            if let Some(Tool::Tasks(l)) = this.agenda_tool.as_mut() {
                                l.limit += PAGE;
                            }
                            cx.notify();
                        },
                    ))),
                );
            }
        }
        div().flex().flex_col().gap(space::S4).child(head).children(filter_pane).child(list).into_any_element()
    }

    fn vault_task_row(&self, i: usize, c: &Card, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let (path, line, done) = (c.task.path.clone(), c.task.line, c.task.done);
        let mut facts: Vec<String> = Vec::new();
        facts.extend(c.task.due.clone());
        facts.extend(c.meta.minutes.map(planner::duration_label));
        facts.extend(planner::energy_label(c).map(|e| format!("Énergie {}", e.to_lowercase())));
        facts.extend(planner::vague_date(c).map(|d| format!("Échéance à préciser : {d}")));
        if c.needs_clarity() {
            facts.push("À clarifier".into());
        }
        let name = path.rsplit('/').next().unwrap_or("").trim_end_matches(".md").to_owned();
        let (p1, p2, p3, p4) = (path.clone(), path.clone(), path.clone(), path);
        div()
            .id(("tache", i))
            .min_h(px(48.))
            .px(space::S2)
            .py(space::S1)
            .flex()
            .items_center()
            .gap(space::S3)
            .rounded(radius::ROW)
            .hover(|s| s.bg(t.raised))
            .child(
                div()
                    .id(("tache-case", i))
                    .role(Role::CheckBox)
                    .aria_label(format!("{} {}", if done { "Remettre à faire" } else { "Terminer" }, c.task.label))
                    .aria_selected(done)
                    .tab_index(0)
                    .size(px(28.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .focus_visible(|s| s.border_1().border_color(t.accent))
                    .on_click(cx.listener(move |this, _, w, cx| this.toggle_vault_task(&p1, line, w, cx)))
                    .child(icon(if done { Icon::SquareCheck } else { Icon::Square }, 16., if done { t.accent } else { t.text_muted })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_size(px(14.)).line_height(px(20.)).text_color(if done { t.text_muted } else { t.text }).child(c.task.label.clone()))
                    .child(
                        div()
                            .flex()
                            .gap(space::S3)
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(t.text_muted)
                            .child(
                                div()
                                    .id(("tache-note", i))
                                    .role(Role::Link)
                                    .aria_label(format!("Ouvrir la note {name}"))
                                    .tab_index(0)
                                    .max_w(px(200.))
                                    .truncate()
                                    .cursor_pointer()
                                    .text_color(t.text_secondary)
                                    .hover(|s| s.text_color(t.text))
                                    .focus_visible(|s| s.text_color(t.accent_ink))
                                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&p2, w, cx)))
                                    .child(name),
                            )
                            .children(facts.into_iter().map(|f| div().flex_none().child(f))),
                    ),
            )
            .when(!done, |d| {
                d.child(button(("tache-reserver", i), "Réserver", ButtonKind::Ghost, cx).aria_label(format!("Réserver du temps pour {}", c.task.label)).on_click(cx.listener(
                    move |this, _, w, cx| this.open_task_slot(&p3, line, w, cx),
                )))
            })
            .child(
                button(("tache-modifier", i), "Modifier", ButtonKind::Ghost, cx)
                    .aria_label(format!("Modifier {}", c.task.label))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_task_sheet(&p4, line, w, cx))),
            )
            .into_any_element()
    }
}

/// Champs saisis d’une fiche de tâche.
pub(crate) fn fields(get: impl Fn(&str) -> String, clarify: bool) -> Fields {
    Fields { title: get("title"), due: get("due"), minutes: get("minutes"), energy: get("energy"), clarify }
}
