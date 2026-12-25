//! Carnet « Sortie du jeu » de la 0.8.2 : fiche de présentation et éléments à livrer, contrôle
//! d’accessibilité de la fiche, fichiers et licences, miniatures, préparation Steam, plateformes
//! visées, calendrier des mises à jour avec annonces, plan d’accessibilité.

use asterelle_studios::game_assets as ga;
use asterelle_studios::game_release as gr;
use asterelle_studios::projects::Project;
use asterelle_studios::release_kit as rk;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::markdown;
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::{
    AnyElement, AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, Stateful, StatefulInteractiveElement, Styled,
    StyledImage, div, img, px, rgb, rgba,
};
use serde_json::Value;

use crate::carnets::{sheet, small};
use crate::forms::Choice;
use crate::{Notice, Shell};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn rows<'a>(book: &'a Value, k: &str) -> &'a [Value] {
    book[k].as_array().map_or(&[], Vec::as_slice)
}

/// Données du kit de sortie, lues hors du fil de l’interface.
struct KitInput {
    kit: Value,
    platforms: Vec<Value>,
    assets: Value,
    root: std::path::PathBuf,
    thumbnail: String,
    icon: String,
    build: Option<String>,
}

impl KitInput {
    fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        let path = asterelle_core::disk::validate_path(path, false)?;
        Ok(std::fs::read(path.split('/').fold(self.root.clone(), |p, part| p.join(part)))?)
    }

    fn archive(self) -> anyhow::Result<Vec<u8>> {
        let picture = |p: &str| self.read(p).map_err(|_| anyhow::anyhow!(rk::NO_PICTURE));
        let (thumbnail, icon) = (picture(&self.thumbnail)?, picture(&self.icon)?);
        let build = match &self.build {
            Some(b) => {
                let data = self.read(b).map_err(|_| anyhow::anyhow!("La version jouable choisie est introuvable dans le dossier du projet."))?;
                Some((b.rsplit('/').next().unwrap_or(b).to_owned(), data))
            }
            None => None,
        };
        let kit = rk::Kit { kit: &self.kit, platforms: &self.platforms, assets: &self.assets, thumbnail: Some(thumbnail), icon: Some(icon), build };
        asterelle_core::zip::stored(&rk::files(kit, asterelle_ui::assets::TITLE_FONT)?)
    }
}

fn steam_key(project: &str) -> String {
    format!("release-steam:{project}")
}

impl Shell {
    fn release_notice(&mut self, text: impl Into<String>, problem: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into().into(), problem });
        cx.notify();
    }

    /// Étapes Steam cochées, gardées dans les réglages du profil (`localStorage` en 0.8.2).
    pub(crate) fn steam_steps(&self, project: &str) -> Vec<String> {
        let Some(settings) = self.settings() else { return Vec::new() };
        let s = settings.lock().unwrap();
        s.values
            .get(&steam_key(project))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|k| gr::STEAM.iter().any(|(x, _, _)| x == k))
            .map(str::to_owned)
            .collect()
    }

    pub fn toggle_steam_step(&mut self, step: &str, cx: &mut Context<Self>) {
        let Some(st) = self.projets.carnet.as_mut() else { return };
        if let Some(i) = st.steam.iter().position(|x| x == step) {
            st.steam.remove(i);
        } else {
            st.steam.push(step.to_owned());
        }
        let (key, list) = (steam_key(&st.project), st.steam.clone());
        if let Some(settings) = self.settings() {
            let mut s = settings.lock().unwrap();
            s.values.insert(key, Value::from(list));
            if s.persist().is_err() {
                drop(s);
                return self.release_notice("La progression reste disponible dans cette fenêtre.", true, cx);
            }
        }
        cx.notify();
    }

    /// Fiche « Ressources du jeu » du projet (vide si elle manque ou reste illisible).
    fn release_assets(&self, project: &Project) -> Result<Value, &'static str> {
        let path = ga::book_path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.clone()).unwrap_or_default();
        ga::read(&text)
    }

    /// Listes de la fiche de présentation : fichier jouable, miniature et icône.
    pub(crate) fn release_kit_choices(&self, row: &Value, project: &Project) -> Vec<(&'static str, Choice)> {
        let images = self.release_assets(project).map(|a| gr::images(&a, &project.folder)).unwrap_or_default();
        let files = self.projets.carnet.as_ref().map(|st| st.files.clone()).unwrap_or_default();
        let mut builds = vec![(String::new(), "Aucun".to_owned())];
        builds.extend(files.iter().map(|f| (s(f, "path").to_owned(), s(f, "path").trim_start_matches(&format!("{}/", project.folder)).to_owned())));
        let build = s(row, "build");
        if !build.is_empty() && !builds.iter().any(|(k, _)| k == build) {
            builds.push((build.to_owned(), format!("Fichier actuel · {}", build.rsplit('/').next().unwrap_or(build))));
        }
        let mut pictures = vec![(String::new(), "Choisir une image".to_owned())];
        pictures.extend(images.iter().map(|i| (s(i, "id").to_owned(), s(i, "title").to_owned())));
        let choose = |title: &str, options: Vec<(String, String)>, current: &str| {
            let selected = options.iter().position(|(k, _)| k == current).unwrap_or(0);
            Choice { title: title.to_owned(), options, selected }
        };
        vec![
            ("build", choose("Fichier jouable local", builds, build)),
            ("thumbnail", choose("Capture pour la miniature", pictures.clone(), s(row, "thumbnail"))),
            ("icon", choose("Image pour l’icône", pictures, s(row, "icon"))),
        ]
    }

    /// Affiche ou masque un contrôle (`audit`, `files`) ou l’annonce d’une mise à jour.
    pub fn set_release_report(&mut self, report: &str, cx: &mut Context<Self>) {
        let Some((_, _, _, Ok(book), project)) = self.carnet_book() else { return };
        let Some(st) = self.projets.carnet.as_mut() else { return };
        st.report = if st.report == report { String::new() } else { report.to_owned() };
        if let Some(id) = st.report.strip_prefix("announce:")
            && let Some(u) = rows(&book, "updates").iter().find(|u| s(u, "id") == id)
            && let Some(e) = st.sim.first().cloned()
        {
            let text = gr::announcement(&project.title, &book["kit"], u);
            e.update(cx, |e, cx| e.set_text(&text, cx));
        }
        cx.notify();
    }

    pub fn choose_release_mode(&mut self, mode: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let mode = mode.to_owned();
        self.persist_carnet(move |book| gr::choose_mode(book, &mode).ok_or_else(|| "Choisis une variante.".to_owned()), window, cx);
    }

    /// Exporte la fiche de disponibilité, la checklist Steam ou l’annonce en cours.
    pub fn export_release(&mut self, what: &str, cx: &mut Context<Self>) {
        let Some((_, _, _, Ok(book), _)) = self.carnet_book() else { return };
        let (text, name, done) = match what {
            "steam" => {
                let steam = self.projets.carnet.as_ref().map(|st| st.steam.clone()).unwrap_or_default();
                (gr::steam_checklist(&steam), "Préparation Steam.md", "Checklist Steam exportée.")
            }
            "announcement" => {
                let text = self.projets.carnet.as_ref().and_then(|st| st.sim.first()).map(|e| e.read(cx).text().trim().to_owned()).unwrap_or_default();
                if text.is_empty() {
                    return self.release_notice("Écris l’annonce avant de l’exporter.", true, cx);
                }
                (text, "Annonce de mise à jour.md", "Annonce exportée.")
            }
            _ => (gr::availability(&book["kit"], rows(&book, "platforms")), "Fiche de disponibilité du jeu.md", "Fiche de disponibilité exportée."),
        };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.release_notice(done, false, cx),
                Err(e) => this.release_notice(format!("Le fichier n’a pas pu être écrit : {e}"), true, cx),
            });
        })
        .detach();
    }

    /// Ce qu’il faut pour le kit : fiche, plateformes, ressources, racine du coffre et chemins
    /// de la miniature, de l’icône et de la version jouable.
    fn release_kit_input(&self) -> Result<KitInput, String> {
        let Some((_, _, _, Ok(book), project)) = self.carnet_book() else { return Err("Rouvre la sortie du jeu.".into()) };
        let kit = book["kit"].clone();
        rk::ready(&kit).map_err(|e| e.to_string())?;
        let Some(root) = self.store.as_ref().map(|s| s.root().to_path_buf()) else {
            return Err("Le kit ZIP avec les visuels du projet se prépare pour un coffre ouvert sur le disque.".into());
        };
        let assets = self.release_assets(&project).map_err(str::to_owned)?;
        let images = gr::images(&assets, &project.folder);
        let pick = |key: &str| images.iter().find(|i| !s(&kit, key).is_empty() && s(i, "id") == s(&kit, key)).map(|i| s(i, "path").to_owned());
        let (Some(thumbnail), Some(icon)) = (pick("thumbnail"), pick("icon")) else { return Err(rk::NO_PICTURE.into()) };
        let build = Some(s(&kit, "build").to_owned()).filter(|b| !b.is_empty());
        Ok(KitInput { platforms: rows(&book, "platforms").to_vec(), kit, assets, root, thumbnail, icon, build })
    }

    /// « Exporter le kit de sortie ZIP ».
    pub fn export_release_kit(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.release_kit_input() {
            return self.release_notice(e, true, cx);
        }
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(rk::FILE_NAME));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let _ = this.update(cx, |this, cx| this.export_release_kit_to(path, cx));
        })
        .detach();
    }

    pub fn export_release_kit_to(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let input = match self.release_kit_input() {
            Ok(i) => i,
            Err(e) => return self.release_notice(e, true, cx),
        };
        if self.projets.carnet.as_ref().is_some_and(|st| st.busy) {
            return self.release_notice("Attends la fin de l’export en cours.", true, cx);
        }
        if let Some(st) = self.projets.carnet.as_mut() {
            st.busy = true;
        }
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { input.archive().and_then(|zip| Ok(std::fs::write(&path, zip)?)) }).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(st) = this.projets.carnet.as_mut() {
                    st.busy = false;
                }
                match result {
                    Ok(()) => this.release_notice("Kit de sortie exporté.", false, cx),
                    Err(e) => this.release_notice(e.to_string(), true, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_release(
        &mut self,
        title: Div,
        book: &Value,
        project: &Project,
        tab: usize,
        cx: &mut Context<Self>,
    ) -> (Div, Stateful<Div>, AnyElement) {
        let t = cx.theme().clone();
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S3)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)))
            .child(
                button("presentation-sortie", "Préparer la présentation", ButtonKind::Primary, cx)
                    .child(icon(Icon::File, 16., t.on_accent))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, w, cx| this.edit_carnet("kit", None, w, cx))),
            );
        let mut nav = div().id("onglets-sortie").flex().flex_wrap().gap(space::S2).aria_label(tr("Préparer la sortie", cx));
        for (i, (_, label)) in gr::TABS.iter().enumerate() {
            nav = nav.child(
                button(("onglet-sortie", i), *label, if i == tab { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(i == tab)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_carnet_tab(i, cx))),
            );
        }
        let content = match gr::TABS[tab.min(gr::TABS.len() - 1)].0 {
            "kit" => self.release_kit(book, project, cx),
            "steam" => self.release_steam(cx),
            "platforms" => self.release_platforms(book, cx),
            "updates" => self.release_updates(book, cx),
            _ => self.release_access(book, cx),
        };
        (header, nav, content)
    }

    fn release_kit(&mut self, book: &Value, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let kit = &book["kit"];
        let assets = self.release_assets(project);
        let images: Vec<Value> = assets.as_ref().map(|a| gr::images(a, &project.folder)).unwrap_or_default();
        let ids: Vec<String> = images.iter().map(|i| s(i, "id").to_owned()).collect();
        let report = self.projets.carnet.as_ref().map(|st| st.report.clone()).unwrap_or_default();
        let presentation = sheet("presentation", "Présentation", cx).child(if s(kit, "title").is_empty() {
            small("Prépare le texte et les fichiers à remettre avec ton jeu.", cx).into_any_element()
        } else {
            markdown::render("presentation-sortie", &gr::availability(kit, rows(book, "platforms")), None, cx).into_any_element()
        });
        let mut list = div().flex().flex_col().gap(space::S2);
        for (ready, label) in gr::checklist(kit, &ids) {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(icon(if ready { Icon::Check } else { Icon::Clock }, 16., if ready { t.positive } else { t.text_muted }))
                    .child(div().flex_1().text_size(px(15.)).text_color(t.text).child(label))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text_secondary).child(if ready {
                        "Prêt"
                    } else {
                        "À ajouter"
                    })),
            );
        }
        let actions = div()
            .flex()
            .flex_wrap()
            .gap(space::S2)
            .child(
                button("controle-fiche", "Vérifier l’accessibilité de la fiche", ButtonKind::Secondary, cx)
                    .aria_selected(report == "audit")
                    .child(icon(Icon::Check, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.set_release_report("audit", cx))),
            )
            .child(
                button("controle-fichiers", "Vérifier les fichiers et licences", ButtonKind::Secondary, cx)
                    .aria_selected(report == "files")
                    .child(icon(Icon::Check, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.set_release_report("files", cx))),
            )
            .child(
                button("exporter-disponibilite", "Exporter la fiche de disponibilité", ButtonKind::Ghost, cx)
                    .child(icon(Icon::Download, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.export_release("availability", cx))),
            )
            .child(
                button("exporter-kit", "Exporter le kit de sortie ZIP", ButtonKind::Primary, cx)
                    .child(icon(Icon::Download, 16., t.on_accent))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.export_release_kit(cx))),
            );
        let mut deliver = sheet("a-livrer", "Éléments à livrer", cx).child(list).child(actions);
        match report.as_str() {
            "audit" => {
                let mut dl = div().id("controle-accessibilite").aria_label(tr("Contrôle d’accessibilité de la fiche", cx)).flex().flex_col().gap(space::S2);
                for (label, value) in gr::audit(kit, rows(book, "platforms"), &ids) {
                    dl = dl.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(space::S3)
                            .child(div().w(px(260.)).text_size(px(14.)).text_color(t.text_secondary).child(label))
                            .child(div().flex_1().min_w(px(200.)).text_size(px(15.)).text_color(t.text).child(value)),
                    );
                }
                deliver = deliver.child(report_box("Contrôle d’accessibilité de la fiche", dl, cx));
            }
            "files" => deliver = deliver.child(self.release_files(book, project, assets.as_ref().ok(), cx)),
            _ => {}
        }
        let variants = self.release_variants(kit, &images, project, cx);
        div()
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().flex_wrap().gap(space::S4).items_start().child(presentation.flex_1().min_w(px(320.))).child(deliver.flex_1().min_w(px(320.))))
            .child(variants)
            .into_any_element()
    }

    fn release_files(&mut self, book: &Value, project: &Project, assets: Option<&Value>, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let items: Vec<Value> = assets.and_then(|a| a["items"].as_array().cloned()).unwrap_or_default();
        let build = s(&book["kit"], "build");
        let present: Option<Vec<String>> = self.store.as_ref().map(|store| {
            std::iter::once(build)
                .chain(items.iter().map(|i| s(i, "path")))
                .filter(|p| !p.is_empty() && p.starts_with(&format!("{}/", project.folder)))
                .filter(|p| std::fs::symlink_metadata(store.root().join(p)).is_ok_and(|m| m.is_file()))
                .map(str::to_owned)
                .collect()
        });
        let (missing, checked) = ga::audit(&items, build, present.as_deref());
        let mut body = div().flex().flex_col().gap(space::S2).child(small(
            if checked {
                "Contrôle réalisé dans le dossier du projet."
            } else {
                "Ouvre un coffre sur le disque pour vérifier les fichiers sur ton ordinateur."
            },
            cx,
        ));
        body = body.child(div().pt(space::S2).text_size(px(15.)).text_color(t.text).child(tr("Fichiers manquants", cx)));
        let declared = !build.is_empty() || items.iter().any(|i| !s(i, "path").is_empty());
        if missing.is_empty() {
            body = body.child(small(
                if !declared && items.is_empty() {
                    "Aucun fichier enregistré dans la fiche."
                } else if checked {
                    "Tous les fichiers indiqués sont présents."
                } else {
                    "Présence des fichiers locaux à vérifier."
                },
                cx,
            ));
        }
        for (title, detail) in missing {
            body = body.child(line(&title, &detail, cx));
        }
        body = body.child(div().pt(space::S2).text_size(px(15.)).text_color(t.text).child(tr("Licences à joindre au build", cx)));
        if items.is_empty() {
            body = body.child(small("Ajoute tes ressources au projet pour préparer leurs crédits.", cx));
        }
        for it in &items {
            let rights = if s(it, "rights").is_empty() { "Licence manquante" } else { s(it, "rights") };
            let detail = if s(it, "author").is_empty() { rights.to_owned() } else { format!("{rights} · {}", s(it, "author")) };
            body = body.child(line(s(it, "title"), &detail, cx));
        }
        report_box("Fichiers et licences", body, cx)
    }

    /// « Comparer les miniatures » : la capture choisie dans les trois variantes.
    fn release_variants(&mut self, kit: &Value, images: &[Value], project: &Project, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let mut out = sheet("miniatures", "Comparer les miniatures", cx);
        let picture = images.iter().find(|i| s(i, "id") == s(kit, "thumbnail"));
        let file = picture.and_then(|p| self.store.as_ref().map(|store| store.root().join(s(p, "path")))).filter(|f| f.is_file());
        let Some(file) = file else {
            return out.child(small("Sélectionne la capture à utiliser dans la présentation du jeu.", cx));
        };
        let name = if s(kit, "title").is_empty() { project.title.clone() } else { s(kit, "title").to_owned() };
        let mut row = div().flex().flex_wrap().gap(space::S4);
        for (i, (mode, label)) in gr::MODES.iter().enumerate() {
            let (w, h) = (288., 162.);
            let picture = img(file.clone()).object_fit(ObjectFit::Cover);
            let mut frame = div().relative().w(px(w)).h(px(h)).rounded(px(8.)).overflow_hidden().bg(rgb(0x231d38));
            frame = match *mode {
                "side" => frame
                    .child(div().absolute().top_0().right_0().w(px(w * 0.57)).h_full().child(picture.size_full()))
                    .child(div().absolute().left(px(w * 0.07)).top(px(h * 0.2)).w(px(w * 0.08)).h(px(2.)).bg(rgb(0xe7e0fa)))
                    .child(thumb_title(&name, w * 0.07, h * 0.3, w * 0.32, 16.)),
                "low" => frame
                    .child(picture.size_full())
                    .child(div().absolute().left_0().bottom_0().w_full().h(px(h * 0.56)).bg(rgba(0x181222d9)))
                    .child(thumb_title(&name, w * 0.075, h * 0.55, w * 0.84, 18.)),
                _ => frame.child(picture.size_full()),
            };
            let chosen = s(kit, "mode") == *mode;
            let m = (*mode).to_owned();
            row = row.child(
                div()
                    .id(("miniature", i))
                    .aria_label(if s(kit, "alternative").is_empty() { label.to_string() } else { format!("{label} · {}", s(kit, "alternative")) })
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(frame)
                    .child(div().text_size(px(14.)).text_color(t.text).child(*label))
                    .child(if chosen {
                        small("Sélectionnée", cx).into_any_element()
                    } else {
                        button(("choisir-miniature", i), format!("Choisir {label}"), ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.choose_release_mode(&m, w, cx)))
                            .into_any_element()
                    }),
            );
        }
        out = out.child(row);
        out
    }

    fn release_steam(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let steam = self.projets.carnet.as_ref().map(|st| st.steam.clone()).unwrap_or_default();
        let done = steam.len() as f32 / gr::STEAM.len() as f32;
        let mut list = div().flex().flex_col().gap(space::S2);
        for (i, (key, title, detail)) in gr::STEAM.iter().enumerate() {
            let on = steam.iter().any(|x| x == key);
            list = list.child(
                div()
                    .id(("etape-steam", i))
                    .aria_label(title.to_string())
                    .aria_selected(on)
                    .flex()
                    .items_start()
                    .gap(space::S3)
                    .p(space::S2)
                    .rounded(radius::CONTROL)
                    .cursor_pointer()
                    .hover(|d| d.bg(t.raised_hover))
                    .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 18., if on { t.accent } else { t.text_muted }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(*title))
                            .child(small(*detail, cx)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_steam_step(key, cx))),
            );
        }
        let mut links = div().flex().flex_wrap().gap(space::S2).child(
            button("exporter-steam", "Exporter la checklist", ButtonKind::Secondary, cx)
                .child(icon(Icon::Download, 16., t.text_secondary))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, _, cx| this.export_release("steam", cx))),
        );
        for (i, (_, label, url)) in gr::STEAM_LINKS.iter().enumerate() {
            links = links.child(
                button(("guide-steam", i), *label, ButtonKind::Ghost, cx)
                    .child(icon(Icon::ArrowUpRight, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(move |_, _, cx| cx.open_url(url)),
            );
        }
        sheet("sortie-steam", "Préparer une sortie Steam", cx)
            .child(
                div().text_size(px(15.)).text_color(t.text_secondary).child(tr("Fais le point sur le build et la page boutique avant de publier dans Steamworks", cx)),
            )
            .child(div().id("progression-steam").aria_label(tr("Préparation Steam", cx)).text_size(px(14.)).text_color(t.text).child(gr::steam_progress(&steam)))
            .child(div().h(px(6.)).w_full().rounded(px(3.)).bg(t.raised).child(div().h_full().w(gpui::relative(done)).rounded(px(3.)).bg(t.accent)))
            .child(list)
            .child(links)
            .into_any_element()
    }

    fn release_platforms(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut out = sheet("plateformes", "Plateformes visées", cx).child(add_button("ajouter-plateforme", "Ajouter une plateforme", "platforms", cx));
        let list = rows(book, "platforms");
        if list.is_empty() {
            return out.child(small("Ajoute les appareils sur lesquels tu veux vérifier le jeu.", cx)).into_any_element();
        }
        let cell = |w: f32, text: &str, strong: bool| {
            div().w(px(w)).flex_none().text_size(px(14.)).text_color(if strong { t.text } else { t.text_secondary }).child(text.to_owned())
        };
        out = out.child(
            div()
                .flex()
                .gap(space::S3)
                .pb(space::S2)
                .border_b_1()
                .border_color(t.hairline)
                .child(cell(160., "Plateforme", false))
                .child(cell(200., "Contrôles", false))
                .child(cell(140., "Résolution", false))
                .child(cell(200., "Format de distribution", false))
                .child(cell(110., "État", false)),
        );
        for (i, p) in list.iter().enumerate() {
            let id = s(p, "id").to_owned();
            out = out.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .py(space::S1)
                    .child(cell(160., s(p, "name"), true))
                    .child(cell(200., s(p, "input"), false))
                    .child(cell(140., s(p, "resolution"), false))
                    .child(cell(200., s(p, "distribution"), false))
                    .child(cell(110., asterelle_studios::carnet::label(&gr::STATES, s(p, "state")), false))
                    .child(
                        button(("modifier-plateforme", i), "Modifier", ButtonKind::Ghost, cx)
                            .aria_label(format!("Modifier {}", s(p, "name")))
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet("platforms", Some(&id), w, cx))),
                    ),
            );
        }
        out.into_any_element()
    }

    fn release_updates(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let report = self.projets.carnet.as_ref().map(|st| st.report.clone()).unwrap_or_default();
        let mut out =
            sheet("mises-a-jour", "Calendrier des mises à jour", cx).child(add_button("ajouter-mise-a-jour", "Programmer une mise à jour", "updates", cx));
        let list = gr::updates_by_date(book);
        if list.is_empty() {
            return out.child(small("Aucune mise à jour programmée.", cx)).into_any_element();
        }
        for (i, u) in list.iter().enumerate() {
            let (id, id2) = (s(u, "id").to_owned(), s(u, "id").to_owned());
            let open = report == format!("announce:{id}");
            let mut item = div()
                .pt(space::S3)
                .border_t_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(div().text_size(px(17.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(s(u, "version").to_owned()))
                .child(meta(s(u, "date").to_owned(), cx))
                .child(div().text_size(px(15.)).text_color(t.text_secondary).child(s(u, "changes").to_owned()));
            if !s(u, "announcement").is_empty() {
                item = item.child(small(format!("Brouillon d’annonce · {}", s(u, "announcement")), cx));
            }
            item = item.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .pt(space::S1)
                    .child(
                        button(("annonce", i), if open { "Fermer l’annonce" } else { "Préparer l’annonce" }, ButtonKind::Secondary, cx)
                            .aria_selected(open)
                            .child(icon(Icon::Send, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(move |this, _, _, cx| this.set_release_report(&format!("announce:{id}"), cx))),
                    )
                    .child(
                        button(("modifier-mise-a-jour", i), "Modifier", ButtonKind::Ghost, cx)
                            .aria_label(format!("Modifier {}", s(u, "version")))
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet("updates", Some(&id2), w, cx))),
                    ),
            );
            if open && let Some(editor) = self.projets.carnet.as_ref().and_then(|st| st.sim.first().cloned()) {
                let count = editor.read(cx).text().encode_utf16().count();
                item = item.child(report_box(
                    "Annonce de mise à jour",
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .child(small("Message de l’annonce", cx))
                        .child(
                            div()
                                .min_h(px(140.))
                                .px(space::S3)
                                .py(space::S2)
                                .rounded(radius::CONTROL)
                                .border_1()
                                .border_color(t.hairline_strong)
                                .bg(t.raised)
                                .child(editor),
                        )
                        .child(small(format!("{count} sur 2 000 caractères"), cx))
                        .child(
                            div().flex().child(
                                button(("exporter-annonce", i), "Exporter le texte", ButtonKind::Secondary, cx)
                                    .child(icon(Icon::Download, 16., t.text_secondary))
                                    .flex_row_reverse()
                                    .on_click(cx.listener(|this, _, _, cx| this.export_release("announcement", cx))),
                            ),
                        ),
                    cx,
                ));
            }
            out = out.child(item);
        }
        out.into_any_element()
    }

    fn release_access(&mut self, book: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut out = sheet("plan-accessibilite", "Plan d’accessibilité du jeu", cx).child(add_button(
            "ajouter-controle-acces",
            "Ajouter un contrôle d’accessibilité",
            "access",
            cx,
        ));
        let list = rows(book, "access");
        if list.is_empty() {
            return out.child(small("Prépare les besoins à vérifier pendant les essais du jeu.", cx)).into_any_element();
        }
        for (i, a) in list.iter().enumerate() {
            let id = s(a, "id").to_owned();
            let area = asterelle_studios::carnet::label(&gr::AREAS, s(a, "area"));
            out = out.child(
                div()
                    .pt(space::S3)
                    .border_t_1()
                    .border_color(t.hairline)
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(space::S3)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .min_w(px(0.))
                            .child(div().text_size(px(17.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(area))
                            .child(div().text_size(px(15.)).text_color(t.text_secondary).child(s(a, "needs").to_owned()))
                            .child(div().text_size(px(15.)).text_color(t.text_secondary).child(format!("Essai · {}", s(a, "test"))))
                            .child(small(asterelle_studios::carnet::label(&gr::STATES, s(a, "state")), cx)),
                    )
                    .child(
                        button(("modifier-acces", i), "Modifier", ButtonKind::Ghost, cx)
                            .aria_label(format!("Modifier {area}"))
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet("access", Some(&id), w, cx))),
                    ),
            );
        }
        out.into_any_element()
    }
}

fn add_button(id: &'static str, label: &'static str, kind: &'static str, cx: &mut Context<Shell>) -> Div {
    let t = cx.theme().clone();
    div().flex().child(
        button(id, label, ButtonKind::Primary, cx)
            .child(icon(Icon::Plus, 16., t.on_accent))
            .flex_row_reverse()
            .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet(kind, None, w, cx))),
    )
}

fn report_box(title: &str, body: impl IntoElement, cx: &Context<Shell>) -> Div {
    let t = cx.theme();
    div()
        .mt(space::S2)
        .p(space::S4)
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(t.hairline_strong)
        .bg(t.raised)
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(title.to_owned()))
        .child(body)
}

fn line(title: &str, detail: &str, cx: &Context<Shell>) -> Div {
    let t = cx.theme();
    div()
        .flex()
        .flex_wrap()
        .gap_x(space::S2)
        .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(title.to_owned()))
        .child(div().text_size(px(14.)).text_color(t.text_secondary).child(detail.to_owned()))
}

/// Titre posé sur une miniature (trois lignes au plus, comme le canvas de la 0.8.2).
fn thumb_title(text: &str, left: f32, top: f32, width: f32, size: f32) -> Div {
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .max_h(px(size * 1.05 * 3.))
        .overflow_hidden()
        .text_size(px(size))
        .line_height(px(size * 1.05))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(rgb(0xfffbf5))
        .child(text.to_owned())
}
