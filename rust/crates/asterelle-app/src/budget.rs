//! « Ouvrir le budget » (classe `A6` de la 0.8.2) : trésorerie du mois depuis le solde de
//! départ, enveloppes par catégorie, mouvements, dépenses récurrentes à pointer, sorties par
//! semaine et simulation d’achat, gardés dans `Budget.md` du projet.

use asterelle_studios::budget::{self as bd, Book, Movement};
use asterelle_studios::portfolio::day_month;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, icon, meta};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::{AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};

use crate::actions::Op;
use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct BudgetState {
    pub project: String,
    pub month: String,
    pub simulation: Vec<Movement>,
    /// « Solde par date » déplié.
    pub dates: bool,
    /// « Banque et administration » ouverte.
    pub finance: Option<crate::banque::FinanceState>,
}

/// Champ d’un formulaire du budget : clé, libellé, valeur, indication.
pub type Input = (String, String, String, String);

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Formulaire d’une commande du budget (`openForm` de la 0.8.2).
fn editor(book: &Book, op: &'static str, id: &str, due: &str, month: &str) -> Option<Kind> {
    let today = today();
    let first = if today.starts_with(&format!("{month}-")) { today.clone() } else { format!("{month}-01") };
    let money = |c: i64| bd::money(c, &book.currency);
    let mut inputs: Vec<Input> = vec![];
    let mut hidden: Vec<(String, String)> = vec![];
    let mut choices: Vec<(String, Choice)> = vec![];
    let mut notes: Vec<String> = vec![];
    let mut confirm = "Enregistrer";
    let input = |k: &str, l: &str, v: String, p: &str| (k.to_owned(), l.to_owned(), v, p.to_owned());
    let known = bd::categories(book);
    let category_hint = if known.is_empty() { "Courses, logement…".to_owned() } else { known.join(", ") };
    let choice = |title: &str, options: &[(&str, &str)], current: &str| Choice {
        title: title.into(),
        options: options.iter().map(|(k, l)| ((*k).into(), (*l).into())).collect(),
        selected: options.iter().position(|(k, _)| *k == current).unwrap_or(0),
    };
    let title = match op {
        "opening" => {
            if book.is_empty() {
                let options: Vec<(&str, &str)> = bd::CURRENCIES.to_vec();
                choices.push(("currency".into(), choice("Devise", &options, &book.currency)));
            } else {
                notes.push(bd::currency_label(&book.currency).into());
            }
            let o = book.opening.as_ref();
            inputs.push(input("on", "Date de départ", o.map_or(first.clone(), |o| o.on.clone()), "AAAA-MM-JJ"));
            inputs.push(input("balance", "Solde au début de cette date", bd::input(Some(o.map_or(0, |o| o.balance))), "0,00"));
            inputs.push(input("reserve", "Seuil de réserve (facultatif)", bd::input(o.and_then(|o| o.reserve)), "Facultatif"));
            notes.push("Les mouvements du jour de départ sont inclus dans la prévision.".into());
            "Solde de départ".to_owned()
        }
        "envelope" => {
            let e = book.envelopes.iter().find(|e| e.month == month && !id.is_empty() && bd::key(&e.category) == bd::key(id));
            notes.push(bd::month_title(month));
            match e {
                Some(e) => {
                    hidden.push(("category".into(), e.category.clone()));
                    notes.push(format!("Catégorie · {}", e.category));
                }
                None => inputs.push(input("category", "Catégorie", id.to_owned(), &category_hint)),
            }
            inputs.push(input("amount", "Montant prévu", bd::input(e.map(|e| e.current())), "0,00"));
            if let Some(e) = e {
                inputs.push(input("reason", "Raison du changement", String::new(), "Pourquoi le montant change"));
                if !e.revisions.is_empty() {
                    notes.push(format!("Historique depuis {}", money(e.initial)));
                    notes.extend(e.revisions.iter().map(|r| format!("{} · {} · {}", day_month(&r.on), money(r.amount), r.reason)));
                }
            }
            if e.is_some() { "Modifier l’enveloppe" } else { "Fixer une enveloppe" }.to_owned()
        }
        "entry" => {
            let e = book.entries.iter().find(|e| e.id == id);
            let series = e.is_some_and(|e| !e.series.is_empty());
            inputs.push(input("title", "Libellé", e.map_or(String::new(), |e| e.title.clone()), "Courses, salaire…"));
            if series {
                hidden.push(("kind".into(), "expense".into()));
                hidden.push(("state".into(), "settled".into()));
            } else {
                choices.push(("kind".into(), choice("Type", &[("expense", "Dépense"), ("income", "Entrée d’argent")], e.map_or("expense", |e| &e.kind))));
                choices.push(("state".into(), choice("État", &[("planned", "Prévu"), ("settled", "Confirmé")], e.map_or("planned", |e| &e.state))));
            }
            inputs.push(input("on", "Date du mouvement", e.map_or(first.clone(), |e| e.on.clone()), "AAAA-MM-JJ"));
            inputs.push(input("amount", "Montant", bd::input(e.map(|e| e.amount)), "0,00"));
            inputs.push(input("category", "Catégorie", e.map_or(String::new(), |e| e.category.clone()), &category_hint));
            notes.push("La catégorie est requise pour une dépense.".into());
            if e.is_some() { "Modifier le mouvement" } else { "Ajouter un mouvement" }.to_owned()
        }
        "recurring" => {
            let r = book.recurring.iter().find(|r| r.id == id);
            let fixed = r.is_some_and(|r| book.entries.iter().any(|e| e.series == r.id));
            inputs.push(input("title", "Libellé", r.map_or(String::new(), |r| r.title.clone()), "Loyer, abonnement…"));
            inputs.push(input("amount", "Montant", bd::input(r.map(|r| r.amount)), "0,00"));
            inputs.push(input("category", "Catégorie", r.map_or(String::new(), |r| r.category.clone()), &category_hint));
            match r.filter(|_| fixed) {
                Some(r) => {
                    hidden.push(("start".into(), r.start.clone()));
                    hidden.push(("frequency".into(), r.frequency.to_string()));
                    notes.push(format!("{} depuis le {}", bd::frequency_label(r.frequency), day_month(&r.start)));
                }
                None => {
                    let freq = r.map_or("1".to_owned(), |r| r.frequency.to_string());
                    let options: Vec<(String, &str)> = bd::FREQUENCIES.iter().map(|(n, l)| (n.to_string(), *l)).collect();
                    let options: Vec<(&str, &str)> = options.iter().map(|(n, l)| (n.as_str(), *l)).collect();
                    choices.push(("frequency".into(), choice("Rythme", &options, &freq)));
                    inputs.push(input("start", "Première échéance", r.map_or(first.clone(), |r| r.start.clone()), "AAAA-MM-JJ"));
                }
            }
            inputs.push(input("end", "Date de fin (facultative)", r.map_or(String::new(), |r| r.end.clone()), "AAAA-MM-JJ"));
            if r.is_some() { "Modifier la récurrence" } else { "Ajouter une dépense récurrente" }.to_owned()
        }
        "settle" => {
            let r = book.recurring(id)?;
            notes.push(format!("{} · Échéance du {}", r.title, day_month(due)));
            inputs.push(input("on", "Date du paiement", due.to_owned(), "AAAA-MM-JJ"));
            inputs.push(input("amount", "Montant réglé", bd::input(Some(r.amount)), "0,00"));
            "Pointer une échéance".to_owned()
        }
        "simulate" => {
            inputs.push(input("on", "Date de l’achat", first.clone(), "AAAA-MM-JJ"));
            for (i, e) in book.envelopes.iter().filter(|e| e.month == month).enumerate() {
                inputs.push(input(&format!("part-{i}"), &e.category, String::new(), "0,00"));
            }
            confirm = "Simuler";
            "Simuler un achat".to_owned()
        }
        _ => return None,
    };
    Some(Kind::Budget {
        op,
        title,
        id: id.to_owned(),
        due: due.to_owned(),
        month: month.to_owned(),
        inputs,
        hidden,
        choices,
        notes,
        confirm,
        book: Box::new(book.clone()),
        today,
    })
}

fn line(label: String, value: String, t: &Theme) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(space::S3)
        .py(space::S1)
        .child(div().text_size(px(14.)).text_color(t.text_secondary).child(label))
        .child(div().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(value))
}

impl Shell {
    pub fn open_budget(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.budget = Some(BudgetState { project: project.to_owned(), month: today()[..7].to_owned(), simulation: vec![], dates: false, finance: None });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_budget(&mut self, cx: &mut Context<Self>) {
        self.projets.budget = None;
        cx.notify();
    }

    /// Chemin et texte de `Budget.md` (titre par défaut si la note n’existe pas).
    fn budget_note(&self) -> Option<(String, String)> {
        let st = self.projets.budget.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = bd::path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| bd::DEFAULT_TEXT.to_owned(), |n| n.text.clone());
        Some((path, text))
    }

    /// Carnet du budget : `Some(None)` s’il est illisible.
    pub fn budget_book(&self) -> Option<Option<Book>> {
        self.budget_note().map(|(_, text)| bd::read(&text))
    }

    pub fn budget_month(&self) -> Option<String> {
        self.projets.budget.as_ref().map(|s| s.month.clone())
    }

    /// Vue du mois affiché, simulation comprise.
    pub fn budget_view(&self) -> Option<bd::Month> {
        let st = self.projets.budget.as_ref()?;
        let book = self.budget_book()??;
        Some(bd::month(&book, &st.month, &st.simulation))
    }

    pub fn set_budget_month(&mut self, month: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.budget.as_mut()
            && bd::month_ok(month)
            && st.month != month
        {
            st.month = month.to_owned();
            st.simulation.clear();
        }
        cx.notify();
    }

    pub fn clear_budget_simulation(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.budget.as_mut() {
            st.simulation.clear();
        }
        cx.notify();
    }

    pub fn ask_budget(&mut self, op: &'static str, id: &str, due: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(Some(book)), Some(month)) = (self.budget_book(), self.budget_month()) else { return };
        if let Some(kind) = editor(&book, op, id, due, &month) {
            self.open_form(kind, window, cx);
        }
    }

    pub(crate) fn simulate_budget(&mut self, movements: Vec<Movement>, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.budget.as_mut() {
            st.simulation = movements;
        }
        cx.notify();
    }

    /// Enregistre le carnet si le budget n’a pas changé depuis l’ouverture du formulaire.
    pub(crate) fn save_budget(&mut self, base: Book, book: Book, on: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, text)) = self.budget_note() else { return };
        if bd::read(&text).as_ref() != Some(&base) {
            self.notice = Some(Notice { text: bd::CHANGED.into(), problem: true });
            cx.notify();
            return;
        }
        if book != base {
            match bd::write(&text, &book) {
                Ok(next) if next.len() > 4_000_000 => {
                    self.notice = Some(Notice { text: "Cette note a atteint la taille maximale du coffre.".into(), problem: true });
                    cx.notify();
                    return;
                }
                Ok(next) => {
                    let expected = self.vault.notes().iter().position(|n| n.path == path).and_then(|i| self.revs.get(i).cloned());
                    self.apply_op(Op::Write { path, text: next, expected }, None, "Budget enregistré.", window, cx);
                }
                Err(e) => {
                    self.notice = Some(Notice { text: e.into(), problem: true });
                    cx.notify();
                    return;
                }
            }
        }
        if let Some(on) = on.filter(|o| o.len() >= 7) {
            self.set_budget_month(&on[..7], cx);
        }
    }

    /// Enregistre un carnet entier (outils de capture).
    pub fn save_budget_public(&mut self, book: Book, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Some(base)) = self.budget_book() {
            self.save_budget(base, book, None, window, cx);
        }
    }

    pub(crate) fn render_budget(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_budget(cx)));
        if self.projets.budget.as_ref().is_some_and(|s| s.finance.is_some()) {
            return self.render_finance(cx);
        }
        let page = div().id("budget").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.budget.as_ref() else { return div().into_any_element() };
        let (month, simulation, dates_open) = (st.month.clone(), st.simulation.clone(), st.dates);
        let Some(project) = Project::from_path(&st.project) else { return page.child(div().flex().child(back)).into_any_element() };
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Budget", cx));
        let book = match self.budget_book() {
            Some(Some(b)) => b,
            Some(None) => {
                let path = bd::path(&project.folder);
                return page
                    .child(div().flex().child(back))
                    .child(title)
                    .child(div().text_size(px(15.)).text_color(t.negative).child(tr("Ouvre Budget.md dans Notes pour récupérer le contenu du budget", cx)))
                    .child(
                        div().flex().child(
                            button("ouvrir-budget", "Ouvrir la note", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
            None => return page.into_any_element(),
        };
        let currency = book.currency.clone();
        let money = |c: i64| bd::money(c, &currency);
        let view = bd::month(&book, &month, &simulation);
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
                        button("budget-banque", "Banque et administration", ButtonKind::Secondary, cx)
                            .child(icon(Icon::BookOpen, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, _, cx| this.open_finance(cx))),
                    )
                    .child(
                        button("budget-mouvement", "Ajouter un mouvement", ButtonKind::Primary, cx)
                            .child(icon(Icon::Plus, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.ask_budget("entry", "", "", w, cx))),
                    ),
            );
        let (prev, next) = (bd::shift_month(&month, -1), bd::shift_month(&month, 1));
        let mut nav = div().flex().items_center().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Mois", cx)));
        let p2 = prev.clone();
        let n2 = next.clone();
        let mut b_prev = button("mois-precedent", "‹", ButtonKind::Secondary, cx).aria_label(tr("Mois précédent", cx));
        if bd::month_ok(&prev) {
            b_prev = b_prev.on_click(cx.listener(move |this, _, _, cx| this.set_budget_month(&p2, cx)));
        }
        let mut b_next = button("mois-suivant", "›", ButtonKind::Secondary, cx).aria_label(tr("Mois suivant", cx));
        if bd::month_ok(&next) {
            b_next = b_next.on_click(cx.listener(move |this, _, _, cx| this.set_budget_month(&n2, cx)));
        }
        nav = nav
            .child(b_prev)
            .child(div().min_w(px(150.)).flex().justify_center().text_size(px(15.)).text_color(t.text).child(bd::month_title(&month)))
            .child(b_next);
        let card =
            |id: &'static str| div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3);
        let hint = |s: &str, t: &Theme| div().text_size(px(14.)).text_color(t.text_muted).child(s.to_owned());
        let head = |title: Div, actions: Vec<AnyElement>| {
            div().flex().items_center().justify_between().gap(space::S3).child(title).child(div().flex().gap(space::S2).children(actions))
        };

        // Trésorerie.
        let mut cash = card("budget-tresorerie").child(head(
            card_title(Icon::Wallet, "Trésorerie", cx),
            vec![
                button(
                    "budget-solde",
                    if book.opening.is_some() { "Modifier le solde de départ" } else { "Définir le solde de départ" },
                    ButtonKind::Secondary,
                    cx,
                )
                .on_click(cx.listener(|this, _, w, cx| this.ask_budget("opening", "", "", w, cx)))
                .into_any_element(),
            ],
        ));
        match &view.forecast {
            Some(f) => {
                let metric = |label: String, v: i64, t: &Theme| {
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .p(space::S3)
                        .rounded(radius::CONTROL)
                        .bg(t.raised)
                        .child(div().text_size(px(13.)).text_color(t.text_secondary).child(label))
                        .child(
                            div()
                                .font_family(font::MONO)
                                .text_size(px(20.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if v < 0 { t.negative } else { t.text })
                                .child(money(v)),
                        )
                };
                cash = cash.child(
                    div()
                        .flex()
                        .gap(space::S3)
                        .child(metric(format!("Au {}", day_month(&f.start)), f.opening, &t))
                        .child(metric("Fin de mois estimée".into(), f.closing, &t))
                        .child(metric(format!("Plus bas · {}", day_month(&f.low.0)), f.low.1, &t)),
                );
                if let Some(r) = f.reserve {
                    cash = cash.child(if f.alert {
                        div().id("budget-alerte").aria_label(tr("Alerte de réserve", cx)).text_size(px(14.)).text_color(t.negative).child(format!(
                            "Sous la réserve de {} le {}.",
                            money(r),
                            day_month(&f.low.0)
                        ))
                    } else {
                        div().id("budget-reserve").text_size(px(14.)).text_color(t.text_muted).child(format!("Réserve respectée · {}", money(r)))
                    });
                }
                if !f.dates.is_empty() {
                    cash = cash.child(
                        div().flex().child(
                            button("budget-dates", "Solde par date", ButtonKind::Ghost, cx)
                                .child(icon(if dates_open { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_secondary))
                                .flex_row_reverse()
                                .aria_selected(dates_open)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(st) = this.projets.budget.as_mut() {
                                        st.dates = !st.dates;
                                    }
                                    cx.notify();
                                })),
                        ),
                    );
                    if dates_open {
                        cash = cash.child(div().flex().flex_col().children(f.dates.iter().map(|(on, b)| line(day_month(on), money(*b), &t))));
                    }
                }
            }
            None => {
                cash = cash.child(hint(
                    &book.opening.as_ref().map_or("Renseigne ton solde de départ pour estimer ce qu’il te restera.".to_owned(), |o| {
                        format!("Le solde de départ est daté du {}.", day_month(&o.on))
                    }),
                    &t,
                ));
            }
        }

        // Enveloppes.
        let has_envelopes = book.envelopes.iter().any(|e| e.month == month);
        let mut env_actions = vec![
            button("budget-enveloppe", "Fixer une enveloppe", ButtonKind::Secondary, cx)
                .on_click(cx.listener(|this, _, w, cx| this.ask_budget("envelope", "", "", w, cx)))
                .into_any_element(),
        ];
        if has_envelopes {
            env_actions.push(
                button("budget-simuler", "Simuler un achat", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.ask_budget("simulate", "", "", w, cx)))
                    .into_any_element(),
            );
        }
        let mut envelopes = card("budget-enveloppes").child(head(card_title(Icon::Panels, "Enveloppes", cx), env_actions));
        if view.rows.is_empty() {
            envelopes = envelopes.child(hint("Alloue un montant à chaque catégorie de dépenses.", &t));
        } else {
            let cell = |d: Div| d.flex_1().min_w(px(72.)).px(space::S2);
            // La catégorie garde sa ligne : « Communication » ne se coupe pas.
            let first = |d: Div| d.flex_none().w(px(150.)).px(space::S2);
            let mut table = div().flex().flex_col().rounded(radius::CONTROL).border_1().border_color(t.hairline).child(
                div().flex().py(space::S2).bg(t.raised).children(
                    ["Catégorie", "Budget", "Réglé", "Prévu", "Restant", ""]
                        .map(|h| if h == "Catégorie" { first(div()) } else { cell(div()) }.text_size(px(12.)).text_color(t.text_muted).child(h)),
                ),
            );
            for (i, r) in view.rows.iter().enumerate() {
                let num = |s: String, color| cell(div()).font_family(font::MONO).text_size(px(13.)).text_color(color).child(s);
                let left = r.left();
                let category = r.category.clone();
                let label = if r.envelope.is_some() { "Modifier" } else { "Fixer" };
                let mut name = first(div()).flex().flex_col().child(div().text_size(px(14.)).text_color(t.text).child(r.category.clone()));
                if let Some(e) = r.envelope.as_ref().filter(|e| !e.revisions.is_empty()) {
                    name = name.child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("Initial {}", money(e.initial))));
                }
                table = table.child(
                    div()
                        .flex()
                        .items_center()
                        .py(space::S2)
                        .border_t_1()
                        .border_color(t.hairline)
                        .child(name)
                        .child(num(r.envelope.as_ref().map_or("—".into(), |e| money(e.current())), t.text))
                        .child(num(money(r.settled), t.text_secondary))
                        .child(num(money(r.planned), t.text_secondary))
                        .child(num(left.map_or("—".into(), money), if left.is_some_and(|l| l < 0) { t.negative } else { t.text }))
                        .child(
                            cell(div()).child(
                                button(("enveloppe", i), label, ButtonKind::Ghost, cx)
                                    .aria_label(format!("{label} l’enveloppe {}", r.category))
                                    .on_click(cx.listener(move |this, _, w, cx| this.ask_budget("envelope", &category, "", w, cx))),
                            ),
                        ),
                );
            }
            envelopes = envelopes.child(table);
        }

        // Mouvements du mois.
        let mut moves = card("budget-mouvements").child(card_title(Icon::ListChecks, "Mouvements du mois", cx));
        if view.movements.is_empty() {
            moves = moves.child(hint("Ajoute une entrée d’argent ou une dépense.", &t));
        }
        for (i, m) in view.movements.iter().enumerate() {
            let mut meta_line = day_month(&m.on);
            if !m.category.is_empty() {
                meta_line = format!("{meta_line} · {}", m.category);
            }
            meta_line = format!("{meta_line} · {}", m.label());
            let value = format!("{}{}", if m.income() { "+" } else { "−" }, money(m.amount));
            let mut row = div()
                .flex()
                .items_center()
                .gap(space::S3)
                .py(space::S2)
                .border_t_1()
                .border_color(t.hairline)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(14.)).text_color(t.text).child(m.title.clone()))
                        .child(div().text_size(px(12.)).text_color(t.text_muted).child(meta_line)),
                )
                .child(div().font_family(font::MONO).text_size(px(14.)).text_color(if m.income() { t.positive } else { t.text }).child(value));
            if !m.simulated {
                row = row.child(match &m.id {
                    Some(id) => {
                        let id = id.clone();
                        button(("modifier-mouvement", i), "Modifier", ButtonKind::Ghost, cx)
                            .aria_label(format!("Modifier {}", m.title))
                            .on_click(cx.listener(move |this, _, w, cx| this.ask_budget("entry", &id, "", w, cx)))
                    }
                    None => {
                        let (series, due) = (m.series.clone(), m.due.clone());
                        button(("pointer-echeance", i), "Pointer", ButtonKind::Ghost, cx)
                            .aria_label(format!("Pointer {}", m.title))
                            .on_click(cx.listener(move |this, _, w, cx| this.ask_budget("settle", &series, &due, w, cx)))
                    }
                });
            }
            moves = moves.child(row);
        }

        // Dépenses récurrentes.
        let today = today();
        let from = if format!("{month}-01") > today { format!("{month}-01") } else { today };
        let mut recurring = card("budget-recurrences").child(head(
            card_title(Icon::RefreshCw, "Dépenses récurrentes", cx),
            vec![
                button("budget-recurrence", "Ajouter une récurrence", ButtonKind::Secondary, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.ask_budget("recurring", "", "", w, cx)))
                    .into_any_element(),
            ],
        ));
        if book.recurring.is_empty() {
            recurring = recurring.child(hint("Prévois un loyer, un abonnement ou une échéance annuelle.", &t));
        }
        for (i, r) in book.recurring.iter().enumerate() {
            let next = bd::next_due(&book, r, &from).map_or("Terminée".to_owned(), |d| format!("Prochaine {}", day_month(&d)));
            let id = r.id.clone();
            recurring = recurring.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .py(space::S2)
                    .border_t_1()
                    .border_color(t.hairline)
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(14.)).text_color(t.text).child(r.title.clone()))
                            .child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("{} · {next}", bd::frequency_label(r.frequency)))),
                    )
                    .child(div().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(money(r.amount)))
                    .child(
                        button(("modifier-recurrence", i), "Modifier", ButtonKind::Ghost, cx)
                            .aria_label(format!("Modifier la récurrence {}", r.title))
                            .on_click(cx.listener(move |this, _, w, cx| this.ask_budget("recurring", &id, "", w, cx))),
                    ),
            );
        }

        // Sorties par semaine.
        let mut weeks = card("budget-semaines").child(card_title(Icon::Calendar, "Sorties par semaine", cx));
        if view.weeks.is_empty() {
            weeks = weeks.child(hint("Les dépenses datées apparaissent ici.", &t));
        }
        for w in &view.weeks {
            let detail = (w.settled != 0 && w.planned != 0).then(|| format!("{} réglés · {} prévus", money(w.settled), money(w.planned)));
            weeks = weeks.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .py(space::S2)
                    .border_t_1()
                    .border_color(t.hairline)
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(14.)).text_color(t.text).child(format!("Semaine du {}", day_month(&w.monday))))
                            .children(detail.map(|d| div().text_size(px(12.)).text_color(t.text_muted).child(d))),
                    )
                    .child(div().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(format!(
                        "{}{}",
                        money(w.settled + w.planned),
                        if w.settled != 0 { "" } else { " prévus" }
                    ))),
            );
        }

        let mut page = page.child(div().flex().child(back)).child(header).child(nav);
        if !simulation.is_empty() {
            page = page.child(
                div()
                    .id("budget-simulation")
                    .aria_label(tr("Simulation active", cx))
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .p(space::S3)
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .child(
                        div().text_size(px(14.)).text_color(t.text).child(format!("Simulation active · {}", money(simulation.iter().map(|m| m.amount).sum()))),
                    )
                    .child(
                        button("effacer-simulation", "Effacer la simulation", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.clear_budget_simulation(cx))),
                    ),
            );
        }
        page.child(cash)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S4)
                    .items_start()
                    .child(div().flex_1().min_w(px(420.)).flex().flex_col().gap(space::S4).child(envelopes).child(moves))
                    .child(div().flex_1().min_w(px(320.)).flex().flex_col().gap(space::S4).child(recurring).child(weeks)),
            )
            .into_any_element()
    }
}
