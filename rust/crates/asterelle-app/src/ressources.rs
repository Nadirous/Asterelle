//! Carnet « Ressources du jeu » de la 0.8.2 : bibliothèque des médias d’un projet de jeu
//! (auteur, droits, justificatif), convention de noms, fichiers trouvés dans le dossier du
//! projet et export des crédits.

use asterelle_studios::carnet;
use asterelle_studios::game_assets as ga;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, meta, state_mark};
use asterelle_ui::theme::{ActiveTheme, State, space};
use gpui::{AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};
use serde_json::{Value, json};

use crate::carnets::{sheet, small};
use crate::{Notice, Shell};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

impl Shell {
    /// Filtres saisis (recherche, type, scène).
    pub fn asset_filter(&self, cx: &gpui::App) -> ga::Filter {
        let Some(st) = self.projets.carnet.as_ref() else { return ga::Filter::default() };
        let text = |i: usize| st.sim.get(i).map(|e| e.read(cx).text().to_owned()).unwrap_or_default();
        ga::Filter { query: text(0), kind: st.kind.clone(), scene: text(1) }
    }

    pub fn set_asset_kind(&mut self, kind: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            st.kind = kind.to_owned();
        }
        cx.notify();
    }

    /// « Renseigner » : fiche préremplie depuis un fichier trouvé (à relire).
    pub fn add_asset_file(&mut self, path: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(file) = self.projets.carnet.as_ref().and_then(|st| st.files.iter().find(|f| s(f, "path") == path).cloned()) else { return };
        let row = json!({"title": file["title"], "type": file["type"], "stage": "review"});
        let hidden = vec![("path", path.to_owned()), ("kind", "file".to_owned())];
        self.edit_carnet_preset("items", None, Some((row, hidden)), window, cx);
    }

    /// « Exporter les crédits » : `Crédits du jeu.md`.
    pub fn export_credits(&mut self, cx: &mut Context<Self>) {
        let Some((_, _, _, book, project)) = self.carnet_book() else { return };
        let book = match book {
            Ok(b) => b,
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                return cx.notify();
            }
        };
        let text = ga::credits(&book, &project.title);
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some("Crédits du jeu.md"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Crédits exportés.".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_assets(&mut self, title: Div, book: &Value, project: &Project, cx: &mut Context<Self>) -> (Div, AnyElement) {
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
                        button("convention-noms", "Convention de noms", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Settings, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.edit_carnet("convention", None, w, cx))),
                    )
                    .child(
                        button("exporter-credits", "Exporter les crédits", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Download, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, _, cx| this.export_credits(cx))),
                    )
                    .child(
                        button("ajouter-ressource", "Ajouter une ressource", ButtonKind::Primary, cx)
                            .child(icon(Icon::Plus, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.edit_carnet("items", None, w, cx))),
                    ),
            );
        let filter = self.asset_filter(cx);
        let Some(st) = self.projets.carnet.as_ref() else { return (header, div().into_any_element()) };
        let (query, scene, files) = (st.sim.first().cloned(), st.sim.get(1).cloned(), st.files.clone());
        let mut kinds = div().id("type-ressource").flex().flex_wrap().gap(space::S2).aria_label(tr("Type de ressource", cx));
        for (i, (key, label)) in std::iter::once(("", "Tous les types")).chain(ga::TYPES).enumerate() {
            let on = filter.kind == key;
            kinds = kinds.child(
                button(("type-ressource", i), label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_asset_kind(key, cx))),
            );
        }
        let mut filters = sheet("filtres-ressources", "Bibliothèque", cx);
        if let (Some(q), Some(sc)) = (query, scene) {
            filters = filters.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S3)
                    .child(div().flex_1().min_w(px(240.)).child(field("Recherche", q, cx)))
                    .child(div().flex_1().min_w(px(240.)).child(field("Scène ou zone", sc, cx))),
            );
        }
        filters = filters.child(small("Type de ressource", cx)).child(kinds);
        let mut out = div().flex().flex_col().gap(space::S4).child(filters);
        let groups = ga::groups(book, &filter);
        let loose = ga::loose(book, &files, &filter);
        for (gi, (scene, items)) in groups.iter().enumerate() {
            let needed = items.iter().filter(|x| s(x, "stage") == "needed").count();
            let mut group = sheet(("groupe-ressources", gi), scene, cx).child(small(format!("{needed} à créer sur {}", items.len()), cx));
            for it in items {
                group = group.child(self.asset_row(it, book, project, false, cx));
            }
            out = out.child(group);
        }
        if !loose.is_empty() {
            let mut group = sheet("fichiers-trouves", "Fichiers trouvés", cx);
            for f in &loose {
                group = group.child(self.asset_row(f, book, project, true, cx));
            }
            out = out.child(group);
        }
        if groups.is_empty() && loose.is_empty() {
            out = out.child(small("Aucune ressource trouvée.", cx));
        }
        (header, out.into_any_element())
    }

    fn asset_row(&mut self, it: &Value, book: &Value, project: &Project, file: bool, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let tag = SharedString::from(if file { format!("fichier-{}", s(it, "path")) } else { format!("ressource-{}", s(it, "id")) });
        let stage = s(it, "stage");
        let mark = match stage {
            "approved" | "integrated" => state_mark(State::Done, t.positive, cx),
            "making" => state_mark(State::Work, t.accent, cx),
            _ => state_mark(State::Wait, t.text_muted, cx),
        };
        let mut tags = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::S3)
            .text_size(px(13.))
            .text_color(t.text_secondary)
            .child(carnet::label(&ga::TYPES, s(it, "type")));
        tags = if file {
            tags.child(tr("Fichier du projet", cx))
        } else {
            tags.child(div().flex().items_center().gap(space::S1).child(mark).child(carnet::label(&ga::STAGES, stage)))
        };
        if !s(it, "scene").is_empty() {
            tags = tags.child(s(it, "scene").to_owned());
        }
        let mut info = div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .flex_1()
            .min_w(px(0.))
            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(s(it, "title").to_owned()))
            .child(tags);
        let path = s(it, "path");
        if !path.is_empty() {
            let short = path.strip_prefix(&format!("{}/", project.folder)).unwrap_or(path);
            info = info.child(meta(short.to_owned(), cx));
        }
        if !file {
            let author = if s(it, "author").is_empty() { "Auteur à renseigner" } else { s(it, "author") };
            let rights = if s(it, "rights").is_empty() { "Droits à vérifier" } else { s(it, "rights") };
            info = info.child(small(format!("{author} · {rights}"), cx));
            if !ga::conforms(it, book) {
                info = info.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .child(icon(Icon::Alert, 16., t.negative))
                        .child(div().text_size(px(13.)).text_color(t.negative).child(tr("Hors convention de noms", cx))),
                );
            }
            if !s(it, "cue").is_empty() {
                info = info.child(small(s(it, "cue").to_owned(), cx));
            }
        }
        let mut actions = div().flex().flex_wrap().items_center().gap(space::S1);
        if !s(it, "source").is_empty() {
            let url = s(it, "source").to_owned();
            actions = actions.child(
                button((tag.clone(), 0usize), "Source", ButtonKind::Ghost, cx)
                    .child(icon(Icon::Link, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
            );
        }
        let key = if file { path.to_owned() } else { s(it, "id").to_owned() };
        let (label, title) = if file { ("Renseigner", format!("Renseigner {}", s(it, "title"))) } else { ("Modifier", format!("Modifier {}", s(it, "title"))) };
        actions = actions.child(button((tag, 1usize), label, ButtonKind::Secondary, cx).aria_label(title).on_click(cx.listener(move |this, _, w, cx| {
            if file {
                this.add_asset_file(&key, w, cx);
            } else {
                this.edit_carnet("items", Some(&key), w, cx);
            }
        })));
        div().pt(space::S3).border_t_1().border_color(t.hairline).flex().flex_wrap().items_start().justify_between().gap(space::S3).child(info).child(actions)
    }
}
