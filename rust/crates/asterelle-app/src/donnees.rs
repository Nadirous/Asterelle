//! « Tables de données » (`vault-tables-studio.mjs`) et « Garder un article »
//! (`reference-capture.mjs`) de la 0.8.2.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use asterelle_core::Vault;
use asterelle_studios::article;
use asterelle_studios::tables::{self, Draft, Edit, Extra, Field, Shelf, Table, Type};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, list_row};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    uniform_list,
};
use serde_json::Value;

use crate::actions::Op;
use crate::forms::{Choice, Kind, Submit};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR, View};

const DRAFT: &str = "Enregistre d’abord le brouillon de la note des tables.";
pub const EXPORTED: &str = "Formulaire enregistré";
/// Au-delà, une ligne liée se désigne par son intitulé au lieu d’une liste de boutons.
const MAX_BUTTONS: usize = 12;
const NAME_WIDTH: f32 = 240.;
const CELL_WIDTH: f32 = 168.;
const ROW: f32 = 44.;

pub(crate) struct TablesState {
    vault: String,
    from: View,
    /// Table montrée.
    pub open: Option<String>,
    read: Option<(Arc<Vault>, ReadShelf)>,
}

type ReadShelf = Result<Arc<Shelf>, String>;

/// Nom de fichier sans caractère interdit sous Windows.
pub(crate) fn file_name(name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_control() || r#"<>:"|?*\/"#.contains(c) { '-' } else { c }).collect();
    let clean = clean.trim().trim_start_matches('.').trim_end_matches(['.', ' ']).to_owned();
    if clean.is_empty() { "table".into() } else { clean }
}

fn form(op: &'static str, id: &str, title: &str, confirm: &str, tables: &[Table]) -> Kind {
    Kind::Venture {
        op,
        tool: "",
        id: id.to_owned(),
        title: title.to_owned(),
        values: vec![],
        choices: vec![],
        notes: vec![],
        confirm: confirm.to_owned(),
        removable: false,
        base: Box::new(serde_json::to_value(tables).unwrap_or_default()),
        today: chrono::Local::now().format("%Y-%m-%d").to_string(),
    }
}

fn yes_no(title: &str, on: bool) -> Choice {
    Choice { title: title.to_owned(), options: vec![(String::new(), "Non".into()), ("on".into(), "Oui".into())], selected: usize::from(on) }
}

/// « Ajouter un champ ».
fn field_form(table: &Table, tables: &[Table]) -> Kind {
    let mut kind = form("table-field", &table.id, "Ajouter un champ", "Enregistrer le champ", tables);
    let others: Vec<(String, String)> = tables.iter().filter(|t| t.id != table.id).map(|t| (t.id.clone(), t.name.clone())).collect();
    if let Kind::Venture { values, choices, .. } = &mut kind {
        for (key, label, long) in
            [("name", "Nom du champ", false), ("min", "Minimum facultatif", false), ("max", "Maximum facultatif", false), ("options", "Choix, un par ligne", true)]
        {
            values.push((key.into(), label.into(), String::new(), long));
        }
        let types = Type::ALL.into_iter().filter(|t| *t != Type::Relation || !others.is_empty()).map(|t| (t.key().to_owned(), t.label().to_owned())).collect();
        choices.push(("type".into(), Choice { title: "Type du champ".into(), options: types, selected: 0 }));
        choices.push(("required".into(), yes_no("Champ obligatoire", false)));
        if !others.is_empty() {
            choices.push(("target".into(), Choice { title: "Table liée".into(), options: others, selected: 0 }));
        }
    }
    kind
}

/// Champs du formulaire sans rapport avec le type choisi.
pub(crate) fn hidden(op: &str, choices: &[(String, Choice)], picks: &[usize]) -> Vec<&'static str> {
    if op != "table-field" {
        return vec![];
    }
    let kind = choices.first().zip(picks.first()).and_then(|(c, p)| c.1.options.get(*p)).map(|o| o.0.as_str()).unwrap_or_default();
    let shown: &[&str] = match kind {
        "number" => &["min", "max"],
        "choice" => &["options"],
        "relation" => &["target"],
        _ => &[],
    };
    ["min", "max", "options", "target"].into_iter().filter(|k| !shown.contains(k)).collect()
}

fn targets<'a>(field: &Field, tables: &'a [Table]) -> &'a [tables::Row] {
    match &field.extra {
        Extra::Relation { target } => tables.iter().find(|t| t.id == *target).map_or(&[], |t| &t.rows),
        _ => &[],
    }
}

/// « Ajouter une ligne », ou la ligne `row` à changer.
fn row_form(table: &Table, tables: &[Table], row: Option<&tables::Row>) -> Kind {
    let id = format!("{}/{}", table.id, row.map_or("", |r| r.id.as_str()));
    let title = row.map_or_else(|| "Ajouter une ligne".to_owned(), |r| r.name.clone());
    let mut kind = form("table-row", &id, &title, "Enregistrer la ligne", tables);
    if let Kind::Venture { values, choices, removable, .. } = &mut kind {
        *removable = row.is_some();
        values.push(("name".into(), "Intitulé de la ligne".into(), row.map(|r| r.name.clone()).unwrap_or_default(), false));
        for f in &table.fields {
            let current = row.and_then(|r| r.values.get(&f.id));
            let text = match current {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string().replace('.', ","),
                _ => String::new(),
            };
            let label = if f.required { format!("{}, obligatoire", f.name) } else { f.name.clone() };
            let mut pick = |options: Vec<(String, String)>| {
                let mut all = vec![(String::new(), "Aucun".to_owned())];
                all.extend(options);
                let selected = all.iter().position(|o| o.0 == text).unwrap_or(0);
                choices.push((f.id.clone(), Choice { title: label.clone(), options: all, selected }));
            };
            match (&f.extra, f.kind) {
                (Extra::Choice { options }, _) => pick(options.iter().map(|o| (o.clone(), o.clone())).collect()),
                (Extra::Relation { .. }, _) => {
                    let rows = targets(f, tables);
                    if rows.len() <= MAX_BUTTONS {
                        pick(rows.iter().map(|r| (r.id.clone(), r.name.clone())).collect());
                    } else {
                        let name = rows.iter().find(|r| r.id == text).map(|r| r.name.clone()).unwrap_or_default();
                        values.push((f.id.clone(), format!("{label} (intitulé de la ligne liée)"), name, false));
                    }
                }
                (_, Type::Check) => choices.push((f.id.clone(), yes_no(&label, current == Some(&Value::Bool(true))))),
                (Extra::Number { min, max }, _) => {
                    let n = |v: &f64| v.to_string().replace('.', ",");
                    let limits = match (min, max) {
                        (Some(a), Some(b)) => format!(" (de {} à {})", n(a), n(b)),
                        (Some(a), None) => format!(" (au moins {})", n(a)),
                        (None, Some(b)) => format!(" (au plus {})", n(b)),
                        _ => String::new(),
                    };
                    values.push((f.id.clone(), label + &limits, text, false));
                }
                (_, Type::Date) => {
                    let day = tables::shown(f, current, tables);
                    values.push((f.id.clone(), label + " (jj/mm/aaaa)", day, false));
                }
                _ => values.push((f.id.clone(), label, text, false)),
            }
        }
    }
    kind
}

/// Identifiant d’une ligne liée à partir de ce qui est saisi : la valeur gardée si l’intitulé n’a
/// pas changé, sinon la seule ligne qui porte ce nom.
fn linked(typed: &str, field: &Field, tables: &[Table], kept: Option<&str>) -> Result<String, String> {
    let typed = typed.trim();
    let rows = targets(field, tables);
    if typed.is_empty() || rows.iter().any(|r| r.id == typed) {
        return Ok(typed.to_owned());
    }
    if let Some(row) = rows.iter().find(|r| Some(r.id.as_str()) == kept && r.name == typed) {
        return Ok(row.id.clone());
    }
    let low = typed.to_lowercase();
    let same: Vec<_> = rows.iter().filter(|r| r.name.to_lowercase() == low).collect();
    match same[..] {
        [row] => Ok(row.id.clone()),
        [] => Err(format!("Sélectionne un enregistrement valide pour « {} ».", field.name)),
        _ => Err(format!("Plusieurs lignes s’appellent « {typed} ». Renomme l’une d’elles pour la lier.")),
    }
}

/// `15/12/2026` ou `2026-12-15` ; le reste passe tel quel et sera refusé.
fn day(text: &str) -> String {
    let text = text.trim();
    match text.split('/').collect::<Vec<_>>()[..] {
        [d, m, y] if y.len() == 4 => format!("{y}-{m:0>2}-{d:0>2}"),
        _ => text.to_owned(),
    }
}

/// Contrôle le formulaire sur les tables lues à l’ouverture ; le Shell refait le changement sur la
/// note du moment.
pub(crate) fn build(op: &str, id: &str, base: &Value, fields: &[(String, String)], remove: bool, today: &str) -> Result<Submit, String> {
    let get = |key: &str| fields.iter().find(|f| f.0 == key).map(|f| f.1.clone()).unwrap_or_default();
    if op == "article" {
        let (title, source, text) = (get("title"), get("source"), get("text"));
        return Ok(Submit::Article { text: article::offline(&title, &source, &text, false, today)?, title });
    }
    let mut all = tables::read(&format!("```asterelle-tables\n{base}\n```"))?.tables;
    let edit = match op {
        "table-new" => Edit::Table { id: tables::new_id(), name: get("name") },
        "table-field" => Edit::Field {
            table: id.to_owned(),
            draft: Draft {
                name: get("name"),
                kind: get("type"),
                required: get("required") == "on",
                options: get("options"),
                min: get("min"),
                max: get("max"),
                target: get("target"),
            },
        },
        _ => {
            let (table, row) = id.split_once('/').unwrap_or((id, ""));
            if remove {
                Edit::RemoveRow { table: table.to_owned(), id: row.to_owned() }
            } else {
                let current = all.iter().find(|t| t.id == table).ok_or(tables::GONE)?;
                let kept = current.rows.iter().find(|r| r.id == row);
                let mut values = BTreeMap::new();
                for f in &current.fields {
                    let typed = get(&f.id);
                    let value = match f.kind {
                        Type::Relation => linked(&typed, f, &all, kept.and_then(|r| r.values.get(&f.id)).and_then(Value::as_str))?,
                        Type::Date => day(&typed),
                        _ => typed,
                    };
                    values.insert(f.id.clone(), value.into());
                }
                Edit::Row { table: table.to_owned(), id: (!row.is_empty()).then(|| row.to_owned()), name: get("name"), values }
            }
        }
    };
    edit.apply(&mut all)?;
    Ok(Submit::Tables(Box::new(edit)))
}

impl Shell {
    pub fn open_tables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.view;
        self.go(View::Projets, window, cx);
        self.projets.tables = Some(TablesState { vault: self.vault_key.clone(), from, open: None, read: None });
    }

    pub fn close_tables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.tables.take() {
            self.go(st.from, window, cx);
        }
    }

    pub(crate) fn tables_are_current(&mut self) -> bool {
        if self.projets.tables.as_ref().is_some_and(|st| st.vault != self.vault_key) {
            self.projets.tables = None;
        }
        self.projets.tables.is_some()
    }

    /// Tables du coffre, relues seulement quand il change.
    pub(crate) fn table_shelf(&mut self) -> ReadShelf {
        if let Some((_, shelf)) = self.projets.tables.as_ref().and_then(|st| st.read.as_ref()).filter(|r| Arc::ptr_eq(&r.0, &self.vault)) {
            return shelf.clone();
        }
        let shelf = self.note_at(tables::PATH).map_or(Ok(Shelf::default()), |id| tables::read(&self.vault.note(id).text)).map(Arc::new);
        if let Some(st) = self.projets.tables.as_mut() {
            st.read = Some((self.vault.clone(), shelf.clone()));
        }
        shelf
    }

    /// Table montrée : celle choisie, sinon la première.
    fn shown_table(&mut self) -> Option<(Table, Arc<Shelf>)> {
        let shelf = self.table_shelf().ok()?;
        let open = self.projets.tables.as_ref()?.open.clone();
        let table = shelf.tables.iter().find(|t| Some(&t.id) == open.as_ref()).or(shelf.tables.first())?.clone();
        Some((table, shelf))
    }

    pub fn show_table(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.tables.as_mut() {
            st.open = Some(id.to_owned());
            cx.notify();
        }
    }

    fn tables_say(&mut self, text: impl Into<SharedString>, problem: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem });
        cx.notify();
    }

    /// « Nouvelle table ».
    pub fn ask_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.table_shelf() {
            Ok(shelf) => {
                let mut kind = form("table-new", "", "Nouvelle table", "Créer la table", &shelf.tables);
                if let Kind::Venture { values, .. } = &mut kind {
                    values.push(("name".into(), "Nom de la table".into(), String::new(), false));
                }
                self.open_form(kind, window, cx);
            }
            Err(e) => self.tables_say(e, true, cx),
        }
    }

    /// « Ajouter un champ ».
    pub fn ask_table_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((table, shelf)) = self.shown_table() {
            self.open_form(field_form(&table, &shelf.tables), window, cx);
        }
    }

    /// « Ajouter une ligne », ou la ligne `row`.
    pub fn ask_table_row(&mut self, row: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((table, shelf)) = self.shown_table() {
            let row = row.and_then(|id| table.rows.iter().find(|r| r.id == id));
            self.open_form(row_form(&table, &shelf.tables, row), window, cx);
        }
    }

    /// Ouvre une ligne liée, dans sa table.
    pub fn follow_table_link(&mut self, table: &str, row: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_table(table, cx);
        self.ask_table_row(Some(row), window, cx);
    }

    /// Écrit un changement dans `Données/Tables.md`, le reste de la note intact.
    pub(crate) fn change_tables(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        if self.drafts.get(tables::PATH).is_some() {
            return self.tables_say(DRAFT, true, cx);
        }
        let note = self.note_at(tables::PATH);
        let text = note.map(|id| self.vault.note(id).text.clone()).unwrap_or_default();
        let expected = note.map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        match tables::change(&text, |all| edit.apply(all)) {
            Ok(text) => {
                if let (Edit::Table { id, .. }, Some(st)) = (&edit, self.projets.tables.as_mut()) {
                    st.open = Some(id.clone());
                }
                self.apply_op(Op::Write { path: tables::PATH.into(), text, expected }, None, edit.done(), window, cx);
            }
            Err(e) => self.tables_say(e, true, cx),
        }
    }

    /// « Exporter le formulaire HTML ».
    pub fn export_table_form(&mut self, cx: &mut Context<Self>) {
        let Some((table, _)) = self.shown_table() else { return };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&format!("Formulaire {}.html", file_name(&table.name))));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                let _ = this.update(cx, |this, cx| this.export_table_form_to(&table.id, path, cx));
            }
        })
        .detach();
    }

    pub fn export_table_form_to(&mut self, table: &str, path: PathBuf, cx: &mut Context<Self>) {
        let page = self.table_shelf().ok().and_then(|s| s.tables.iter().find(|t| t.id == table).map(|t| tables::form_file(t, &s.tables)));
        match page.map(|page| std::fs::write(path, page)) {
            Some(Ok(())) => self.tables_say(EXPORTED, false, cx),
            Some(Err(e)) => self.tables_say(format!("Le formulaire n’a pas pu être enregistré : {e}"), true, cx),
            None => self.tables_say(tables::GONE, true, cx),
        }
    }

    /// « Importer les réponses JSON ».
    pub fn import_table_answers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((table, _)) = self.shown_table() else { return };
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Ajouter les réponses".into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.import_table_answers_from(&table.id, &path, window, cx));
            }
        })
        .detach();
    }

    pub fn import_table_answers_from(&mut self, table: &str, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let size = std::fs::metadata(path).map_or(0, |m| m.len());
        let json = if (1..=tables::MAX_ANSWERS as u64).contains(&size) { std::fs::read_to_string(path).unwrap_or_default() } else { String::new() };
        self.change_tables(Edit::Answers { table: table.to_owned(), json }, window, cx);
    }

    /// « Garder un article ».
    pub fn ask_article(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut kind = form("article", "", "Garder un article", "Garder dans mes références", &[]);
        if let Kind::Venture { values, notes, .. } = &mut kind {
            for (key, label, long) in [("title", "Titre de l’article", false), ("source", "Lien de la page", false), ("text", "Texte de l’article", true)] {
                values.push((key.into(), label.into(), String::new(), long));
            }
            notes.push("Colle le texte, ou choisis la page enregistrée depuis ton navigateur. Rien n’est téléchargé.".into());
        }
        self.open_form(kind, window, cx);
    }

    pub(crate) fn keep_article(&mut self, title: &str, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let title: String = title.chars().take(130).collect();
        let path = asterelle_core::store::free_path(&self.vault, article::FOLDER, &title);
        self.apply_op(Op::Write { path: path.clone(), text, expected: None }, Some(path), "Article gardé", window, cx);
    }

    /// Démonstration des captures : un cahier de lecture lié à ses auteurs. Rend la table des
    /// livres et sa première ligne.
    pub fn show_demo_tables(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (String, String) {
        let (authors, books) = (tables::new_id(), tables::new_id());
        let text = tables::change("", |all| {
            tables::add_table(all, &books, "Lectures")?;
            tables::add_table(all, &authors, "Auteurs")?;
            for name in ["Colette", "Jules Verne", "Émile Zola", "George Sand", "Annie Ernaux"] {
                tables::put_row(all, &authors, None, name, &BTreeMap::new())?;
            }
            let field = |name: &str, kind: &str| Draft { name: name.into(), kind: kind.into(), ..Default::default() };
            tables::add_field(all, &books, &Draft { target: authors.clone(), ..field("Auteur", "relation") })?;
            tables::add_field(all, &books, &Draft { options: "Lu\nEn cours\nÀ lire".into(), ..field("État", "choice") })?;
            tables::add_field(all, &books, &Draft { min: "1".into(), ..field("Pages", "number") })?;
            tables::add_field(all, &books, &field("Fini le", "date"))?;
            tables::add_field(all, &books, &field("Au programme", "check"))?;
            for (name, author, state, pages, day, school) in [
                ("Sido", 0, "Lu", "96", "2026-09-28", "on"),
                ("Les Vrilles de la vigne", 0, "Lu", "184", "2026-10-11", "on"),
                ("Vingt mille lieues sous les mers", 1, "En cours", "606", "", ""),
                ("Germinal", 2, "À lire", "592", "", "on"),
                ("La Mare au diable", 3, "Lu", "160", "2026-11-22", ""),
                ("La Place", 4, "Lu", "113", "2026-12-06", "on"),
                ("Au Bonheur des dames", 2, "À lire", "544", "", ""),
            ] {
                let author = all[1].rows[author].id.clone();
                let values = all[0].fields.iter().zip([author.as_str(), state, pages, day, school]).map(|(f, v)| (f.id.clone(), v.into())).collect();
                tables::put_row(all, &books, None, name, &values)?;
            }
            Ok(())
        })
        .expect("tables de démonstration");
        let first = tables::read(&text).ok().and_then(|s| s.tables[0].rows.first().map(|r| r.id.clone())).unwrap_or_default();
        self.apply_op(Op::Write { path: tables::PATH.into(), text, expected: None }, None, "", window, cx);
        (books, first)
    }

    pub(crate) fn render_tables(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-tables", "Revenir", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, w, cx| this.close_tables(w, cx)));
        let shelf = self.table_shelf();
        let new = button("nouvelle-table", "Nouvelle table", if shelf.as_ref().is_ok_and(|s| s.tables.is_empty()) { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
            .on_click(cx.listener(|this, _, w, cx| this.ask_table(w, cx)));
        let header = div()
            .flex()
            .flex_none()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Tables de données", cx)))
            .child(new);
        let page = div()
            .id("tables")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().flex_none().child(back))
            .child(header);
        let say = |text: String, color| div().py(space::S2).text_size(px(14.)).line_height(px(22.)).text_color(color).child(text);
        let shelf = match shelf {
            Ok(shelf) => shelf,
            Err(e) => {
                let open = button("ouvrir-note-tables", "Ouvrir la note", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.open_path(tables::PATH, w, cx)));
                return page.child(say(e, t.negative)).child(div().flex().child(open)).into_any_element();
            }
        };
        let Some((table, _)) = self.shown_table() else {
            return page.child(say("Crée une table pour commencer".into(), t.text_secondary)).into_any_element();
        };
        let partial = shelf.partial.then(|| say(tables::PARTIAL.into(), t.negative));
        let mut list = vec![];
        for (i, other) in shelf.tables.iter().enumerate() {
            let (id, on) = (other.id.clone(), other.id == table.id);
            list.push(
                list_row(("table", i), Icon::Panels, other.name.clone(), other.rows.len().to_string(), on, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.show_table(&id, cx))),
            );
        }
        let actions = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .gap(space::S2)
            .child(button("ajouter-ligne", "Ajouter une ligne", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_table_row(None, w, cx))))
            .child(button("ajouter-champ", "Ajouter un champ", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_table_field(w, cx))))
            .when(!table.fields.is_empty(), |d| {
                d.child(button("exporter-formulaire", "Exporter le formulaire HTML", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export_table_form(cx))))
                    .child(
                        button("importer-reponses", "Importer les réponses JSON", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.import_table_answers(w, cx))),
                    )
            });
        let plural = |n: usize| if n > 1 { "s" } else { "" };
        let (r, f) = (table.rows.len(), table.fields.len());
        let count = format!("{r} ligne{}, {f} champ{}", plural(r), plural(f));
        let content = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_baseline()
                    .gap(space::S3)
                    .child(div().min_w(px(0.)).truncate().text_size(px(20.)).line_height(px(28.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(table.name.clone()))
                    .child(div().flex_none().text_size(px(13.)).text_color(t.text_muted).child(count)),
            )
            .children(partial)
            .child(actions)
            .child(self.table_grid(table, shelf.clone(), window, cx));
        page.child(
            div()
                .flex()
                .flex_1()
                .min_h(px(0.))
                .gap(space::S6)
                .child(
                    div()
                        .id("liste-tables")
                        .role(Role::List)
                        .aria_label(tr("Table à ouvrir", cx))
                        .w(px(232.))
                        .flex_none()
                        .h_full()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .children(list),
                )
                .child(content),
        )
        .into_any_element()
    }

    /// Lignes de la table ; seules celles à l’écran sont dessinées.
    fn table_grid(&self, table: Table, shelf: Arc<Shelf>, _window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let empty = match (table.rows.is_empty(), table.fields.is_empty()) {
            (true, true) => Some("Ajoute un champ, puis une ligne"),
            (true, false) => Some("Ajoute une ligne, ou importe les réponses d’un formulaire"),
            _ => None,
        };
        let cell = |width: f32, right: bool| div().w(px(width)).flex_none().px(space::S3).truncate().when(right, |d| d.text_right());
        let total = NAME_WIDTH + CELL_WIDTH * table.fields.len() as f32;
        let head = div()
            .flex()
            .flex_none()
            .h(px(36.))
            .items_center()
            .border_b_1()
            .border_color(t.hairline)
            .text_size(px(13.))
            .text_color(t.text_muted)
            .child(cell(NAME_WIDTH, false).child(tr("Intitulé", cx)))
            .children(table.fields.iter().map(|f| cell(CELL_WIDTH, f.kind == Type::Number).child(f.name.clone())));
        let entity = cx.entity();
        let count = table.rows.len();
        let table = Arc::new(table);
        let rows = uniform_list(("lignes-table", 0usize), count, move |range, _, cx| {
            let t = cx.theme().clone();
            range
                .map(|i| {
                    let row = &table.rows[i];
                    let (id, shell) = (row.id.clone(), entity.clone());
                    let cells = table.fields.iter().enumerate().map(|(n, f)| {
                        let value = row.values.get(&f.id);
                        let text = match (f.kind, value) {
                            // Une case vide se lit d’un coup d’œil.
                            (Type::Check, Some(Value::Bool(false)) | None) => "—".into(),
                            _ => tables::shown(f, value, &shelf.tables),
                        };
                        let base = div()
                            .w(px(CELL_WIDTH))
                            .flex_none()
                            .px(space::S3)
                            .truncate()
                            .when(f.kind == Type::Number, |d| d.text_right().font_family(font::MONO).text_size(px(13.)));
                        match (&f.extra, value.and_then(Value::as_str)) {
                            (Extra::Relation { target }, Some(to)) if !to.is_empty() && targets(f, &shelf.tables).iter().any(|r| r.id == to) => {
                                let (target, to, shell) = (target.clone(), to.to_owned(), entity.clone());
                                base.child(
                                    div()
                                        .id(("lien", i * 100 + n))
                                        .role(Role::Link)
                                        .aria_label(text.clone())
                                        .tab_index(0)
                                        .truncate()
                                        .cursor_pointer()
                                        .text_color(t.accent_ink)
                                        .hover(|d| d.underline())
                                        .focus_visible(|d| d.underline())
                                        .child(text)
                                        .on_click(move |_, w, cx| {
                                            cx.stop_propagation();
                                            shell.update(cx, |s, cx| s.follow_table_link(&target, &to, w, cx));
                                        }),
                                )
                            }
                            _ => base.child(text),
                        }
                    });
                    div()
                        .id(("ligne-table", i))
                        .role(Role::Button)
                        .aria_label(format!("Ouvrir la ligne {}", row.name))
                        .tab_index(0)
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .border_b_1()
                        .border_color(t.hairline)
                        .cursor_pointer()
                        .text_size(px(14.))
                        .text_color(t.text_secondary)
                        .hover(|d| d.bg(t.raised_hover))
                        .focus_visible(|d| d.bg(t.raised_hover))
                        .child(div().w(px(NAME_WIDTH)).flex_none().px(space::S3).truncate().text_color(t.text).child(row.name.clone()))
                        .children(cells)
                        .on_click(move |_, w, cx| shell.update(cx, |s, cx| s.ask_table_row(Some(&id), w, cx)))
                })
                .collect::<Vec<_>>()
        })
        .flex_1()
        .min_h(px(0.));
        let height = 36. + ROW * count as f32 + 2.;
        div()
            .id("table-ouverte")
            .flex_1()
            .min_h(px(0.))
            .child(
                div()
                    .id("table-defilement")
                    .w_full()
                    .max_h_full()
                    .h(px(if empty.is_some() { 36. + 64. } else { height }))
                    .overflow_x_scroll()
                    .rounded(radius::CARD)
                    .border_1()
                    .border_color(t.hairline)
                    .bg(t.card)
                    .child(div().w_full().min_w(px(total)).h_full().flex().flex_col().child(head).map(|d| match empty {
                        Some(text) => d.child(div().px(space::S3).py(space::S5).text_size(px(14.)).text_color(t.text_secondary).child(text)),
                        None => d.child(rows),
                    })),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_days_and_linked_names_become_stored_values() {
        assert_eq!((day("15/12/2026"), day("2026-12-15"), day("5/3/2026"), day("demain")), ("2026-12-15".into(), "2026-12-15".into(), "2026-03-05".into(), "demain".into()));
        let mut all = vec![];
        tables::add_table(&mut all, "a", "Auteurs").unwrap();
        tables::add_table(&mut all, "l", "Livres").unwrap();
        for name in ["Colette", "Sand", "Sand"] {
            tables::put_row(&mut all, "a", None, name, &BTreeMap::new()).unwrap();
        }
        tables::add_field(&mut all, "l", &Draft { name: "Auteur".into(), kind: "relation".into(), target: "a".into(), ..Default::default() }).unwrap();
        let (field, colette, sand) = (all[1].fields[0].clone(), all[0].rows[0].id.clone(), all[0].rows[2].id.clone());
        assert_eq!(linked(" colette ", &field, &all, None), Ok(colette));
        assert_eq!(linked("Sand", &field, &all, Some(&sand)), Ok(sand));
        assert!(linked("Sand", &field, &all, None).unwrap_err().starts_with("Plusieurs lignes"));
        assert!(linked("Hugo", &field, &all, None).unwrap_err().starts_with("Sélectionne"));
        assert_eq!(file_name("..Notes : 1/2 ?"), "Notes - 1-2 -");
    }
}
