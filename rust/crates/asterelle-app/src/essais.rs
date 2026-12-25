//! « Essais du jeu » d’un projet Jeu ou Roblox : le carnet `asterelle-game-tests` de la 0.8.2
//! (`Essais du jeu.md`) avec retours filtrés et synthèse des avis, scénarios, suivi des joueurs,
//! groupes et versions, durées et guide d’entretien, glossaire partagé.

use asterelle_studios::game_tests::{self as gt, Sheet};
use asterelle_studios::projects::{Project, Template};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription, Window,
    div, px, relative,
};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Onglets du carnet, dans l’ordre de la 0.8.2.
pub const TABS: [(&str, &str); 6] = [
    ("results", "Retours du jeu"),
    ("scenarios", "Scénarios"),
    ("activity", "Suivi des joueurs"),
    ("sessions", "Groupes et versions"),
    ("plan", "Durée et entretien"),
    ("vocab", "Glossaire partagé"),
];

pub(crate) struct EssaisState {
    pub project: String,
    pub tab: usize,
    /// Filtre « niveau ou mécanique » des retours.
    pub search: Entity<TextEditor>,
    /// Filtres des retours : type et groupe (vides : tous).
    pub kind: String,
    pub group: String,
    /// Une écriture du carnet est en cours.
    pub busy: bool,
    _changed: Subscription,
}

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn rows(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

/// Date et heure courtes comme `Intl.DateTimeFormat('fr', {dateStyle: 'short', timeStyle: 'short'})`.
fn when(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso).map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string()).unwrap_or_default()
}

/// Pourcentage français à une décimale au plus (« 33,3 % »).
pub fn percent(ratio: f64) -> String {
    let v = (ratio * 1000.).round() / 10.;
    let text = if v.fract() == 0. { format!("{v:.0}") } else { format!("{v:.1}").replace('.', ",") };
    format!("{text}\u{202f}%")
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

impl Shell {
    pub fn open_essais(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| TextEditor::new("", cx).single_line("Niveau ou mécanique"));
        let changed = cx.subscribe(&search, |_, _, _: &Changed, cx| cx.notify());
        self.projets.open = Some(project.to_owned());
        self.projets.essais =
            Some(EssaisState { project: project.to_owned(), tab: 0, search, kind: String::new(), group: String::new(), busy: false, _changed: changed });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_essais(&mut self, cx: &mut Context<Self>) {
        self.projets.essais = None;
        cx.notify();
    }

    pub fn set_essais_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.essais.as_mut() {
            st.tab = tab.min(TABS.len() - 1);
        }
        cx.notify();
    }

    /// Filtres des retours : texte cherché, type et groupe (vides : tous).
    pub fn set_essais_filter(&mut self, search: Option<&str>, kind: Option<&str>, group: Option<&str>, cx: &mut Context<Self>) {
        let Some(st) = self.projets.essais.as_mut() else { return };
        if let Some(k) = kind {
            st.kind = k.to_owned();
        }
        if let Some(g) = group {
            st.group = g.to_owned();
        }
        if let Some(text) = search {
            let editor = st.search.clone();
            editor.update(cx, |e, cx| e.set_text(text, cx));
        }
        cx.notify();
    }

    /// Chemin, texte de la note (vide si absente), carnet lu, projet.
    pub fn essais_book(&self) -> Option<(String, String, Result<Value, &'static str>, Project)> {
        let st = self.projets.essais.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = gt::book_path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.clone()).unwrap_or_default();
        let book = gt::read(&text, &gt::now_iso());
        Some((path, text, book, project))
    }

    fn essais_problem(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.to_owned().into(), problem: true });
        cx.notify();
    }

    /// Ouvre la fiche d’un type (neuve si `id` est vide) ; `sheet` vide : questions d’entretien.
    pub fn edit_game_test(&mut self, sheet: Option<Sheet>, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, book, project)) = self.essais_book() else { return };
        let book = match book {
            Ok(b) => b,
            Err(e) => return self.essais_problem(e, cx),
        };
        let roblox = project.template == Template::Roblox;
        let row = match (sheet, id) {
            (Some(sheet), Some(id)) => match rows(&book[sheet.key()]).into_iter().find(|r| r["id"] == id) {
                Some(r) => r,
                None => return,
            },
            _ => Value::Null,
        };
        let v = |k: &str| s(&row[k]);
        let pick = |list: &[(&str, &str)], key: &str, default: usize| list.iter().position(|(k, _)| *k == key).unwrap_or(default);
        let options = |list: &[(&str, &str)]| list.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect::<Vec<_>>();
        let choice = |title: &str, options: Vec<(String, String)>, selected: usize| Choice { title: title.to_owned(), options, selected };
        let mut choices: Vec<(&'static str, Choice)> = Vec::new();
        let values: Vec<(&'static str, String)> = match sheet {
            None => {
                let text = book["interview"].as_str().filter(|t| !t.is_empty()).unwrap_or(gt::INTERVIEW).to_owned();
                vec![("interview", text)]
            }
            Some(Sheet::Report) => {
                let groups: Vec<(String, String)> =
                    std::iter::once((String::new(), "Aucun".to_owned())).chain(rows(&book["groups"]).iter().map(|g| (s(&g["id"]), s(&g["name"])))).collect();
                let at = groups.iter().position(|(k, _)| *k == v("group")).unwrap_or(0);
                choices.push(("type", choice("Type de retour", options(&gt::REPORT_TYPES), pick(&gt::REPORT_TYPES, &v("type"), 1))));
                choices.push(("group", choice("Groupe lié", groups, at)));
                let tags = row["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
                vec![
                    ("version", v("version")),
                    ("scene", v("scene")),
                    ("moment", v("moment")),
                    ("player", v("player")),
                    ("minute", v("minute")),
                    ("body", v("body")),
                    ("steps", v("steps")),
                    ("expected", v("expected")),
                    ("tags", tags),
                ]
            }
            Some(Sheet::Group) if row.is_null() => {
                let code = match gt::group_code(&book, || {
                    let mut b = [0u8; 8];
                    let _ = getrandom::fill(&mut b);
                    b
                }) {
                    Ok(c) => c,
                    Err(e) => return self.essais_problem(e, cx),
                };
                vec![("name", String::new()), ("version", String::new()), ("code", code), ("used", String::new()), ("notes", String::new())]
            }
            Some(Sheet::Group) => vec![("name", v("name")), ("used", v("used")), ("notes", v("notes"))],
            Some(Sheet::Term) => {
                let aliases = row["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
                vec![("title", v("title")), ("aliases", aliases), ("definition", v("definition"))]
            }
            Some(Sheet::Plan) => {
                let n = |k: &str| if row.is_null() { "0".to_owned() } else { v(k) };
                vec![("scene", v("scene")), ("discover", n("discover")), ("practice", n("practice")), ("finish", n("finish")), ("notes", v("notes"))]
            }
            Some(Sheet::Scenario) => {
                choices.push(("result", choice("État du test", options(&gt::RESULTS), pick(&gt::RESULTS, &v("result"), 0))));
                let steps = row["steps"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n");
                let mut values = vec![
                    ("name", v("name")),
                    ("place", v("place")),
                    ("version", v("version")),
                    ("steps", steps),
                    ("expected", v("expected")),
                    ("observed", v("observed")),
                ];
                if roblox {
                    let replay = &row["replay"];
                    choices.push(("platform", choice("Mode de test", options(&gt::PLATFORMS), pick(&gt::PLATFORMS, &s(&replay["platform"]), 0))));
                    let players = if replay.is_null() { "1".to_owned() } else { s(&replay["players"]) };
                    values.push(("studio", gt::studio_text(&row["studio"])));
                    values.push(("players", players));
                    values.push(("commands", gt::replay_text(replay)));
                }
                values
            }
            Some(Sheet::Activity) => {
                let date = if row.is_null() { chrono::Local::now().format("%Y-%m-%d").to_string() } else { v("date") };
                vec![
                    ("scene", v("scene")),
                    ("version", v("version")),
                    ("date", date),
                    ("started", v("started")),
                    ("continued", v("continued")),
                    ("source", v("source")),
                ]
            }
        };
        let id = id.map(str::to_owned);
        self.open_form(Kind::GameTest { sheet, id, values, choices, book: Box::new(book) }, window, cx);
    }

    /// Range une fiche vérifiée dans le carnet relu, puis l’écrit sans écraser une version plus récente.
    pub(crate) fn save_game_test(&mut self, sheet: Option<Sheet>, fields: gt::Fields, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.essais.as_ref().is_none_or(|st| st.busy) {
            return self.essais_problem("Attends l’enregistrement du carnet.", cx);
        }
        let Some((path, text, book, _)) = self.essais_book() else { return };
        let next = book.and_then(|book| match sheet {
            Some(sheet) => gt::save(&book, sheet, &fields, &gt::now_iso(), asterelle_studios::levels::fresh_id),
            None => gt::save_interview(&book, fields.get("interview").and_then(Value::as_str).unwrap_or("")),
        });
        let next = match next {
            Ok(n) => n,
            Err(e) => return self.essais_problem(e, cx),
        };
        let base = if text.is_empty() { "# Essais du jeu\n".to_owned() } else { text };
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(st) = self.projets.essais.as_mut() {
            st.busy = true;
        }
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(st) = this.projets.essais.as_mut() {
                st.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: gt::write(&base, &next), expected }, None, "Carnet de test enregistré", Some(release), window, cx);
    }

    /// Texte exporté du guide d’entretien.
    pub fn interview_export(&self) -> Option<String> {
        let (_, _, book, project) = self.essais_book()?;
        let book = book.ok()?;
        let questions = book["interview"].as_str().filter(|t| !t.is_empty())?;
        Some(format!("# Questions pour les testeurs · {}\n\n{questions}\n", project.title))
    }

    fn export_interview(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.interview_export() else { return };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some("Guide d’entretien joueur.md"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Questions exportées.".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Depuis les scénarios d’un projet Roblox : revient à l’atelier ouvert, sinon l’ouvre.
    fn essais_to_studio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projets.essais.as_ref().map(|st| st.project.clone()) else { return };
        self.projets.essais = None;
        if self.projets.studio.is_none() {
            self.open_studio(&project, window, cx);
        }
        cx.notify();
    }

    pub(crate) fn render_essais(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.essais.as_ref() else { return div().into_any_element() };
        let (tab, kind_filter, group_filter, search) = (st.tab, st.kind.clone(), st.group.clone(), st.search.clone());
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_essais(cx)));
        let page = div().id("essais").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some((path, _, book, project)) = self.essais_book() else { return page.child(div().flex().child(back)).into_any_element() };
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Essais du jeu", cx));
        let book = match book {
            Ok(b) => b,
            Err(e) => {
                return page
                    .child(div().flex().child(back))
                    .child(title)
                    .child(div().text_size(px(15.)).text_color(t.negative).child(e))
                    .child(
                        div().flex().child(
                            button("ouvrir-essais", "Ouvrir la note", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
        };
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S3)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)))
            .child(
                button("noter-retour", "Noter un retour", ButtonKind::Primary, cx)
                    .child(icon(Icon::Plus, 16., t.on_accent))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, w, cx| this.edit_game_test(Some(Sheet::Report), None, w, cx))),
            );
        let mut nav = div().id("onglets-essais").flex().flex_wrap().gap(space::S2).aria_label(tr("Carnet des essais", cx));
        for (i, (_, label)) in TABS.iter().enumerate() {
            let kind = if i == tab { ButtonKind::Secondary } else { ButtonKind::Ghost };
            nav = nav.child(
                button(("onglet-essais", i), *label, kind, cx).aria_selected(i == tab).on_click(cx.listener(move |this, _, _, cx| this.set_essais_tab(i, cx))),
            );
        }
        let content = match TABS[tab].0 {
            "results" => self.essais_results(&book, &search, &kind_filter, &group_filter, cx),
            "scenarios" => self.essais_scenarios(&book, project.template == Template::Roblox, cx),
            "activity" => self.essais_activity(&book, cx),
            "sessions" => self.essais_groups(&book, cx),
            "plan" => self.essais_plans(&book, cx),
            _ => self.essais_terms(&book, cx),
        };
        page.child(div().flex().child(back)).child(header).child(nav).child(content).into_any_element()
    }
}

/// Carte d’une section du carnet.
fn card(id: impl Into<gpui::ElementId>, heading: &str, cx: &Context<Shell>) -> gpui::Stateful<Div> {
    let t = cx.theme();
    div()
        .id(id)
        .p(space::S5)
        .rounded(radius::CARD)
        .bg(t.card)
        .border_1()
        .border_color(t.hairline)
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(div().text_size(px(18.)).text_color(t.text).child(heading.to_owned()))
}

fn small(text: impl Into<String>, cx: &Context<Shell>) -> Div {
    div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(text.into())
}

fn body(text: impl Into<String>, cx: &Context<Shell>) -> Div {
    div().text_size(px(14.)).text_color(cx.theme().text).child(text.into())
}

/// Ligne d’une liste : contenu à gauche, bouton « Modifier » à droite.
fn row(content: Div, edit: impl IntoElement, cx: &Context<Shell>) -> Div {
    div()
        .pt(space::S3)
        .border_t_1()
        .border_color(cx.theme().hairline)
        .flex()
        .items_start()
        .gap(space::S3)
        .child(content.flex_1().min_w(px(0.)).flex().flex_col().gap(space::S1))
        .child(edit)
}

impl Shell {
    fn edit_button(&self, id: (&'static str, usize), label: &str, sheet: Sheet, row_id: String, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        button(id, label.to_owned(), ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.edit_game_test(Some(sheet), Some(&row_id), w, cx)))
    }

    fn add_button(&self, id: &'static str, label: &str, sheet: Sheet, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        div().flex().child(
            button(id, label.to_owned(), ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(move |this, _, w, cx| this.edit_game_test(Some(sheet), None, w, cx))),
        )
    }

    fn essais_results(&mut self, book: &Value, search: &Entity<TextEditor>, kind: &str, group: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let groups = rows(&book["groups"]);
        let chips = |prefix: &'static str, list: Vec<(String, String)>, current: &str, is_kind: bool, cx: &mut Context<Self>| {
            let mut line = div().flex().flex_wrap().gap(space::S2);
            for (i, (key, label)) in list.into_iter().enumerate() {
                let chosen = key == current;
                let kind = if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost };
                line = line.child(button((prefix, i), label, kind, cx).aria_selected(chosen).on_click(cx.listener(move |this, _, _, cx| {
                    if is_kind {
                        this.set_essais_filter(None, Some(&key), None, cx);
                    } else {
                        this.set_essais_filter(None, None, Some(&key), cx);
                    }
                })));
            }
            line
        };
        let types =
            std::iter::once((String::new(), "Tous".to_owned())).chain(gt::REPORT_TYPES.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned()))).collect();
        let group_list = std::iter::once((String::new(), "Tous".to_owned())).chain(groups.iter().map(|g| (s(&g["id"]), s(&g["name"])))).collect();
        let label = |text: &str| div().text_size(px(13.)).text_color(t.text_secondary).child(text.to_owned());
        let filters = div()
            .id("filtres-retours")
            .p(space::S5)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(label("Filtrer par niveau ou mécanique"))
            .child(div().px(space::S3).py(space::S2).rounded(px(8.)).bg(t.raised).border_1().border_color(t.hairline).child(search.clone()))
            .child(label("Type de retour"))
            .child(chips("filtre-type", types, kind, true, cx))
            .child(label("Groupe"))
            .child(chips("filtre-groupe", group_list, group, false, cx));

        let needle = search.read(cx).text().to_owned();
        let shown = gt::filter_reports(book, &needle, kind, group);
        let themes = gt::feedback_themes(book, &shown);
        let mut list = card("retours", "Observations et retours", cx);
        if shown.is_empty() {
            list = list.child(small("Aucune observation pour ce filtre.", cx));
        }
        for (i, r) in shown.iter().enumerate() {
            let linked = groups.iter().find(|g| g["id"] == r["group"]);
            let version = Some(s(&r["version"])).filter(|v| !v.is_empty()).or_else(|| linked.map(|g| gt::actual_version(g, &groups))).unwrap_or_default();
            let line: Vec<String> = [
                s(&r["scene"]),
                s(&r["moment"]),
                s(&r["minute"]),
                version,
                linked.map(|g| s(&g["name"])).unwrap_or_default(),
                s(&r["player"]),
                when(&s(&r["when"])),
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
            let tags = r["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            let (steps, expected) = (s(&r["steps"]), s(&r["expected"]));
            let content = div()
                .child(body(gt::label(&gt::REPORT_TYPES, &s(&r["type"])), cx).font_weight(gpui::FontWeight::MEDIUM))
                .child(div().text_size(px(12.)).text_color(t.text_muted).child(line.join(" · ")))
                .child(body(s(&r["body"]), cx))
                .when(!steps.is_empty(), |d| {
                    d.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Étapes et résultat attendu", cx)))
                        .child(small(steps.clone(), cx))
                        .child(small(expected.clone(), cx))
                })
                .when(!tags.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(t.text_muted).child(tags.clone())));
            let edit = self.edit_button(("modifier-retour", i), "Modifier le retour", Sheet::Report, s(&r["id"]), cx);
            list = list.child(row(content, edit, cx));
        }
        let mut out = div().flex().flex_col().gap(space::S4).child(filters).child(list);
        if !themes.is_empty() {
            let mut synth = card("synthese", "Synthèse des avis", cx);
            for theme in &themes {
                synth = synth.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .justify_between()
                        .gap(space::S3)
                        .child(body(theme.title.clone(), cx))
                        .child(small(format!("{} · {}", plural(theme.players, "testeur"), theme.scenes.join(", ")), cx)),
                );
            }
            out = out.child(synth);
        }
        out.into_any_element()
    }

    fn essais_scenarios(&mut self, book: &Value, roblox: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut actions = div().flex().flex_wrap().gap(space::S2).child(self.add_button("nouveau-scenario", "Nouveau scénario", Sheet::Scenario, cx));
        if roblox {
            actions = actions.child(
                button("ouvrir-atelier-roblox", "Ouvrir l’atelier Roblox", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.essais_to_studio(w, cx))),
            );
        }
        let mut out =
            card("scenarios", "Scénarios de test", cx).child(small("Suis les étapes pendant ta partie, puis note le résultat obtenu.", cx)).child(actions);
        let list = rows(&book["scenarios"]);
        if list.is_empty() {
            out = out.child(small("Aucun scénario pour ce projet.", cx));
        }
        for (i, sc) in list.iter().enumerate() {
            let line: Vec<String> =
                [s(&sc["place"]), s(&sc["version"]), gt::label(&gt::RESULTS, &s(&sc["result"])).to_owned()].into_iter().filter(|x| !x.is_empty()).collect();
            let failed = sc["result"] == "failed";
            let mut steps = div().flex().flex_col().gap(px(2.));
            for (n, step) in sc["steps"].as_array().into_iter().flatten().filter_map(Value::as_str).enumerate() {
                steps = steps.child(
                    div()
                        .flex()
                        .gap(space::S2)
                        .child(div().w(px(20.)).flex_none().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(format!("{}.", n + 1)))
                        .child(small(step.to_owned(), cx)),
                );
            }
            let observed = s(&sc["observed"]);
            let checks = sc["studio"].as_array().map_or(0, Vec::len);
            let replay = &sc["replay"];
            let content = div()
                .child(body(s(&sc["name"]), cx).font_weight(gpui::FontWeight::MEDIUM))
                .child(div().text_size(px(12.)).text_color(if failed { t.negative } else { t.text_muted }).child(line.join(" · ")))
                .child(steps)
                .child(small(format!("Résultat attendu · {}", s(&sc["expected"])), cx))
                .when(!observed.is_empty(), |d| d.child(small(format!("Résultat observé · {observed}"), cx)))
                .when(checks > 0, |d| {
                    d.child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("{} dans Studio", plural(checks, "vérification"))))
                })
                .when(!replay.is_null(), |d| {
                    let commands = replay["commands"].as_array().map_or(0, Vec::len);
                    let players = replay["players"].as_u64().unwrap_or(1) as usize;
                    d.child(div().text_size(px(12.)).text_color(t.text_muted).child(format!(
                        "{} joueur · {} · {}",
                        plural(commands, "commande"),
                        plural(players, "joueur"),
                        gt::label(&gt::PLATFORMS, &s(&replay["platform"]))
                    )))
                });
            let edit = self.edit_button(("modifier-scenario", i), "Modifier le scénario", Sheet::Scenario, s(&sc["id"]), cx);
            out = out.child(row(content, edit, cx));
        }
        out.into_any_element()
    }

    fn essais_activity(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut out = card("suivi", "Suivi des joueurs", cx)
            .child(small("Reporte les chiffres disponibles pour une étape du jeu, par exemple depuis Roblox Analytics.", cx))
            .child(self.add_button("ajouter-mesure", "Ajouter une mesure", Sheet::Activity, cx));
        let list = gt::sorted_activity(book);
        if list.is_empty() {
            out = out.child(small("Aucune mesure enregistrée.", cx));
        }
        for (i, m) in list.iter().enumerate() {
            let (started, continued) = (m["started"].as_i64().unwrap_or(1).max(1), m["continued"].as_i64().unwrap_or(0));
            let left = started - continued;
            let feedback = gt::activity_feedback(m, book);
            let source = s(&m["source"]);
            let meta_line = if source.is_empty() {
                format!("{} · {}", s(&m["version"]), s(&m["date"]))
            } else {
                format!("{} · {} · {source}", s(&m["version"]), s(&m["date"]))
            };
            let bar = div()
                .id(("barre-suivi", i))
                .h(px(6.))
                .w_full()
                .rounded_full()
                .bg(t.raised)
                .aria_label(tr("Joueurs qui ont continué", cx))
                .child(div().h_full().rounded_full().bg(t.accent).w(relative(continued as f32 / started as f32)));
            let mut related = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(13.)).text_color(t.text_muted).child(format!("Retours de cette version ({})", feedback.len())));
            if feedback.is_empty() {
                related = related.child(small("Aucun retour associé à cette étape et à cette version.", cx));
            }
            for r in &feedback {
                related = related.child(small(format!("{} · {}", gt::label(&gt::REPORT_TYPES, &s(&r["type"])), s(&r["body"])), cx));
            }
            let content = div()
                .child(body(s(&m["scene"]), cx).font_weight(gpui::FontWeight::MEDIUM))
                .child(div().text_size(px(12.)).text_color(t.text_muted).child(meta_line))
                .child(body(format!("{left} sur {started} ont quitté l’étape · {}", percent(left as f64 / started as f64)), cx))
                .child(bar)
                .child(related);
            let edit = self.edit_button(("modifier-mesure", i), "Modifier la mesure", Sheet::Activity, s(&m["id"]), cx);
            out = out.child(row(content, edit, cx));
        }
        out.into_any_element()
    }

    fn essais_groups(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let groups = rows(&book["groups"]);
        let mut out = card("groupes", "Groupes de test", cx).child(self.add_button("ajouter-groupe", "Ajouter un groupe", Sheet::Group, cx));
        if groups.is_empty() {
            out = out.child(small("Aucun groupe enregistré.", cx));
        }
        for (i, g) in groups.iter().enumerate() {
            let (used, code, notes) = (s(&g["used"]), s(&g["code"]), s(&g["notes"]));
            let actual = gt::actual_version(g, &groups);
            let state = if used.is_empty() {
                "Code utilisé à relever pendant le test".to_owned()
            } else {
                format!("Code relevé {used} · {}", if actual.is_empty() { "Version inconnue".to_owned() } else { actual })
            };
            let content = div()
                .child(body(s(&g["name"]), cx).font_weight(gpui::FontWeight::MEDIUM))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(space::S2)
                        .child(small(s(&g["version"]), cx))
                        .child(div().font_family(font::MONO).text_size(px(13.)).text_color(t.text).child(code.clone())),
                )
                .child(div().text_size(px(12.)).text_color(t.text_muted).child(state))
                .when(!used.is_empty() && used != code, |d| {
                    d.child(div().text_size(px(13.)).text_color(t.negative).child(tr("Le code relevé diffère du code attribué", cx)))
                })
                .when(!notes.is_empty(), |d| d.child(small(notes.clone(), cx)));
            let edit = self.edit_button(("modifier-groupe", i), "Modifier le groupe", Sheet::Group, s(&g["id"]), cx);
            out = out.child(row(content, edit, cx));
        }
        out.into_any_element()
    }

    fn essais_plans(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let plans = rows(&book["plans"]);
        let minutes = |p: &Value, k: &str| p[k].as_i64().unwrap_or(0);
        let total: i64 = plans.iter().map(|p| minutes(p, "discover") + minutes(p, "practice") + minutes(p, "finish")).sum();
        let mut durations = card("durees", "Durée prévue par niveau", cx).child(self.add_button("planifier-niveau", "Planifier un niveau", Sheet::Plan, cx));
        if !plans.is_empty() {
            durations = durations.child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(space::S2)
                    .child(small("Durée totale prévue", cx))
                    .child(div().font_family(font::MONO).text_size(px(18.)).text_color(t.text).child(format!("{total} min"))),
            );
        }
        for (i, p) in plans.iter().enumerate() {
            let notes = s(&p["notes"]);
            let content = div()
                .child(body(s(&p["scene"]), cx).font_weight(gpui::FontWeight::MEDIUM))
                .child(small(
                    format!("Découverte {} min · Maîtrise {} min · Résolution {} min", minutes(p, "discover"), minutes(p, "practice"), minutes(p, "finish")),
                    cx,
                ))
                .when(!notes.is_empty(), |d| d.child(small(notes.clone(), cx)));
            let edit = self.edit_button(("modifier-duree", i), "Modifier les durées", Sheet::Plan, s(&p["id"]), cx);
            durations = durations.child(row(content, edit, cx));
        }
        let interview = s(&book["interview"]);
        let mut guide = card("entretien", "Guide d’entretien joueur", cx);
        let mut line = div().flex().flex_wrap().gap(space::S2).child(
            button("preparer-questions", "Préparer les questions", ButtonKind::Secondary, cx)
                .child(icon(Icon::BookOpen, 16., t.text_secondary))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.edit_game_test(None, None, w, cx))),
        );
        if !interview.is_empty() {
            line = line.child(
                button("exporter-questions", "Exporter les questions", ButtonKind::Ghost, cx)
                    .child(icon(Icon::Download, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.export_interview(cx))),
            );
        }
        guide = guide.child(line);
        guide = if interview.is_empty() {
            guide.child(small("Prépare les questions à poser après la partie.", cx))
        } else {
            guide.child(asterelle_ui::markdown::render("questions-entretien", &interview, None, cx))
        };
        div().flex().flex_col().gap(space::S4).child(durations).child(guide).into_any_element()
    }

    fn essais_terms(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let terms = rows(&book["terms"]);
        let mut out = card("glossaire", "Termes communs", cx).child(self.add_button("ajouter-terme", "Ajouter un terme", Sheet::Term, cx));
        if terms.is_empty() {
            out = out.child(small("Ajoute des termes communs pour rapprocher les mots des testeurs dans la synthèse.", cx));
        }
        for (i, term) in terms.iter().enumerate() {
            let aliases = term["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            let content = div()
                .child(body(s(&term["title"]), cx).font_weight(gpui::FontWeight::MEDIUM))
                .child(small(s(&term["definition"]), cx))
                .when(!aliases.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("Variantes · {aliases}"))));
            let edit = self.edit_button(("modifier-terme", i), "Modifier le terme", Sheet::Term, s(&term["id"]), cx);
            out = out.child(row(content, edit, cx));
        }
        out.into_any_element()
    }
}
