//! « Prévisions du projet » (classe `qE` de la 0.8.2) : hypothèses, trois scénarios, jalons avec
//! chemin critique et retard simulé, risques et décision par critères, gardés dans
//! `Prévisions.md` du projet.

use asterelle_studios::forecast::{self as fc, Book};
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::{AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};

use crate::actions::Op;
use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct ForecastState {
    pub project: String,
    pub tab: &'static str,
    /// Jalon retardé et nombre de jours du simulateur.
    pub delay: Option<String>,
    pub days: u32,
}

/// Formulaire d’un élément du carnet (`editor` de la 0.8.2).
fn editor(book: &Book, tab: &'static str, id: Option<&str>) -> Kind {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let n = |v: f64| fc::js(v);
    let mut values: Vec<(String, String, bool)> = Vec::new();
    let mut choices = Vec::new();
    let mut toggles = Vec::new();
    let name = |s: &str| ("Nom".to_owned(), s.to_owned(), false);
    match tab {
        "assumptions" => {
            let a = id.and_then(|i| book.assumptions.iter().find(|a| a.id == i));
            values.push(name(a.map_or("", |a| a.name.as_str())));
            values.push(("Date de référence".into(), a.map_or(today, |a| a.date.clone()), false));
            values.push(("Source ou raisonnement".into(), a.map_or(String::new(), |a| a.source.clone()), true));
            for (i, (_, label)) in fc::SCENARIOS.iter().enumerate() {
                values.push(((*label).into(), a.map_or("0".into(), |a| n(a.values[i])), false));
            }
            let selected = a.and_then(|a| fc::CONFIDENCE.iter().position(|(k, _)| *k == a.confidence)).unwrap_or(0);
            choices.push(Choice {
                title: "Niveau de confiance".into(),
                options: fc::CONFIDENCE.iter().map(|(k, l)| ((*k).into(), (*l).into())).collect(),
                selected,
            });
        }
        "projection" => {
            for (key, label) in fc::PARAMETERS {
                let mut options = vec![(String::new(), "Choisir…".to_owned())];
                options.extend(book.assumptions.iter().map(|a| (a.id.clone(), a.name.clone())));
                let current = book.projection.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).unwrap_or("");
                let selected = options.iter().position(|(k, _)| k == current).unwrap_or(0);
                choices.push(Choice { title: label.into(), options, selected });
            }
        }
        "risks" => {
            let r = id.and_then(|i| book.risks.iter().find(|r| r.id == i));
            values.push(name(r.map_or("", |r| r.name.as_str())));
            values.push(("Probabilité (1 à 5)".into(), r.map_or("3".into(), |r| n(r.probability)), false));
            values.push(("Impact (1 à 5)".into(), r.map_or("3".into(), |r| n(r.impact)), false));
            values.push(("Effet attendu".into(), r.map_or(String::new(), |r| r.consequence.clone()), true));
            values.push(("Action prévue".into(), r.map_or(String::new(), |r| r.response.clone()), true));
        }
        "tasks" => {
            let t = id.and_then(|i| book.tasks.iter().find(|t| t.id == i));
            values.push(name(t.map_or("", |t| t.name.as_str())));
            for (label, v) in
                [("Favorable (jours)", t.map(|t| t.best)), ("Habituelle (jours)", t.map(|t| t.usual)), ("Défavorable (jours)", t.map(|t| t.worst))]
            {
                values.push((label.into(), v.map_or("1".into(), n), false));
            }
            for other in book.tasks.iter().filter(|o| Some(o.id.as_str()) != id) {
                toggles.push((other.id.clone(), other.name.clone(), t.is_some_and(|t| t.deps.contains(&other.id))));
            }
            toggles.push((String::new(), "Jalon terminé".into(), t.is_some_and(|t| t.done)));
        }
        "criteria" => {
            let c = id.and_then(|i| book.criteria.iter().find(|c| c.id == i));
            values.push(name(c.map_or("", |c| c.name.as_str())));
            values.push(("Poids du critère".into(), c.map_or("1".into(), |c| n(c.weight)), false));
        }
        _ => {
            let o = id.and_then(|i| book.options.iter().find(|o| o.id == i));
            values.push(name(o.map_or("", |o| o.name.as_str())));
            for c in &book.criteria {
                let score = o.and_then(|o| o.scores.iter().find(|(k, _)| *k == c.id)).map_or(String::new(), |(_, s)| n(*s));
                values.push((format!("{} / 10", c.name), score, false));
            }
        }
    }
    Kind::Forecast { tab, id: id.map(str::to_owned), values, choices, toggles, book: Box::new(book.clone()) }
}

fn table(head: &[&str], rows: Vec<Vec<AnyElement>>, cx: &mut Context<Shell>) -> Div {
    let t = cx.theme().clone();
    let cell = |d: Div| d.flex_1().min_w(px(90.)).px(space::S2);
    let mut out = div().flex().flex_col().rounded(radius::CONTROL).border_1().border_color(t.hairline);
    out = out.child(
        div().flex().py(space::S2).bg(t.raised).children(head.iter().map(|h| cell(div()).text_size(px(12.)).text_color(t.text_muted).child((*h).to_owned()))),
    );
    for row in rows {
        out =
            out.child(div().flex().items_center().py(space::S2).border_t_1().border_color(t.hairline).children(row.into_iter().map(|c| cell(div()).child(c))));
    }
    out
}

impl Shell {
    pub fn open_forecast(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.forecast = Some(ForecastState { project: project.to_owned(), tab: "assumptions", delay: None, days: 0 });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_forecast(&mut self, cx: &mut Context<Self>) {
        self.projets.forecast = None;
        cx.notify();
    }

    /// Chemin et texte de `Prévisions.md` (titre par défaut si la note n’existe pas).
    fn forecast_note(&self) -> Option<(String, String)> {
        let st = self.projets.forecast.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = fc::path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| "# Prévisions\n".to_owned(), |n| n.text.clone());
        Some((path, text))
    }

    pub fn forecast_book(&self) -> Option<Result<Book, String>> {
        self.forecast_note().map(|(_, text)| fc::read(&text))
    }

    pub fn set_forecast_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.forecast.as_mut() {
            st.tab = tab;
        }
        cx.notify();
    }

    pub fn set_forecast_delay(&mut self, task: Option<String>, days: u32, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.forecast.as_mut() {
            st.delay = task;
            st.days = days.min(5000);
        }
        cx.notify();
    }

    pub fn ask_forecast(&mut self, tab: &'static str, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(book)) = self.forecast_book() else { return };
        self.open_form(editor(&book, tab, id), window, cx);
    }

    /// Enregistre un carnet entier (outils de capture).
    pub fn save_forecast_public(&mut self, book: Book, window: &mut Window, cx: &mut Context<Self>) {
        self.save_forecast(book, window, cx);
    }

    pub(crate) fn save_forecast(&mut self, book: Book, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, text)) = self.forecast_note() else { return };
        match fc::write(&text, &book) {
            Ok(next) if next.len() > 4_000_000 => {
                self.notice = Some(Notice { text: "Cette note a atteint la taille maximale du coffre.".into(), problem: true });
                cx.notify();
            }
            Ok(next) => {
                let expected = self.vault.notes().iter().position(|n| n.path == path).and_then(|i| self.revs.get(i).cloned());
                self.apply_op(Op::Write { path, text: next, expected }, None, "Prévisions enregistrées.", window, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    pub(crate) fn render_forecast(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_forecast(cx)));
        let page =
            div().id("previsions").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.forecast.as_ref() else { return div().into_any_element() };
        let (tab, delay, days) = (st.tab, st.delay.clone(), st.days);
        let Some(project) = Project::from_path(&st.project) else { return page.child(div().flex().child(back)).into_any_element() };
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Prévisions du projet", cx));
        let page = page.child(div().flex().child(back));
        let book = match self.forecast_book() {
            Some(Ok(b)) => b,
            Some(Err(e)) => {
                let path = fc::path(&project.folder);
                return page
                    .child(title)
                    .child(div().text_size(px(15.)).text_color(t.negative).child(e))
                    .child(
                        div().flex().child(
                            button("ouvrir-previsions", "Ouvrir la note", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
            None => return page.into_any_element(),
        };
        let header = div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx));
        let mut nav = div().flex().flex_wrap().gap(space::S2).id("outils-prevision");
        for (key, label) in fc::TABS {
            let on = key == tab;
            nav = nav.child(
                button(("onglet-prevision", key.len() * 7 + label.len()), label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_forecast_tab(key, cx))),
            );
        }
        let edit = |kind: &'static str, id: &str, name: &str, n: usize, cx: &mut Context<Self>| -> AnyElement {
            let id = id.to_owned();
            button(("modifier-prevision", n), "Modifier", ButtonKind::Ghost, cx)
                .aria_label(format!("Modifier {name}"))
                .on_click(cx.listener(move |this, _, w, cx| this.ask_forecast(kind, Some(&id), w, cx)))
                .into_any_element()
        };
        let txt = |s: String, t: &asterelle_ui::theme::Theme| div().text_size(px(14.)).text_color(t.text).child(s).into_any_element();
        let small = |s: String, t: &asterelle_ui::theme::Theme| div().text_size(px(13.)).text_color(t.text_secondary).child(s).into_any_element();
        let hint = |s: &str, t: &asterelle_ui::theme::Theme| div().text_size(px(14.)).text_color(t.text_muted).child(s.to_owned());
        let add = |kind: &'static str, label: &'static str, primary: bool, cx: &mut Context<Self>| {
            button(("ajouter-prevision", kind.len()), label, if primary { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                .on_click(cx.listener(move |this, _, w, cx| this.ask_forecast(kind, None, w, cx)))
        };
        let mut body =
            div().id("prevision-contenu").p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S4);
        match tab {
            "assumptions" => {
                body = body.child(card_title(Icon::Lightbulb, "Hypothèses du projet", cx)).child(div().flex().child(add(
                    "assumptions",
                    "Ajouter une hypothèse",
                    true,
                    cx,
                )));
                if book.assumptions.is_empty() {
                    body = body.child(hint("Note les chiffres de départ, leur source et la date à laquelle tu les as relevés.", &t));
                } else {
                    let rows = book
                        .assumptions
                        .iter()
                        .enumerate()
                        .map(|(i, a)| {
                            let mut row = vec![
                                txt(a.name.clone(), &t),
                                small(format!("{} · {}", a.date, a.source), &t),
                                small(fc::CONFIDENCE.iter().find(|(k, _)| *k == a.confidence).map_or("", |(_, l)| l).to_owned(), &t),
                            ];
                            row.extend(a.values.iter().map(|v| txt(fc::fr(*v), &t)));
                            row.push(edit("assumptions", &a.id, &a.name, i, cx));
                            row
                        })
                        .collect();
                    body = body.child(table(&["Hypothèse", "Référence", "Confiance", "Optimiste", "Central", "Prudent", ""], rows, cx));
                }
            }
            "projection" => {
                body = body.child(card_title(Icon::Compare, "Comparer trois scénarios", cx)).child(div().flex().child(add(
                    "projection",
                    "Relier les hypothèses",
                    true,
                    cx,
                )));
                let outcomes = fc::scenarios(&book);
                if outcomes.is_empty() {
                    body = body.child(hint("Relie tes hypothèses de quantité, prix, coûts et délai pour obtenir les trois résultats.", &t));
                } else {
                    let rows = outcomes
                        .iter()
                        .map(|o| {
                            vec![
                                txt(o.label.to_owned(), &t),
                                txt(fc::fr(o.quantity), &t),
                                txt(fc::fr(o.days), &t),
                                txt(fc::euros(o.revenue), &t),
                                txt(fc::euros(o.expense), &t),
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if o.margin < 0. { t.negative } else { t.text })
                                    .child(fc::euros(o.margin))
                                    .into_any_element(),
                            ]
                        })
                        .collect();
                    body = body.child(table(&["Scénario", "Quantité", "Délai (jours)", "Recettes", "Coûts", "Marge"], rows, cx));
                }
            }
            "risks" => {
                body = body.child(card_title(Icon::Alert, "Risques du projet", cx)).child(div().flex().child(add("risks", "Ajouter un risque", true, cx)));
                let mut risks = book.risks.clone();
                risks.sort_by(|a, b| (b.probability * b.impact).total_cmp(&(a.probability * a.impact)));
                if risks.is_empty() {
                    body = body.child(hint("Indique ce qui peut arriver, sa probabilité et la réponse à préparer.", &t));
                } else {
                    let rows = risks
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            vec![
                                txt(r.name.clone(), &t),
                                txt(fc::fr(r.probability), &t),
                                txt(fc::fr(r.impact), &t),
                                txt(fc::fr(r.probability * r.impact), &t),
                                small(r.consequence.clone(), &t),
                                small(r.response.clone(), &t),
                                edit("risks", &r.id, &r.name, i, cx),
                            ]
                        })
                        .collect();
                    body = body.child(table(&["Risque", "Probabilité / 5", "Impact / 5", "Priorité / 25", "Effet attendu", "Action prévue", ""], rows, cx));
                }
            }
            "options" => {
                body = body.child(card_title(Icon::Check, "Comparer des options", cx)).child(
                    div().flex().gap(space::S2).child(add("criteria", "Ajouter un critère", false, cx)).child(add("options", "Ajouter une option", true, cx)),
                );
                if !book.criteria.is_empty() {
                    let mut list = div().flex().flex_wrap().gap(space::S3);
                    for (i, c) in book.criteria.iter().enumerate() {
                        list =
                            list.child(div().flex().items_center().gap(space::S1).child(small(format!("{} · {}", c.name, fc::fr(c.weight)), &t)).child(edit(
                                "criteria",
                                &c.id,
                                &c.name,
                                500 + i,
                                cx,
                            )));
                    }
                    body = body.child(list);
                }
                let ratings = fc::ratings(&book);
                if ratings.is_empty() {
                    body = body.child(hint("Crée tes critères, attribue-leur un poids et note chaque option sur 10.", &t));
                } else {
                    let mut head: Vec<String> = vec!["Option".into()];
                    head.extend(book.criteria.iter().map(|c| format!("{} × {}", c.name, fc::fr(c.weight))));
                    head.extend(["Résultat pondéré".into(), String::new()]);
                    let rows = ratings
                        .iter()
                        .enumerate()
                        .map(|(i, (o, r))| {
                            let mut row = vec![txt(o.name.clone(), &t)];
                            row.extend(
                                book.criteria
                                    .iter()
                                    .map(|c| small(o.scores.iter().find(|(k, _)| *k == c.id).map_or("À noter".into(), |(_, s)| fc::fr(*s)), &t)),
                            );
                            row.push(txt(r.map_or("À compléter".into(), |r| format!("{} / 10", fc::fr(r))), &t));
                            row.push(edit("options", &o.id, &o.name, 1000 + i, cx));
                            row
                        })
                        .collect();
                    let head: Vec<&str> = head.iter().map(String::as_str).collect();
                    body = body.child(table(&head, rows, cx));
                }
            }
            _ => {
                body =
                    body.child(card_title(Icon::Calendar, "Jalons et dépendances", cx)).child(div().flex().child(add("tasks", "Ajouter un jalon", true, cx)));
                if book.tasks.is_empty() {
                    body = body.child(hint("Ajoute un jalon avec ses trois estimations et les étapes qui doivent le précéder.", &t));
                } else if let (Ok((end, rows)), Ok((sim_end, sim))) =
                    (fc::schedule(&book.tasks, None), fc::schedule(&book.tasks, delay.as_deref().map(|d| (d, f64::from(days)))))
                {
                    // Simulateur : jalon retardé et jours de retard.
                    let mut pick = div().flex().flex_wrap().gap(space::S2);
                    pick = pick.child(
                        button("retard-aucun", "Aucun", if delay.is_none() { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                            .on_click(cx.listener(move |this, _, _, cx| this.set_forecast_delay(None, days, cx))),
                    );
                    for (i, task) in book.tasks.iter().enumerate() {
                        let on = delay.as_deref() == Some(task.id.as_str());
                        let id = task.id.clone();
                        pick = pick.child(
                            button(("retard-jalon", i), task.name.clone(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                                .aria_selected(on)
                                .on_click(cx.listener(move |this, _, _, cx| this.set_forecast_delay(Some(id.clone()), days, cx))),
                        );
                    }
                    let d = delay.clone();
                    let d2 = delay.clone();
                    let stepper = div()
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .child(small("Retard à simuler (jours)".into(), &t))
                        .child(
                            button("retard-moins", "−", ButtonKind::Secondary, cx)
                                .aria_label(tr("Un jour de moins", cx))
                                .on_click(cx.listener(move |this, _, _, cx| this.set_forecast_delay(d.clone(), days.saturating_sub(1), cx))),
                        )
                        .child(div().w(px(40.)).flex().justify_center().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(days.to_string()))
                        .child(
                            button("retard-plus", "+", ButtonKind::Secondary, cx)
                                .aria_label(tr("Un jour de plus", cx))
                                .on_click(cx.listener(move |this, _, _, cx| this.set_forecast_delay(d2.clone(), days + 1, cx))),
                        );
                    body = body.child(div().flex().flex_col().gap(space::S2).child(small("Jalon retardé".into(), &t)).child(pick)).child(stepper).child(
                        div().text_size(px(15.)).text_color(t.text).child(format!(
                            "{} jours prévus{}",
                            fc::fr(end),
                            if delay.is_some() { format!(" · {} jours avec le retard", fc::fr(sim_end)) } else { String::new() }
                        )),
                    );
                    let by_id = |id: &str| book.tasks.iter().find(|x| x.id == id);
                    let table_rows = rows
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            let s = sim.iter().find(|x| x.task.id == r.task.id).unwrap_or(r);
                            let blocked = r.task.deps.iter().any(|d| by_id(d).is_some_and(|x| !x.done));
                            let deps = r.task.deps.iter().filter_map(|d| by_id(d).map(|x| x.name.clone())).collect::<Vec<_>>().join(", ");
                            let state = if r.task.done {
                                "Terminé"
                            } else if blocked {
                                "Bloqué par un prérequis"
                            } else if s.critical {
                                "Chemin critique"
                            } else {
                                "À faire"
                            };
                            vec![
                                txt(r.task.name.clone(), &t),
                                small(if deps.is_empty() { "Aucun".into() } else { deps }, &t),
                                txt(format!("{} j", fc::fr(r.length)), &t),
                                txt(format!("J+{}", fc::fr(r.end)), &t),
                                txt(format!("J+{}", fc::fr(s.end)), &t),
                                small(state.to_owned(), &t),
                                edit("tasks", &r.task.id, &r.task.name, 2000 + i, cx),
                            ]
                        })
                        .collect();
                    body = body.child(table(&["Jalon", "Prérequis", "Durée estimée", "Fin prévue", "Fin simulée", "État", ""], table_rows, cx));
                    // Chronologie : une barre par jalon, le chemin critique à l’accent.
                    let span = sim_end.max(1.);
                    let mut bars = div().id("chronologie-jalons").flex().flex_col().gap(space::S2).aria_label(tr("Chronologie des jalons", cx));
                    for r in &rows {
                        let s = sim.iter().find(|x| x.task.id == r.task.id).unwrap_or(r);
                        let (left, width) = ((s.start / span) as f32, (s.length / span) as f32);
                        bars = bars.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space::S3)
                                .child(div().w(px(160.)).flex_none().truncate().text_size(px(13.)).text_color(t.text_secondary).child(r.task.name.clone()))
                                .child(
                                    div().flex_1().h(px(10.)).rounded(px(5.)).bg(t.raised).relative().child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .h_full()
                                            .left(gpui::relative(left))
                                            .w(gpui::relative(width.max(0.01)))
                                            .rounded(px(5.))
                                            .bg(if s.critical { t.accent } else { t.text_muted }),
                                    ),
                                ),
                        );
                    }
                    body = body.child(bars);
                }
            }
        }
        page.child(header).child(nav).child(body).into_any_element()
    }
}
