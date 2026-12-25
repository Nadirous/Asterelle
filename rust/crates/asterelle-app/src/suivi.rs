//! Travail scolaire autour d’un devoir : « S’entraîner sur le devoir » et « Construire et relire le
//! texte » (classe `qb` de la 0.8.2), « Cahier de suivi scolaire » (classe `g8`).

use asterelle_studios::homework as hw;
use asterelle_studios::school::{self, Input, Section};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, PathBuilder, StatefulInteractiveElement, Styled, Subscription,
    canvas, div, point, px,
};
use serde_json::{Value, json};

use crate::Shell;
use crate::devoirs::{add_button, card, date, prose, s, section};
use crate::forms::{Choice, Kind};

pub(crate) struct Journal {
    pub section: &'static str,
    pub search: Entity<TextEditor>,
    _changed: Subscription,
}

type Value4 = (String, String, String, bool);

fn choice(title: &str, options: Vec<(String, String)>, chosen: &str) -> Choice {
    let selected = options.iter().position(|o| o.0 == chosen).unwrap_or(0);
    Choice { title: title.into(), options, selected }
}

/// Titre, champs, listes et notes d’un formulaire.
pub(crate) type Parts = (String, Vec<Value4>, Vec<(String, Choice)>, Vec<String>);

/// Champs d’une fiche d’entraînement (`editor` de `qb`).
pub(crate) fn drill_form(work: &Value, kind: &str, id: &str, notes: &[(String, String)]) -> Option<Parts> {
    let p = hw::practice(work.get("practice").filter(|p| p.is_object()).unwrap_or(&json!({}))).ok()?;
    let empty = Value::Null;
    let e = p[kind].as_array().and_then(|a| a.iter().find(|e| e["id"] == id)).unwrap_or(&empty);
    let v = |k: &str, l: &str, from: &Value, long: bool| (k.to_owned(), l.to_owned(), s(from, k).to_owned(), long);
    let (mut choices, mut hints) = (vec![], vec![]);
    let (title, values) = match kind {
        "hints" => ("Indice", vec![v("title", "Titre", e, false), v("body", "Texte de l’indice", e, true)]),
        "reasons" => {
            ("Étape du raisonnement", vec![v("title", "Titre", e, false), v("rule", "Règle ou notion utilisée", e, false), v("body", "Justification du passage", e, true)])
        }
        "examples" => {
            let kinds = vec![("example".into(), "Exemple".into()), ("counter".into(), "Contre-exemple".into())];
            choices.push(("type".into(), choice("Type de cas", kinds, s(e, "type"))));
            ("Exemple ou contre-exemple", vec![v("title", "Titre", e, false), v("body", "Explication", e, true)])
        }
        "arguments" => {
            let source = s(e, "source");
            let mut list = vec![(String::new(), "Aucun document".to_owned())];
            list.extend(notes.iter().cloned());
            if !source.is_empty() && !list.iter().any(|n| n.0 == source) {
                list.push((source.to_owned(), source.rsplit('/').next().unwrap_or(source).trim_end_matches(".md").to_owned()));
            }
            choices.push(("source".into(), choice("Document qui appuie l’idée", list, source)));
            ("Partie du devoir", vec![v("title", "Idée principale", e, false), v("evidence", "Exemple ou preuve", e, true), v("draft", "Texte de cette partie", e, true)])
        }
        "rephrase" => {
            let r = &p["rephrase"];
            let points: Vec<&str> = r["points"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            hints.push("Le contrôle repère les mots-clés repris. Relis le cours pour vérifier le sens.".into());
            (
                "Reformuler le cours",
                vec![("points".into(), "Idées essentielles, une par ligne".into(), points.join("\n"), true), v("answer", "Ton explication avec tes mots", r, true)],
            )
        }
        "lab" => ("Fiche d’expérience", hw::LAB.iter().map(|(k, l)| v(k, l, &p["lab"], true)).collect()),
        "drafts" => ("Comparer deux formulations", vec![v("original", "Texte original", &p["drafts"], true), v("alternative", "Variante rédigée", &p["drafts"], true)]),
        _ => return None,
    };
    Some((title.into(), values, choices, hints))
}

/// Champs d’une fiche du cahier de suivi (`editor` de `g8`).
pub(crate) fn journal_form(sec: &Section, entry: Option<&Value>, today: &str) -> (String, Vec<Value4>, Vec<(String, Choice)>) {
    let (mut values, mut choices) = (vec![], vec![]);
    for f in sec.fields {
        let now = entry.map_or_else(|| if f.input == Input::Date { today.to_owned() } else { String::new() }, |e| school::text(e.get(f.key)));
        match f.input {
            Input::Options(o) => choices.push((f.key.to_owned(), choice(f.label, o.iter().map(|(k, l)| ((*k).into(), (*l).into())).collect(), &now))),
            i => values.push((f.key.to_owned(), if f.required { f.label.to_owned() } else { format!("{} (facultatif)", f.label) }, now, i == Input::Long)),
        }
    }
    (if entry.is_some() { "Modifier la fiche" } else { sec.action }.to_owned(), values, choices)
}

fn percent(n: f64) -> String {
    format!("{} %", n.to_string().replace('.', ","))
}

fn small(text: impl Into<gpui::SharedString>, t: &Theme) -> Div {
    div().text_size(px(13.)).text_color(t.text_secondary).child(text.into())
}

fn strong(text: impl Into<gpui::SharedString>, t: &Theme) -> Div {
    div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(text.into())
}

fn row(t: &Theme) -> Div {
    div().flex().items_start().gap(space::S3).py(space::S2).border_t_1().border_color(t.hairline)
}

/// Courbe d’une compétence : de 0 à 100 %, un point par devoir.
fn curve(points: Vec<f64>, t: &Theme) -> impl IntoElement {
    let (grid, ink, bg) = (t.hairline_strong, t.accent, t.card);
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let at = |i: usize, p: f64| {
                point(b.left() + px(8. + (w - 16.) * i as f32 / points.len().saturating_sub(1).max(1) as f32), b.top() + px(8. + (h - 16.) * (1. - p as f32 / 100.)))
            };
            for y in [0., 50., 100.] {
                let mut p = PathBuilder::stroke(px(1.));
                let left = at(0, y);
                p.move_to(point(b.left(), left.y));
                p.line_to(point(b.right(), left.y));
                if let Ok(p) = p.build() {
                    window.paint_path(p, grid);
                }
            }
            if points.len() > 1 {
                let mut p = PathBuilder::stroke(px(2.));
                for (i, v) in points.iter().enumerate() {
                    if i == 0 { p.move_to(at(i, *v)) } else { p.line_to(at(i, *v)) }
                }
                if let Ok(p) = p.build() {
                    window.paint_path(p, ink);
                }
            }
            for (i, v) in points.iter().enumerate() {
                let c = at(i, *v);
                for (r, color) in [(5., bg), (4., ink)] {
                    let box_ = gpui::Bounds::new(point(c.x - px(r), c.y - px(r)), gpui::size(px(2. * r), px(2. * r)));
                    window.paint_quad(gpui::fill(box_, color).corner_radii(px(r)));
                }
            }
        },
    )
    .w_full()
    .h(px(120.))
}

impl Shell {
    /// Notes du projet proposées comme preuve d’une idée.
    pub(crate) fn homework_sources(&self) -> Vec<(String, String)> {
        let Some(folder) = self.projets.homework.as_ref().and_then(|st| asterelle_studios::projects::Project::from_path(&st.project)).map(|p| p.folder) else {
            return vec![];
        };
        let prefix = format!("{folder}/");
        let mine = |p: &str| p.starts_with(&prefix) && !p.ends_with("/Devoirs.md");
        self.vault.notes().iter().filter(|n| mine(&n.path)).take(40).map(|n| (n.path.clone(), n.title.to_string())).collect()
    }

    /// Indices déjà révélés pour le devoir ouvert.
    fn hints_shown(&self, work: &str) -> usize {
        self.projets.homework.as_ref().and_then(|st| st.hints.get(work).copied()).unwrap_or(0)
    }

    pub fn reveal_homework_hint(&mut self, work: &str, more: bool, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.homework.as_mut() {
            if more {
                *st.hints.entry(work.to_owned()).or_default() += 1;
            } else {
                st.hints.remove(work);
            }
        }
        cx.notify();
    }

    pub fn open_school_journal(&mut self, cx: &mut Context<Self>) {
        let search = cx.new(|cx| TextEditor::new("", cx).single_line("Terme, matière, date…"));
        let changed = cx.subscribe(&search, |_, _, _: &Changed, cx| cx.notify());
        if let Some(st) = self.projets.homework.as_mut() {
            st.journal = Some(Journal { section: "glossary", search, _changed: changed });
        }
        cx.notify();
    }

    pub fn close_school_journal(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.homework.as_mut() {
            st.journal = None;
        }
        cx.notify();
    }

    pub fn set_school_section(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if let Some(j) = self.projets.homework.as_mut().and_then(|st| st.journal.as_mut()) {
            j.section = key;
            j.search.update(cx, |e, cx| e.set_text("", cx));
        }
        cx.notify();
    }

    pub fn set_school_search(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(j) = self.projets.homework.as_ref().and_then(|st| st.journal.as_ref()) {
            j.search.update(cx, |e, cx| e.set_text(text, cx));
        }
        cx.notify();
    }

    /// Fiches affichées du cahier de suivi.
    pub fn school_entries(&self, cx: &gpui::App) -> Vec<Value> {
        let Some(j) = self.projets.homework.as_ref().and_then(|st| st.journal.as_ref()) else { return vec![] };
        let book = self.homework_book().flatten().unwrap_or(Value::Null);
        school::shown(&school::clean(book.get("school")), j.section, j.search.read(cx).text())
    }

    pub fn ask_school(&mut self, id: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(key) = self.projets.homework.as_ref().and_then(|st| st.journal.as_ref()).map(|j| j.section) else { return };
        self.ask_homework("school", key, id, window, cx);
    }

    fn drill_edit(&self, kind: &'static str, i: usize, e: &Value, cx: &mut Context<Self>) -> AnyElement {
        let id = s(e, "id").to_owned();
        button(("modifier-entrainement", i), "Modifier", ButtonKind::Ghost, cx)
            .aria_label(format!("Modifier {}", s(e, "title")))
            .on_click(cx.listener(move |this, _, w, cx| this.ask_homework("practice", kind, &id, w, cx)))
            .into_any_element()
    }

    /// « S’entraîner sur le devoir ».
    pub(crate) fn practice_panel(&self, w: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let p = hw::practice(w.get("practice").filter(|p| p.is_object()).unwrap_or(&json!({}))).unwrap_or_default();
        let of = |k: &str| p[k].as_array().cloned().unwrap_or_default();
        let ask = |id: &'static str, label: &'static str, kind: &'static str, cx: &mut Context<Self>| {
            add_button(id, label, cx, move |this, win, cx| this.ask_homework("practice", kind, "", win, cx))
        };
        let work = s(w, "id").to_owned();
        let hints = of("hints");
        let shown = self.hints_shown(&work).min(hints.len());
        let mut list = div().flex().flex_col();
        for (i, e) in hints.iter().take(shown).enumerate() {
            let text = div().flex_1().min_w(px(0.)).child(strong(format!("{}. {}", i + 1, s(e, "title")), &t)).child(prose(s(e, "body"), &t));
            list = list.child(row(&t).child(text).child(self.drill_edit("hints", 100 + i, e, cx)));
        }
        let mut reveal = div().flex().items_center().gap(space::S2);
        if shown < hints.len() {
            let id = work.clone();
            let label = if shown > 0 { "Révéler l’indice suivant" } else { "Révéler le premier indice" };
            reveal = reveal.child(button("reveler-indice", label, ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| this.reveal_homework_hint(&id, true, cx))));
        }
        if shown > 0 {
            let id = work.clone();
            reveal = reveal.child(
                button("replier-indices", "Replier les indices", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.reveal_homework_hint(&id, false, cx))),
            );
        }
        if !hints.is_empty() {
            reveal = reveal.child(small(format!("{shown} sur {}", hints.len()), &t));
            list = list.child(reveal.pt(space::S2));
        }

        let mut reasons = div().flex().flex_col();
        for (i, e) in of("reasons").iter().enumerate() {
            let text =
                div().flex_1().min_w(px(0.)).child(strong(s(e, "title").to_owned(), &t)).child(small(format!("Règle · {}", s(e, "rule")), &t)).child(prose(s(e, "body"), &t));
            reasons = reasons.child(row(&t).child(text).child(self.drill_edit("reasons", 200 + i, e, cx)));
        }

        let points: Vec<String> = p["rephrase"]["points"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
        let answer = s(&p["rephrase"], "answer");
        let mut rephrase = div().flex().flex_col();
        if !answer.is_empty() {
            for r in hw::rephrase(&points, answer) {
                let (label, color) = if r.found { ("Idée repérée", t.positive) } else { ("Idée à préciser", t.accent_ink) };
                rephrase = rephrase.child(
                    row(&t)
                        .child(div().flex_1().min_w(px(0.)).child(strong(r.point, &t)))
                        .child(div().text_size(px(13.)).text_color(color).child(label))
                        .child(small(format!("{}/{} mots-clés", r.present, r.total), &t)),
                );
            }
        }

        let mut examples = div().flex().flex_col();
        for (i, e) in of("examples").iter().enumerate() {
            let kind = if s(e, "type") == "counter" { "Contre-exemple" } else { "Exemple" };
            let text = div().flex_1().min_w(px(0.)).child(strong(s(e, "title").to_owned(), &t)).child(small(kind, &t)).child(prose(s(e, "body"), &t));
            examples = examples.child(row(&t).child(text).child(self.drill_edit("examples", 300 + i, e, cx)));
        }

        let mut lab = div().flex().flex_col();
        for (k, label) in hw::LAB {
            let v = s(&p["lab"], k);
            if !v.is_empty() {
                lab = lab.child(row(&t).child(small(label, &t).w(px(200.)).flex_none()).child(prose(v, &t).flex_1().min_w(px(0.))));
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S5)
            .child(section("Aides progressives", list.into_any_element(), ask("ajouter-indice", "Préparer un indice", "hints", cx), &t))
            .child(section("Raisonnement", reasons.into_any_element(), ask("ajouter-raison", "Relier une étape à une règle", "reasons", cx), &t))
            .child(section("Reformulation", rephrase.into_any_element(), ask("reformuler", "Reformuler et comparer au cours", "rephrase", cx), &t))
            .child(section("Exemples et contre-exemples", examples.into_any_element(), ask("ajouter-exemple", "Ajouter un cas concret", "examples", cx), &t))
            .child(section("Fiche d’expérience", lab.into_any_element(), ask("experience", "Renseigner l’expérience", "lab", cx), &t))
            .into_any_element()
    }

    /// « Construire et relire le texte ».
    pub(crate) fn writing_panel(&self, w: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let p = hw::practice(w.get("practice").filter(|p| p.is_object()).unwrap_or(&json!({}))).unwrap_or_default();
        let parts = p["arguments"].as_array().cloned().unwrap_or_default();
        let counts: Vec<usize> = parts.iter().map(|e| hw::words(s(e, "draft")).len()).collect();
        let total: usize = counts.iter().sum();
        let mut plan = div().flex().flex_col();
        if total > 0 {
            plan = plan.child(small(format!("{total} mots dans le plan"), &t).pb(space::S2));
        }
        for (i, e) in parts.iter().enumerate() {
            let share = if total > 0 { (counts[i] as f64 * 100. / total as f64).round() } else { 0. };
            let mut text = div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S1).child(strong(format!("{}. {}", i + 1, s(e, "title")), &t));
            if !s(e, "evidence").is_empty() {
                text = text.child(prose(s(e, "evidence"), &t));
            }
            let source = s(e, "source").to_owned();
            if !source.is_empty() {
                let label = source.rsplit('/').next().unwrap_or(&source).trim_end_matches(".md").to_owned();
                text = text.child(
                    div().flex().child(
                        button(("preuve-devoir", i), label, ButtonKind::Ghost, cx)
                            .child(icon(Icon::File, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(move |this, _, w, cx| this.open_path(&source, w, cx))),
                    ),
                );
            }
            text = text
                .child(small(format!("{} mots · {share} % du plan", counts[i]), &t))
                .child(div().h(px(4.)).w_full().rounded(px(2.)).bg(t.hairline).child(div().h_full().rounded(px(2.)).bg(t.accent).w(gpui::relative(share as f32 / 100.))));
            plan = plan.child(row(&t).child(text).child(self.drill_edit("arguments", 400 + i, e, cx)));
        }
        let (original, alternative) = (s(&p["drafts"], "original"), s(&p["drafts"], "alternative"));
        let mut drafts = div().flex().flex_col().gap(space::S3);
        let mut pair = div().flex().gap(space::S4);
        for (label, text) in [("Texte original", original), ("Variante", alternative)] {
            if !text.is_empty() {
                pair = pair.child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .child(strong(label, &t))
                        .child(prose(text, &t))
                        .child(small(format!("{} mots", hw::words(text).len()), &t)),
                );
            }
        }
        if !original.is_empty() || !alternative.is_empty() {
            drafts = drafts.child(pair);
        }
        let repeated = hw::repeated(if alternative.is_empty() { original } else { alternative });
        if !repeated.is_empty() {
            let title = if alternative.is_empty() { "Termes répétés dans l’original" } else { "Termes répétés dans la variante" };
            let list = repeated.iter().map(|(w, n)| format!("{w} ({n})")).collect::<Vec<_>>().join(", ");
            drafts = drafts.child(div().child(strong(title, &t)).child(small(list, &t)));
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S5)
            .child(section(
                "Plan et preuves",
                plan.into_any_element(),
                add_button("ajouter-partie", "Ajouter une partie", cx, |this, win, cx| this.ask_homework("practice", "arguments", "", win, cx)),
                &t,
            ))
            .child(section(
                "Comparer deux formulations",
                drafts.into_any_element(),
                add_button("variante", "Préparer une variante de texte", cx, |this, win, cx| this.ask_homework("practice", "drafts", "", win, cx)),
                &t,
            ))
            .into_any_element()
    }

    /// Cahier de suivi, à la place de la liste des devoirs.
    pub(crate) fn render_school(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some((key, search)) = self.projets.homework.as_ref().and_then(|st| st.journal.as_ref()).map(|j| (j.section, j.search.clone())) else {
            return div().into_any_element();
        };
        let Some(sec) = school::section(key) else { return div().into_any_element() };
        let mut rail = card("suivi-rubriques", &t).w(px(240.)).flex_none().p(space::S3).gap(space::S1);
        for (i, s) in school::SECTIONS.iter().enumerate() {
            let on = s.key == key;
            rail = rail.child(
                div()
                    .id(("suivi-rubrique", i))
                    .role(gpui::Role::Tab)
                    .aria_label(s.label)
                    .aria_selected(on)
                    .tab_index(0)
                    .h(px(36.))
                    .px(space::S3)
                    .flex()
                    .items_center()
                    .rounded(radius::CONTROL)
                    .text_size(px(14.))
                    .text_color(if on { t.text } else { t.text_secondary })
                    .when(on, |d| d.bg(t.raised))
                    .hover(|d| d.bg(t.raised))
                    .cursor_pointer()
                    .child(s.label)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_school_section(s.key, cx))),
            );
        }
        let entries = self.school_entries(cx);
        let bar = div().flex().items_end().justify_between().gap(space::S3).child(div().w(px(320.)).child(field("Chercher dans cette rubrique", search, cx))).child(
            button("suivi-ajouter", sec.action, ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.ask_school("", w, cx))),
        );
        let mut content = card("suivi-fiches", &t).flex_1().min_w(px(0.)).child(div().font_family(font::DISPLAY).text_size(px(24.)).text_color(t.text).child(sec.title)).child(bar);
        if entries.is_empty() {
            content = content.child(div().text_size(px(14.)).text_color(t.text_muted).child(tr("Aucune fiche dans cette rubrique", cx)));
        }
        match key {
            "timeline" if !entries.is_empty() => {
                let mut line = div().flex().flex_col().gap(space::S3).pb(space::S2);
                for (e, at, width) in school::timeline(&entries) {
                    // Un événement d’une année garde un trait visible.
                    let at = at.min(99.) as f32 / 100.;
                    line = line.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(
                                div()
                                    .flex()
                                    .gap(space::S2)
                                    .child(div().font_family(font::MONO).text_size(px(13.)).text_color(t.text_secondary).child(school::span_label(&e)))
                                    .child(div().text_size(px(13.)).text_color(t.text).child(s(&e, "title").to_owned())),
                            )
                            .child(div().relative().h(px(8.)).w_full().rounded(px(4.)).bg(t.raised).child(
                                div().absolute().top_0().h_full().min_w(px(8.)).left(gpui::relative(at)).w(gpui::relative(width as f32 / 100.)).rounded(px(4.)).bg(t.accent),
                            )),
                    );
                }
                content = content.child(line);
            }
            "scores" => {
                let mut charts = div().flex().flex_wrap().gap(space::S5);
                for p in school::progress(&entries) {
                    let values: Vec<f64> = p.points.iter().map(|q| q.2).collect();
                    let last = values.last().copied().unwrap_or(0.);
                    let list = p.points.iter().map(|(day, title, v)| format!("{} · {title} · {}", date(day), percent(*v))).collect::<Vec<_>>();
                    charts = charts.child(
                        div()
                            .flex_1()
                            .min_w(px(280.))
                            .flex()
                            .flex_col()
                            .gap(space::S2)
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .child(strong(p.label.clone(), &t))
                                    .child(div().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(percent(last))),
                            )
                            .child(
                                div()
                                    .id(gpui::SharedString::from(format!("progression-{}", p.label)))
                                    .role(gpui::Role::Image)
                                    .aria_label(format!("Progression en {} : {}", p.label, list.join(", ")))
                                    .child(curve(values, &t)),
                            )
                            .children(list.into_iter().map(|l| small(l, &t))),
                    );
                }
                content = content.child(charts);
            }
            "sessions" if !entries.is_empty() => {
                let totals = school::worked(&entries);
                let most = totals.first().map_or(1, |w| w.minutes.max(1));
                let mut list = div().flex().flex_col().gap(space::S3);
                for (i, w) in totals.iter().enumerate() {
                    let [a, b, c] = w.efforts;
                    let plural = |n: usize, one: &str| format!("{n} {one}{}", if n > 1 { "s" } else { "" });
                    list = list.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .child(strong(w.subject.clone(), &t))
                                    .child(div().font_family(font::MONO).text_size(px(14.)).text_color(t.text).child(hw::duration(w.minutes))),
                            )
                            .child(
                                div()
                                    .h(px(8.))
                                    .w_full()
                                    .rounded(px(4.))
                                    .bg(t.raised)
                                    .child(div().h_full().rounded(px(4.)).bg(if i == 0 { t.accent } else { t.text_muted }).w(gpui::relative(w.minutes as f32 / most as f32))),
                            )
                            .child(small(format!("{}, {}, {}", plural(a, "facile"), plural(b, "moyenne"), plural(c, "difficile")), &t)),
                    );
                }
                content = content.child(list);
            }
            _ => {}
        }
        for (i, e) in entries.iter().enumerate() {
            let id = s(e, "id").to_owned();
            let title = school::entry_title(e, key);
            let mut body = div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S2).child(strong(title.clone(), &t));
            for f in sec.fields {
                let v = school::text(e.get(f.key));
                if f.key == "title" || v.is_empty() || (key == "concepts" && ["known", "expected"].contains(&f.key)) {
                    continue;
                }
                let v = match f.input {
                    Input::Date => date(&v),
                    Input::Options(o) => o.iter().find(|o| o.0 == v).map_or(v.clone(), |o| o.1.to_owned()),
                    Input::Number(..) if key == "timeline" => school::year_label(e[f.key].as_f64().unwrap_or(0.)),
                    Input::Number(..) => v.replace('.', ","),
                    _ => v,
                };
                body = body.child(div().flex().gap(space::S3).child(small(f.label, &t).w(px(160.)).flex_none()).child(prose(&v, &t).flex_1().min_w(px(0.))));
            }
            if key == "concepts" {
                for (name, known) in school::needs(e) {
                    let (state, color) = if known { ("Maîtrisé", t.positive) } else { ("À revoir", t.accent_ink) };
                    body = body.child(div().flex().gap(space::S3).child(div().w(px(160.)).flex_none().text_size(px(13.)).text_color(color).child(state)).child(small(name, &t)));
                }
            }
            content = content.child(
                row(&t).child(body).child(
                    button(("suivi-modifier", i), "Modifier", ButtonKind::Ghost, cx)
                        .aria_label(format!("Modifier {title}"))
                        .on_click(cx.listener(move |this, _, w, cx| this.ask_school(&id, w, cx))),
                ),
            );
        }
        div().flex().items_start().gap(space::S4).child(rail).child(content).into_any_element()
    }
}

/// Formulaire d’entraînement ou de suivi : entier, avec « Retirer » si la fiche existe.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sheet(op: &'static str, book: &Value, work: &str, kind: &str, id: &str, today: &str, parts: Parts) -> Kind {
    let (title, values, choices, notes) = parts;
    Kind::Homework {
        op,
        work: work.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
        title,
        values,
        choices,
        toggles: vec![],
        notes,
        confirm: "Enregistrer",
        removable: !id.is_empty(),
        book: Box::new(book.clone()),
        today: today.to_owned(),
    }
}
