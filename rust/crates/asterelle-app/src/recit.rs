//! Carnet « Récit du jeu » de la 0.8.2 : scènes et choix, essai du récit, personnages et
//! vocabulaire, indices, chronologie, export des répliques pour le doublage.

use asterelle_studios::game_story as gs;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use serde_json::{Value, json};

use crate::carnets::{Carnet, sheet, small};
use crate::forms::{Choice, Kind};
use crate::{Notice, Shell};

/// Champs saisis et listes de choix d’un formulaire.
type Sheet = (Vec<(&'static str, String)>, Vec<(&'static str, Choice)>);

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn rows<'a>(book: &'a Value, k: &str) -> &'a [Value] {
    book[k].as_array().map_or(&[], Vec::as_slice)
}

/// Liste de choix d’un formulaire ; la valeur absente retombe sur la première option.
fn pick(title: &str, options: Vec<(String, String)>, current: &str) -> Choice {
    let selected = options.iter().position(|(k, _)| k == current).unwrap_or(0);
    Choice { title: title.to_owned(), options, selected }
}

/// Nom d’une scène, ou « Scène introuvable ».
fn scene_name(book: &Value, id: &str) -> String {
    rows(book, "scenes").iter().find(|x| s(x, "id") == id).map_or("Scène introuvable", |x| s(x, "title")).to_owned()
}

fn label(kind: &str, key: &str) -> &'static str {
    gs::fields(kind).iter().find(|f| f.key == key).map_or("", |f| f.label)
}

fn sid(prefix: &str, id: &str) -> SharedString {
    SharedString::from(format!("{prefix}-{id}"))
}

impl Shell {
    /// Ouvre une fiche du récit ; `scene` : scène qui contient un choix.
    pub fn edit_story(&mut self, kind: &'static str, scene: Option<&str>, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((carnet, _, _, book, _)) = self.carnet_book() else { return };
        let book = match book {
            Ok(b) => b,
            Err(e) => return self.story_problem(e, cx),
        };
        let scenes = rows(&book, "scenes");
        let parent = scenes.iter().find(|x| Some(s(x, "id")) == scene);
        if kind == "choices" && parent.is_none() {
            return self.story_problem("Choisis la scène qui contient le dialogue.", cx);
        }
        if matches!(kind, "clues" | "events") && scenes.is_empty() {
            return self.story_problem("Ajoute au moins une scène dans Dialogues.", cx);
        }
        let list = match parent {
            Some(p) if kind == "choices" => rows(p, "choices"),
            _ => rows(&book, kind),
        };
        let row = id.and_then(|id| list.iter().find(|r| s(r, "id") == id)).cloned().unwrap_or_else(|| json!({}));
        let v = |k: &str| asterelle_studios::carnet::shown(&row[k]);
        let or = |k: &str, d: &str| if row.get(k).is_some_and(|x| !x.is_null()) { v(k) } else { d.to_owned() };
        let names: Vec<(String, String)> = scenes.iter().map(|x| (s(x, "id").to_owned(), s(x, "title").to_owned())).collect();
        let own = s(&row, "id").to_owned();
        let (values, choices): Sheet = match kind {
            "scenes" => {
                let mut people = vec![(String::new(), "Narration".to_owned())];
                people.extend(rows(&book, "characters").iter().map(|c| (s(c, "id").to_owned(), s(c, "name").to_owned())));
                let ending = if row["ending"] == true { "yes" } else { "" };
                (
                    vec![("title", v("title")), ("chapter", or("chapter", "1")), ("line", v("line")), ("context", v("context")), ("pause", or("pause", "0"))],
                    vec![
                        ("speaker", pick(label(kind, "speaker"), people, s(&row, "speaker"))),
                        ("ending", pick(label(kind, "ending"), vec![(String::new(), "Non".into()), ("yes".into(), "Oui".into())], ending)),
                    ],
                )
            }
            "choices" => {
                let mut prior = vec![(String::new(), "Aucun".to_owned())];
                for sc in scenes {
                    for c in rows(sc, "choices").iter().filter(|c| s(c, "id") != own) {
                        prior.push((s(c, "id").to_owned(), format!("{} · {}", s(sc, "title"), s(c, "label"))));
                    }
                }
                (
                    vec![("label", v("label")), ("item", v("item")), ("gives", v("gives")), ("objective", v("objective"))],
                    vec![("target", pick(label(kind, "target"), names, s(&row, "target"))), ("prior", pick(label(kind, "prior"), prior, s(&row, "prior")))],
                )
            }
            "characters" => (vec![("name", v("name")), ("role", v("role")), ("arc", v("arc")), ("voice", v("voice"))], Vec::new()),
            "terms" => {
                let aliases = row["aliases"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                (vec![("title", v("title")), ("meaning", v("meaning")), ("aliases", aliases)], Vec::new())
            }
            "clues" => (
                vec![("title", v("title")), ("notes", v("notes"))],
                ["found", "reveal", "solved"].into_iter().map(|k| (k, pick(label(kind, k), names.clone(), s(&row, k)))).collect(),
            ),
            "events" => {
                let mut after = vec![(String::new(), "Aucun préalable".to_owned())];
                after.extend(rows(&book, "events").iter().filter(|e| s(e, "id") != own).map(|e| (s(e, "id").to_owned(), s(e, "title").to_owned())));
                (
                    vec![("title", v("title")), ("day", or("day", "1")), ("hour", or("hour", "0")), ("notes", v("notes"))],
                    vec![("scene", pick(label(kind, "scene"), names, s(&row, "scene"))), ("after", pick(label(kind, "after"), after, s(&row, "after")))],
                )
            }
            _ => return,
        };
        let title = gs::KINDS.iter().find(|(k, _)| *k == kind).map_or("", |(_, t)| t).to_owned();
        let hidden = match (kind, scene) {
            ("choices", Some(sc)) => vec![("_scene", sc.to_owned())],
            _ => Vec::new(),
        };
        let kind = Kind::Carnet {
            carnet,
            collection: kind,
            id: id.map(str::to_owned),
            title,
            values: values.into_iter().map(|(k, v)| (k.into(), v)).collect(),
            choices,
            hidden,
            labels: Vec::new(),
            book: Box::new(book),
        };
        self.open_form(kind, window, cx);
    }

    fn story_problem(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.to_owned().into(), problem: true });
        cx.notify();
    }

    /// Fait d’une scène le début du récit.
    pub fn set_story_start(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.persist_carnet(move |book| gs::set_start(book, &id).ok_or_else(|| "Cette scène n’existe plus.".to_owned()), window, cx);
    }

    pub fn set_story_speed(&mut self, wpm: u32, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            st.wpm = wpm;
        }
        cx.notify();
    }

    /// Choix dans l’essai du récit.
    pub fn story_pick(&mut self, choice: &str, cx: &mut Context<Self>) {
        let Some((_, _, _, Ok(book), _)) = self.carnet_book() else { return };
        if let Some(st) = self.projets.carnet.as_mut() {
            st.play.pick(&book, choice);
        }
        cx.notify();
    }

    pub fn story_reset(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            st.play = gs::Play::default();
        }
        cx.notify();
    }

    /// « Exporter les répliques » : tableau pour le doublage.
    pub fn export_story(&mut self, cx: &mut Context<Self>) {
        let Some((_, _, _, book, _)) = self.carnet_book() else { return };
        let book = match book {
            Ok(b) => b,
            Err(e) => return self.story_problem(e, cx),
        };
        let text = gs::csv(&book);
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some("Répliques pour le doublage.csv"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Répliques exportées.".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// En-tête, onglets et contenu de l’onglet ouvert.
    pub(crate) fn render_story(
        &mut self,
        title: Div,
        book: &Value,
        project: &Project,
        tab: usize,
        cx: &mut Context<Self>,
    ) -> (Div, gpui::Stateful<Div>, AnyElement) {
        let t = cx.theme().clone();
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S3)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(
                        button("exporter-repliques", "Exporter les répliques", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Download, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, _, cx| this.export_story(cx))),
                    )
                    .child(
                        button("ajouter-scene", "Ajouter une scène", ButtonKind::Primary, cx)
                            .child(icon(Icon::Plus, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.edit_story("scenes", None, None, w, cx))),
                    ),
            );
        let mut nav = div().id("onglets-carnet").flex().flex_wrap().gap(space::S2).aria_label(Carnet::Story.title());
        for (i, (_, label)) in gs::TABS.iter().enumerate() {
            let kind = if i == tab { ButtonKind::Secondary } else { ButtonKind::Ghost };
            nav = nav.child(
                button(("onglet-carnet", i), *label, kind, cx).aria_selected(i == tab).on_click(cx.listener(move |this, _, _, cx| this.set_carnet_tab(i, cx))),
            );
        }
        let content = match gs::TABS[tab.min(gs::TABS.len() - 1)].0 {
            "graph" => self.story_graph(book, cx),
            "play" => self.story_play(book, cx),
            "people" => self.story_people(book, cx),
            "clues" => self.story_clues(book, cx),
            _ => self.story_timeline(book, cx),
        };
        (header, nav, content)
    }

    /// Lien vers une scène (nom, ou « Scène introuvable »).
    fn route_link(&mut self, name: String, tag: SharedString, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        button(tag, name, ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronRight, 16., t.text_secondary))
            .flex_row_reverse()
            .on_click(cx.listener(|this, _, _, cx| this.set_carnet_tab(0, cx)))
    }

    fn story_graph(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let wpm = self.projets.carnet.as_ref().map_or(145, |st| st.wpm);
        let scenes = rows(book, "scenes");
        let people = rows(book, "characters");
        let check = gs::branches(book);
        let mut warnings: Vec<(String, String)> = Vec::new();
        warnings.extend(check.unreachable.iter().map(|x| ("Scène sans accès".to_owned(), s(x, "id").to_owned())));
        warnings.extend(check.blocked.iter().map(|x| ("Branche sans issue".to_owned(), s(x, "id").to_owned())));
        warnings.extend(check.broken.iter().map(|(sc, c)| (format!("Destination introuvable pour « {} »", s(c, "label")), s(sc, "id").to_owned())));
        let mut speeds = div().id("rythme-lecture").flex().flex_wrap().gap(space::S2).aria_label(tr("Rythme de lecture", cx));
        for (i, (n, label)) in gs::SPEEDS.iter().enumerate() {
            let n = *n;
            let kind = if n == wpm { ButtonKind::Secondary } else { ButtonKind::Ghost };
            speeds = speeds.child(
                button(("rythme", i), *label, kind, cx).aria_selected(n == wpm).on_click(cx.listener(move |this, _, _, cx| this.set_story_speed(n, cx))),
            );
        }
        let mut verify = sheet("verifier-branches", "Vérifier les branches", cx).child(small("Rythme de lecture", cx)).child(speeds);
        if warnings.is_empty() {
            verify = verify.child(small(
                if scenes.is_empty() { "Ajoute la première scène du récit." } else { "Chaque scène est reliée au départ et conduit à une fin." },
                cx,
            ));
        }
        for (i, (text, scene)) in warnings.iter().enumerate() {
            let link = self.route_link(scene_name(book, scene), sid("alerte-scene", &i.to_string()), cx);
            verify = verify.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(space::S2)
                    .child(icon(Icon::Alert, 16., t.negative))
                    .child(div().text_size(px(14.)).text_color(t.text).child(text.clone()))
                    .child(link),
            );
        }
        let start = gs::start(book).unwrap_or("").to_owned();
        let mut out = div().flex().flex_col().gap(space::S4).child(verify);
        for sc in scenes {
            let id = s(sc, "id").to_owned();
            let (_, seconds) = gs::timing(sc, wpm);
            let who = people.iter().find(|c| s(c, "id") == s(sc, "speaker")).map_or("Narration", |c| s(c, "name"));
            let line = format!("Chapitre {} · {who} · {} s", asterelle_studios::carnet::shown(&sc["chapter"]), (seconds + 0.5).floor());
            let edit = id.clone();
            let mut card = sheet(sid("scene", &id), s(sc, "title"), cx)
                .child(small(line, cx))
                .child(div().text_size(px(15.)).line_height(px(22.)).text_color(t.text).child(s(sc, "line").to_owned()))
                .child(
                    div().flex().flex_wrap().items_center().gap(space::S2).child(
                        button(sid("modifier-scene", &id), format!("Modifier {}", s(sc, "title")), ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_story("scenes", None, Some(&edit), w, cx))),
                    ),
                );
            let mut marks = div().flex().flex_wrap().items_center().gap(space::S3);
            if sc["ending"] == true {
                marks = marks.child(div().text_size(px(13.)).text_color(t.accent_ink).child(tr("Fin du récit", cx)));
            }
            if id == start {
                marks = marks.child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Début du récit", cx)));
            } else {
                let pick = id.clone();
                marks = marks.child(
                    button(sid("debut", &id), "Définir comme début", ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.set_story_start(&pick, w, cx))),
                );
            }
            card = card.child(marks);
            for c in rows(sc, "choices") {
                let cid = s(c, "id").to_owned();
                let mut info = div().flex().flex_col().gap(space::S1).flex_1().min_w(px(0.)).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(space::S2)
                        .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(s(c, "label").to_owned()))
                        .child(self.route_link(scene_name(book, s(c, "target")), sid("vers", &cid), cx)),
                );
                if !s(c, "item").is_empty() {
                    info = info.child(small(format!("Objet requis · {}", s(c, "item")), cx));
                }
                if !s(c, "prior").is_empty() {
                    info = info.child(small("Accessible après le choix précédent indiqué", cx));
                }
                if !s(c, "objective").is_empty() {
                    info = info.child(small(format!("Objectif · {}", s(c, "objective")), cx));
                }
                let (scene_id, edit) = (id.clone(), cid.clone());
                card = card.child(
                    div()
                        .pt(space::S3)
                        .border_t_1()
                        .border_color(t.hairline)
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .justify_between()
                        .gap(space::S3)
                        .child(info)
                        .child(
                            button(sid("modifier-choix", &cid), format!("Modifier {}", s(c, "label")), ButtonKind::Ghost, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.edit_story("choices", Some(&scene_id), Some(&edit), w, cx))),
                        ),
                );
            }
            if sc["ending"] != true {
                let scene_id = id.clone();
                card = card.child(
                    div().flex().child(
                        button(sid("ajouter-choix", &id), "Ajouter un choix", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Plus, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_story("choices", Some(&scene_id), None, w, cx))),
                    ),
                );
            }
            out = out.child(card);
        }
        out.into_any_element()
    }

    fn story_play(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let play = self.projets.carnet.as_ref().map(|st| st.play.clone()).unwrap_or_default();
        let Some(scene) = play.current(book) else {
            return sheet("essai-recit", "Essai du récit", cx).child(small("Ajoute une scène avant de commencer l’essai.", cx)).into_any_element();
        };
        let people = rows(book, "characters");
        let who = people.iter().find(|c| s(c, "id") == s(scene, "speaker")).map_or("Narration", |c| s(c, "name"));
        let mut current = sheet("essai-scene", s(scene, "title"), cx)
            .child(small(format!("{who} · Chapitre {}", asterelle_studios::carnet::shown(&scene["chapter"])), cx))
            .child(
                div()
                    .pl(space::S4)
                    .border_l_2()
                    .border_color(t.accent)
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .text_color(t.text)
                    .child(s(scene, "line").to_owned()),
            );
        if scene["ending"] == true {
            current = current.child(div().text_size(px(13.)).text_color(t.accent_ink).child(tr("Fin du récit", cx)));
        } else {
            let scenes = rows(book, "scenes");
            for (i, c) in rows(scene, "choices").iter().enumerate() {
                let open = play.open(c) && scenes.iter().any(|x| s(x, "id") == s(c, "target"));
                let note = if open {
                    if s(c, "objective").is_empty() { String::new() } else { format!(" · Objectif débloqué {}", s(c, "objective")) }
                } else {
                    let why: Vec<String> = [
                        (!s(c, "item").is_empty()).then(|| format!("Objet requis {}", s(c, "item"))),
                        (!s(c, "prior").is_empty()).then(|| "Un autre choix doit être effectué avant".to_owned()),
                    ]
                    .into_iter()
                    .flatten()
                    .collect();
                    if why.is_empty() { "Scène introuvable".to_owned() } else { why.join(" · ") }
                };
                let cid = s(c, "id").to_owned();
                let choice = if open {
                    button(("choix-essai", i), s(c, "label").to_owned(), ButtonKind::Secondary, cx)
                        .on_click(cx.listener(move |this, _, _, cx| this.story_pick(&cid, cx)))
                } else {
                    div()
                        .id(("choix-ferme", i))
                        .aria_label(format!("{} (indisponible)", s(c, "label")))
                        .px(space::S3)
                        .py(space::S2)
                        .rounded(radius::CONTROL)
                        .border_1()
                        .border_color(t.hairline)
                        .text_size(px(14.))
                        .text_color(t.text_muted)
                        .child(s(c, "label").to_owned())
                };
                current =
                    current.child(div().flex().flex_wrap().items_center().gap(space::S2).child(choice).when(!note.is_empty(), |d| d.child(small(note, cx))));
            }
        }
        current = current.child(
            div().flex().child(
                button("recommencer-recit", "Recommencer", ButtonKind::Ghost, cx)
                    .child(icon(Icon::Play, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.story_reset(cx))),
            ),
        );
        let numbered = |list: &[String], cx: &mut Context<Self>| {
            let mut d = div().flex().flex_col().gap(space::S1);
            for (i, x) in list.iter().enumerate() {
                d = d.child(small(format!("{}. {x}", i + 1), cx));
            }
            d
        };
        let mut goals = sheet("objectifs-atteints", "Objectifs atteints", cx);
        goals = if play.objectives.is_empty() {
            goals.child(small("Aucun objectif débloqué à ce stade.", cx))
        } else {
            goals.child(numbered(&play.objectives, cx))
        };
        let items =
            if play.items.is_empty() { "Aucun objet obtenu".to_owned() } else { play.items.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(", ") };
        let mut route = sheet("objets-parcours", "Objets et parcours", cx).child(div().text_size(px(14.)).text_color(t.text).child(items));
        if !play.route.is_empty() {
            route = route.child(numbered(&play.route, cx));
        }
        div().flex().flex_col().gap(space::S4).child(current).child(goals).child(route).into_any_element()
    }

    /// Ligne d’une liste de fiches : titre, textes, liens de scènes, bouton « Modifier ».
    fn story_item(
        &mut self,
        kind: &'static str,
        row: &Value,
        heading: &str,
        lines: Vec<(String, bool)>,
        links: Vec<(&str, String)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = cx.theme().clone();
        let id = s(row, "id");
        let heading = s(row, heading);
        let mut info = div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .flex_1()
            .min_w(px(0.))
            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(heading.to_owned()));
        for (text, quiet) in lines {
            info = info.child(if quiet { small(text, cx) } else { div().text_size(px(14.)).text_color(t.text).child(text) });
        }
        if !links.is_empty() {
            let mut row = div().flex().flex_wrap().items_center().gap(space::S1);
            for (n, (caption, target)) in links.into_iter().enumerate() {
                if !caption.is_empty() {
                    row = row.child(small(caption.to_owned(), cx));
                }
                row = row.child(self.route_link(target, SharedString::from(format!("lien-{kind}-{id}-{n}")), cx));
            }
            info = info.child(row);
        }
        let edit = id.to_owned();
        div().pt(space::S3).border_t_1().border_color(t.hairline).flex().flex_wrap().items_start().justify_between().gap(space::S3).child(info).child(
            button(sid(&format!("modifier-{kind}"), id), format!("Modifier {heading}"), ButtonKind::Ghost, cx)
                .on_click(cx.listener(move |this, _, w, cx| this.edit_story(kind, None, Some(&edit), w, cx))),
        )
    }

    fn story_add(&mut self, kind: &'static str, label: &'static str, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        div().flex().child(
            button(sid("ajouter", kind), label, ButtonKind::Primary, cx)
                .child(icon(Icon::Plus, 16., t.on_accent))
                .flex_row_reverse()
                .on_click(cx.listener(move |this, _, w, cx| this.edit_story(kind, None, None, w, cx))),
        )
    }

    fn story_people(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let scenes = rows(book, "scenes");
        let add = self.story_add("characters", "Ajouter un personnage", cx);
        let mut people = sheet("personnages", "Personnages", cx).child(add);
        for c in rows(book, "characters") {
            let mut lines = vec![(s(c, "role").to_owned(), false)];
            if !s(c, "arc").is_empty() {
                lines.push((s(c, "arc").to_owned(), false));
            }
            let links = scenes.iter().filter(|x| s(x, "speaker") == s(c, "id")).map(|x| ("", s(x, "title").to_owned())).collect();
            people = people.child(self.story_item("characters", c, "name", lines, links, cx));
        }
        let add = self.story_add("terms", "Ajouter un terme", cx);
        let mut terms = sheet("vocabulaire", "Vocabulaire du monde", cx).child(add);
        for term in rows(book, "terms") {
            let mut lines = vec![(s(term, "meaning").to_owned(), false)];
            let aliases: Vec<&str> = term["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            if !aliases.is_empty() {
                lines.push((format!("Variantes à harmoniser · {}", aliases.join(", ")), true));
            }
            let links = scenes.iter().filter(|x| !gs::variants_in(x, term).is_empty()).map(|x| ("", s(x, "title").to_owned())).collect();
            terms = terms.child(self.story_item("terms", term, "title", lines, links, cx));
        }
        div().flex().flex_col().gap(space::S4).child(people).child(terms).into_any_element()
    }

    fn story_clues(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let add = self.story_add("clues", "Ajouter un indice", cx);
        let mut out = sheet("indices", "Indices et révélations", cx).child(add);
        for c in rows(book, "clues") {
            let lines = if s(c, "notes").is_empty() { Vec::new() } else { vec![(s(c, "notes").to_owned(), false)] };
            let links = vec![
                ("Apparition", scene_name(book, s(c, "found"))),
                ("Révélation", scene_name(book, s(c, "reveal"))),
                ("Résolution", scene_name(book, s(c, "solved"))),
            ];
            out = out.child(self.story_item("clues", c, "title", lines, links, cx));
        }
        out.into_any_element()
    }

    fn story_timeline(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let warnings: Vec<(String, String)> = gs::timeline_warnings(book).into_iter().map(|(e, m)| (s(e, "id").to_owned(), m)).collect();
        let add = self.story_add("events", "Ajouter un événement", cx);
        let mut out = sheet("chronologie", "Chronologie du récit", cx).child(add);
        for e in gs::sorted_events(book) {
            let id = s(e, "id");
            let mut lines = vec![(format!("Jour {} · {} h", asterelle_studios::carnet::shown(&e["day"]), asterelle_studios::carnet::shown(&e["hour"])), true)];
            if !s(e, "notes").is_empty() {
                lines.push((s(e, "notes").to_owned(), false));
            }
            let mut item = self.story_item("events", e, "title", lines, vec![("", scene_name(book, s(e, "scene")))], cx);
            for (_, m) in warnings.iter().filter(|(w, _)| w == id) {
                item = item.child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .child(icon(Icon::Alert, 16., t.negative))
                        .child(div().text_size(px(13.)).text_color(t.negative).child(m.clone())),
                );
            }
            out = out.child(item);
        }
        out.into_any_element()
    }
}
