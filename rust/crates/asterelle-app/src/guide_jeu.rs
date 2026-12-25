//! Carnet « Guide du jeu » de la 0.8.2 : brouillon pour les joueurs, aperçu, composition depuis
//! six rubriques et des notes du projet, enregistrement sans écraser une note plus récente,
//! export Markdown ou HTML.

use asterelle_studios::carnet::Fields;
use asterelle_studios::game_guide as gg;
use asterelle_studios::projects::{Project, Template};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::markdown;
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::{AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::carnets::{Carnet, sheet, small};
use crate::forms::{Choice, Kind};
use crate::{Notice, Shell};

/// Clés des notes proposées dans « Composer le guide » (une liste de choix par note).
const NOTE_KEYS: [&str; 40] = [
    "n0", "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8", "n9", "n10", "n11", "n12", "n13", "n14", "n15", "n16", "n17", "n18", "n19", "n20", "n21", "n22",
    "n23", "n24", "n25", "n26", "n27", "n28", "n29", "n30", "n31", "n32", "n33", "n34", "n35", "n36", "n37", "n38", "n39",
];

impl Shell {
    fn guide_problem(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.to_owned().into(), problem: true });
        cx.notify();
    }

    /// Brouillon en cours.
    pub fn guide_draft(&self, cx: &gpui::App) -> String {
        self.projets.carnet.as_ref().and_then(|st| st.sim.first()).map(|e| e.read(cx).text().to_owned()).unwrap_or_default()
    }

    /// Texte de la note dans le coffre (guide de départ si elle manque).
    fn guide_on_disk(&self, project: &Project) -> String {
        let path = gg::book_path(&project.folder);
        self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| gg::starter(&project.title), |n| n.text.clone())
    }

    /// `lM` : notes du dossier du projet qui peuvent être reprises (chemin, titre, texte).
    pub fn guide_notes(&self, project: &Project) -> Vec<(String, String, String)> {
        let roblox = project.template == Template::Roblox;
        self.vault
            .notes()
            .iter()
            .filter(|n| gg::usable(&project.folder, roblox, &n.path))
            .map(|n| {
                let title = n.path.rsplit('/').next().unwrap_or("").trim_end_matches(".md").to_owned();
                (n.path.clone(), title, n.text.clone())
            })
            .take(NOTE_KEYS.len())
            .collect()
    }

    /// Ouvre « Composer le guide » avec les rubriques et l’ordre des notes du dernier brouillon.
    pub fn compose_guide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((carnet, _, _, Ok(book), project)) = self.carnet_book() else { return };
        let Some(memo) = self.projets.carnet.as_ref().map(|st| st.memo.clone()) else { return };
        let get = |k: &str| memo.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let values: Vec<(SharedString, String)> = gg::FIELDS.iter().map(|f| (f.key.into(), get(f.key))).collect();
        let notes = self.guide_notes(&project);
        let mut choices: Vec<(&'static str, Choice)> = Vec::new();
        let mut hidden: Vec<(&'static str, String)> = Vec::new();
        for (i, (path, title, _)) in notes.iter().enumerate() {
            let mut options = vec![(String::new(), "Ne pas reprendre".to_owned())];
            options.extend((1..=notes.len()).map(|n| (n.to_string(), format!("En position {n}"))));
            let current = memo.get(&format!("pos:{path}")).and_then(Value::as_str).unwrap_or("");
            let selected = options.iter().position(|(k, _)| k == current).unwrap_or(0);
            choices.push((NOTE_KEYS[i], Choice { title: format!("Reprendre {title}"), options, selected }));
            // Chemin de la note proposée, pour vérifier à l’envoi que la liste n’a pas changé.
            hidden.push((path_key(NOTE_KEYS[i]), path.clone()));
        }
        let kind = Kind::Carnet {
            carnet,
            collection: "compose",
            id: None,
            title: "Composer le guide".to_owned(),
            values,
            choices,
            hidden,
            labels: Vec::new(),
            book: Box::new(book),
        };
        self.open_form(kind, window, cx);
    }

    /// « Préparer le brouillon » : compose le guide et le place dans le brouillon.
    pub(crate) fn guide_composed(&mut self, fields: Fields, cx: &mut Context<Self>) {
        let Some((_, _, _, _, project)) = self.carnet_book() else { return };
        let text = |k: &str| fields.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let notes = self.guide_notes(&project);
        let mut picked: Vec<(usize, usize)> = Vec::new();
        let mut memo = Fields::new();
        for f in &gg::FIELDS {
            memo.insert(f.key.into(), Value::String(text(f.key)));
        }
        for (i, (path, _, _)) in notes.iter().enumerate() {
            let pos = text(NOTE_KEYS[i]);
            if text(path_key(NOTE_KEYS[i])) != *path {
                continue;
            }
            if let Ok(n) = pos.parse::<usize>() {
                picked.push((n, i));
                memo.insert(format!("pos:{path}"), Value::String(pos));
            }
        }
        picked.sort();
        let chosen: Vec<(String, String)> = picked.iter().map(|(_, i)| (notes[*i].1.clone(), notes[*i].2.clone())).collect();
        let draft = gg::compose(&project.title, |k| text(k), &chosen);
        if let Some(st) = self.projets.carnet.as_mut() {
            st.memo = memo;
            if let Some(e) = st.sim.first().cloned() {
                e.update(cx, |e, cx| e.set_text(&draft, cx));
            }
        }
        cx.notify();
    }

    /// Le guide a changé dans le coffre depuis l’ouverture du brouillon.
    fn guide_conflict(&self, project: &Project) -> bool {
        self.projets.carnet.as_ref().is_some_and(|st| st.base != self.guide_on_disk(project))
    }

    pub fn save_guide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, path, _, _, project)) = self.carnet_book() else { return };
        let draft = self.guide_draft(cx);
        if let Err(e) = gg::check(&draft) {
            return self.guide_problem(e, cx);
        }
        if self.guide_conflict(&project) {
            return self.guide_problem("Le guide a changé sur le disque. Ton brouillon est toujours affiché.", cx);
        }
        if self.projets.carnet.as_ref().is_none_or(|st| st.busy) {
            return;
        }
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(st) = self.projets.carnet.as_mut() {
            st.busy = true;
        }
        let saved = draft.clone();
        let then: AfterOp = Box::new(move |this: &mut Shell, ok, _| {
            if let Some(st) = this.projets.carnet.as_mut() {
                st.busy = false;
                if ok {
                    st.base = saved;
                }
            }
        });
        self.apply_op_then(Op::Write { path, text: draft, expected }, None, Carnet::Guide.done(), Some(then), window, cx);
    }

    /// Exporte le brouillon en Markdown ou en page HTML.
    pub fn export_guide(&mut self, html: bool, cx: &mut Context<Self>) {
        let Some((_, _, _, _, project)) = self.carnet_book() else { return };
        let draft = self.guide_draft(cx);
        if let Err(e) = gg::check(&draft) {
            return self.guide_problem(e, cx);
        }
        let (text, name) = if html { (gg::html(&project.title, &draft), "Guide du jeu.html") } else { (draft, "Guide du jeu.md") };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: "Guide exporté.".into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_game_guide(&mut self, title: Div, _path: &str, project: &Project, cx: &mut Context<Self>) -> (Div, AnyElement) {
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
                        button("composer-guide", "Composer avec les notes", ButtonKind::Secondary, cx)
                            .child(icon(Icon::BookOpen, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.compose_guide(w, cx))),
                    )
                    .child(
                        button("enregistrer-guide", "Enregistrer le guide", ButtonKind::Primary, cx)
                            .child(icon(Icon::Check, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.save_guide(w, cx))),
                    ),
            );
        let Some(editor) = self.projets.carnet.as_ref().and_then(|st| st.sim.first().cloned()) else { return (header, div().into_any_element()) };
        let draft = editor.read(cx).text().to_owned();
        let mut body = div().flex().flex_col().gap(space::S4);
        if self.guide_conflict(project) {
            body = body.child(
                div()
                    .id("guide-conflit")
                    .aria_label(tr("Alerte", cx))
                    .text_size(px(15.))
                    .text_color(t.negative)
                    .child(tr("La note Guide du jeu a changé dans le coffre. Copie ton brouillon avant de rouvrir le guide.", cx)),
            );
        }
        let draft_card = sheet("brouillon-guide", "Brouillon", cx).flex_1().min_w(px(0.)).child(
            div()
                .id("guide-brouillon")
                .aria_label(tr("Brouillon", cx))
                .min_h(px(360.))
                .px(space::S3)
                .py(space::S2)
                .rounded(radius::CONTROL)
                .border_1()
                .border_color(t.hairline_strong)
                .bg(t.raised)
                .child(editor),
        );
        let preview = if draft.trim().is_empty() {
            small("Le guide est vide.", cx).into_any_element()
        } else {
            markdown::render("guide-apercu", &draft, None, cx).into_any_element()
        };
        let preview_card = sheet("apercu-guide", "Aperçu pour les joueurs", cx).flex_1().min_w(px(0.)).child(div().min_h(px(200.)).child(preview)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(
                    button("exporter-guide-md", "Exporter en Markdown", ButtonKind::Ghost, cx)
                        .child(icon(Icon::Download, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, _, cx| this.export_guide(false, cx))),
                )
                .child(
                    button("exporter-guide-html", "Exporter en HTML", ButtonKind::Ghost, cx)
                        .child(icon(Icon::Download, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, _, cx| this.export_guide(true, cx))),
                ),
        );
        body = body.child(div().flex().flex_wrap().gap(space::S4).items_start().child(draft_card).child(preview_card));
        (header, body.into_any_element())
    }
}

/// Clé cachée qui porte le chemin de la note proposée sous `key`.
fn path_key(key: &str) -> &'static str {
    const PATHS: [&str; 40] = [
        "p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9", "p10", "p11", "p12", "p13", "p14", "p15", "p16", "p17", "p18", "p19", "p20", "p21", "p22",
        "p23", "p24", "p25", "p26", "p27", "p28", "p29", "p30", "p31", "p32", "p33", "p34", "p35", "p36", "p37", "p38", "p39",
    ];
    NOTE_KEYS.iter().position(|k| *k == key).map_or("p", |i| PATHS[i])
}
