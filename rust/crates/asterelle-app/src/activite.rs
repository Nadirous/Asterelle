//! « Développer mon activité » du cahier de tests (classe `O4` de la 0.8.2) : quatre groupes,
//! dix-neuf rubriques de fiches, pipeline des opportunités, cohortes, conversions, devis,
//! dossiers d’accueil et maquettes de préinscription, gardés dans la clé `venture` du cahier.

use std::collections::HashSet;

use asterelle_studios::business;
use asterelle_studios::finance::js_string;
use asterelle_studios::layout::js;
use asterelle_studios::projects::Project;
use asterelle_studios::venture::{self as ve, Field};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, meta};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::forms::{Choice, Kind, Submit};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub const CHANGED: &str = "Le cahier a changé. Rouvre cette fiche.";

pub(crate) struct VentureState {
    pub group: &'static str,
    pub tool: &'static str,
    pub search: Entity<TextEditor>,
    /// Fiches dépliées.
    pub open: HashSet<String>,
    _changed: Subscription,
}

fn find<'a>(data: &'a Value, kind: &str, id: &str) -> Option<&'a Value> {
    data[kind].as_array()?.iter().find(|x| x["id"].as_str() == Some(id))
}

/// Choix d’un lien (`options`) : notes du projet, éléments observés, étapes, autres fiches.
fn link_options(link: &str, book: &Value, data: &Value, notes: &[(String, String)]) -> Vec<(String, String)> {
    match link {
        "notes" => notes.to_vec(),
        "proofs" => book["proofs"]
            .as_array()
            .map_or(vec![], |l| {
                l.iter()
                    .map(|p| {
                        let detail = String::from_utf16_lossy(&js_string(p.get("detail")).encode_utf16().take(75).collect::<Vec<_>>());
                        (js_string(p.get("id")), format!("{} · {detail}", js_string(p.get("source"))))
                    })
                    .collect()
            }),
        "stages" => data["stages"].as_array().map_or(vec![], |l| l.iter().map(|s| (js_string(s.get("id")), js_string(s.get("label")))).collect()),
        kind => data[kind].as_array().map_or(vec![], |l| l.iter().map(|s| (js_string(s.get("id")), js_string(s.get("title")))).collect()),
    }
}

/// Formulaire d’une commande (`op` : edit, stages, line, landing).
pub(crate) fn editor(book: &Value, tool: &'static str, op: &'static str, id: &str, notes: &[(String, String)], today: &str) -> Option<Kind> {
    let data = ve::normalize(book.get("venture"));
    let mut values = Vec::new();
    let mut choices = Vec::new();
    let mut extra = Vec::new();
    let (title, confirm, removable) = match op {
        "edit" => {
            let sheet = ve::sheet(tool)?;
            let existing = if id.is_empty() { None } else { Some(find(&data, tool, id)?) };
            for (key, label, f) in sheet.fields {
                let current = existing.map(|e| js_string(e.get(*key)));
                match f {
                    Field::Options(options) => {
                        let options: Vec<(String, String)> = options.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
                        let selected = current.and_then(|c| options.iter().position(|o| o.0 == c)).unwrap_or(0);
                        choices.push(((*key).to_owned(), Choice { title: (*label).to_owned(), options, selected }));
                    }
                    Field::Link(link, _) => {
                        let mut options = vec![(String::new(), "Sélectionner".to_owned())];
                        options.extend(link_options(link, book, &data, notes));
                        let current = current.unwrap_or_default();
                        if !current.is_empty() && !options.iter().any(|o| o.0 == current) {
                            options.push((current.clone(), "Lien archivé".into()));
                        }
                        let selected = options.iter().position(|o| o.0 == current).unwrap_or(0);
                        choices.push(((*key).to_owned(), Choice { title: (*label).to_owned(), options, selected }));
                    }
                    _ => {
                        let value = current.unwrap_or_else(|| match f {
                            Field::Date => today.to_owned(),
                            Field::Number(min, ..) => js(*min),
                            _ => String::new(),
                        });
                        values.push(((*key).to_owned(), (*label).to_owned(), value, matches!(f, Field::Long(_))));
                    }
                }
            }
            (if existing.is_some() { "Modifier la fiche".to_owned() } else { sheet.add.to_owned() }, "Enregistrer".to_owned(), existing.is_some())
        }
        "stages" => {
            let labels: Vec<String> = data["stages"].as_array().map_or(vec![], |l| l.iter().map(|s| js_string(s.get("label"))).collect());
            values.push(("stages".into(), "Une étape par ligne".into(), labels.join("\n"), true));
            ("Personnaliser les étapes".into(), "Enregistrer les étapes".into(), false)
        }
        "line" => {
            let quote = find(&data, "quotes", id)?;
            let currency = js_string(quote.get("currency"));
            let products: Vec<(String, String)> = data["products"]
                .as_array()
                .map_or(vec![], |l| {
                    l.iter()
                        .filter(|p| js_string(p.get("currency")) == currency)
                        .map(|p| (js_string(p.get("id")), format!("{} · {}", js_string(p.get("title")), js_string(p.get("variant")))))
                        .collect()
                });
            if !products.is_empty() {
                let mut options = vec![(String::new(), "Ligne libre".to_owned())];
                options.extend(products);
                choices.push(("product".into(), Choice { title: "Variante du catalogue".into(), options, selected: 0 }));
            }
            values.push(("label".into(), "Libellé".into(), String::new(), false));
            values.push(("quantity".into(), "Quantité".into(), "1".into(), false));
            values.push(("unit".into(), "Prix unitaire HT".into(), "0".into(), false));
            ("Ajouter une ligne de devis".into(), "Ajouter au devis".into(), false)
        }
        "landing" => {
            let page = find(&data, "pages", id)?;
            extra.push(js_string(page.get("title")));
            extra.push(js_string(page.get("promise")));
            let context = js_string(page.get("context"));
            if !context.is_empty() {
                extra.push(context);
            }
            extra.push("La demande s’enregistre dans ce projet.".into());
            values.push(("contact".into(), "Adresse de contact".into(), String::new(), false));
            ("Maquette de préinscription".into(), js_string(page.get("cta")), false)
        }
        _ => return None,
    };
    Some(Kind::Venture { op, tool, id: id.to_owned(), title, values, choices, notes: extra, confirm, removable, base: Box::new(book.clone()), today: today.to_owned() })
}

/// Applique un formulaire vérifié à la partie `venture` lue à l’ouverture.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build(
    op: &str,
    tool: &str,
    id: &str,
    base: &Value,
    fields: &[(String, String)],
    remove: bool,
    today: &str,
    make_id: &mut dyn FnMut() -> String,
) -> Result<Submit, String> {
    let data = ve::normalize(base.get("venture"));
    let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
    let (data, active, done) = match op {
        "edit" => {
            let existing = if id.is_empty() { None } else { Some(find(&data, tool, id).ok_or("Choisis une fiche du projet.")?) };
            if remove {
                (ve::set(&data, tool, Some(id), None)?, None, "Fiche retirée")
            } else {
                if existing.is_none() && data[tool].as_array().map_or(0, Vec::len) >= 300 {
                    return Err("Cette rubrique contient déjà 300 fiches.".into());
                }
                let key = match existing {
                    Some(e) => js_string(e.get("id")),
                    None => make_id(),
                };
                let card = ve::edit(tool, existing, fields, &key)?;
                let next = ve::set(&data, tool, existing.map(|_| id), Some(card))?;
                (next, Some(key), "Fiche enregistrée")
            }
        }
        "stages" => (ve::set_stages(&data, &get("stages"), make_id)?, None, "Étapes enregistrées"),
        "line" => {
            let quote = find(&data, "quotes", id).ok_or("Choisis une fiche du projet.")?;
            let (mut label, mut unit) = (get("label"), get("unit"));
            // Une variante du catalogue remplit le libellé et le prix, comme à son choix dans la 0.8.2.
            if let Some(p) = find(&data, "products", &get("product")) {
                if label.trim().is_empty() {
                    label = format!("{} · {}", js_string(p.get("title")), js_string(p.get("variant")));
                }
                if unit.trim().is_empty() || unit.trim() == "0" {
                    unit = js_string(p.get("amount"));
                }
            }
            // Le champ numérique du navigateur accepte la virgule française.
            let next = ve::add_line(quote, &label, &get("quantity").replace(',', "."), &unit.replace(',', "."), &make_id())?;
            (ve::set(&data, "quotes", Some(id), Some(next))?, Some(id.to_owned()), "Ligne ajoutée au devis")
        }
        "landing" => {
            let page = find(&data, "pages", id).ok_or("Choisis une fiche du projet.")?;
            let contact = get("contact");
            let c = contact.trim();
            if c.is_empty() {
                return Err("Renseigne « Adresse de contact ».".into());
            }
            if !c.split_once('@').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !c.contains(char::is_whitespace)) || c.encode_utf16().count() > 200 {
                return Err("Vérifie « Adresse de contact ».".into());
            }
            let next = ve::signup(page, c, today)?;
            (ve::set(&data, "pages", Some(id), Some(next))?, Some(id.to_owned()), "Demande enregistrée.")
        }
        _ => return Err(String::new()),
    };
    Ok(Submit::Venture { base: Box::new(base.clone()), data: Box::new(data), active, done })
}

impl Shell {
    pub fn open_venture(&mut self, cx: &mut Context<Self>) {
        let search = cx.new(|cx| TextEditor::new("", cx).single_line("Titre, client, canal…"));
        let changed = cx.subscribe(&search, |_, _, _: &Changed, cx| cx.notify());
        if let Some(st) = self.projets.business.as_mut() {
            st.venture = Some(VentureState { group: "test", tool: ve::first_tool("test"), search, open: HashSet::new(), _changed: changed });
        }
        cx.notify();
    }

    pub fn close_venture(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.business.as_mut() {
            st.venture = None;
        }
        cx.notify();
    }

    fn venture_state(&mut self) -> Option<&mut VentureState> {
        self.projets.business.as_mut()?.venture.as_mut()
    }

    pub fn set_venture_group(&mut self, group: &str, cx: &mut Context<Self>) {
        let Some(key) = ve::GROUPS.iter().find(|g| g.0 == group).map(|g| g.0) else { return };
        if let Some(st) = self.venture_state() {
            st.group = key;
            st.tool = ve::first_tool(key);
            st.search.update(cx, |e, cx| e.set_text("", cx));
        }
        cx.notify();
    }

    pub fn set_venture_tool(&mut self, tool: &str, cx: &mut Context<Self>) {
        let Some(st) = self.venture_state() else { return };
        let Some(sheet) = ve::SHEETS.iter().find(|s| s.kind == tool && s.group == st.group) else { return };
        st.tool = sheet.kind;
        st.search.update(cx, |e, cx| e.set_text("", cx));
        cx.notify();
    }

    pub fn set_venture_search(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.venture_state() {
            st.search.update(cx, |e, cx| e.set_text(text, cx));
        }
        cx.notify();
    }

    pub fn toggle_venture_row(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.venture_state()
            && !st.open.remove(id)
        {
            st.open.insert(id.to_owned());
        }
        cx.notify();
    }

    pub fn venture_tool(&self) -> Option<&'static str> {
        self.projets.business.as_ref()?.venture.as_ref().map(|v| v.tool)
    }

    /// Cahier lu et partie `venture` nettoyée (`None` si le cahier est illisible).
    pub fn venture_data(&self) -> Option<(Value, Value)> {
        let (_, _, book) = self.business_book()?;
        let book = book?;
        let data = ve::normalize(book.get("venture"));
        Some((book, data))
    }

    /// Notes du projet proposées pour « Document lié » (`references`).
    fn venture_notes(&self) -> Vec<(String, String)> {
        let Some(st) = self.projets.business.as_ref() else { return vec![] };
        let Some(project) = Project::from_path(&st.project) else { return vec![] };
        let book = business::book_path(&project.folder);
        let prefix = format!("{}/", project.folder);
        self.vault
            .notes()
            .iter()
            .filter(|n| n.path.starts_with(&prefix) && n.path != book && n.path.encode_utf16().count() <= 240)
            .map(|n| (n.path.clone(), n.path.rsplit('/').next().unwrap_or(&n.path).trim_end_matches(".md").to_owned()))
            .collect()
    }

    /// Ouvre le formulaire d’une commande (`op` : edit, stages, line, landing).
    pub fn ask_venture(&mut self, op: &'static str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some((book, data)), Some(tool)) = (self.venture_data(), self.venture_tool()) else {
            self.notice = Some(Notice { text: "Le cahier ne peut pas être lu. Consulte sa note pour récupérer le contenu.".into(), problem: true });
            cx.notify();
            return;
        };
        let today = self.projets.business.as_ref().map(|b| b.today.clone()).unwrap_or_default();
        let notes = self.venture_notes();
        if op == "landing" {
            // L’ouverture de la maquette compte une vue, puis le formulaire part du cahier à jour.
            let Some(page) = find(&data, "pages", id) else { return };
            let Ok(next) = ve::set(&data, "pages", Some(id), Some(ve::viewed(page))) else { return };
            let mut after = book.clone();
            after["venture"] = next;
            let Some(kind) = editor(&after, tool, op, id, &notes, &today) else { return };
            self.save_venture(book, after["venture"].clone(), Some(id.to_owned()), "", window, cx);
            self.open_form(kind, window, cx);
            return;
        }
        if let Some(kind) = editor(&book, tool, op, id, &notes, &today) {
            self.open_form(kind, window, cx);
        }
    }

    /// Écrit la partie `venture` si le cahier n’a pas changé depuis l’ouverture du formulaire.
    pub(crate) fn save_venture(&mut self, base: Value, data: Value, active: Option<String>, done: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, text, Some(book))) = self.business_book() else {
            self.notice = Some(Notice { text: CHANGED.into(), problem: true });
            cx.notify();
            return;
        };
        if book != base || self.projets.business.as_ref().is_none_or(|b| b.busy) {
            self.notice = Some(Notice { text: CHANGED.into(), problem: true });
            cx.notify();
            return;
        }
        let mut next = book;
        next["venture"] = data;
        let base_text = if text.is_empty() { "# Cahier de tests\n".to_owned() } else { text };
        let next = match business::write_into(&base_text, &next) {
            Ok(n) => n,
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
                return;
            }
        };
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(st) = self.projets.business.as_mut() {
            st.busy = true;
            if let (Some(v), Some(id)) = (st.venture.as_mut(), active) {
                v.open.insert(id);
            }
        }
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(st) = this.projets.business.as_mut() {
                st.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: next, expected }, None, done, Some(release), window, cx);
    }

    /// Coche ou décoche une étape d’un dossier d’accueil.
    pub fn tick_venture(&mut self, id: &str, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((book, data)) = self.venture_data() else { return };
        let Some(next) = find(&data, "onboarding", id).and_then(|i| ve::tick(i, index)) else { return };
        if let Ok(data) = ve::set(&data, "onboarding", Some(id), Some(next)) {
            self.save_venture(book, data, Some(id.to_owned()), "", window, cx);
        }
    }

    /// « Retirer {ligne} » d’un devis.
    pub fn remove_venture_line(&mut self, quote: &str, line: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((book, data)) = self.venture_data() else { return };
        let Some(q) = find(&data, "quotes", quote) else { return };
        let mut next = q.clone();
        if let Some(lines) = next["lines"].as_array_mut() {
            lines.retain(|l| l["id"].as_str() != Some(line));
        }
        if let Ok(data) = ve::set(&data, "quotes", Some(quote), Some(next)) {
            self.save_venture(book, data, Some(quote.to_owned()), "", window, cx);
        }
    }

    /// « Exporter le devis » en Markdown (`g4`).
    pub fn export_venture_quote(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((_, data)) = self.venture_data() else { return };
        let Some(quote) = find(&data, "quotes", id).cloned() else { return };
        let name: String = js_string(quote.get("title")).chars().map(|c| if "<>:\"|?*\\/".contains(c) || c.is_control() { '-' } else { c }).collect();
        let body = ve::quote_markdown(&quote);
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&format!("{name}.md")));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, body);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Devis exporté.".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_venture(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-cahier", "Revenir au cahier de tests", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_venture(cx)));
        let page = div()
            .id("activite")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back));
        let Some(st) = self.projets.business.as_ref() else { return page.into_any_element() };
        let Some(v) = st.venture.as_ref() else { return page.into_any_element() };
        let (group, tool, search, open) = (v.group, v.tool, v.search.clone(), v.open.clone());
        let project = Project::from_path(&st.project).map(|p| p.title).unwrap_or_default();
        let Some((book, data)) = self.venture_data() else {
            return page
                .child(div().text_size(px(15.)).text_color(t.negative).child(tr("Le cahier ne peut pas être lu. Consulte sa note pour récupérer le contenu.", cx)))
                .into_any_element();
        };
        let sheet = ve::sheet(tool).unwrap_or(&ve::SHEETS[0]);
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Développer mon activité", cx));
        let mut groups = div().id("activite-groupes").role(gpui::Role::TabList).aria_label(tr("Activité", cx)).flex().flex_wrap().gap(space::S2);
        for (i, (key, label)) in ve::GROUPS.iter().enumerate() {
            let on = *key == group;
            groups = groups.child(
                button(("activite-groupe", i), *label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .role(gpui::Role::Tab)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_venture_group(key, cx))),
            );
        }
        let mut tools = div().id("activite-outils").role(gpui::Role::TabList).aria_label(tr("Outils de cette rubrique", cx)).flex().flex_wrap().gap(space::S2);
        for (i, s) in ve::SHEETS.iter().filter(|s| s.group == group).enumerate() {
            let on = s.kind == tool;
            let kind = s.kind;
            tools = tools.child(
                button(("activite-outil", i), s.title, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .role(gpui::Role::Tab)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_venture_tool(kind, cx))),
            );
        }
        let mut bar = div().flex().flex_wrap().items_end().gap(space::S2).child(div().w(px(380.)).child(field("Chercher dans cette rubrique", search.clone(), cx))).child(
            button("activite-ajouter", sheet.add, ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.ask_venture("edit", "", w, cx))),
        );
        if tool == "deals" {
            bar = bar.child(button("activite-etapes", "Personnaliser les étapes", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_venture("stages", "", w, cx))));
        }
        let query = search.read(cx).text().to_owned();
        let shown: Vec<Value> = ve::visible(&data, tool, &query).into_iter().cloned().collect();
        let text = |s: String, t: &Theme| div().text_size(px(14.)).text_color(t.text).child(s);
        let small = |s: String, t: &Theme| div().text_size(px(13.)).text_color(t.text_secondary).child(s);
        let mono = |s: String, t: &Theme| div().font_family(font::MONO).text_size(px(13.)).text_color(t.text).child(s);
        let mut list = div().id("activite-fiches").flex().flex_col().gap(space::S3);

        if tool == "deals" {
            // Pipeline : une colonne par étape.
            let mut lanes = div().flex().gap(space::S3).items_start();
            for (si, stage) in data["stages"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                let sid = js_string(stage.get("id"));
                let mut lane = div()
                    .id(("activite-etape", si))
                    .flex_1()
                    .min_w(px(200.))
                    .p(space::S3)
                    .rounded(radius::CARD)
                    .bg(t.raised)
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(js_string(stage.get("label"))));
                for (di, deal) in shown.iter().enumerate().filter(|(_, d)| js_string(d.get("stage")) == sid) {
                    let id = js_string(deal.get("id"));
                    let name = js_string(deal.get("title"));
                    let next = js_string(deal.get("next"));
                    let amount = ve::money(ve::js_num(deal.get("amount")), &js_string(deal.get("currency")));
                    lane = lane.child(
                        div()
                            .p(space::S3)
                            .rounded(px(10.))
                            .bg(t.card)
                            .border_1()
                            .border_color(t.hairline)
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(text(name.clone(), &t))
                            .child(mono(format!("{amount} · {}", js_string(deal.get("day"))), &t))
                            .when(!next.is_empty(), |d| d.child(small(next, &t)))
                            .child(
                                div().flex().child(
                                    button(("activite-modifier-opportunite", si * 1000 + di), format!("Modifier {name}"), ButtonKind::Ghost, cx)
                                        .on_click(cx.listener(move |this, _, w, cx| this.ask_venture("edit", &id, w, cx))),
                                ),
                            ),
                    );
                }
                lanes = lanes.child(lane);
            }
            list = list.child(lanes);
        } else if shown.is_empty() {
            list = list.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Aucune fiche à afficher", cx)));
        } else {
            let table = |caption: &str, heads: &[&str], rows: Vec<Vec<String>>, t: &Theme| {
                let cell = |s: String, first: bool| div().flex_1().min_w(px(90.)).when(first, |d| d.flex_grow(1.4)).child(s);
                let mut tb = div()
                    .flex()
                    .flex_col()
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(t.hairline)
                    .child(div().px(space::S3).py(space::S2).text_size(px(13.)).text_color(t.text_secondary).child(caption.to_owned()))
                    .child(div().flex().px(space::S3).py(space::S2).bg(t.raised).text_size(px(12.)).text_color(t.text_muted).children(heads.iter().enumerate().map(|(i, h)| cell((*h).to_owned(), i == 0))));
                for r in rows {
                    tb = tb.child(
                        div()
                            .flex()
                            .px(space::S3)
                            .py(space::S2)
                            .border_t_1()
                            .border_color(t.hairline)
                            .font_family(font::MONO)
                            .text_size(px(13.))
                            .text_color(t.text)
                            .children(r.into_iter().enumerate().map(|(i, s)| cell(s, i == 0))),
                    );
                }
                tb
            };
            if tool == "cohorts" {
                let rows = shown
                    .iter()
                    .map(|c| {
                        let joined = ve::js_num(c.get("joined"));
                        vec![
                            js_string(c.get("day")),
                            js_string(c.get("title")),
                            js(joined),
                            format!("{} %", js(ve::rate(ve::js_num(c.get("active7")), joined))),
                            format!("{} %", js(ve::rate(ve::js_num(c.get("active30")), joined))),
                        ]
                    })
                    .collect();
                list = list.child(table("Activité par cohorte", &["Arrivée", "Cohorte", "Clients", "Actifs à J+7", "Actifs à J+30"], rows, &t));
            }
            if tool == "funnels" {
                let rows = ve::funnels(&shown)
                    .into_iter()
                    .map(|(label, v, r, s)| vec![label, js(v), js(r), js(s), format!("{} %", js(ve::rate(r, v))), format!("{} %", js(ve::rate(s, r)))])
                    .collect();
                list = list.child(table("Visites, demandes et ventes", &["Canal", "Visites", "Demandes", "Ventes", "Visite → demande", "Demande → vente"], rows, &t));
            }
            let by = ve::GROUP_BY.iter().find(|g| g.0 == tool).map(|g| g.1);
            // Groupes dans l’ordre d’apparition (`x4`).
            let mut sections: Vec<(String, Vec<&Value>)> = Vec::new();
            for item in &shown {
                let key = by.map(|k| js_string(item.get(k))).unwrap_or_default();
                match sections.iter_mut().find(|s| s.0 == key) {
                    Some(s) => s.1.push(item),
                    None => sections.push((key, vec![item])),
                }
            }
            let mut n = 0usize;
            for (key, items) in sections {
                let mut section = div().flex().flex_col().gap(space::S2);
                if let Some(k) = by {
                    let heading = match sheet.fields.iter().find(|f| f.0 == k).map(|f| f.2) {
                        Some(Field::Options(o)) => ve::option_label(o, &key).map_or(key.clone(), str::to_owned),
                        _ => key.clone(),
                    };
                    section = section.child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(heading));
                    if tool == "suppliers" {
                        let mut names: Vec<String> = items.iter().map(|i| js_string(i.get("supplier")).to_lowercase()).collect();
                        names.dedup();
                        names.sort();
                        names.dedup();
                        if names.len() == 1 {
                            section = section.child(div().text_size(px(13.)).text_color(t.accent_ink).child(tr("Un seul fournisseur déclaré", cx)));
                        }
                    }
                }
                for item in items {
                    section = section.child(self.venture_row(item, tool, by.unwrap_or(""), &book, &data, open.contains(&js_string(item.get("id"))), n, cx));
                    n += 1;
                }
                list = list.child(section);
            }
        }
        page.child(div().flex().flex_col().gap(space::S1).child(title).child(meta(format!("{project} · {}", sheet.title), cx)))
            .child(groups)
            .child(tools)
            .child(bar)
            .child(list)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn venture_row(&self, item: &Value, tool: &'static str, grouped: &str, book: &Value, data: &Value, expanded: bool, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let sheet = ve::sheet(tool).unwrap_or(&ve::SHEETS[0]);
        let id = js_string(item.get("id"));
        let name = ve::name(item, tool);
        let toggle_id = id.clone();
        let head = div()
            .id(("activite-fiche", n))
            .role(gpui::Role::Button)
            .aria_label(name.clone())
            .aria_expanded(expanded)
            .tab_index(0)
            .flex()
            .items_center()
            .gap(space::S2)
            .min_h(px(36.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_venture_row(&toggle_id, cx)))
            .child(icon(if expanded { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(name.clone()));
        let mut row = div().p(space::S4).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3).child(head);
        if !expanded {
            return row.into_any_element();
        }
        let currency = js_string(item.get("currency"));
        let mut body = div().flex().flex_col().gap(space::S3).pl(px(24.));
        // Champs en grille : les courts côte à côte, les textes longs sur toute la largeur.
        let mut grid = div().flex().flex_wrap().gap_x(space::S6).gap_y(space::S3);
        for (k, label, f) in sheet.fields {
            let v = js_string(item.get(*k));
            if *k == grouped || *k == "title" || v.is_empty() || (tool == "onboarding" && *k == "tasks") || (tool == "products" && *k == "variant") {
                continue;
            }
            let cell = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .when(matches!(f, Field::Long(_)), |d| d.w_full())
                .when(!matches!(f, Field::Long(_)), |d| d.min_w(px(200.)))
                .child(div().text_size(px(12.)).text_color(t.text_muted).child(*label));
            let value: AnyElement = match f {
                Field::Link("notes", _) => {
                    let path = v.clone();
                    div()
                        .flex()
                        .child(button(("activite-note", n), path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".md").to_owned(), ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))))
                        .into_any_element()
                }
                Field::Link("proofs", _) => match book["proofs"].as_array().and_then(|l| l.iter().find(|p| js_string(p.get("id")) == v)) {
                    Some(p) => {
                        let note = js_string(p.get("note"));
                        let source = js_string(p.get("source"));
                        let mut d = div().flex().flex_col().gap(px(2.));
                        d = if note.is_empty() {
                            d.child(div().text_size(px(14.)).text_color(t.text).child(source))
                        } else {
                            d.child(div().flex().child(button(("activite-preuve", n), source, ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.open_path(&note, w, cx)))))
                        };
                        d.child(div().text_size(px(13.)).text_color(t.text_secondary).child(js_string(p.get("detail")))).into_any_element()
                    }
                    None => div().text_size(px(14.)).text_color(t.text).child(v).into_any_element(),
                },
                Field::Link(link, _) => {
                    let label = link_options(link, book, data, &[]).into_iter().find(|o| o.0 == v).map_or(v.clone(), |o| o.1);
                    div().text_size(px(14.)).text_color(t.text).child(label).into_any_element()
                }
                Field::Options(o) => div().text_size(px(14.)).text_color(t.text).child(ve::option_label(o, &v).map_or(v.clone(), str::to_owned)).into_any_element(),
                _ => div().text_size(px(14.)).text_color(t.text).child(v).into_any_element(),
            };
            grid = grid.child(cell.child(value));
        }
        body = body.child(grid);
        match tool {
            "pages" => {
                let signups = item["signups"].as_array().map_or(0, Vec::len);
                let p = id.clone();
                body = body.child(div().text_size(px(14.)).text_color(t.text).child(format!("{signups} demandes · {} ouvertures de la maquette", js_string(item.get("views"))))).child(
                    div().flex().child(button(("activite-maquette", n), "Ouvrir la maquette", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_venture("landing", &p, w, cx)))),
                );
            }
            "quotes" => {
                let totals = ve::totals(item);
                let money = |v: f64| ve::money(v, &currency);
                let mut q = div().flex().flex_col().gap(space::S2).child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Lignes du devis", cx)));
                for (li, l) in item["lines"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    let label = js_string(l.get("label"));
                    let (quote, line) = (id.clone(), js_string(l.get("id")));
                    q = q.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .child(div().font_family(font::MONO).text_size(px(13.)).text_color(t.text).child(format!("{label} · {} × {}", js_string(l.get("quantity")), money(ve::js_num(l.get("unit"))))))
                            .child(
                                button(("activite-retirer-ligne", n * 100 + li), format!("Retirer {label}"), ButtonKind::Ghost, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.remove_venture_line(&quote, &line, w, cx))),
                            ),
                    );
                }
                let (a, b) = (id.clone(), id.clone());
                q = q
                    .child(div().font_family(font::MONO).text_size(px(13.)).text_color(t.text_secondary).child(format!("HT {} · Taxe {}", money(totals.net), money(totals.tax))))
                    .child(div().font_family(font::MONO).text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(format!("Total {}", money(totals.total))))
                    .child(
                        div()
                            .flex()
                            .gap(space::S2)
                            .child(button(("activite-ligne", n), "Ajouter une ligne de devis", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_venture("line", &a, w, cx))))
                            .child(button(("activite-exporter", n), "Exporter le devis", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.export_venture_quote(&b, cx)))),
                    );
                body = body.child(q);
            }
            "onboarding" => {
                let tasks = ve::lines(item.get("tasks"));
                let done: Vec<String> = item["done"].as_array().map_or(vec![], |a| a.iter().map(|d| js_string(Some(d))).collect());
                body = body.child(div().text_size(px(14.)).text_color(t.text).child(format!("{} étapes terminées sur {}", done.len(), tasks.len())));
                for (i, task) in tasks.iter().enumerate() {
                    let on = done.contains(task);
                    let card = id.clone();
                    body = body.child(
                        div()
                            .id(gpui::ElementId::Name(format!("activite-etape-{n}-{i}").into()))
                            .role(gpui::Role::CheckBox)
                            .aria_label(task.clone())
                            .aria_selected(on)
                            .tab_index(0)
                            .min_h(px(32.))
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, w, cx| this.tick_venture(&card, i, w, cx)))
                            .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent } else { t.text_muted }))
                            .child(div().text_size(px(14.)).text_color(t.text).child(task.clone())),
                    );
                }
            }
            _ => {}
        }
        let e = id.clone();
        body = body.child(div().flex().child(button(("activite-modifier", n), format!("Modifier {name}"), ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.ask_venture("edit", &e, w, cx)))));
        row = row.child(body);
        row.into_any_element()
    }
}
