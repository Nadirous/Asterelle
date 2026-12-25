//! « Portefeuille de projets » d’un projet Organisation : projets suivis par objectif, charge par
//! semaine, dépendances et modèles de rôles, gardés dans `Portefeuille.md` au format de la 0.8.2.

use asterelle_studios::portfolio::{self, Book};
use asterelle_studios::projects::Project;
use asterelle_studios::study::add_days;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px, relative};

use crate::actions::{AfterOp, Op};
use crate::forms::{Choice, Kind, PortfolioOp};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct PortfolioState {
    pub project: String,
    /// Vue affichée (`portfolio::TABS`).
    pub tab: usize,
    /// Semaine consultée dans la vue de charge (AAAA-MM-JJ).
    pub week: String,
    /// Modèle de rôles déplié.
    pub open: Option<String>,
    /// Une écriture du portefeuille est en cours.
    pub busy: bool,
}

fn today_iso() -> String {
    chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
}

fn state_label(key: &str) -> &'static str {
    portfolio::STATES.iter().find(|(k, _)| *k == key).map_or("Prévu", |(_, v)| *v)
}

impl Shell {
    pub fn open_portfolio(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.portfolio = Some(PortfolioState { project: project.to_owned(), tab: 0, week: today_iso(), open: None, busy: false });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_portfolio(&mut self, cx: &mut Context<Self>) {
        self.projets.portfolio = None;
        cx.notify();
    }

    pub fn set_portfolio_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.portfolio.as_mut() {
            st.tab = tab.min(portfolio::TABS.len() - 1);
        }
        cx.notify();
    }

    pub fn set_portfolio_week(&mut self, day: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.portfolio.as_mut()
            && asterelle_studios::study::valid_date(day)
        {
            st.week = day.to_owned();
        }
        cx.notify();
    }

    /// Chemin, texte de la note (titre par défaut si absente) et portefeuille lu.
    pub fn portfolio_book(&self) -> Option<(String, String, Result<Book, &'static str>)> {
        let st = self.projets.portfolio.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = portfolio::book_path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| "# Portefeuille de projets\n".to_owned(), |n| n.text.clone());
        let book = Book::parse(&text);
        Some((path, text, book))
    }

    /// Fiches de projets du coffre, triées par titre : (chemin, titre).
    pub fn project_choices(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self.vault.notes().iter().filter_map(|n| Project::from_path(&n.path)).map(|p| (p.path, p.title)).collect();
        out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then_with(|| a.0.cmp(&b.0)));
        out
    }

    fn project_title(&self, path: &str) -> String {
        Project::from_path(path).map_or_else(|| path.rsplit('/').next().unwrap_or(path).trim_end_matches(".md").to_owned(), |p| p.title)
    }

    fn portfolio_problem(&mut self, text: impl Into<gpui::SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem: true });
        cx.notify();
    }

    /// Ouvre un formulaire du portefeuille ; `id` désigne le projet suivi ou le modèle visé.
    pub fn edit_portfolio(&mut self, op: PortfolioOp, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let book = match self.portfolio_book() {
            Some((_, _, Ok(b))) => b,
            Some((_, _, Err(e))) => return self.portfolio_problem(e, cx),
            None => return,
        };
        let projects = self.project_choices();
        let options: Vec<(String, String)> = projects.clone();
        let at = |path: &str| options.iter().position(|(p, _)| p == path).unwrap_or(0);
        let today = today_iso();
        let choice = |title: &str, selected: usize| Choice { title: title.into(), options: options.clone(), selected };
        let (values, choices) = match op {
            PortfolioOp::Item => {
                let old = id.and_then(|p| book.items.iter().find(|i| i.path == p));
                if id.is_some() && old.is_none() {
                    return;
                }
                let states = Choice {
                    title: "État du projet".into(),
                    options: portfolio::STATES.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
                    selected: old.and_then(|o| portfolio::STATES.iter().position(|(k, _)| *k == o.state)).unwrap_or(0),
                };
                let values = match old {
                    Some(o) => vec![o.goal.clone(), o.start.clone(), o.end.clone(), portfolio::hours(o.effort)],
                    None => vec![String::new(), today.clone(), today, "5".into()],
                };
                (values, vec![choice("Projet suivi", old.map_or(0, |o| at(&o.path))), states])
            }
            PortfolioOp::Capacity => (vec![portfolio::hours(book.capacity)], Vec::new()),
            PortfolioOp::Edge => {
                (Vec::new(), vec![choice("Projet à finir en premier", 0), choice("Projet qui en dépend", 1.min(options.len().saturating_sub(1)))])
            }
            PortfolioOp::Template => {
                let old = id.and_then(|i| book.roles.iter().find(|t| t.id == i));
                if id.is_some() && old.is_none() {
                    return;
                }
                (old.map_or_else(|| vec![String::new(), String::new()], |t| vec![t.name.clone(), portfolio::template_lines(t)]), Vec::new())
            }
            PortfolioOp::Apply => {
                if id.is_none_or(|i| !book.roles.iter().any(|t| t.id == i)) {
                    return;
                }
                (Vec::new(), vec![choice("Projet destinataire", 0)])
            }
        };
        if matches!(op, PortfolioOp::Item | PortfolioOp::Edge | PortfolioOp::Apply) && projects.is_empty() {
            return self.portfolio_problem("Crée d’abord un projet à suivre.", cx);
        }
        self.open_form(Kind::Portfolio { op, id: id.map(str::to_owned), values, choices, book: Box::new(book) }, window, cx);
    }

    /// Écrit le portefeuille modifié par `change`, jamais par-dessus une version plus récente.
    fn commit_portfolio(
        &mut self,
        change: impl FnOnce(&mut Book) -> Result<(), &'static str>,
        done: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.projets.portfolio.as_ref().is_none_or(|st| st.busy) {
            return self.portfolio_problem("Attends l’enregistrement du portefeuille.", cx);
        }
        let Some((path, text, book)) = self.portfolio_book() else { return };
        let mut book = match book {
            Ok(b) => b,
            Err(e) => return self.portfolio_problem(e, cx),
        };
        if let Err(e) = change(&mut book) {
            return self.portfolio_problem(e, cx);
        }
        let next = book.write_into(&text);
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(st) = self.projets.portfolio.as_mut() {
            st.busy = true;
        }
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(st) = this.projets.portfolio.as_mut() {
                st.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: next, expected }, None, done, Some(release), window, cx);
    }

    pub(crate) fn save_portfolio(
        &mut self,
        op: PortfolioOp,
        id: Option<String>,
        (values, picks): (Vec<String>, Vec<String>),
        remove: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = |i: usize| values.get(i).cloned().unwrap_or_default();
        let pick = |i: usize| picks.get(i).cloned().unwrap_or_default();
        match op {
            PortfolioOp::Item => {
                let item = if remove { None } else { Some(portfolio::item(&pick(0), &value(0), &value(1), &value(2), &value(3).replace(',', "."), &pick(1))) };
                self.commit_portfolio(
                    move |book| match item {
                        None => {
                            book.items.retain(|i| Some(&i.path) != id.as_ref());
                            Ok(())
                        }
                        Some(item) => book.save_item(id.as_deref(), item?),
                    },
                    if remove { "Projet retiré du portefeuille" } else { "Portefeuille enregistré" },
                    window,
                    cx,
                );
            }
            PortfolioOp::Capacity => {
                let capacity = portfolio::capacity(&value(0).replace(',', "."));
                self.commit_portfolio(
                    move |book| {
                        book.capacity = capacity;
                        Ok(())
                    },
                    "Capacité enregistrée",
                    window,
                    cx,
                );
            }
            PortfolioOp::Edge => {
                let (before, after, reason) = (pick(0), pick(1), value(0));
                self.commit_portfolio(move |book| book.add_edge(&before, &after, &reason), "Dépendance enregistrée", window, cx);
            }
            PortfolioOp::Template => {
                if remove {
                    self.commit_portfolio(
                        move |book| {
                            book.roles.retain(|t| Some(&t.id) != id.as_ref());
                            Ok(())
                        },
                        "Modèle retiré",
                        window,
                        cx,
                    );
                    return;
                }
                let new_id = id.clone().unwrap_or_else(asterelle_studios::levels::fresh_id);
                let template = match portfolio::template(&value(0), &value(1), &new_id) {
                    Ok(t) => t,
                    Err(e) => return self.portfolio_problem(e, cx),
                };
                if let Some(st) = self.projets.portfolio.as_mut() {
                    st.open = Some(new_id);
                }
                self.commit_portfolio(
                    move |book| {
                        book.save_template(template);
                        Ok(())
                    },
                    "Modèle enregistré",
                    window,
                    cx,
                );
            }
            PortfolioOp::Apply => {
                let Some((_, _, Ok(book))) = self.portfolio_book() else { return };
                let Some(template) = id.and_then(|i| book.roles.into_iter().find(|t| t.id == i)) else {
                    return self.portfolio_problem("Ce modèle n’est plus disponible.", cx);
                };
                let target = pick(0);
                let Some(project) = Project::from_path(&target).filter(|_| self.note_at(&target).is_some()) else {
                    return self.portfolio_problem("Le projet destinataire n’est plus disponible.", cx);
                };
                let path = portfolio::sheet_path(&project.folder, &template.name);
                if self.vault.notes().iter().any(|n| n.path == path) {
                    return self.portfolio_problem(portfolio::SHEET_TAKEN, cx);
                }
                self.apply_op(Op::Write { path, text: portfolio::sheet(&template), expected: None }, None, "Fiche de rôles créée dans le projet.", window, cx);
            }
        }
    }

    /// « Retirer le lien ».
    pub fn remove_portfolio_edge(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_portfolio(
            move |book| {
                if index >= book.edges.len() {
                    return Err("Ce lien a déjà été retiré.");
                }
                book.edges.remove(index);
                Ok(())
            },
            "Lien retiré",
            window,
            cx,
        );
    }

    pub fn toggle_portfolio_template(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.portfolio.as_mut() {
            st.open = if st.open.as_deref() == Some(id) { None } else { Some(id.to_owned()) };
        }
        cx.notify();
    }

    pub(crate) fn render_portfolio(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.portfolio.as_ref() else { return div().into_any_element() };
        let Some(project) = Project::from_path(&st.project) else { return div().into_any_element() };
        let (tab, week, open) = (st.tab, st.week.clone(), st.open.clone());
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_portfolio(cx)));
        let header = div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Portefeuille de projets", cx)))
            .child(meta(project.title.clone(), cx));
        let mut tabs = div().id("vues-portefeuille").flex().flex_wrap().gap(space::S1);
        for (i, (_, label)) in portfolio::TABS.iter().enumerate() {
            let chosen = i == tab;
            tabs = tabs.child(
                button(("vue-portefeuille", i), *label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(chosen)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_portfolio_tab(i, cx))),
            );
        }
        let page = div()
            .id("portefeuille")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back))
            .child(header)
            .child(tabs);
        let Some((path, _, book)) = self.portfolio_book() else { return page.into_any_element() };
        let book = match book {
            Ok(b) => b,
            Err(e) => {
                return page
                    .child(div().text_size(px(15.)).text_color(t.negative).child(e))
                    .child(
                        div().flex().child(
                            button("ouvrir-portefeuille", "Ouvrir la note", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
        };
        let card = |id: &'static str, cx: &mut Context<Self>| {
            let t = cx.theme().clone();
            div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
        };
        let small = |text: String, cx: &mut Context<Self>| div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(text);
        let muted = |text: String, cx: &mut Context<Self>| div().font_family(font::MONO).text_size(px(12.)).text_color(cx.theme().text_muted).child(text);
        let jump = |id: (&'static str, usize), path: String, title: String, cx: &mut Context<Self>| {
            let t = cx.theme().clone();
            div().id(id).text_size(px(15.)).text_color(t.text).cursor_pointer().hover(move |d| d.text_color(t.accent_ink)).child(title).on_click(cx.listener(
                move |this, _, w, cx| {
                    this.projets.portfolio = None;
                    this.open_project(&path, w, cx);
                },
            ))
        };

        let body = match tab {
            // Par objectif.
            0 => {
                let mut goals: Vec<String> = Vec::new();
                for i in &book.items {
                    if !goals.contains(&i.goal) {
                        goals.push(i.goal.clone());
                    }
                }
                let mut col = div().flex().flex_col().gap(space::S4).child(
                    div().flex().child(
                        button("ajouter-suivi", "Ajouter un projet au portefeuille", ButtonKind::Primary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.edit_portfolio(PortfolioOp::Item, None, w, cx))),
                    ),
                );
                if goals.is_empty() {
                    col = col.child(
                        card("portefeuille-vide", cx).child(small("Ajoute les projets que tu mènes en parallèle et l’objectif qu’ils servent.".into(), cx)),
                    );
                }
                let mut n = 0;
                for (g, goal) in goals.iter().enumerate() {
                    let mut group = card("objectif", cx).id(("objectif", g)).child(div().text_size(px(18.)).text_color(t.text).child(goal.clone()));
                    for i in book.items.iter().filter(|i| &i.goal == goal) {
                        let path = i.path.clone();
                        let title = self.project_title(&i.path);
                        let period = if i.start.is_empty() {
                            String::new()
                        } else {
                            format!(" · {} – {}", portfolio::day_month(&i.start), portfolio::day_month(&i.end))
                        };
                        group = group.child(
                            div()
                                .pt(space::S3)
                                .border_t_1()
                                .border_color(t.hairline)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(space::S3)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(jump(("projet-suivi", n), i.path.clone(), title.clone(), cx))
                                        .child(muted(format!("{} · {} h/semaine{period}", state_label(&i.state), portfolio::hours(i.effort)), cx)),
                                )
                                .child(
                                    button(("modifier-suivi", n), "Modifier", ButtonKind::Ghost, cx)
                                        .on_click(cx.listener(move |this, _, w, cx| this.edit_portfolio(PortfolioOp::Item, Some(&path), w, cx))),
                                ),
                        );
                        n += 1;
                    }
                    col = col.child(group);
                }
                col.into_any_element()
            }
            // Capacité par semaine.
            1 => {
                let weeks = portfolio::weeks(&book, &week, 6);
                let peak = weeks.iter().map(|w| w.sum).fold(book.capacity, f64::max).max(1.);
                let (prev, next) = (add_days(&week, -7), add_days(&week, 7));
                let mut table = card("charge", cx)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(space::S3)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(space::S2)
                                    .child(
                                        button("semaine-avant", "Semaine précédente", ButtonKind::Ghost, cx)
                                            .on_click(cx.listener(move |this, _, _, cx| this.set_portfolio_week(&prev, cx))),
                                    )
                                    .child(
                                        div()
                                            .font_family(font::MONO)
                                            .text_size(px(13.))
                                            .text_color(t.text_secondary)
                                            .child(format!("Semaine du {}", portfolio::day_month(&portfolio::monday(&week)))),
                                    )
                                    .child(
                                        button("semaine-apres", "Semaine suivante", ButtonKind::Ghost, cx)
                                            .on_click(cx.listener(move |this, _, _, cx| this.set_portfolio_week(&next, cx))),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(space::S3)
                                    .child(small(format!("Capacité · {} h par semaine", portfolio::hours(book.capacity)), cx))
                                    .child(
                                        button("regler-capacite", "Régler la capacité", ButtonKind::Secondary, cx)
                                            .on_click(cx.listener(|this, _, w, cx| this.edit_portfolio(PortfolioOp::Capacity, None, w, cx))),
                                    ),
                            ),
                    )
                    .child(div().text_size(px(15.)).text_color(t.text).child(tr("Six semaines de charge", cx)));
                let head = |text: &'static str, cx: &mut Context<Self>| div().text_size(px(12.)).text_color(cx.theme().text_muted).child(text);
                table = table.child(
                    div()
                        .flex()
                        .gap(space::S3)
                        .child(div().w(px(150.)).flex_none().child(head("Semaine", cx)))
                        .child(div().flex_1().child(head("Projets en parallèle", cx)))
                        .child(div().w(px(220.)).flex_none().child(head("Charge", cx)))
                        .child(div().w(px(96.)).flex_none().flex().justify_end().child(head("Dépassement", cx))),
                );
                for (k, w) in weeks.iter().enumerate() {
                    let names = w.active.iter().map(|i| self.project_title(&i.path)).collect::<Vec<_>>().join(", ");
                    let over = w.extra > 0.;
                    let fill = (w.sum / peak) as f32;
                    let mark = (book.capacity / peak) as f32;
                    let bar = div()
                        .relative()
                        .h(px(8.))
                        .w_full()
                        .rounded(px(4.))
                        .bg(t.raised)
                        .child(div().absolute().top_0().left_0().h_full().w(relative(fill.min(1.))).rounded(px(4.)).bg(if over {
                            t.negative
                        } else {
                            t.accent
                        }))
                        .child(div().absolute().top(px(-3.)).left(relative(mark.min(1.))).w(px(2.)).h(px(14.)).bg(t.text_secondary));
                    table = table.child(
                        div()
                            .id(("semaine", k))
                            .pt(space::S3)
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .items_center()
                            .gap(space::S3)
                            .child(div().w(px(150.)).flex_none().text_size(px(14.)).text_color(t.text).child(format!(
                                "{} – {}",
                                portfolio::day_month(&w.day),
                                portfolio::day_month(&w.last)
                            )))
                            .child(div().flex_1().min_w(px(0.)).text_size(px(13.)).text_color(t.text_secondary).child(if names.is_empty() {
                                "—".to_owned()
                            } else {
                                names
                            }))
                            .child(
                                div().w(px(220.)).flex_none().flex().items_center().gap(space::S3).child(div().flex_1().child(bar)).child(
                                    div()
                                        .w(px(56.))
                                        .flex()
                                        .justify_end()
                                        .font_family(font::MONO)
                                        .text_size(px(13.))
                                        .text_color(t.text)
                                        .child(format!("{} h", portfolio::hours(w.sum))),
                                ),
                            )
                            .child(
                                div()
                                    .w(px(96.))
                                    .flex_none()
                                    .flex()
                                    .justify_end()
                                    .font_family(font::MONO)
                                    .text_size(px(13.))
                                    .text_color(if over { t.negative } else { t.text_muted })
                                    .child(if over { format!("{} h", portfolio::hours(w.extra)) } else { "—".into() }),
                            ),
                    );
                }
                table.into_any_element()
            }
            // Dépendances.
            2 => {
                let mut list = card("dependances", cx).child(
                    div().flex().child(
                        button("relier-projets", "Relier deux projets", ButtonKind::Primary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.edit_portfolio(PortfolioOp::Edge, None, w, cx))),
                    ),
                );
                if book.edges.is_empty() {
                    list = list.child(small("Relie un projet à celui qui doit être fini avant lui.".into(), cx));
                }
                for (k, e) in book.edges.iter().enumerate() {
                    let done = book.items.iter().find(|i| i.path == e.before).is_some_and(|i| i.state == "done");
                    let status = format!(
                        "{}{}",
                        if done { "Prérequis terminé" } else { "Prérequis à terminer" },
                        if e.reason.is_empty() { String::new() } else { format!(" · {}", e.reason) }
                    );
                    list = list.child(
                        div()
                            .pt(space::S3)
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(space::S3)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(space::S2)
                                            .child(jump(("lien-avant", k), e.before.clone(), self.project_title(&e.before), cx))
                                            .child(icon(Icon::ChevronRight, 16., t.text_muted))
                                            .child(jump(("lien-apres", k), e.after.clone(), self.project_title(&e.after), cx)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(space::S2)
                                            .child(div().size(px(8.)).rounded_full().bg(if done { t.positive } else { t.text_muted }))
                                            .child(small(status, cx)),
                                    ),
                            )
                            .child(
                                button(("retirer-lien", k), "Retirer le lien", ButtonKind::Ghost, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.remove_portfolio_edge(k, w, cx))),
                            ),
                    );
                }
                list.into_any_element()
            }
            // Modèles de rôles.
            _ => {
                let mut col = div().flex().flex_col().gap(space::S4).child(
                    div().flex().child(
                        button("creer-modele", "Créer un modèle de rôles", ButtonKind::Primary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.edit_portfolio(PortfolioOp::Template, None, w, cx))),
                    ),
                );
                if book.roles.is_empty() {
                    col = col.child(card("modeles-vides", cx).child(small("Prépare une répartition des rôles à réutiliser d’un projet à l’autre.".into(), cx)));
                }
                for (k, m) in book.roles.iter().enumerate() {
                    let expanded = open.as_deref() == Some(m.id.as_str());
                    let (toggle, apply, edit) = (m.id.clone(), m.id.clone(), m.id.clone());
                    let mut block = card("modele", cx).id(("modele", k)).child(
                        div()
                            .id(("titre-modele", k))
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .cursor_pointer()
                            .child(icon(if expanded { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
                            .child(div().text_size(px(16.)).text_color(t.text).child(m.name.clone()))
                            .child(muted(format!("{} rôles", m.roles.len()), cx))
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_portfolio_template(&toggle, cx))),
                    );
                    if expanded {
                        for r in &m.roles {
                            block = block.child(
                                div()
                                    .flex()
                                    .gap(space::S3)
                                    .child(div().w(px(160.)).flex_none().text_size(px(14.)).text_color(t.text).child(r.role.clone()))
                                    .child(div().w(px(140.)).flex_none().text_size(px(14.)).text_color(t.text_secondary).child(r.person.clone()))
                                    .child(div().flex_1().text_size(px(13.)).text_color(t.text_muted).child(r.detail.clone())),
                            );
                        }
                        block = block.child(
                            div()
                                .flex()
                                .gap(space::S2)
                                .child(
                                    button(("utiliser-modele", k), "Utiliser dans un projet", ButtonKind::Secondary, cx)
                                        .on_click(cx.listener(move |this, _, w, cx| this.edit_portfolio(PortfolioOp::Apply, Some(&apply), w, cx))),
                                )
                                .child(
                                    button(("modifier-modele", k), "Modifier le modèle", ButtonKind::Ghost, cx)
                                        .on_click(cx.listener(move |this, _, w, cx| this.edit_portfolio(PortfolioOp::Template, Some(&edit), w, cx))),
                                ),
                        );
                    }
                    col = col.child(block);
                }
                col.into_any_element()
            }
        };
        page.child(body).into_any_element()
    }
}
