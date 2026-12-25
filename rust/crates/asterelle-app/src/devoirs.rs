//! « Suivre les devoirs » (classe `L8` de la 0.8.2) : cahier de `Devoirs.md` d’un projet d’études.
//! Liste filtrée des devoirs, charge par semaine, fiche du devoir (énoncé et consignes retenues,
//! étapes datées, questions, pièces, grille d’évaluation, remises, corrigé, retours à retravailler).

use std::collections::HashSet;

use asterelle_studios::homework::{self as hw, Fields};
use asterelle_studios::portfolio::day_month;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, icon, meta};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use serde_json::Value;

use crate::actions::Op;
use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub const CHANGED: &str = "Le cahier a changé. Rouvre le formulaire.";

/// Libellés des listes (`M8`) : ajout, nom d’une ligne, case à cocher.
pub fn list_labels(kind: &str) -> (&'static str, &'static str, &'static str) {
    match kind {
        "steps" => ("Ajouter une étape", "Étape", "Terminer l’étape"),
        "instructions" => ("Ajouter une consigne", "Consigne", "Vérifier la consigne"),
        "parts" => ("Ajouter une pièce", "Pièce à remettre", "Vérifier la pièce"),
        "questions" => ("Ajouter une question", "Question à poser", "Marquer la question résolue"),
        "criteria" => ("", "", "Vérifier le critère"),
        _ => ("", "", "Terminer la correction"),
    }
}

/// `y8` : « 18 déc. 2026 ».
pub fn date(day: &str) -> String {
    if day.len() < 10 { day.to_owned() } else { format!("{} {}", day_month(day), &day[..4]) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Todo,
    Submitted,
}

pub(crate) struct HomeworkState {
    pub project: String,
    pub selected: String,
    pub filter: Filter,
    /// Panneaux ouverts (`statement`, `preparation`, `rubric`, `receipt`, `workload`, `methods`).
    pub open: HashSet<&'static str>,
    pub scroll: gpui::ScrollHandle,
    /// Indices révélés, par devoir, pour la durée de la visite.
    pub hints: std::collections::HashMap<String, usize>,
    pub journal: Option<crate::suivi::Journal>,
}

pub(crate) fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Formulaire d’une commande du cahier (`openForm` de la 0.8.2).
fn editor(book: &Value, op: &'static str, work: Option<&Value>, kind: &str, id: &str, today: &str) -> Option<Kind> {
    let mut values: Vec<(String, String, String, bool)> = vec![];
    let mut choices: Vec<(String, Choice)> = vec![];
    let mut toggles: Vec<(String, String, bool)> = vec![];
    let mut notes: Vec<String> = vec![];
    let mut confirm = "Enregistrer";
    let v = |k: &str, l: &str, val: String, long: bool| (k.to_owned(), l.to_owned(), val, long);
    let title = match op {
        "work" => {
            let w = work;
            let get = |k: &str| w.map_or(String::new(), |w| s(w, k).to_owned());
            values.push(v("title", "Titre du devoir", get("title"), false));
            values.push(v("subject", "Matière", get("subject"), false));
            values.push(v("topic", "Thème", get("topic"), false));
            values.push(v("statement", "Énoncé", get("statement"), true));
            values.push(v("due", "Date de remise", w.map_or_else(|| today.to_owned(), |w| s(w, "due").to_owned()), false));
            values.push(v("minutes", "Charge estimée (minutes)", w.and_then(|w| w["minutes"].as_i64()).unwrap_or(60).to_string(), false));
            values.push(v("format", "Format attendu", get("format"), false));
            let channel = w.map_or("platform", |w| s(w, "channel"));
            choices.push((
                "channel".into(),
                Choice {
                    title: "Canal de remise".into(),
                    options: hw::CHANNELS.iter().map(|(k, l)| ((*k).into(), (*l).into())).collect(),
                    selected: hw::CHANNELS.iter().position(|c| c.0 == channel).unwrap_or(1),
                },
            ));
            if w.is_none() {
                choices.push((
                    "method".into(),
                    Choice { title: "Structure de départ".into(), options: hw::METHODS.iter().map(|m| (m.key.into(), m.label.into())).collect(), selected: 0 },
                ));
            }
            if w.is_some() { "Modifier le devoir" } else { "Nouveau devoir" }.to_owned()
        }
        "line" => {
            let w = work?;
            let line = w[kind].as_array().and_then(|a| a.iter().find(|e| s(e, "id") == id));
            let (add, label, _) = list_labels(kind);
            values.push(v("title", label, line.map_or(String::new(), |l| s(l, "title").to_owned()), false));
            if kind == "steps" {
                values.push(v("days", "Jours avant la remise", line.and_then(|l| l["days"].as_i64()).unwrap_or(1).to_string(), false));
            }
            if line.is_some() { "Modifier la ligne" } else { add }.to_owned()
        }
        "extract" => {
            let w = work?;
            let kept: HashSet<String> =
                w["instructions"].as_array().map(|a| a.iter().map(|e| s(e, "title").trim().to_lowercase()).collect()).unwrap_or_default();
            for (i, c) in hw::candidates(s(w, "statement")).into_iter().enumerate() {
                if kept.contains(&c.trim().to_lowercase()) {
                    notes.push(format!("Déjà retenue · {c}"));
                } else {
                    toggles.push((i.to_string(), c, true));
                }
            }
            if toggles.is_empty() && notes.is_empty() {
                notes.push("Aucune consigne repérée. Ajoute-la depuis l’énoncé.".into());
            }
            confirm = "Garder les consignes cochées";
            "Consignes repérées".to_owned()
        }
        "rubric" => {
            work?;
            values.push(v("content", "Colle les critères", String::new(), true));
            values.push(v("source", "Origine de la grille", String::new(), false));
            notes.push("Un critère par ligne. Dans un TSV, la deuxième colonne peut contenir les points.".into());
            confirm = "Importer les critères";
            "Importer une grille".to_owned()
        }
        "receipt" => {
            work?;
            values.push(v("on", "Date réelle de remise", today.to_owned(), false));
            values.push(v("edition", "Version remise", String::new(), false));
            values.push(v("proof", "Confirmation ou preuve de remise", String::new(), true));
            "Noter une remise".to_owned()
        }
        "correction" => {
            let w = work?;
            values.push(v("correction", "Texte du corrigé", s(w, "correction").to_owned(), true));
            "Corrigé de référence".to_owned()
        }
        "feedback" => {
            work?;
            values.push(v("quote", "Retour de l’enseignant", String::new(), true));
            values.push(v("title", "Point précis à retravailler", String::new(), false));
            "Ajouter un retour".to_owned()
        }
        _ => return None,
    };
    Some(Kind::Homework {
        op,
        work: work.map_or(String::new(), |w| s(w, "id").to_owned()),
        kind: kind.to_owned(),
        id: id.to_owned(),
        title,
        values,
        choices,
        toggles,
        notes,
        confirm,
        removable: false,
        book: Box::new(book.clone()),
        today: today.to_owned(),
    })
}

/// Champs envoyés à `homework::apply`, comme le `FormData` du formulaire 0.8.2.
pub fn fields(work: &str, kind: &str, id: &str, values: Vec<(String, String)>) -> Fields {
    let mut f = vec![("work".to_owned(), work.to_owned()), ("kind".to_owned(), kind.to_owned()), ("id".to_owned(), id.to_owned())];
    f.extend(values);
    Fields(f)
}

impl Shell {
    pub fn open_homework(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.homework = Some(HomeworkState {
            project: project.to_owned(),
            selected: String::new(),
            filter: Filter::All,
            open: ["statement", "preparation"].into_iter().collect(),
            scroll: gpui::ScrollHandle::new(),
            hints: Default::default(),
            journal: None,
        });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_homework(&mut self, cx: &mut Context<Self>) {
        self.projets.homework = None;
        cx.notify();
    }

    fn homework_note(&self) -> Option<(String, String)> {
        let st = self.projets.homework.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = hw::path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| hw::DEFAULT_TEXT.to_owned(), |n| n.text.clone());
        Some((path, text))
    }

    /// Cahier lu : `Some(None)` si le bloc est illisible.
    pub fn homework_book(&self) -> Option<Option<Value>> {
        self.homework_note().map(|(_, text)| hw::read(&text))
    }

    /// Devoirs affichés (`visibleWorks`), triés par date de remise.
    pub fn homework_works(&self) -> Vec<Value> {
        let (Some(st), Some(Some(book))) = (self.projets.homework.as_ref(), self.homework_book()) else { return vec![] };
        hw::sorted(&book)
            .into_iter()
            .filter(|w| match st.filter {
                Filter::All => true,
                Filter::Todo => !hw::handed_in(w),
                Filter::Submitted => hw::handed_in(w),
            })
            .collect()
    }

    /// Devoir ouvert : celui choisi s’il reste visible, sinon le premier.
    pub fn homework_selected(&self) -> Option<Value> {
        let works = self.homework_works();
        let id = self.projets.homework.as_ref().map(|s| s.selected.clone()).unwrap_or_default();
        works.iter().find(|w| s(w, "id") == id).or(works.first()).cloned()
    }

    pub fn set_homework_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.homework.as_mut() {
            st.filter = filter;
        }
        cx.notify();
    }

    pub fn select_homework(&mut self, id: &str, cx: &mut Context<Self>) {
        let submitted = self.homework_book().flatten().and_then(|b| b["works"].as_array()?.iter().find(|w| s(w, "id") == id).map(hw::handed_in));
        if let Some(st) = self.projets.homework.as_mut() {
            // Comme la 0.8.2 : un devoir à rendre choisi depuis « Rendus » bascule le filtre sur « À faire ».
            if st.filter == Filter::Submitted && submitted == Some(false) {
                st.filter = Filter::Todo;
            }
            st.selected = id.to_owned();
        }
        cx.notify();
    }

    pub fn scroll_homework_to_end(&self) {
        if let Some(st) = self.projets.homework.as_ref() {
            st.scroll.scroll_to_bottom();
        }
    }

    pub fn toggle_homework_panel(&mut self, panel: &'static str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.homework.as_mut()
            && !st.open.remove(panel)
        {
            st.open.insert(panel);
        }
        cx.notify();
    }

    pub fn ask_homework(&mut self, op: &'static str, kind: &str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Some(book)) = self.homework_book() else { return };
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let work = if op == "work" && id.is_empty() { None } else { self.homework_selected() };
        let work = if op == "work" { work.filter(|w| s(w, "id") == id) } else { work };
        if op == "school" {
            let Some(sec) = asterelle_studios::school::section(kind) else { return };
            let school = asterelle_studios::school::clean(book.get("school"));
            let entry = school[kind].as_array().and_then(|a| a.iter().find(|e| s(e, "id") == id));
            let (title, values, choices) = crate::suivi::journal_form(sec, entry, &today);
            let sheet = crate::suivi::sheet(op, &book, "", kind, id, &today, (title, values, choices, vec![]));
            return self.open_form(sheet, window, cx);
        }
        if op == "practice" {
            let Some(w) = work else { return };
            let Some(parts) = crate::suivi::drill_form(&w, kind, id, &self.homework_sources()) else { return };
            let sheet = crate::suivi::sheet(op, &book, s(&w, "id"), kind, id, &today, parts);
            return self.open_form(sheet, window, cx);
        }
        if let Some(kind) = editor(&book, op, work.as_ref(), kind, if op == "work" { "" } else { id }, &today) {
            self.open_form(kind, window, cx);
        }
    }

    /// Coche ou décoche une ligne du devoir ouvert (`toggle`).
    pub fn toggle_homework_line(&mut self, kind: &str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(Some(book)), Some(work)) = (self.homework_book(), self.homework_selected()) else { return };
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        match hw::apply(&book, "toggle", &fields(s(&work, "id"), kind, id, vec![]), &today, &mut crate::forms::uuid_like) {
            Ok((next, _)) => self.save_homework(book, next, "toggle", String::new(), window, cx),
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    pub(crate) fn save_homework(&mut self, base: Value, book: Value, op: &str, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, text)) = self.homework_note() else { return };
        if hw::read(&text).as_ref() != Some(&base) {
            self.notice = Some(Notice { text: CHANGED.into(), problem: true });
            cx.notify();
            return;
        }
        match hw::write(&text, &book) {
            Ok(next) if next.len() > 4_000_000 => {
                self.notice = Some(Notice { text: "Cette note a atteint la taille maximale du coffre.".into(), problem: true });
                cx.notify();
            }
            Ok(next) => {
                let created = op == "work" && !base["works"].as_array().is_some_and(|a| a.iter().any(|w| s(w, "id") == id));
                if let Some(st) = self.projets.homework.as_mut() {
                    if created {
                        st.filter = Filter::All;
                        st.selected = id;
                    } else if op == "receipt" && st.filter == Filter::Todo {
                        st.filter = Filter::Submitted;
                        st.selected = id;
                    }
                }
                let expected = self.vault.notes().iter().position(|n| n.path == path).and_then(|i| self.revs.get(i).cloned());
                let done = if op == "rubric" { "Grille importée." } else { "Cahier enregistré." };
                self.apply_op(Op::Write { path, text: next, expected }, None, done, window, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    /// Enregistre un cahier entier (outils de capture).
    pub fn save_homework_public(&mut self, book: Value, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Some(base)) = self.homework_book() {
            self.save_homework(base, book, "import", String::new(), window, cx);
        }
    }

    pub(crate) fn render_homework(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let journal = self.projets.homework.as_ref().is_some_and(|st| st.journal.is_some());
        let back = button("retour-projet", if journal { "Revenir aux devoirs" } else { "Revenir au projet" }, ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(move |this, _, _, cx| if journal { this.close_school_journal(cx) } else { this.close_homework(cx) }));
        let scroll = self.projets.homework.as_ref().map(|st| st.scroll.clone()).unwrap_or_default();
        let page = div().id("devoirs").size_full().overflow_y_scroll().track_scroll(&scroll).pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.homework.as_ref() else { return div().into_any_element() };
        let (filter, open) = (st.filter, st.open.clone());
        let Some(project) = Project::from_path(&st.project) else { return page.child(div().flex().child(back)).into_any_element() };
        let page = page.child(div().flex().child(back));
        let book = self.homework_book().flatten();
        let mut actions = div().flex().flex_wrap().gap(space::S2).child(
            button("fiches-methode", "Fiches méthode", ButtonKind::Secondary, cx)
                .child(icon(Icon::BookOpen, 16., t.text_secondary))
                .flex_row_reverse()
                .aria_selected(open.contains("methods"))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_homework_panel("methods", cx))),
        );
        actions = actions.child(
            button("pages-manuel", "Pages de manuel", ButtonKind::Secondary, cx)
                .child(icon(Icon::File, 16., t.text_secondary))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.open_library(w, cx))),
        );
        if book.is_some() && !journal {
            actions = actions.child(
                button("cahier-suivi", "Cahier de suivi", ButtonKind::Secondary, cx)
                    .child(icon(Icon::NotebookPen, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.open_school_journal(cx))),
            );
            actions = actions.child(
                button("nouveau-devoir", "Nouveau devoir", ButtonKind::Primary, cx)
                    .child(icon(Icon::Plus, 16., t.on_accent))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, w, cx| this.ask_homework("work", "", "", w, cx))),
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
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(if journal { "Cahier de suivi scolaire" } else { "Devoirs" }))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(actions);
        let mut page = page.child(header);
        if open.contains("methods") {
            let mut sheet = card("devoirs-methodes", &t).child(card_title(Icon::BookOpen, "Fiches méthode", cx));
            for m in hw::METHODS.iter().filter(|m| !m.guide.is_empty()) {
                let mut list = div().flex().flex_col().gap(space::S1);
                for (i, g) in m.guide.iter().enumerate() {
                    list = list.child(div().flex().gap(space::S2).text_size(px(14.)).text_color(t.text_secondary).child(format!("{}.", i + 1)).child(*g));
                }
                sheet = sheet.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(m.label))
                        .child(list),
                );
            }
            page = page.child(sheet);
        }
        let Some(book) = book else {
            let path = hw::path(&project.folder);
            return page
                .child(
                    div()
                        .id("devoirs-illisible")
                        .text_size(px(15.))
                        .text_color(t.negative)
                        .child(tr("Ouvre Devoirs.md dans Notes pour récupérer le contenu du cahier", cx)),
                )
                .child(
                    div().flex().child(
                        button("ouvrir-devoirs", "Ouvrir Devoirs.md", ButtonKind::Secondary, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                    ),
                )
                .into_any_element();
        };
        if journal {
            return page.child(self.render_school(cx)).into_any_element();
        }
        let works = self.homework_works();
        let selected = self.homework_selected();
        let selected_id = selected.as_ref().map(|w| s(w, "id").to_owned()).unwrap_or_default();

        // Colonne de gauche : filtre, devoirs, charge par semaine.
        let mut filters = div().flex().flex_wrap().gap(space::S1);
        for (i, (label, f)) in [("Tous les devoirs", Filter::All), ("À faire", Filter::Todo), ("Rendus", Filter::Submitted)].into_iter().enumerate() {
            let on = filter == f;
            filters = filters.child(
                button(("filtre-devoirs", i), label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_homework_filter(f, cx))),
            );
        }
        let mut rail =
            card("devoirs-liste", &t).w(px(300.)).flex_none().child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Afficher", cx))).child(filters);
        if works.is_empty() {
            rail = rail.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Aucun devoir dans cette liste", cx)));
        } else {
            let mut list = div().flex().flex_col().gap(space::S1);
            for (i, w) in works.iter().enumerate() {
                let on = s(w, "id") == selected_id;
                let id = s(w, "id").to_owned();
                let sub = format!("{} · {}{}", s(w, "subject"), date(s(w, "due")), if hw::handed_in(w) { " · Rendu" } else { "" });
                list = list.child(
                    div()
                        .id(("devoir", i))
                        .role(gpui::Role::Button)
                        .aria_label(SharedString::from(s(w, "title").to_owned()))
                        .aria_selected(on)
                        .tab_index(0)
                        .px(space::S3)
                        .py(space::S2)
                        .rounded(radius::CONTROL)
                        .when(on, |d| d.bg(t.raised))
                        .hover(|d| d.bg(t.raised))
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(14.)).text_color(t.text).child(s(w, "title").to_owned()))
                        .child(div().text_size(px(12.)).text_color(t.text_muted).child(sub))
                        .on_click(cx.listener(move |this, _, _, cx| this.select_homework(&id, cx))),
                );
            }
            rail = rail.child(list);
        }
        let weeks = hw::weeks(&book);
        let mut load =
            div().flex().flex_col().gap(space::S2).child(panel_head("devoirs-charge", "Charge par semaine", open.contains("workload"), "workload", cx));
        if open.contains("workload") {
            if weeks.is_empty() {
                load = load.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucun devoir à préparer", cx)));
            }
            let all = book["works"].as_array().cloned().unwrap_or_default();
            for (wi, week) in weeks.iter().enumerate() {
                let mut block = div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(format!("Semaine du {}", date(&week.monday))))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("{} estimées", hw::duration(week.minutes))));
                for (i, id) in week.works.iter().enumerate() {
                    let Some(w) = all.iter().find(|w| s(w, "id") == id) else { continue };
                    let target = id.clone();
                    block = block.child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id(("charge-devoir", wi * 1000 + i))
                                    .role(gpui::Role::Button)
                                    .tab_index(0)
                                    .cursor_pointer()
                                    .text_size(px(13.))
                                    .text_color(t.accent_ink)
                                    .child(s(w, "title").to_owned())
                                    .on_click(cx.listener(move |this, _, _, cx| this.select_homework(&target, cx))),
                            )
                            .child(div().text_size(px(12.)).text_color(t.text_muted).child(format!(
                                "{} · {}",
                                hw::duration(w["minutes"].as_i64().unwrap_or(0)),
                                date(s(w, "due"))
                            ))),
                    );
                }
                load = load.child(block);
            }
        }
        rail = rail.child(div().h(px(1.)).bg(t.hairline)).child(load);

        let content = match selected {
            Some(w) => self.homework_details(&w, &open, cx),
            None => {
                let empty = book["works"].as_array().is_none_or(|a| a.is_empty());
                let mut c = card("devoirs-vide", &t).child(div().text_size(px(20.)).text_color(t.text).child(if empty {
                    "Prépare ton premier devoir"
                } else {
                    "Aucun devoir à afficher"
                }));
                if empty {
                    c = c.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Rassemble l’énoncé, les étapes et la remise au même endroit", cx)));
                }
                c.into_any_element()
            }
        };
        page.child(div().flex().items_start().gap(space::S4).child(rail).child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S4).child(content)))
            .into_any_element()
    }

    fn homework_details(&self, w: &Value, open: &HashSet<&'static str>, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let info = [
            ("Matière", s(w, "subject").to_owned()),
            ("Thème", s(w, "topic").to_owned()),
            ("Remise", format!("{}{}", date(s(w, "due")), if hw::handed_in(w) { " · Rendu" } else { "" })),
            ("Format", s(w, "format").to_owned()),
            ("Canal", hw::channel_label(s(w, "channel")).to_owned()),
            ("Charge prévue", hw::duration(w["minutes"].as_i64().unwrap_or(0))),
        ];
        let mut grid = div().flex().flex_wrap().gap(space::S4);
        for (k, v) in info {
            grid = grid.child(
                div()
                    .w(px(180.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(k))
                    .child(div().text_size(px(14.)).text_color(t.text).child(v)),
            );
        }
        let id = s(w, "id").to_owned();
        let identity = card("devoir-fiche", &t)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S3)
                    .child(div().font_family(font::DISPLAY).text_size(px(24.)).text_color(t.text).child(s(w, "title").to_owned()))
                    .child(
                        button("modifier-devoir", "Modifier le devoir", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, win, cx| this.ask_homework("work", "", &id, win, cx))),
                    ),
            )
            .child(grid);

        let add = |kind: &'static str, cx: &mut Context<Self>| -> AnyElement {
            add_button(("ajouter-ligne", kind_index(kind)), list_labels(kind).0, cx, move |this, win, cx| this.ask_homework("line", kind, "", win, cx))
        };
        // Énoncé et consignes.
        let statement = div().flex().flex_col().gap(space::S3).child(prose(s(w, "statement"), &t)).child(section(
            "Consignes retenues",
            self.homework_list(w, "instructions", None, true, cx),
            div()
                .flex()
                .gap(space::S2)
                .child(add_button("reperer-consignes", "Repérer les consignes", cx, |this, win, cx| this.ask_homework("extract", "", "", win, cx)))
                .child(add("instructions", cx))
                .into_any_element(),
            &t,
        ));
        let plan = hw::plan(w);
        let steps: Vec<Value> = plan
            .iter()
            .map(|(step, on)| {
                let mut step = step.clone();
                step["on"] = Value::String(on.clone());
                step
            })
            .collect();
        let preparation = div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(section(
                "Étapes",
                self.homework_list_of(&steps, "steps", Some(&|e: &Value| format!("Date proposée · {}", date(s(e, "on")))), true, cx),
                add("steps", cx),
                &t,
            ))
            .child(section("Questions à poser", self.homework_list(w, "questions", None, true, cx), add("questions", cx), &t));
        let criteria_note = |e: &Value| {
            let p = match &e["points"] {
                Value::Number(n) => format!(" · {} points", n.to_string().replace('.', ",")),
                _ => String::new(),
            };
            format!("{}{p}", s(e, "source"))
        };
        let rubric = div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(section("Pièces à remettre", self.homework_list(w, "parts", None, true, cx), add("parts", cx), &t))
            .child(section(
                "Grille d’évaluation",
                self.homework_list(w, "criteria", Some(&criteria_note), false, cx),
                add_button("importer-grille", "Importer une grille", cx, |this, win, cx| this.ask_homework("rubric", "", "", win, cx)),
                &t,
            ));
        let mut receipts: Vec<Value> = w["receipts"].as_array().cloned().unwrap_or_default();
        receipts.reverse();
        receipts.sort_by(|a, b| s(b, "on").cmp(s(a, "on")));
        let mut proofs = div().flex().flex_col().gap(space::S2);
        for r in &receipts {
            proofs = proofs.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .gap(space::S2)
                            .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(s(r, "edition").to_owned()))
                            .child(div().text_size(px(13.)).text_color(t.text_muted).child(date(s(r, "on")))),
                    )
                    .child(prose(s(r, "proof"), &t)),
            );
        }
        let corrected = !s(w, "correction").is_empty();
        let mut correction = div();
        if corrected {
            correction = correction.child(prose(s(w, "correction"), &t));
        }
        let quote = |e: &Value| format!("{} · {}", date(s(e, "on")), s(e, "quote"));
        let handed = div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(section(
                "Preuves de remise",
                proofs.into_any_element(),
                add_button("noter-remise", "Noter une remise", cx, |this, win, cx| this.ask_homework("receipt", "", "", win, cx)),
                &t,
            ))
            .child(section(
                "Corrigé de référence",
                correction.into_any_element(),
                add_button("corrige", if corrected { "Modifier le corrigé" } else { "Ajouter le corrigé" }, cx, |this, win, cx| {
                    this.ask_homework("correction", "", "", win, cx)
                }),
                &t,
            ))
            .child(section(
                "Corrections à retravailler",
                self.homework_list(w, "feedback", Some(&quote), false, cx),
                add_button("ajouter-retour", "Ajouter un retour", cx, |this, win, cx| this.ask_homework("feedback", "", "", win, cx)),
                &t,
            ));
        let shut = || div().into_any_element();
        let practice = if open.contains("practice") { self.practice_panel(w, cx) } else { shut() };
        let writing = if open.contains("writing") { self.writing_panel(w, cx) } else { shut() };
        let panels: [(&'static str, &str, AnyElement); 6] = [
            ("statement", "Énoncé et consignes", statement.into_any_element()),
            ("preparation", "Préparation", preparation.into_any_element()),
            ("rubric", "Pièces et grille d’évaluation", rubric.into_any_element()),
            ("receipt", "Remises et corrections", handed.into_any_element()),
            ("practice", "S’entraîner sur le devoir", practice),
            ("writing", "Construire et relire le texte", writing),
        ];
        let mut out = div().flex().flex_col().gap(space::S4).child(identity);
        for (key, label, body) in panels {
            let on = open.contains(key);
            let mut c = card(key, &t).child(panel_head(("panneau-devoir", kind_index(key)), label, on, key, cx));
            if on {
                c = c.child(body);
            }
            out = out.child(c);
        }
        out.into_any_element()
    }

    fn homework_list(&self, w: &Value, kind: &'static str, note: Option<&dyn Fn(&Value) -> String>, edit: bool, cx: &mut Context<Self>) -> AnyElement {
        let items = w[kind].as_array().cloned().unwrap_or_default();
        self.homework_list_of(&items, kind, note, edit, cx)
    }

    /// `P8` : lignes cochables, avec « Modifier » pour les listes éditables.
    fn homework_list_of(&self, items: &[Value], kind: &'static str, note: Option<&dyn Fn(&Value) -> String>, edit: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut list = div().flex().flex_col();
        let (_, _, toggle) = list_labels(kind);
        for (i, e) in items.iter().enumerate() {
            let done = e["done"].as_bool().unwrap_or(false);
            let (id, id2) = (s(e, "id").to_owned(), s(e, "id").to_owned());
            let mut text = div().flex_1().min_w(px(0.)).flex().flex_col().child(div().text_size(px(14.)).text_color(t.text).child(s(e, "title").to_owned()));
            if let Some(note) = note {
                text = text.child(div().text_size(px(12.)).text_color(t.text_muted).child(note(e)));
            }
            let mut row = div()
                .flex()
                .items_start()
                .gap(space::S2)
                .py(space::S2)
                .border_t_1()
                .border_color(t.hairline)
                .child(
                    div()
                        .id(("case-devoir", kind_index(kind) * 1000 + i))
                        .role(gpui::Role::CheckBox)
                        .aria_label(SharedString::from(format!("{toggle} · {}", s(e, "title"))))
                        .aria_selected(done)
                        .tab_index(0)
                        .cursor_pointer()
                        .pt(px(2.))
                        .child(icon(if done { Icon::SquareCheck } else { Icon::Square }, 16., if done { t.accent } else { t.text_muted }))
                        .on_click(cx.listener(move |this, _, win, cx| this.toggle_homework_line(kind, &id, win, cx))),
                )
                .child(text);
            if edit {
                row = row.child(
                    button(("modifier-ligne", kind_index(kind) * 1000 + i), "Modifier", ButtonKind::Ghost, cx)
                        .aria_label(format!("Modifier {}", s(e, "title")))
                        .on_click(cx.listener(move |this, _, win, cx| this.ask_homework("line", kind, &id2, win, cx))),
                );
            }
            list = list.child(row);
        }
        list.into_any_element()
    }
}

fn kind_index(kind: &str) -> usize {
    ["steps", "instructions", "parts", "questions", "criteria", "feedback", "statement", "preparation", "rubric", "receipt", "practice", "writing"]
        .iter()
        .position(|k| *k == kind)
        .unwrap_or(99)
}

pub(crate) fn card(id: &'static str, t: &Theme) -> gpui::Stateful<Div> {
    div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S4)
}

pub(crate) fn prose(text: &str, t: &Theme) -> Div {
    div().text_size(px(14.)).line_height(px(22.)).text_color(t.text_secondary).children(text.split('\n').map(|l| div().min_h(px(22.)).child(l.to_owned())))
}

pub(crate) fn section(title: &str, body: AnyElement, action: AnyElement, t: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(space::S2)
                .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(title.to_owned()))
                .child(action),
        )
        .child(body)
}

pub(crate) fn add_button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    cx: &mut Context<Shell>,
    f: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let t = cx.theme().clone();
    button(id, label, ButtonKind::Ghost, cx)
        .child(icon(Icon::Plus, 14., t.text_secondary))
        .flex_row_reverse()
        .on_click(cx.listener(move |this, _, win, cx| f(this, win, cx)))
        .into_any_element()
}

fn panel_head(id: impl Into<gpui::ElementId>, label: &str, on: bool, key: &'static str, cx: &mut Context<Shell>) -> gpui::Stateful<Div> {
    let t = cx.theme().clone();
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(label.to_owned()))
        .aria_selected(on)
        .tab_index(0)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(space::S2)
        .child(icon(if on { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_secondary))
        .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(label.to_owned()))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_homework_panel(key, cx)))
}
