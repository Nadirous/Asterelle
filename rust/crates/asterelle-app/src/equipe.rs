//! « Travail d’équipe » (classe `A0` de la 0.8.2) : carnet `Équipe.md` d’un projet — fils de
//! commentaires sur les blocs des notes, ordre du jour avec votes, séances, responsabilités,
//! guide d’accueil coché étape par étape, demandes internes et FAQ validée.

use std::collections::HashSet;

use asterelle_studios::finance::js_string;
use asterelle_studios::projects::Project;
use asterelle_studios::team::{self, Field};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::{Map, Value, json};

use crate::actions::{AfterOp, Op};
use crate::forms::{Choice, Kind, Submit};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub struct TeamState {
    pub project: String,
    pub tab: &'static str,
    pub open: HashSet<String>,
    pub busy: bool,
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn now_ms() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64
}

/// Titre d’une note : son nom de fichier sans `.md` (`T` de la 0.8.2).
fn note_title(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name).to_owned()
}

/// Formulaire d’une commande (`edit`, `thread`, `reply`, `vote`).
fn editor(book: &Value, tab: &'static str, op: &'static str, id: &str, notes: &[(String, String)], today: &str) -> Option<Kind> {
    let existing = book.get(tab).and_then(Value::as_array).and_then(|l| l.iter().find(|x| x["id"] == id)).cloned();
    let mut values: Vec<(String, String, String, bool)> = Vec::new();
    let mut choices: Vec<(String, Choice)> = Vec::new();
    let (title, confirm) = match op {
        "edit" => {
            let sheet = team::sheet(tab)?;
            for (key, label, field) in sheet.fields {
                let current = existing.as_ref().map(|e| js_string(e.get(*key))).unwrap_or_default();
                match field {
                    Field::Date => values.push(((*key).into(), (*label).into(), if existing.is_some() { current } else { today.to_owned() }, false)),
                    Field::Options(opts) => {
                        let options: Vec<(String, String)> = opts.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
                        let selected = options.iter().position(|o| o.0 == current).unwrap_or(0);
                        choices.push(((*key).into(), Choice { title: (*label).into(), options, selected }));
                    }
                    Field::Note(_) => {
                        let mut options = vec![(String::new(), "Aucune note".to_owned())];
                        options.extend(notes.iter().cloned());
                        if !current.is_empty() && !options.iter().any(|o| o.0 == current) {
                            options.push((current.clone(), note_title(&current)));
                        }
                        let selected = options.iter().position(|o| o.0 == current).unwrap_or(0);
                        choices.push(((*key).into(), Choice { title: (*label).into(), options, selected }));
                    }
                    Field::Long(_) => values.push(((*key).into(), (*label).into(), current, true)),
                    Field::Text(..) => values.push(((*key).into(), (*label).into(), current, false)),
                }
            }
            (if existing.is_some() { "Modifier la fiche".to_owned() } else { sheet.add.to_owned() }, "Enregistrer la fiche")
        }
        "thread" => (String::from("Commenter un bloc"), "Ouvrir le fil"),
        "reply" => {
            existing.as_ref().filter(|e| e["closed"] != json!(true))?;
            ("Répondre au fil".into(), "Enregistrer la réponse")
        }
        "vote" => {
            existing.as_ref()?;
            ("Voter pour ce sujet".into(), "Enregistrer mon vote")
        }
        _ => return None,
    };
    if matches!(op, "thread" | "reply" | "vote") {
        values.push(("author".into(), "Ton nom".into(), String::new(), false));
    }
    if op == "thread" {
        values.push(("body".into(), "Commentaire".into(), String::new(), true));
    }
    if op == "reply" {
        values.push(("body".into(), "Réponse".into(), String::new(), true));
    }
    let mut hint = Vec::new();
    if op == "thread" {
        // La 0.8.2 choisit la note puis le bloc ; ici, une seule liste « note · bloc ».
        hint.push("Un bloc devient commentable quand sa ligne finit par une ancre ^nom.".to_owned());
    }
    Some(Kind::Team { op, tab, id: id.to_owned(), title, values, choices, notes: hint, confirm: confirm.into(), base: Box::new(book.clone()) })
}

/// Fiche, fil, réponse ou vote prêts à écrire (`persist`).
pub fn build(op: &str, tab: &str, id: &str, base: &Value, fields: &[(String, String)], make_id: &mut dyn FnMut() -> String) -> Result<Submit, String> {
    let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
    let existing = base.get(tab).and_then(Value::as_array).and_then(|l| l.iter().find(|x| x["id"] == id)).cloned();
    let (kind, item, check) = match op {
        "edit" => {
            let mut merged: Map<String, Value> = existing.as_ref().and_then(Value::as_object).cloned().unwrap_or_default();
            for (k, v) in fields {
                merged.insert(k.clone(), json!(v));
            }
            let id = if existing.is_some() { id.to_owned() } else { make_id() };
            (tab.to_owned(), team::card(tab, &merged, &id)?, None)
        }
        "thread" => {
            let target = get("block");
            let (path, block) = target.split_once('|').ok_or("Choisis un bloc adressable du projet.")?;
            let input = json!({ "path": path, "block": block, "author": get("author"), "body": get("body"), "at": now_ms() });
            ("threads".to_owned(), team::thread(&input, &make_id(), now_ms())?, Some((path.to_owned(), block.to_owned())))
        }
        "reply" => {
            let item = existing.filter(|e| e["closed"] != json!(true)).ok_or(team::CHANGED)?;
            ("threads".to_owned(), team::reply(&item, &get("author"), &get("body"), now_ms())?, None)
        }
        "vote" => ("agenda".to_owned(), team::vote(&existing.ok_or(team::CHANGED)?, &get("author"))?, None),
        _ => return Err(String::new()),
    };
    let active = item["id"].as_str().map(str::to_owned);
    let book = team::put(base, &kind, item)?;
    Ok(Submit::Team { base: Box::new(base.clone()), book: Box::new(book), active, check })
}

impl Shell {
    pub fn open_team(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.team = Some(TeamState { project: project.to_owned(), tab: "threads", open: HashSet::new(), busy: false });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_team(&mut self, cx: &mut Context<Self>) {
        self.projets.team = None;
        cx.notify();
    }

    pub fn set_team_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.team.as_mut() {
            st.tab = tab;
        }
        cx.notify();
    }

    pub fn toggle_team_row(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.team.as_mut()
            && !st.open.remove(id)
        {
            st.open.insert(id.to_owned());
        }
        cx.notify();
    }

    fn team_project(&self) -> Option<Project> {
        Project::from_path(&self.projets.team.as_ref()?.project)
    }

    /// Chemin et texte de `Équipe.md` (texte par défaut s’il manque).
    fn team_note(&self) -> Option<(String, String)> {
        let path = team::path(&self.team_project()?.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| team::DEFAULT_TEXT.to_owned(), |n| n.text.clone());
        Some((path, text))
    }

    /// Carnet lu : `Some(Err(…))` s’il est illisible.
    pub fn team_book(&self) -> Option<Result<Value, &'static str>> {
        let (_, text) = self.team_note()?;
        Some(team::read(&text, now_ms()))
    }

    /// Notes du projet proposées comme documents (sans le carnet lui-même).
    fn team_notes(&self) -> Vec<(String, String)> {
        let Some(project) = self.team_project() else { return Vec::new() };
        let book = team::path(&project.folder);
        let prefix = format!("{}/", project.folder);
        self.vault.notes().iter().filter(|n| n.path.starts_with(&prefix) && n.path != book).map(|n| (n.path.clone(), note_title(&n.path))).collect()
    }

    /// Blocs ancrés des notes du projet : (« chemin|bloc », « Note · texte du bloc »).
    pub fn team_blocks(&self) -> Vec<(String, String)> {
        let Some(project) = self.team_project() else { return Vec::new() };
        let book = team::path(&project.folder);
        let prefix = format!("{}/", project.folder);
        self.vault
            .notes()
            .iter()
            .filter(|n| n.path.starts_with(&prefix) && n.path != book)
            .flat_map(|n| {
                team::blocks(&n.text)
                    .into_iter()
                    .filter(|b| !b.id.is_empty())
                    .map(|b| (format!("{}|{}", n.path, b.id), format!("{} · {}", note_title(&n.path), b.value.trim().chars().take(150).collect::<String>())))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn team_problem(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into().into(), problem: true });
        cx.notify();
    }

    /// Ouvre le formulaire d’une commande sur le carnet tel qu’il est.
    pub fn ask_team(&mut self, op: &'static str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(st) = self.projets.team.as_ref() else { return };
        let tab = st.tab;
        let book = match self.team_book() {
            Some(Ok(b)) => b,
            Some(Err(e)) => return self.team_problem(e, cx),
            None => return,
        };
        let (op, tab) = if op == "edit" && tab == "threads" { ("thread", "threads") } else { (op, tab) };
        if op == "thread" {
            let blocks = self.team_blocks();
            if blocks.is_empty() {
                return self.team_problem(team::NO_BLOCK, cx);
            }
            let Some(Kind::Team { op, tab, id, title, values, mut choices, notes, confirm, base }) = editor(&book, tab, op, id, &[], &today()) else { return };
            choices.push(("block".into(), Choice { title: "Bloc de texte".into(), options: blocks, selected: 0 }));
            return self.open_form(Kind::Team { op, tab, id, title, values, choices, notes, confirm, base }, window, cx);
        }
        let notes = self.team_notes();
        if let Some(kind) = editor(&book, tab, op, id, &notes, &today()) {
            self.open_form(kind, window, cx);
        }
    }

    /// Écrit le carnet si personne ne l’a changé depuis l’ouverture du formulaire.
    pub(crate) fn save_team(&mut self, base: Value, book: Value, active: Option<String>, check: Option<(String, String)>, window: &mut Window, cx: &mut Context<Self>) {
        let (Some((path, text)), Some(Ok(current))) = (self.team_note(), self.team_book()) else {
            return self.team_problem(team::CHANGED, cx);
        };
        if current != base || self.projets.team.as_ref().is_none_or(|st| st.busy) {
            return self.team_problem(team::CHANGED, cx);
        }
        if let Some((note, block)) = check
            && !self.vault.notes().iter().find(|n| n.path == note).is_some_and(|n| team::blocks(&n.text).iter().any(|b| b.id == block))
        {
            return self.team_problem("Le bloc a changé.", cx);
        }
        let next = team::write(&text, &book);
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(st) = self.projets.team.as_mut() {
            st.busy = true;
            if let Some(id) = active {
                st.open.insert(id);
            }
        }
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(st) = this.projets.team.as_mut() {
                st.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: next, expected }, None, "", Some(release), window, cx);
    }

    /// « Résoudre le fil » ou « Rouvrir le fil ».
    pub fn resolve_team_thread(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(book)) = self.team_book() else { return };
        let Some(mut item) = book["threads"].as_array().and_then(|l| l.iter().find(|x| x["id"] == id)).cloned() else { return };
        item["closed"] = json!(item["closed"] != json!(true));
        if let Ok(next) = team::put(&book, "threads", item) {
            self.save_team(book, next, Some(id.to_owned()), None, window, cx);
        }
    }

    /// Coche ou décoche une étape du guide d’accueil.
    pub fn toggle_team_step(&mut self, id: &str, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(book)) = self.team_book() else { return };
        let Some(item) = book["onboarding"].as_array().and_then(|l| l.iter().find(|x| x["id"] == id)).and_then(|i| team::toggle_step(i, index)) else { return };
        if let Ok(next) = team::put(&book, "onboarding", item) {
            self.save_team(book, next, Some(id.to_owned()), None, window, cx);
        }
    }

    pub(crate) fn render_team(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_team(cx)));
        let page = div().id("equipe").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.team.as_ref() else { return div().into_any_element() };
        let (tab, open) = (st.tab, st.open.clone());
        let Some(project) = self.team_project() else { return page.child(div().flex().child(back)).into_any_element() };
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Travail d’équipe", cx));
        let page = page.child(div().flex().child(back)).child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)));
        let book = match self.team_book() {
            Some(Ok(b)) => b,
            Some(Err(e)) => return page.child(div().text_size(px(14.)).text_color(t.text_secondary).child(e)).into_any_element(),
            None => return page.into_any_element(),
        };
        let mut tabs = div().flex().flex_wrap().gap(space::S1);
        for (i, (key, label)) in team::tabs().into_iter().enumerate() {
            let on = key == tab;
            tabs = tabs.child(
                div()
                    .id(("equipe-onglet", i))
                    .h(px(32.))
                    .px(space::S3)
                    .flex()
                    .items_center()
                    .rounded(radius::CONTROL)
                    .text_size(px(14.))
                    .text_color(if on { t.text } else { t.text_secondary })
                    .when(on, |d| d.bg(t.raised).border_1().border_color(t.hairline_strong))
                    .cursor_pointer()
                    .hover(|s| s.bg(t.raised))
                    .aria_selected(on)
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_team_tab(key, cx))),
            );
        }
        let add_label = team::sheet(tab).map_or("Commenter un bloc", |s| s.add);
        let add = button("equipe-ajouter", add_label, ButtonKind::Primary, cx)
            .child(icon(Icon::Plus, 16., t.on_accent))
            .flex_row_reverse()
            .on_click(cx.listener(|this, _, w, cx| this.ask_team("edit", "", w, cx)));
        let page = page.child(div().flex().items_center().justify_between().gap(space::S4).flex_wrap().child(tabs).child(add));
        let rows = team::ordered(&book, tab);
        if rows.is_empty() {
            return page.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Aucune fiche dans cette rubrique", cx))).into_any_element();
        }
        let mut list = div().flex().flex_col().gap(space::S3).max_w(px(960.));
        let mut n = 0usize;
        if tab == "agenda" {
            for (day, minutes, items) in team::agenda_days(&rows) {
                list = list.child(div().pt(space::S2).text_size(px(13.)).text_color(t.text_muted).font_family(font::MONO).child(format!("{day} · {minutes} min")));
                for item in items {
                    let expanded = open.contains(item["id"].as_str().unwrap_or_default());
                    list = list.child(self.team_row(&item, tab, expanded, n, cx));
                    n += 1;
                }
            }
        } else {
            for item in rows {
                let expanded = open.contains(item["id"].as_str().unwrap_or_default());
                list = list.child(if tab == "threads" { self.team_thread(&item, expanded, n, cx) } else { self.team_row(&item, tab, expanded, n, cx) });
                n += 1;
            }
        }
        page.child(list).into_any_element()
    }

    fn team_head(&self, label: String, id: &str, expanded: bool, n: usize, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let toggle = id.to_owned();
        div()
            .id(("equipe-fiche", n))
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .aria_expanded(expanded)
            .tab_index(0)
            .flex()
            .items_center()
            .gap(space::S2)
            .min_h(px(36.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_team_row(&toggle, cx)))
            .child(icon(if expanded { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(label))
    }

    fn team_row(&self, item: &Value, tab: &'static str, expanded: bool, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(sheet) = team::sheet(tab) else { return div().into_any_element() };
        let id = js_string(item.get("id"));
        let mut label = js_string(item.get("title"));
        if tab == "faq" {
            label = format!("{label} · {}", if item["state"] == "approved" { "Validée" } else { "Brouillon" });
        }
        let card = div().p(space::S4).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3);
        let card = card.child(self.team_head(label, &id, expanded, n, cx));
        if !expanded {
            return card.into_any_element();
        }
        let mut grid = div().flex().flex_wrap().gap_x(space::S6).gap_y(space::S3);
        for (key, label, field) in sheet.fields {
            let v = js_string(item.get(*key));
            if *key == "title" || v.is_empty() || (tab == "onboarding" && *key == "list") {
                continue;
            }
            let cell = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .when(matches!(field, Field::Long(_)), |d| d.w_full())
                .when(!matches!(field, Field::Long(_)), |d| d.min_w(px(200.)))
                .child(div().text_size(px(12.)).text_color(t.text_muted).child(*label));
            let value: AnyElement = match field {
                Field::Note(_) => {
                    let path = v.clone();
                    div()
                        .flex()
                        .child(button(("equipe-note", n), note_title(&v), ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))))
                        .into_any_element()
                }
                Field::Options(opts) => div().text_size(px(14.)).text_color(t.text).child(opts.iter().find(|o| o.0 == v).map_or(v.clone(), |o| o.1.to_owned())).into_any_element(),
                _ => div().text_size(px(14.)).line_height(px(21.)).text_color(t.text).child(v).into_any_element(),
            };
            grid = grid.child(cell.child(value));
        }
        let mut body = div().flex().flex_col().gap(space::S3).pl(px(24.)).child(grid);
        let mut actions = div().flex().flex_wrap().gap(space::S2);
        if tab == "agenda" {
            let votes: Vec<String> = item["votes"].as_array().map(|v| v.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
            let line = if votes.is_empty() { format!("{} vote(s)", votes.len()) } else { format!("{} vote(s) · {}", votes.len(), votes.join(", ")) };
            body = body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(line));
            let vid = id.clone();
            actions = actions.child(button(("equipe-voter", n), "Voter pour ce sujet", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_team("vote", &vid, w, cx))));
        }
        if tab == "onboarding" {
            let done: Vec<String> = item["done"].as_array().map(|v| v.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
            body = body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(format!("{} étapes terminées", done.len())));
            let mut steps = div().flex().flex_col().gap(px(2.));
            for (i, step) in team::steps(item["list"].as_str().unwrap_or_default()).into_iter().enumerate() {
                let checked = done.contains(&step);
                let sid = id.clone();
                steps = steps.child(
                    div()
                        .id(("equipe-etape", n * 64 + i))
                        .role(gpui::Role::CheckBox)
                        .aria_label(step.clone())
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .cursor_pointer()
                        .child(icon(if checked { Icon::CircleCheck } else { Icon::Check }, 16., if checked { t.accent_ink } else { t.text_muted }))
                        .child(div().text_size(px(14.)).text_color(if checked { t.text_secondary } else { t.text }).when(checked, |d| d.line_through()).child(step))
                        .on_click(cx.listener(move |this, _, w, cx| this.toggle_team_step(&sid, i, w, cx))),
                );
            }
            body = body.child(steps);
        }
        let eid = id.clone();
        let title = js_string(item.get("title"));
        actions = actions.child(button(("equipe-modifier", n), format!("Modifier {title}"), ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_team("edit", &eid, w, cx))));
        card.child(body.child(actions)).into_any_element()
    }

    fn team_thread(&self, item: &Value, expanded: bool, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let id = js_string(item.get("id"));
        let closed = item["closed"] == json!(true);
        let path = js_string(item.get("path"));
        let label = format!("{} · {} · {}", note_title(&path), js_string(item.get("author")), if closed { "Résolu" } else { "Ouvert" });
        let card = div().p(space::S4).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3);
        let card = card.child(self.team_head(label, &id, expanded, n, cx));
        if !expanded {
            return card.into_any_element();
        }
        let open_path = path.clone();
        let mut body = div().flex().flex_col().gap(space::S3).pl(px(24.)).child(
            div().flex().child(
                button(("equipe-bloc", n), "Voir le bloc commenté", ButtonKind::Ghost, cx)
                    .child(icon(Icon::ArrowUpRight, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&open_path, w, cx))),
            ),
        );
        let mut comments = div().flex().flex_col().gap(space::S3);
        let replies = item["replies"].as_array().cloned().unwrap_or_default();
        for c in std::iter::once(item.clone()).chain(replies) {
            comments = comments.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(js_string(c.get("author"))))
                    .child(div().text_size(px(14.)).line_height(px(21.)).text_color(t.text_secondary).child(js_string(c.get("body")))),
            );
        }
        body = body.child(comments);
        let mut actions = div().flex().flex_wrap().gap(space::S2);
        if !closed {
            let rid = id.clone();
            actions = actions.child(button(("equipe-repondre", n), "Répondre au fil", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_team("reply", &rid, w, cx))));
        }
        let sid = id.clone();
        actions = actions.child(
            button(("equipe-resoudre", n), if closed { "Rouvrir le fil" } else { "Résoudre le fil" }, ButtonKind::Ghost, cx)
                .on_click(cx.listener(move |this, _, w, cx| this.resolve_team_thread(&sid, w, cx))),
        );
        card.child(body.child(actions)).into_any_element()
    }
}
