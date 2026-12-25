//! « Tester mon idée » d’un projet Business : le cahier de tests de la 0.8.2
//! (`Cahier de tests.md`) avec hypothèses, éléments observés, essais à seuils, mesures,
//! décisions et bilan d’exploration exporté en Markdown.

use std::collections::HashMap;

use asterelle_studios::business::{self, Operation};
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::forms::Kind;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct BusinessState {
    pub project: String,
    /// Hypothèse affichée.
    pub selected: Option<String>,
    /// Une écriture du cahier est en cours.
    pub busy: bool,
    /// Date du jour (AAAA-MM-JJ), réglable pour les tests.
    pub today: String,
    /// « Développer mon activité » ouvert.
    pub venture: Option<crate::activite::VentureState>,
}

const BROKEN: &str = "Le cahier ne peut pas être lu. Consulte sa note pour récupérer le contenu.";

fn today_iso() -> String {
    chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_owned()
}

fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn plain(v: f64) -> String {
    format!("{v}").replace('.', ",")
}

impl Shell {
    pub fn open_business(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.business = Some(BusinessState { project: project.to_owned(), selected: None, busy: false, today: today_iso(), venture: None });
        if let Some((_, _, Some(book))) = self.business_book() {
            let first = book["hypotheses"].as_array().and_then(|a| a.first()).map(|h| s(&h["id"]));
            if let Some(st) = self.projets.business.as_mut() {
                st.selected = first;
            }
        }
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_business(&mut self, cx: &mut Context<Self>) {
        self.projets.business = None;
        cx.notify();
    }

    pub fn set_business_today(&mut self, today: &str) {
        if let Some(st) = self.projets.business.as_mut() {
            st.today = today.to_owned();
        }
    }

    pub fn select_hypothesis(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.business.as_mut() {
            st.selected = Some(id.to_owned());
        }
        cx.notify();
    }

    /// Chemin, texte de la note (vide si absente) et cahier lu (`None` s’il est abîmé).
    pub fn business_book(&self) -> Option<(String, String, Option<Value>)> {
        let st = self.projets.business.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = business::book_path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.clone()).unwrap_or_default();
        let book = business::parse(&text);
        Some((path, text, book))
    }

    /// Ouvre le formulaire d’une opération ; `id` désigne l’hypothèse, l’élément ou l’essai visé.
    pub fn edit_business(&mut self, op: Option<Operation>, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, Some(book))) = self.business_book() else {
            self.notice = Some(Notice { text: BROKEN.into(), problem: true });
            cx.notify();
            return;
        };
        let Some(st) = self.projets.business.as_ref() else { return };
        let (today, selected) = (st.today.clone(), st.selected.clone().unwrap_or_default());
        let find = |key: &str, id: &str| list(&book[key]).into_iter().find(|e| e["id"] == id);
        let pick = |options: &[(&str, &str)], key: &str| options.iter().position(|(k, _)| *k == key).unwrap_or(0);
        let mut note = String::new();
        let (values, choice) = match (op, id) {
            (Some(Operation::Hypothesis), Some(id)) => {
                let Some(h) = find("hypotheses", id) else { return };
                (vec![s(&h["title"]), s(&h["missing"])], pick(&business::STATES, &s(&h["state"])))
            }
            (Some(Operation::Hypothesis), None) => (vec![String::new(), String::new()], 0),
            (Some(Operation::Proof), Some(id)) => {
                let Some(p) = find("proofs", id) else { return };
                (vec![s(&p["detail"]), s(&p["source"]), s(&p["on"]), s(&p["note"])], pick(&business::KINDS, &s(&p["kind"])))
            }
            (Some(Operation::Proof), None) => (vec![String::new(), String::new(), today, String::new()], 0),
            (Some(Operation::Trial), Some(id)) => {
                let Some(t) = find("trials", id) else { return };
                let (stop, go) = (t["stop"].as_f64().unwrap_or(0.), t["go"].as_f64().unwrap_or(0.));
                (vec![s(&t["title"]), s(&t["metric"]), s(&t["unit"]), plain(stop), plain(go)], pick(&business::DIRECTIONS, &s(&t["direction"])))
            }
            (Some(Operation::Trial), None) => (vec![String::new(); 5], 0),
            (Some(Operation::Measure), Some(id)) => {
                let Some(t) = find("trials", id) else { return };
                let unit = s(&t["unit"]);
                note = if unit.is_empty() { "Résultat".into() } else { format!("Résultat ({unit})") };
                (vec![String::new(), today], 0)
            }
            (Some(Operation::Measure), None) => return,
            (Some(Operation::Decision), _) => {
                note = find("hypotheses", &selected).map(|h| s(&h["title"])).unwrap_or_default();
                (vec![String::new(), String::new(), String::new(), today], usize::from(!note.is_empty()))
            }
            (None, _) => (Vec::new(), 0),
        };
        // Les éléments et essais neufs se rattachent à l’hypothèse affichée ; une décision la propose.
        let hypothesis = match op {
            Some(Operation::Proof | Operation::Trial | Operation::Decision) => selected,
            _ => String::new(),
        };
        let hypothesis = if op == Some(Operation::Decision) && note.is_empty() { String::new() } else { hypothesis };
        self.open_form(Kind::Business { op, id: id.map(str::to_owned), hypothesis, values, choice, note, book: Box::new(book) }, window, cx);
    }

    /// Applique un formulaire vérifié au cahier lu à nouveau, puis l’écrit sans écraser une version plus récente.
    pub(crate) fn save_business(&mut self, op: Operation, fields: Vec<(String, String)>, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.business.as_ref().is_none_or(|st| st.busy) {
            self.notice = Some(Notice { text: "Attends l’enregistrement du cahier.".into(), problem: true });
            cx.notify();
            return;
        }
        let Some((path, text, book)) = self.business_book() else { return };
        let Some(book) = book else {
            self.notice = Some(Notice { text: BROKEN.into(), problem: true });
            cx.notify();
            return;
        };
        let form: HashMap<&str, String> = fields.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        let mut created = None;
        let next = business::apply(&book, op, &form, || {
            let id = asterelle_studios::levels::fresh_id();
            created.get_or_insert_with(|| id.clone());
            id
        });
        let base = if text.is_empty() { "# Cahier de tests\n".to_owned() } else { text };
        let next = match next.and_then(|b| business::write_into(&base, &b)) {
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
            if op == Operation::Hypothesis && created.is_some() {
                st.selected = created;
            }
        }
        let done = match op {
            Operation::Hypothesis => "Hypothèse enregistrée",
            Operation::Proof => "Élément enregistré",
            Operation::Trial => "Essai enregistré",
            Operation::Measure => "Mesure notée",
            Operation::Decision => "Décision notée",
        };
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(st) = this.projets.business.as_mut() {
                st.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: next, expected }, None, done, Some(release), window, cx);
    }

    /// Texte du bilan d’exploration.
    pub fn business_report(&self, limits: &str, questions: &str) -> Result<String, String> {
        let st = self.projets.business.as_ref().ok_or("Rouvre le cahier de tests.")?;
        let project = Project::from_path(&st.project).ok_or("Rouvre le cahier de tests.")?;
        let (_, _, book) = self.business_book().ok_or("Rouvre le cahier de tests.")?;
        let book = book.ok_or(BROKEN)?;
        Ok(business::report(&project.title, &book, &st.today, limits, questions))
    }

    pub(crate) fn run_business_report(&mut self, limits: String, questions: String, cx: &mut Context<Self>) {
        let text = match self.business_report(&limits, &questions) {
            Ok(t) => t,
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
                return;
            }
        };
        let title = self.projets.business.as_ref().and_then(|st| Project::from_path(&st.project)).map(|p| p.title).unwrap_or_default();
        let name = format!("Bilan d’exploration — {title}.md");
        let dir = crate::montage::dirs_home();
        let answer = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Bilan exporté.".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_business(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.business.as_ref() else { return div().into_any_element() };
        if st.venture.is_some() {
            return self.render_venture(cx);
        }
        let Some(project) = Project::from_path(&st.project) else { return div().into_any_element() };
        let selected = st.selected.clone();
        let readable = matches!(self.business_book(), Some((_, _, Some(_))));
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_business(cx)));
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S3)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Cahier de tests", cx)))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(
                div()
                    .flex()
                    .gap(space::S2)
                    .when(readable, |d| {
                        d.child(
                            button("developper-activite", "Développer mon activité", ButtonKind::Secondary, cx)
                                .child(icon(Icon::Target, 16., t.text_secondary))
                                .flex_row_reverse()
                                .on_click(cx.listener(|this, _, _, cx| this.open_venture(cx))),
                        )
                    })
                    .when(selected.is_some(), |d| {
                        d.child(
                            button("preparer-bilan", "Préparer le bilan", ButtonKind::Secondary, cx)
                                .child(icon(Icon::Download, 16., t.text_secondary))
                                .flex_row_reverse()
                                .on_click(cx.listener(|this, _, w, cx| this.edit_business(None, None, w, cx))),
                        )
                    }),
            );
        let page = div()
            .id("cahier")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back))
            .child(header);
        let Some((path, _, book)) = self.business_book() else { return page.into_any_element() };
        let Some(book) = book else {
            return page
                .child(div().text_size(px(15.)).text_color(t.negative).child(BROKEN))
                .child(
                    div().flex().child(
                        button("ouvrir-cahier", "Ouvrir la note", ButtonKind::Secondary, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                    ),
                )
                .into_any_element();
        };
        let card = |id: &'static str, cx: &mut Context<Self>| {
            let t = cx.theme().clone();
            div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
        };
        let title = |text: String, size: f32, cx: &mut Context<Self>| div().text_size(px(size)).text_color(cx.theme().text).child(text);
        let small = |text: String, cx: &mut Context<Self>| div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(text);
        let muted = |text: String, cx: &mut Context<Self>| div().font_family(font::MONO).text_size(px(12.)).text_color(cx.theme().text_muted).child(text);

        // Hypothèses.
        let hypotheses = list(&book["hypotheses"]);
        let mut aside = card("hypotheses", cx).w(px(300.)).flex_none().child(title("Hypothèses".into(), 18., cx));
        for (i, h) in hypotheses.iter().enumerate() {
            let id = s(&h["id"]);
            let chosen = selected.as_deref() == Some(id.as_str());
            let (hover, raised) = (t.raised, t.raised);
            aside = aside.child(
                div()
                    .id(("hypothese", i))
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(px(8.))
                    .when(chosen, |d| d.bg(raised).border_1().border_color(t.hairline))
                    .hover(move |d| d.bg(hover))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(14.)).text_color(t.text).child(s(&h["title"])))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(business::label(&business::STATES, &s(&h["state"]))))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_hypothesis(&id, cx))),
            );
        }
        aside = aside.child(
            div().flex().child(
                button("ajouter-hypothese", "Ajouter une hypothèse", ButtonKind::Primary, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.edit_business(Some(Operation::Hypothesis), None, w, cx))),
            ),
        );

        // Détail de l’hypothèse.
        let current = selected.as_ref().and_then(|id| hypotheses.iter().find(|h| h["id"] == id.as_str()));
        let mut detail = div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S4);
        match current {
            None => {
                detail = detail.child(
                    card("hypothese-vide", cx)
                        .child(title("Quelle idée veux-tu tester ?".into(), 18., cx))
                        .child(small("Note ce que tu penses et ce qui te permettrait de le vérifier.".into(), cx)),
                );
            }
            Some(h) => {
                let hid = s(&h["id"]);
                let edit = hid.clone();
                detail = detail.child(
                    card("hypothese-detail", cx)
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .justify_between()
                                .gap(space::S3)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(space::S1)
                                        .child(title(s(&h["title"]), 22., cx))
                                        .child(muted(business::label(&business::STATES, &s(&h["state"])).into(), cx)),
                                )
                                .child(
                                    button("modifier-hypothese", "Modifier l’hypothèse", ButtonKind::Ghost, cx)
                                        .on_click(cx.listener(move |this, _, w, cx| this.edit_business(Some(Operation::Hypothesis), Some(&edit), w, cx))),
                                ),
                        )
                        .child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Ce qui reste à prouver", cx)))
                        .child(div().text_size(px(14.)).text_color(t.text_secondary).child(s(&h["missing"]))),
                );

                // Éléments observés.
                let proofs: Vec<Value> = list(&book["proofs"]).into_iter().filter(|p| p["hypothesis"] == hid.as_str()).collect();
                let mut seen = card("elements", cx).child(
                    div().flex().items_center().justify_between().child(title("Éléments observés".into(), 18., cx)).child(
                        button("ajouter-element", "Ajouter un élément", ButtonKind::Secondary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.edit_business(Some(Operation::Proof), None, w, cx))),
                    ),
                );
                if proofs.is_empty() {
                    seen = seen.child(small("Ajoute un retour, un essai ou un engagement.".into(), cx));
                }
                for (i, p) in business::newest_first(&proofs).iter().enumerate() {
                    let id = s(&p["id"]);
                    let note = s(&p["note"]);
                    seen = seen.child(
                        div()
                            .pt(space::S3)
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .items_start()
                            .gap(space::S3)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    .gap(space::S1)
                                    .child(muted(format!("{} · {}", business::label(&business::KINDS, &s(&p["kind"])), s(&p["on"])), cx))
                                    .child(div().text_size(px(14.)).text_color(t.text).child(s(&p["detail"])))
                                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(s(&p["source"])))
                                    .when(!note.is_empty(), |d| {
                                        let target = note.clone();
                                        d.child(
                                            div()
                                                .id(("note-liee", i))
                                                .text_size(px(13.))
                                                .text_color(t.accent_ink)
                                                .cursor_pointer()
                                                .child(note.clone())
                                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&target, w, cx))),
                                        )
                                    }),
                            )
                            .child(
                                button(("modifier-element", i), "Modifier l’élément", ButtonKind::Ghost, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.edit_business(Some(Operation::Proof), Some(&id), w, cx))),
                            ),
                    );
                }

                // Essais.
                let trials: Vec<Value> = list(&book["trials"]).into_iter().filter(|x| x["hypothesis"] == hid.as_str()).collect();
                let mut tests = card("essais", cx).child(
                    div().flex().items_center().justify_between().child(title("Essais".into(), 18., cx)).child(
                        button("preparer-essai", "Préparer un essai", ButtonKind::Secondary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.edit_business(Some(Operation::Trial), None, w, cx))),
                    ),
                );
                if trials.is_empty() {
                    tests = tests.child(small("Choisis ce que tu vas mesurer et les seuils avant l’essai.".into(), cx));
                }
                for (i, x) in trials.iter().enumerate() {
                    let id = s(&x["id"]);
                    let obs = business::newest_first(&list(&x["observations"]));
                    let unit = s(&x["unit"]);
                    let signal = business::signal(x, obs.first());
                    let higher = x["direction"] == "higher";
                    let value = obs.first().map_or("En attente".to_owned(), |o| business::amount(o["value"].as_f64().unwrap_or(0.), &unit));
                    let tone = match signal {
                        "go" => t.positive,
                        "stop" => t.negative,
                        _ => t.text_secondary,
                    };
                    let (measure, change) = (id.clone(), id.clone());
                    let mut block = div()
                        .pt(space::S3)
                        .border_t_1()
                        .border_color(t.hairline)
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(space::S3)
                                .child(div().text_size(px(15.)).text_color(t.text).child(s(&x["title"])))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(space::S2)
                                        .child(div().size(px(8.)).rounded_full().bg(tone))
                                        .child(div().text_size(px(13.)).text_color(t.text_secondary).child(business::label(&business::SIGNALS, signal))),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_baseline()
                                .gap(space::S3)
                                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(s(&x["metric"])))
                                .child(div().font_family(font::MONO).text_size(px(20.)).text_color(t.text).child(value)),
                        )
                        .child(muted(
                            format!(
                                "Arrêt {} {}   Poursuite {} {}",
                                if higher { "≤" } else { "≥" },
                                business::amount(x["stop"].as_f64().unwrap_or(0.), &unit),
                                if higher { "≥" } else { "≤" },
                                business::amount(x["go"].as_f64().unwrap_or(0.), &unit),
                            ),
                            cx,
                        ));
                    if let Some(last) = obs.first() {
                        let comment = s(&last["comment"]);
                        block = block.child(small(if comment.is_empty() { s(&last["on"]) } else { format!("{} · {comment}", s(&last["on"])) }, cx));
                    }
                    if obs.len() > 1 {
                        let earlier = obs[1..]
                            .iter()
                            .map(|o| format!("{} : {}", s(&o["on"]), business::amount(o["value"].as_f64().unwrap_or(0.), &unit)))
                            .collect::<Vec<_>>()
                            .join("   ");
                        block = block.child(muted(format!("Mesures précédentes ({})   {earlier}", obs.len() - 1), cx));
                    }
                    block = block.child(
                        div()
                            .flex()
                            .gap(space::S2)
                            .child(
                                button(("noter-mesure", i), "Noter une mesure", ButtonKind::Secondary, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.edit_business(Some(Operation::Measure), Some(&measure), w, cx))),
                            )
                            .when(obs.is_empty(), |d| {
                                d.child(
                                    button(("modifier-essai", i), "Modifier l’essai", ButtonKind::Ghost, cx)
                                        .on_click(cx.listener(move |this, _, w, cx| this.edit_business(Some(Operation::Trial), Some(&change), w, cx))),
                                )
                            }),
                    );
                    tests = tests.child(block);
                }
                let wide = f32::from(window.viewport_size().width) >= 1280.;
                detail = detail.child(if wide {
                    div().flex().items_start().gap(space::S4).child(div().flex_1().min_w(px(0.)).child(seen)).child(div().flex_1().min_w(px(0.)).child(tests))
                } else {
                    div().flex().flex_col().gap(space::S4).child(seen).child(tests)
                });
            }
        }

        // Décisions du projet.
        let decisions = list(&book["decisions"]);
        let mut journal = card("decisions", cx).child(
            div().flex().items_center().justify_between().child(title("Décisions du projet".into(), 18., cx)).child(
                button("noter-decision", "Noter une décision", ButtonKind::Secondary, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.edit_business(Some(Operation::Decision), None, w, cx))),
            ),
        );
        if decisions.is_empty() {
            journal = journal.child(small("Garde la raison d’un changement et ce que tu vas essayer ensuite.".into(), cx));
        }
        for d in business::newest_first(&decisions) {
            let about = hypotheses.iter().find(|h| h["id"] == d["hypothesis"]).map_or("Projet entier".to_owned(), |h| s(&h["title"]));
            let next = s(&d["next"]);
            journal = journal.child(
                div()
                    .pt(space::S3)
                    .border_t_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(muted(format!("{} · {about}", s(&d["on"])), cx))
                    .child(div().text_size(px(15.)).text_color(t.text).child(s(&d["title"])))
                    .child(div().text_size(px(14.)).text_color(t.text_secondary).child(s(&d["reason"])))
                    .when(!next.is_empty(), |el| el.child(small(format!("Suite : {next}"), cx))),
            );
        }
        detail = detail.child(journal);
        page.child(div().flex().items_start().gap(space::S4).child(aside).child(detail)).into_any_element()
    }
}
