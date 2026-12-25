//! « Banque et administration » du budget (classe `u6` de la 0.8.2) : réserve annuelle,
//! montants en devise, relevés de compte rapprochés et répartis, échéances, dossiers,
//! clauses, contrats et coordonnées, gardés dans la clé `finance` de `Budget.md`.

use std::collections::HashSet;

use asterelle_studios::budget::{self as bd, Book};
use asterelle_studios::finance::{self as fi, Import};
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, meta};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::{
    AnyElement, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
};
use serde_json::Value;

use crate::forms::{Choice, Kind, Submit};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub const CHANGED: &str = "Le budget a changé. Rouvre la fiche.";

pub(crate) struct FinanceState {
    pub tab: &'static str,
    pub search: Entity<TextEditor>,
    /// Fiches dépliées.
    pub open: HashSet<String>,
    _changed: Subscription,
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn tab_key(tab: &str) -> &'static str {
    fi::TABS.iter().find(|t| t.0 == tab).map_or("reserve", |t| t.0)
}

/// Formulaire d’une fiche (`reserve`, `fx`, `bank`, `admin`, `reconcile`, `split` de la 0.8.2).
pub(crate) fn editor(book: &Book, tab: &'static str, op: &'static str, id: &str, text: Option<String>) -> Option<Kind> {
    let data = fi::normalize(book.finance());
    let found = data[tab].as_array().and_then(|l| l.iter().find(|x| x["id"].as_str() == Some(id))).cloned();
    let s = |v: &Value| fi::js_string(Some(v));
    let mut values: Vec<(String, String, String, bool)> = vec![];
    let mut choices: Vec<(String, Choice)> = vec![];
    let mut toggles: Vec<(String, String, bool)> = vec![];
    let mut notes: Vec<String> = vec![];
    let value = |k: &str, l: &str, v: String, long: bool| (k.to_owned(), l.to_owned(), v, long);
    let money = |c: i64| bd::money(c, &book.currency);
    let choice = |title: &str, options: Vec<(String, String)>, current: &str| {
        let selected = options.iter().position(|o| o.0 == current).unwrap_or(0);
        Choice { title: title.into(), options, selected }
    };
    let month = today()[..7].to_owned();
    let (title, confirm) = match (op, tab) {
        ("edit", "reserve") => {
            let e = found.as_ref();
            values.push(value("title", "Échéance ou dépense", e.map_or(String::new(), |e| s(&e["title"])), false));
            values.push(value("amount", "Montant à couvrir", e.map_or(String::new(), |e| fi::input(fi::int(e.get("amount")))), false));
            values.push(value("saved", "Déjà réservé", e.map_or("0".into(), |e| fi::input(fi::int(e.get("saved")))), false));
            values.push(value("start", "Premier mois", e.map_or(month.clone(), |e| s(&e["start"])), false));
            values.push(value("end", "Dernier mois", e.map_or(month.clone(), |e| s(&e["end"])), false));
            ("Préparer une réserve annuelle".to_owned(), "Enregistrer la réserve")
        }
        ("edit", "fx") => {
            let e = found.as_ref();
            values.push(value("title", "Libellé", e.map_or(String::new(), |e| s(&e["title"])), false));
            values.push(value("amount", "Montant en devise", e.map_or(String::new(), |e| fi::input(fi::int(e.get("amount")))), false));
            let options = bd::CURRENCIES.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
            choices.push(("currency".into(), choice("Devise du montant", options, e.map_or("USD", |e| e["currency"].as_str().unwrap_or("USD")))));
            values.push(value("rate", &format!("Taux vers {}", book.currency), e.map_or("1".into(), |e| s(&e["rate"])), false));
            values.push(value("day", "Date du taux", e.map_or_else(today, |e| s(&e["day"])), false));
            ("Montant en devise".to_owned(), "Enregistrer le montant")
        }
        ("edit", "bank") => {
            values.push(value("table", "Ou colle le relevé", text.unwrap_or_default(), true));
            values.push(value("day", "Colonne de la date", "1".into(), false));
            values.push(value("title", "Colonne du libellé", "2".into(), false));
            values.push(value("amount", "Colonne du montant signé", "3".into(), false));
            let options = fi::DELIMITERS.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
            choices.push(("delimiter".into(), choice("Séparateur", options, "auto")));
            toggles.push(("skip".into(), "Le fichier commence par les noms de colonnes".into(), true));
            ("Importer un relevé CSV".to_owned(), "Contrôler le relevé")
        }
        ("edit", _) => {
            let sheet = fi::sheet(tab)?;
            let e = found.as_ref();
            for (k, label) in sheet.fields {
                let current = e.map_or(String::new(), |e| s(&e[*k]));
                match *k {
                    "day" | "end" => values.push(value(k, label, if current.is_empty() { today() } else { current }, false)),
                    "status" => {
                        let options = fi::STATES.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
                        choices.push(((*k).into(), choice(label, options, if current.is_empty() { "todo" } else { &current })));
                    }
                    "source" | "body" | "address" | "parties" | "pieces" => values.push(value(k, label, current, true)),
                    _ => values.push(value(k, label, current, false)),
                }
            }
            (if e.is_some() { "Modifier la fiche".to_owned() } else { sheet.add.to_owned() }, "Enregistrer la fiche")
        }
        ("match", "bank") => {
            let tx = found.as_ref()?;
            notes.push(format!("{} · {}", s(&tx["title"]), money(fi::int(tx.get("amount")))));
            let bank = data["bank"].as_array().cloned().unwrap_or_default();
            let linked: Vec<&str> = tx["links"].as_array().map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
            for e in fi::candidates(&bank, tx, &book.entries) {
                toggles.push((e.id.clone(), format!("{} · {} · {}", e.title, e.on, money(e.amount)), linked.contains(&e.id.as_str())));
            }
            if toggles.is_empty() {
                notes.push("Aucun mouvement réglé du budget ne peut expliquer cette transaction.".into());
            }
            ("Rapprocher une transaction".to_owned(), "Enregistrer le rapprochement")
        }
        ("split", "bank") => {
            let tx = found.as_ref()?;
            notes.push(format!("{} · {}", s(&tx["title"]), money(fi::int(tx.get("amount")))));
            let parts: Vec<String> = tx["parts"].as_array().map_or(vec![], |a| {
                a.iter().map(|p| format!("{} | {} | {}", s(&p["category"]), s(&p["project"]), fi::input(fi::int(p.get("amount"))))).collect()
            });
            values.push(value("parts", "Catégorie | Projet facultatif | Montant", parts.join("\n"), true));
            notes.push("Une ligne par part. Le total doit correspondre au montant du relevé.".into());
            ("Fractionner la transaction".to_owned(), "Enregistrer la répartition")
        }
        _ => return None,
    };
    Some(Kind::Finance {
        op,
        tab,
        id: id.to_owned(),
        title,
        values,
        choices,
        toggles,
        notes,
        confirm,
        removable: op == "edit" && tab != "bank" && found.is_some(),
        base: Box::new(book.clone()),
        staged: vec![],
    })
}

/// Valide un formulaire de fiche et rend la nouvelle partie `finance`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build(
    op: &str,
    tab: &str,
    id: &str,
    base: &Book,
    fields: &[(String, String)],
    checked: &[String],
    staged: &[Value],
    remove: bool,
    make_id: &mut dyn FnMut() -> String,
) -> Result<Submit, String> {
    let data = fi::normalize(base.finance());
    let get = |k: &str| fields.iter().find(|f| f.0 == k).map_or("", |f| f.1.as_str());
    let found = data[tab].as_array().and_then(|l| l.iter().find(|x| x["id"].as_str() == Some(id))).cloned();
    let done = |data: Value, active: Option<String>| Ok(Submit::Finance { base: Box::new(base.clone()), data: Box::new(data), active });
    if remove {
        return done(fi::set(&data, tab, Some(id), None)?, None);
    }
    let fresh = if found.is_some() { id.to_owned() } else { make_id() };
    let existing = found.as_ref().map(|_| id);
    match (op, tab) {
        ("edit", "reserve") => {
            let item = fi::reserve(fields, &fresh)?;
            done(fi::set(&data, tab, existing, Some(item))?, Some(fresh))
        }
        ("edit", "fx") => {
            let item = fi::foreign(fields, &fresh)?;
            done(fi::set(&data, tab, existing, Some(item))?, Some(fresh))
        }
        ("edit", "bank") => {
            let opts = Import { day: get("day"), title: get("title"), amount: get("amount"), skip: checked.iter().any(|c| c == "skip"), delimiter: get("delimiter") };
            let bank = data["bank"].as_array().cloned().unwrap_or_default();
            let (entries, duplicates) = fi::import(get("table"), &opts, &bank, make_id)?;
            Ok(Submit::FinancePreview { base: Box::new(base.clone()), entries, duplicates })
        }
        ("confirm", "bank") => {
            let mut bank = data["bank"].as_array().cloned().unwrap_or_default();
            if bank.len() + staged.len() > 2000 {
                return Err("Le journal contient déjà trop de transactions.".into());
            }
            bank.extend(staged.iter().cloned());
            let mut next = data.as_object().cloned().unwrap_or_default();
            next.insert("bank".into(), Value::Array(bank));
            done(Value::Object(next), None)
        }
        ("match", "bank") => {
            let tx = found.ok_or("Cette fiche n’est plus disponible.")?;
            let bank = data["bank"].as_array().cloned().unwrap_or_default();
            let item = fi::reconcile(&bank, &tx, &base.entries, checked)?;
            done(fi::set(&data, tab, Some(id), Some(item))?, Some(id.to_owned()))
        }
        ("split", "bank") => {
            let tx = found.ok_or("Cette fiche n’est plus disponible.")?;
            let item = fi::split(&tx, get("parts"))?;
            done(fi::set(&data, tab, Some(id), Some(item))?, Some(id.to_owned()))
        }
        ("edit", _) => {
            let item = fi::admin(tab, found.as_ref(), fields, &fresh)?;
            done(fi::set(&data, tab, existing, Some(item))?, Some(fresh))
        }
        _ => Err("Cette fiche n’est plus disponible.".into()),
    }
}

impl Shell {
    pub fn open_finance(&mut self, cx: &mut Context<Self>) {
        let search = cx.new(|cx| TextEditor::new("", cx).single_line("Libellé, date, responsable…"));
        let changed = cx.subscribe(&search, |_, _, _: &Changed, cx| cx.notify());
        if let Some(st) = self.projets.budget.as_mut() {
            st.finance = Some(FinanceState { tab: "reserve", search, open: HashSet::new(), _changed: changed });
        }
        cx.notify();
    }

    pub fn close_finance(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.budget.as_mut() {
            st.finance = None;
        }
        cx.notify();
    }

    fn finance_state(&mut self) -> Option<&mut FinanceState> {
        self.projets.budget.as_mut()?.finance.as_mut()
    }

    pub fn set_finance_tab(&mut self, tab: &str, cx: &mut Context<Self>) {
        let key = tab_key(tab);
        if let Some(st) = self.finance_state() {
            st.tab = key;
            st.search.update(cx, |e, cx| e.set_text("", cx));
        }
        cx.notify();
    }

    pub fn set_finance_search(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.finance_state() {
            st.search.update(cx, |e, cx| e.set_text(text, cx));
        }
        cx.notify();
    }

    pub fn toggle_finance_row(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.finance_state()
            && !st.open.remove(id)
        {
            st.open.insert(id.to_owned());
        }
        cx.notify();
    }

    /// Partie `finance` lue et nettoyée, avec le carnet (`None` si le budget est illisible).
    pub fn finance_data(&self) -> Option<(Book, Value)> {
        let book = self.budget_book()??;
        let data = fi::normalize(book.finance());
        Some((book, data))
    }

    pub fn finance_tab(&self) -> Option<&'static str> {
        self.projets.budget.as_ref()?.finance.as_ref().map(|f| f.tab)
    }

    /// Ouvre le formulaire d’une fiche (`op` : edit, match, split).
    pub fn ask_finance(&mut self, op: &'static str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(Some(book)), Some(tab)) = (self.budget_book(), self.finance_tab()) else { return };
        if let Some(kind) = editor(&book, tab, op, id, None) {
            self.open_form(kind, window, cx);
        }
    }

    /// « Charger un fichier CSV » : le texte du relevé remplit le formulaire d’import.
    pub fn finance_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let text = match std::fs::metadata(&path) {
                Ok(m) if m.len() > 2_000_000 => Err("Choisis un fichier de moins de 2 Mo ou le texte collé.".to_owned()),
                _ => std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| format!("Le fichier n’a pas pu être lu : {e}")),
            };
            let _ = this.update_in(cx, |this, window, cx| match text {
                Ok(text) => this.import_finance_text(text, window, cx),
                Err(e) => {
                    this.notice = Some(Notice { text: e.into(), problem: true });
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Ouvre l’import avec un relevé déjà chargé.
    pub fn import_finance_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Some(book)) = self.budget_book() else { return };
        if let Some(kind) = editor(&book, "bank", "edit", "", Some(text)) {
            self.open_form(kind, window, cx);
        }
    }

    /// Relevé contrôlé : aperçu puis « Valider l’import ».
    pub(crate) fn preview_finance(&mut self, base: Book, entries: Vec<Value>, duplicates: usize, window: &mut Window, cx: &mut Context<Self>) {
        let summary = format!("{} transactions nouvelles · {duplicates} doublons", entries.len());
        if entries.is_empty() {
            self.notice = Some(Notice { text: summary.into(), problem: false });
            cx.notify();
            return;
        }
        let money = |c: i64| bd::money(c, &base.currency);
        let mut notes = vec![summary];
        notes.extend(entries.iter().take(8).map(|e| format!("{} · {} · {}", fi::js_string(e.get("day")), fi::js_string(e.get("title")), money(fi::int(e.get("amount"))))));
        let kind = Kind::Finance {
            op: "confirm",
            tab: "bank",
            id: String::new(),
            title: "Importer un relevé CSV".into(),
            values: vec![],
            choices: vec![],
            toggles: vec![],
            notes,
            confirm: "Valider l’import",
            removable: false,
            base: Box::new(base),
            staged: entries,
        };
        self.open_form(kind, window, cx);
    }

    /// Enregistre la partie `finance` si le budget n’a pas changé depuis l’ouverture.
    pub(crate) fn save_finance(&mut self, base: Book, data: Value, active: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.budget_book() != Some(Some(base.clone())) {
            self.notice = Some(Notice { text: CHANGED.into(), problem: true });
            cx.notify();
            return;
        }
        let mut book = base.clone();
        book.rest.insert("finance".into(), data);
        if let Some(id) = active
            && let Some(st) = self.finance_state()
        {
            st.open.insert(id);
        }
        self.save_budget(base, book, None, window, cx);
    }

    /// Coche ou décoche une pièce d’un dossier.
    pub fn toggle_finance_piece(&mut self, id: &str, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((book, data)) = self.finance_data() else { return };
        let Some(item) = data["cases"].as_array().and_then(|l| l.iter().find(|x| x["id"].as_str() == Some(id))) else { return };
        let Some(next) = fi::toggle_piece(item, index) else { return };
        if let Ok(data) = fi::set(&data, "cases", Some(id), Some(next)) {
            self.save_finance(book, data, Some(id.to_owned()), window, cx);
        }
    }

    /// « Exporter les coordonnées » en Markdown.
    pub fn export_finance_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((_, data)) = self.finance_data() else { return };
        let Some(item) = data["profiles"].as_array().and_then(|l| l.iter().find(|x| x["id"].as_str() == Some(id))).cloned() else { return };
        let name: String = fi::js_string(item.get("title")).chars().map(|c| if "<>:\"|?*\\/".contains(c) || c.is_control() { '-' } else { c }).collect();
        let body = fi::profile_markdown(&item);
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&format!("{name}.md")));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, body);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Coordonnées exportées.".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_finance(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-budget", "Revenir au budget", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_finance(cx)));
        let page = div()
            .id("banque")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back));
        let Some(st) = self.projets.budget.as_ref() else { return page.into_any_element() };
        let Some(fin) = st.finance.as_ref() else { return page.into_any_element() };
        let (tab, search, open) = (fin.tab, fin.search.clone(), fin.open.clone());
        let project = Project::from_path(&st.project).map(|p| p.title).unwrap_or_default();
        let Some((book, data)) = self.finance_data() else {
            return page
                .child(div().text_size(px(15.)).text_color(t.negative).child(tr("Ouvre Budget.md dans Notes pour récupérer le contenu du budget", cx)))
                .into_any_element();
        };
        let currency = book.currency.clone();
        let money = |c: i64, cur: &str| bd::money(c, cur);
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Banque et administration", cx));
        let mut tabs = div().id("banque-rubriques").role(gpui::Role::TabList).aria_label(tr("Banque et administration", cx)).flex().flex_wrap().gap(space::S2);
        for (i, (key, label)) in fi::TABS.iter().enumerate() {
            let on = *key == tab;
            tabs = tabs.child(
                button(("banque-rubrique", i), *label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .role(gpui::Role::Tab)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_finance_tab(key, cx))),
            );
        }
        let mut tools = div().flex().items_end().gap(space::S2).child(div().w(px(380.)).child(field("Chercher dans cette rubrique", search.clone(), cx)));
        if tab == "bank" {
            tools = tools.child(button("banque-fichier", "Charger un fichier CSV", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.finance_file(w, cx))));
        }
        tools = tools.child(
            button("banque-ajouter", fi::add_label(tab), ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.ask_finance("edit", "", w, cx))),
        );
        let query = search.read(cx).text().to_owned();
        let shown = fi::visible(&data, tab, &query);
        let text = |s: String, t: &Theme| div().text_size(px(14.)).text_color(t.text).child(s);
        let small = |s: String, t: &Theme| div().text_size(px(13.)).text_color(t.text_secondary).child(s);
        let mono = |s: String, t: &Theme| div().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(s);
        let mut list = div().id("banque-fiches").flex().flex_col().gap(space::S3);
        if shown.is_empty() {
            list = list.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Aucune fiche à afficher", cx)));
        }
        if tab == "fx" && !shown.is_empty() {
            let owned: Vec<Value> = shown.iter().map(|v| (*v).clone()).collect();
            let mut table = div()
                .flex()
                .flex_col()
                .rounded(radius::CONTROL)
                .border_1()
                .border_color(t.hairline)
                .child(div().px(space::S3).py(space::S2).text_size(px(13.)).text_color(t.text_secondary).child(tr("Totaux par devise", cx)))
                .child(
                    div()
                        .flex()
                        .px(space::S3)
                        .py(space::S2)
                        .bg(t.raised)
                        .text_size(px(12.))
                        .text_color(t.text_muted)
                        .child(div().flex_1().child(tr("Devise", cx)))
                        .child(div().flex_1().child(tr("Montant d’origine", cx)))
                        .child(div().flex_1().child(format!("Converti en {currency}"))),
                );
            for (cur, original, converted) in fi::totals(&owned) {
                table = table.child(
                    div()
                        .flex()
                        .px(space::S3)
                        .py(space::S2)
                        .border_t_1()
                        .border_color(t.hairline)
                        .child(div().flex_1().child(text(cur.clone(), &t)))
                        .child(div().flex_1().child(mono(money(original, &cur), &t)))
                        .child(div().flex_1().child(mono(money(converted, &currency), &t))),
                );
            }
            list = list.child(table);
        }
        for (n, item) in shown.iter().enumerate() {
            let id = fi::js_string(item.get("id"));
            let name = fi::js_string(item.get("title"));
            let expanded = open.contains(&id);
            let toggle_id = id.clone();
            let head = div()
                .id(("banque-fiche", n))
                .role(gpui::Role::Button)
                .aria_label(name.clone())
                .aria_expanded(expanded)
                .tab_index(0)
                .flex()
                .items_center()
                .gap(space::S2)
                .min_h(px(36.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_finance_row(&toggle_id, cx)))
                .child(icon(if expanded { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
                .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(name.clone()));
            let mut body = div().flex().flex_col().gap(space::S2).pl(px(24.));
            match tab {
                "reserve" => {
                    let total = fi::int(item.get("amount"));
                    let saved = fi::int(item.get("saved"));
                    body = body.child(text(
                        format!(
                            "Échéance {} · À mettre de côté {} sur {}",
                            fi::js_string(item.get("end")),
                            money(total - saved, &currency),
                            money(total, &currency)
                        ),
                        &t,
                    ));
                    for (month, amount) in fi::spread(item).unwrap_or_default() {
                        body = body.child(small(format!("{month} · {}", money(amount, &currency)), &t));
                    }
                }
                "fx" => {
                    let cur = fi::js_string(item.get("currency"));
                    body = body
                        .child(text(
                            format!(
                                "{} · {} · {}",
                                money(fi::int(item.get("amount")), &cur),
                                money(fi::converted(item), &currency),
                                fi::js_string(item.get("day"))
                            ),
                            &t,
                        ))
                        .child(small(format!("Taux saisi · 1 {cur} = {} {currency}", fi::js_string(item.get("rate"))), &t));
                }
                "bank" => {
                    let (label, linked) = fi::reconciled(item, &book.entries);
                    body = body.child(text(format!("{} · {} · {label}", fi::js_string(item.get("day")), money(fi::int(item.get("amount")), &currency)), &t));
                    for e in &linked {
                        body = body.child(small(format!("{} · {}", e.title, money(e.amount, &currency)), &t));
                    }
                    let parts = item["parts"].as_array().cloned().unwrap_or_default();
                    if !parts.is_empty() {
                        body = body.child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Montants répartis", cx)));
                        for p in &parts {
                            let project = fi::js_string(p.get("project"));
                            let extra = if project.is_empty() { String::new() } else { format!(" · {project}") };
                            body = body.child(small(format!("{}{extra} · {}", fi::js_string(p.get("category")), money(fi::int(p.get("amount")), &currency)), &t));
                        }
                    }
                    let (a, b) = (id.clone(), id.clone());
                    body = body.child(
                        div()
                            .flex()
                            .gap(space::S2)
                            .child(
                                button(("banque-rapprocher", n), "Rapprocher avec les mouvements", ButtonKind::Secondary, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.ask_finance("match", &a, w, cx))),
                            )
                            .child(
                                button(("banque-repartir", n), "Répartir la transaction", ButtonKind::Ghost, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.ask_finance("split", &b, w, cx))),
                            ),
                    );
                }
                _ => {
                    if let Some(sheet) = fi::sheet(tab) {
                        for (k, label) in sheet.fields.iter().filter(|(k, _)| *k != "title" && *k != "pieces") {
                            let v = fi::js_string(item.get(*k));
                            let row = div().flex().flex_col().gap(px(2.)).child(div().text_size(px(12.)).text_color(t.text_muted).child(*label));
                            let value: AnyElement = if *k == "status" {
                                text(fi::state_label(&v).to_owned(), &t).into_any_element()
                            } else if *k == "source" && v.starts_with("https://") && !v.contains(char::is_whitespace) {
                                let url = v.clone();
                                div()
                                    .flex()
                                    .child(
                                        button(("banque-lien", n), "Ouvrir le lien", ButtonKind::Ghost, cx)
                                            .aria_label(format!("Ouvrir le lien {v}"))
                                            .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
                                    )
                                    .into_any_element()
                            } else if *k == "source" && v.to_lowercase().ends_with(".md") && !v.contains(['|', '\r', '\n', '\\']) {
                                let path = v.clone();
                                div()
                                    .flex()
                                    .child(
                                        button(("banque-note", n), v.clone(), ButtonKind::Ghost, cx)
                                            .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                                    )
                                    .into_any_element()
                            } else {
                                text(v, &t).into_any_element()
                            };
                            body = body.child(row.child(value));
                        }
                    }
                    if tab == "cases" {
                        let list = fi::pieces(item["pieces"].as_str().unwrap_or(""));
                        let done: Vec<&str> = item["done"].as_array().map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
                        body = body.child(text(format!("{} pièces prêtes sur {}", done.len(), list.len()), &t));
                        for (i, p) in list.iter().enumerate() {
                            let on = done.contains(&p.as_str());
                            let case = id.clone();
                            body = body.child(
                                div()
                                    .id(SharedId::piece(n, i))
                                    .role(gpui::Role::CheckBox)
                                    .aria_label(p.clone())
                                    .aria_selected(on)
                                    .tab_index(0)
                                    .min_h(px(32.))
                                    .flex()
                                    .items_center()
                                    .gap(space::S2)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, w, cx| this.toggle_finance_piece(&case, i, w, cx)))
                                    .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent } else { t.text_muted }))
                                    .child(div().text_size(px(14.)).text_color(t.text).child(p.clone())),
                            );
                        }
                    }
                    if tab == "profiles" {
                        let p = id.clone();
                        body = body.child(
                            div().flex().child(
                                button(("banque-exporter", n), "Exporter les coordonnées", ButtonKind::Secondary, cx)
                                    .on_click(cx.listener(move |this, _, _, cx| this.export_finance_profile(&p, cx))),
                            ),
                        );
                    }
                }
            }
            if tab != "bank" {
                let e = id.clone();
                body = body.child(
                    div().flex().child(
                        button(("banque-modifier", n), format!("Modifier {name}"), ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.ask_finance("edit", &e, w, cx))),
                    ),
                );
            }
            let mut row = div().p(space::S4).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3).child(head);
            if expanded {
                row = row.child(body);
            }
            list = list.child(row);
        }
        page.child(
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(title)
                .child(meta(format!("{project} · {}", fi::tab_title(tab)), cx)),
        )
        .child(tabs)
        .child(tools)
        .child(list)
        .into_any_element()
    }
}

/// Identifiant d’une case de pièce, unique dans la liste.
struct SharedId;

impl SharedId {
    fn piece(row: usize, index: usize) -> gpui::ElementId {
        gpui::ElementId::Name(format!("banque-piece-{row}-{index}").into())
    }
}
