//! « Gérer les stocks » (classe `pD` de la 0.8.2) : articles avec seuil minimal, emplacements,
//! quantités par emplacement et journal des mouvements, gardés dans `Stocks.md` du projet.

use asterelle_studios::inventory::{self as inv, Book};
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, field, icon, meta};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
};

use crate::actions::Op;
use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct StockState {
    pub project: String,
    /// Emplacement filtré (`None` : tous).
    pub place: Option<String>,
    pub search: Entity<TextEditor>,
    _changed: Subscription,
}

/// Formulaire d’un article, d’un emplacement ou d’un mouvement (`editor` de la 0.8.2).
fn editor(book: &Book, op: &'static str, item: Option<&str>, place: Option<&str>) -> Option<Kind> {
    let found = item.and_then(|i| book.items.iter().find(|x| x.id == i));
    let mut inputs: Vec<(String, String, String)> = vec![];
    let mut choices: Vec<(String, Choice)> = vec![];
    let input = |k: &str, l: &str, v: String| (k.to_owned(), l.to_owned(), v);
    let title = match op {
        "item" => {
            inputs.push(input("name", "Nom de l’article", found.map_or(String::new(), |i| i.name.clone())));
            inputs.push(input("reference", "Référence", found.map_or(String::new(), |i| i.reference.clone())));
            inputs.push(input("unit", "Unité", found.map_or("pièces".into(), |i| i.unit.clone())));
            inputs.push(input("minimum", "Quantité minimale", found.map_or(0, |i| i.minimum).to_string()));
            if found.is_some() { "Modifier l’article" } else { "Ajouter un article" }.to_owned()
        }
        "place" => {
            inputs.push(input("name", "Nom de l’emplacement", String::new()));
            "Ajouter un emplacement".to_owned()
        }
        "move" => {
            let i = found?;
            let current = place.unwrap_or(&book.places[0].id);
            let places: Vec<(String, String)> = book.places.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
            let at = places.iter().position(|p| p.0 == current).unwrap_or(0);
            choices.push((
                "direction".into(),
                Choice { title: "Type de mouvement".into(), options: inv::DIRECTIONS.iter().map(|(k, l)| ((*k).into(), (*l).into())).collect(), selected: 0 },
            ));
            choices.push(("from".into(), Choice { title: "Emplacement de départ".into(), options: places.clone(), selected: at }));
            choices.push(("to".into(), Choice { title: "Emplacement d’arrivée".into(), options: places, selected: at }));
            inputs.push(input("quantity", "Quantité", "1".into()));
            inputs.push(input("date", "Date", chrono::Local::now().format("%Y-%m-%d").to_string()));
            inputs.push(input("reason", "Raison", String::new()));
            format!("Mouvement · {}", i.name)
        }
        _ => return None,
    };
    Some(Kind::Stock { op, item: found.map(|i| i.id.clone()), title, inputs, choices, book: Box::new(book.clone()) })
}

fn table(head: &[&str], rows: Vec<Vec<AnyElement>>, t: &Theme) -> Div {
    // Une colonne d’actions sans titre garde sa largeur pour ne pas empiler les boutons.
    let actions = head.last().is_some_and(|h| h.is_empty());
    let last = head.len().saturating_sub(1);
    let cell = move |d: Div, i: usize| if actions && i == last { d.flex_none().w(px(300.)).px(space::S2) } else { d.flex_1().min_w(px(90.)).px(space::S2) };
    let mut out = div().flex().flex_col().rounded(radius::CONTROL).border_1().border_color(t.hairline);
    out = out.child(
        div()
            .flex()
            .py(space::S2)
            .bg(t.raised)
            .children(head.iter().enumerate().map(|(i, h)| cell(div(), i).text_size(px(12.)).text_color(t.text_muted).child((*h).to_owned()))),
    );
    for row in rows {
        out = out.child(
            div()
                .flex()
                .items_center()
                .py(space::S2)
                .border_t_1()
                .border_color(t.hairline)
                .children(row.into_iter().enumerate().map(|(i, c)| cell(div(), i).child(c))),
        );
    }
    out
}

impl Shell {
    pub fn open_stocks(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| TextEditor::new("", cx).single_line("Nom ou référence"));
        let changed = cx.subscribe(&search, |_, _, _: &Changed, cx| cx.notify());
        self.projets.open = Some(project.to_owned());
        self.projets.stocks = Some(StockState { project: project.to_owned(), place: None, search, _changed: changed });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_stocks(&mut self, cx: &mut Context<Self>) {
        self.projets.stocks = None;
        cx.notify();
    }

    fn stock_note(&self) -> Option<(String, String)> {
        let st = self.projets.stocks.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = inv::path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| inv::DEFAULT_TEXT.to_owned(), |n| n.text.clone());
        Some((path, text))
    }

    pub fn stock_book(&self) -> Option<Result<Book, String>> {
        self.stock_note().map(|(_, text)| inv::read(&text))
    }

    pub fn set_stock_place(&mut self, place: Option<String>, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.stocks.as_mut() {
            st.place = place;
        }
        cx.notify();
    }

    pub fn set_stock_search(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.stocks.as_ref() {
            st.search.update(cx, |e, cx| e.set_text(text, cx));
        }
        cx.notify();
    }

    /// Articles affichés (recherche appliquée).
    pub fn stock_items(&self, cx: &gpui::App) -> Vec<String> {
        let (Some(st), Some(Ok(book))) = (self.projets.stocks.as_ref(), self.stock_book()) else { return vec![] };
        let q = st.search.read(cx).text().to_owned();
        inv::search(&book, &q).into_iter().map(|i| i.id.clone()).collect()
    }

    pub fn ask_stock(&mut self, op: &'static str, item: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(book)) = self.stock_book() else { return };
        let place = self.projets.stocks.as_ref().and_then(|s| s.place.clone());
        if let Some(kind) = editor(&book, op, item, place.as_deref()) {
            self.open_form(kind, window, cx);
        }
    }

    pub(crate) fn save_stock(&mut self, base: Book, book: Book, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, text)) = self.stock_note() else { return };
        if inv::read(&text).as_ref() != Ok(&base) {
            self.notice = Some(Notice { text: "Rouvre la fiche du stock actif.".into(), problem: true });
            cx.notify();
            return;
        }
        match inv::write(&text, &book) {
            Ok(next) if next.len() > 4_000_000 => {
                self.notice = Some(Notice { text: "Cette note a atteint la taille maximale du coffre.".into(), problem: true });
                cx.notify();
            }
            Ok(next) => {
                let expected = self.vault.notes().iter().position(|n| n.path == path).and_then(|i| self.revs.get(i).cloned());
                self.apply_op(Op::Write { path, text: next, expected }, None, "Stock enregistré.", window, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    /// Enregistre un inventaire entier (outils de capture).
    pub fn save_stock_public(&mut self, book: Book, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Ok(base)) = self.stock_book() {
            self.save_stock(base, book, window, cx);
        }
    }

    pub(crate) fn render_stocks(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_stocks(cx)));
        let page = div().id("stocks").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.stocks.as_ref() else { return div().into_any_element() };
        let (place, search) = (st.place.clone(), st.search.clone());
        let Some(project) = Project::from_path(&st.project) else { return page.child(div().flex().child(back)).into_any_element() };
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Stocks", cx));
        let page = page.child(div().flex().child(back));
        let book = match self.stock_book() {
            Some(Ok(b)) => b,
            Some(Err(e)) => {
                let path = inv::path(&project.folder);
                return page
                    .child(title)
                    .child(div().id("stock-erreur").aria_label(tr("Erreur de stock", cx)).text_size(px(15.)).text_color(t.negative).child(e))
                    .child(
                        div().flex().child(
                            button("ouvrir-stocks", "Ouvrir la note", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
            None => return page.into_any_element(),
        };
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)))
            .child(
                div()
                    .flex()
                    .gap(space::S2)
                    .child(
                        button("stock-emplacement", "Ajouter un emplacement", ButtonKind::Secondary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.ask_stock("place", None, w, cx))),
                    )
                    .child(
                        button("stock-article", "Ajouter un article", ButtonKind::Primary, cx)
                            .child(icon(Icon::Plus, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.ask_stock("item", None, w, cx))),
                    ),
            );
        let levels = inv::levels(&book).unwrap_or_default();
        let query = search.read(cx).text().to_owned();
        let shown = inv::search(&book, &query);
        // Filtre par emplacement et recherche.
        let mut places = div().flex().flex_wrap().gap(space::S2).child(
            button("emplacement-tous", "Tous les emplacements", if place.is_none() { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                .aria_selected(place.is_none())
                .on_click(cx.listener(|this, _, _, cx| this.set_stock_place(None, cx))),
        );
        for (i, p) in book.places.iter().enumerate() {
            let on = place.as_deref() == Some(p.id.as_str());
            let id = p.id.clone();
            places = places.child(
                button(("emplacement", i), p.name.clone(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_stock_place(Some(id.clone()), cx))),
            );
        }
        let card =
            |id: &'static str| div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S4);
        let small = |s: String, t: &Theme| div().text_size(px(13.)).text_color(t.text_secondary).child(s).into_any_element();
        let mono = |s: String, t: &Theme| div().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(s).into_any_element();
        let mut items = card("stock-articles")
            .child(card_title(Icon::Archive, "Articles", cx))
            .child(div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Emplacement", cx))).child(places))
            .child(div().max_w(px(420.)).child(field("Rechercher un article", search.clone(), cx)));
        if shown.is_empty() {
            items = items.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Aucun article à afficher", cx)));
        } else {
            let rows = shown
                .iter()
                .enumerate()
                .map(|(n, i)| {
                    let (here, total) = inv::stock(&levels, &i.id, place.as_deref());
                    let mut name = div().flex().flex_col().child(div().text_size(px(14.)).text_color(t.text).child(i.name.clone()));
                    if !i.reference.is_empty() {
                        name = name.child(div().text_size(px(12.)).text_color(t.text_muted).child(i.reference.clone()));
                    }
                    if total < i.minimum {
                        name = name.child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(t.negative).child(tr("Stock bas", cx)));
                    }
                    let (a, b) = (i.id.clone(), i.id.clone());
                    vec![
                        name.into_any_element(),
                        mono(format!("{here} {}", i.unit), &t),
                        mono(total.to_string(), &t),
                        mono(i.minimum.to_string(), &t),
                        div()
                            .flex()
                            .gap(space::S1)
                            .child(
                                button(("stock-mouvement", n), "Noter un mouvement", ButtonKind::Secondary, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.ask_stock("move", Some(&a), w, cx))),
                            )
                            .child(
                                button(("stock-modifier", n), "Modifier", ButtonKind::Ghost, cx)
                                    .aria_label(format!("Modifier {}", i.name))
                                    .on_click(cx.listener(move |this, _, w, cx| this.ask_stock("item", Some(&b), w, cx))),
                            )
                            .into_any_element(),
                    ]
                })
                .collect();
            items = items.child(table(&["Article", "Quantité sur place", "Stock total", "Minimum", ""], rows, &t));
        }
        let journal_moves: Vec<&inv::Move> =
            book.moves.iter().filter(|m| shown.iter().any(|i| i.id == m.item) && place.as_ref().is_none_or(|p| m.from == *p || m.to == *p)).collect();
        let mut journal = card("stock-journal").child(card_title(Icon::History, "Journal des mouvements", cx));
        if journal_moves.is_empty() {
            journal = journal.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Aucun mouvement enregistré pour cette vue", cx)));
        } else {
            let rows = journal_moves
                .iter()
                .rev()
                .take(150)
                .map(|m| {
                    vec![
                        div()
                            .text_size(px(14.))
                            .text_color(t.text)
                            .child(book.items.iter().find(|i| i.id == m.item).map_or(String::new(), |i| i.name.clone()))
                            .into_any_element(),
                        small(m.date.clone(), &t),
                        small(m.label(&book), &t),
                        mono(m.quantity.to_string(), &t),
                        small(m.reason.clone(), &t),
                    ]
                })
                .collect();
            journal = journal.child(table(&["Article", "Date", "Mouvement", "Quantité", "Raison"], rows, &t));
        }
        page.child(header).child(items).child(journal).into_any_element()
    }
}
