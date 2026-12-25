//! « Versions du projet » d’un projet Jeu ou Roblox (classe `vT` de la 0.8.2) : points de retour
//! gardés dans le profil, comparaison avec les fichiers actuels ou une autre version, textes côte à
//! côte, vérification des copies, archive ZIP portable, vérification d’un transfert et restauration
//! choisie, précédée d’un point « Avant de restaurer ».

use std::collections::BTreeSet;
use std::path::PathBuf;

use asterelle_studios::carnet::fr_number;
use asterelle_studios::projects::Project;
use asterelle_studios::snapshots::{self as sn, Meta, Row, Scope, Snapshots, Transfer, Version};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Lignes de texte montrées au plus pour chaque côté d’une comparaison.
const SHOWN_LINES: usize = 400;

/// Résultat affiché sous la comparaison.
pub(crate) enum Report {
    Verified(usize, Vec<(String, String)>),
    Diff { file: String, state: &'static str, before: Option<Meta>, after: Option<Meta>, text: Option<(String, String)> },
    Transfer(Transfer),
}

pub(crate) struct VersionsState {
    pub project: String,
    pub versions: Vec<Version>,
    pub selected: String,
    /// `current` ou l’identifiant d’une autre version.
    pub reference: String,
    /// Lignes comparées (vide pendant la lecture).
    pub rows: Option<Vec<Row>>,
    /// Fichiers cochés pour la restauration.
    pub checked: BTreeSet<String>,
    /// Fichiers et empreintes vus à la comparaison, en attente de confirmation.
    pub pending: Vec<(String, Option<String>)>,
    pub report: Option<Report>,
    /// Une écriture (point de retour ou restauration) est en cours.
    pub busy: bool,
    /// Numéro de la dernière demande : une réponse plus ancienne est ignorée.
    request: u64,
}

fn kind_label(kind: &str) -> &'static str {
    sn::KINDS.iter().find(|(k, _)| *k == kind).map_or("", |(_, l)| l)
}

fn state_label(state: &str) -> &'static str {
    sn::STATES.iter().find(|(k, _)| *k == state).map_or("", |(_, l)| l)
}

/// « 18/12/2026 16:13 » comme `Intl.DateTimeFormat('fr', {dateStyle: 'short', timeStyle: 'short'})`.
fn when(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string()).unwrap_or_default()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Shell {
    /// Dépôt des versions (profil) et projet suivi : racine du coffre et dossier.
    fn versions_place(&self) -> Option<(Snapshots, PathBuf, String)> {
        let st = self.projets.versions.as_ref()?;
        let root = self.store.as_ref()?.root().to_path_buf();
        let folder = Project::from_path(&st.project)?.folder;
        let profile = match &self.profile {
            Some((dir, _)) => dir.join("Versions de projets"),
            None => std::env::temp_dir().join(format!("asterelle-versions-{}", std::process::id())),
        };
        Some((Snapshots::new(profile), root, folder))
    }

    /// Lance `job` hors du fil de l’interface, puis `then` si la fenêtre est toujours ouverte.
    fn versions_job<T: Send + 'static>(
        &mut self,
        job: impl FnOnce(&Snapshots, &Scope) -> anyhow::Result<T> + Send + 'static,
        then: impl FnOnce(&mut Shell, T, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some((snaps, root, folder)) = self.versions_place() else { return };
        let Some(st) = self.projets.versions.as_mut() else { return };
        st.request += 1;
        let (request, project) = (st.request, st.project.clone());
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { job(&snaps, &Scope { root: &root, folder: &folder }) }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(st) = this.projets.versions.as_mut() else { return };
                if st.project != project || st.request != request {
                    return;
                }
                st.busy = false;
                match result {
                    Ok(value) => then(this, value, cx),
                    Err(e) => this.versions_notice(e.to_string(), true, cx),
                }
            });
        })
        .detach();
    }

    fn versions_notice(&mut self, text: impl Into<String>, problem: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into().into(), problem });
        cx.notify();
    }

    pub fn open_versions(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.versions = Some(VersionsState {
            project: project.to_owned(),
            versions: Vec::new(),
            selected: String::new(),
            reference: "current".into(),
            rows: None,
            checked: BTreeSet::new(),
            pending: Vec::new(),
            report: None,
            busy: false,
            request: 0,
        });
        self.go(crate::View::Projets, window, cx);
        self.load_versions(cx);
    }

    /// Nombre de versions et de fichiers différents de la comparaison affichée.
    pub fn versions_summary(&self) -> Option<(usize, usize)> {
        let st = self.projets.versions.as_ref()?;
        Some((st.versions.len(), st.rows.as_ref().map_or(0, |r| r.iter().filter(|r| r.state != "same").count())))
    }

    pub fn close_versions(&mut self, cx: &mut Context<Self>) {
        self.projets.versions = None;
        cx.notify();
    }

    /// Relit la liste des versions puis la comparaison.
    pub fn load_versions(&mut self, cx: &mut Context<Self>) {
        self.versions_job(
            |snaps, scope| snaps.versions(scope),
            |this, versions, cx| {
                if let Some(st) = this.projets.versions.as_mut() {
                    if !versions.iter().any(|v| v.id == st.selected) {
                        st.selected = versions.first().map(|v| v.id.clone()).unwrap_or_default();
                    }
                    st.versions = versions;
                }
                this.compare_versions(cx);
            },
            cx,
        );
    }

    fn compare_versions(&mut self, cx: &mut Context<Self>) {
        let Some(st) = self.projets.versions.as_mut() else { return };
        st.checked.clear();
        st.report = None;
        if st.reference == st.selected || !st.versions.iter().any(|v| v.id == st.reference) {
            st.reference = "current".into();
        }
        if st.selected.is_empty() {
            st.rows = Some(Vec::new());
            return cx.notify();
        }
        st.rows = None;
        let (id, reference) = (st.selected.clone(), st.reference.clone());
        cx.notify();
        self.versions_job(
            move |snaps, scope| snaps.compare(scope, &id, &reference),
            |this, rows, cx| {
                if let Some(st) = this.projets.versions.as_mut() {
                    st.rows = Some(rows);
                }
                cx.notify();
            },
            cx,
        );
    }

    pub fn select_version(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.versions.as_mut() {
            st.selected = id.to_owned();
        }
        self.compare_versions(cx);
    }

    pub fn set_version_reference(&mut self, reference: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.versions.as_mut() {
            st.reference = reference.to_owned();
        }
        self.compare_versions(cx);
    }

    pub fn toggle_restore_file(&mut self, file: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.versions.as_mut()
            && !st.checked.remove(file)
        {
            st.checked.insert(file.to_owned());
        }
        cx.notify();
    }

    /// « Enregistrer un point de retour ».
    pub fn ask_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = sn::KINDS[..2].iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
        self.open_form(Kind::Version { kind: Choice { title: "Type de version".into(), options, selected: 0 } }, window, cx);
    }

    pub fn create_version(&mut self, name: &str, kind: &str, cx: &mut Context<Self>) {
        let Some(st) = self.projets.versions.as_mut() else { return };
        if st.busy {
            return self.versions_notice("Attends la fin de l’enregistrement en cours.", true, cx);
        }
        st.busy = true;
        let (name, kind) = (name.to_owned(), kind.to_owned());
        self.versions_job(
            move |snaps, scope| snaps.create(scope, &name, &kind),
            |this, versions, cx| {
                if let Some(st) = this.projets.versions.as_mut() {
                    st.selected = versions.first().map(|v| v.id.clone()).unwrap_or_default();
                    st.reference = "current".into();
                    st.versions = versions;
                }
                this.compare_versions(cx);
                this.versions_notice("Point de retour enregistré.", false, cx);
            },
            cx,
        );
    }

    /// « Restaurer les fichiers choisis » : refusé si un fichier choisi est en cours d’écriture.
    pub fn ask_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editing = self.editor.as_ref().map(|e| e.read(cx).text().to_owned());
        let open = self.vault.notes().get(self.note.0).map(|n| (n.path.clone(), n.text.clone()));
        let Some(st) = self.projets.versions.as_mut() else { return };
        let Some(rows) = st.rows.as_ref() else { return };
        let selection: Vec<(String, Option<String>)> =
            rows.iter().filter(|r| st.checked.contains(&r.file)).map(|r| (r.file.clone(), r.after.as_ref().map(|m| m.hash.clone()))).collect();
        if selection.is_empty() {
            return;
        }
        let draft = matches!((&editing, &open), (Some(text), Some((path, saved))) if text != saved && selection.iter().any(|(f, _)| f == path));
        if draft || selection.iter().any(|(f, _)| self.drafts.get(f).is_some()) {
            return self.versions_notice("Enregistre ou résous le brouillon des fichiers choisis avant de les restaurer.", true, cx);
        }
        let folder = Project::from_path(&st.project).map(|p| p.folder).unwrap_or_default();
        let files = selection.iter().map(|(f, _)| f.get(folder.len() + 1..).unwrap_or(f).to_owned()).collect();
        st.pending = selection;
        self.open_form(Kind::VersionRestore { files }, window, cx);
    }

    pub fn restore_versions(&mut self, cx: &mut Context<Self>) {
        let Some(st) = self.projets.versions.as_mut() else { return };
        if st.busy || st.pending.is_empty() {
            return;
        }
        st.busy = true;
        let (id, selection) = (st.selected.clone(), std::mem::take(&mut st.pending));
        self.versions_job(
            move |snaps, scope| snaps.restore(scope, &id, &selection),
            |this, (restored, _), cx| {
                this.reload(cx);
                this.load_versions(cx);
                this.versions_notice(format!("{} {}", restored, if restored == 1 { "fichier restauré." } else { "fichiers restaurés." }), false, cx);
            },
            cx,
        );
    }

    /// « Vérifier les copies ».
    pub fn verify_version(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.projets.versions.as_ref().map(|st| st.selected.clone()) else { return };
        self.versions_job(
            move |snaps, scope| snaps.verify(scope, &id),
            |this, (checked, problems), cx| {
                if let Some(st) = this.projets.versions.as_mut() {
                    st.report = Some(Report::Verified(checked, problems));
                }
                cx.notify();
            },
            cx,
        );
    }

    /// « Comparer » un fichier : tailles, empreintes et textes côte à côte.
    pub fn show_version_diff(&mut self, file: &str, cx: &mut Context<Self>) {
        let Some(st) = self.projets.versions.as_ref() else { return };
        let Some(row) = st.rows.as_ref().and_then(|rows| rows.iter().find(|r| r.file == file)).cloned() else { return };
        let (id, reference, path) = (st.selected.clone(), st.reference.clone(), file.to_owned());
        self.versions_job(
            move |snaps, scope| snaps.text_diff(scope, &id, &path, &reference),
            move |this, text, cx| {
                if let Some(st) = this.projets.versions.as_mut() {
                    st.report = Some(Report::Diff { file: row.file, state: row.state, before: row.before, after: row.after, text });
                }
                cx.notify();
            },
            cx,
        );
    }

    /// « Exporter le projet en ZIP ».
    pub fn export_version_archive(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some("Projet Asterelle.zip"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let _ = this.update(cx, |this, cx| this.export_version_archive_to(path, cx));
        })
        .detach();
    }

    pub fn export_version_archive_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(id) = self.projets.versions.as_ref().map(|st| st.selected.clone()) else { return };
        self.versions_job(
            move |snaps, scope| {
                let data = snaps.portable(scope, &id)?;
                std::fs::write(&path, data)?;
                Ok(())
            },
            |this, (), cx| this.versions_notice("Archive du projet exportée.", false, cx),
            cx,
        );
    }

    /// « Vérifier un transfert » : dossier décompressé choisi par l’utilisateur.
    pub fn ask_transfer(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choisir le dossier décompressé".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = paths.await else { return };
            let Some(folder) = paths.pop() else { return };
            let _ = this.update(cx, |this, cx| this.verify_transfer_at(folder, cx));
        })
        .detach();
    }

    pub fn verify_transfer_at(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.versions_job(
            move |_, _| sn::verify_transfer(&folder),
            |this, transfer, cx| {
                if let Some(st) = this.projets.versions.as_mut() {
                    st.report = Some(Report::Transfer(transfer));
                }
                cx.notify();
            },
            cx,
        );
    }

    pub(crate) fn render_versions(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_versions(cx)));
        let page = div().id("versions").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.versions.as_ref() else { return div().into_any_element() };
        let Some(project) = Project::from_path(&st.project) else { return page.child(div().flex().child(back)).into_any_element() };
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Versions du projet", cx));
        let mut header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S3)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)));
        if self.store.is_none() {
            return page
                .child(div().flex().child(back))
                .child(header)
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(t.text_secondary)
                        .child(tr("La sauvegarde des versions de code et de médias est disponible pour un coffre ouvert sur le disque", cx)),
                )
                .into_any_element();
        }
        header = header.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(
                    button("verifier-transfert", "Vérifier un transfert", ButtonKind::Secondary, cx)
                        .child(icon(Icon::Check, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, _, cx| this.ask_transfer(cx))),
                )
                .child(
                    button("nouveau-point", "Enregistrer un point de retour", ButtonKind::Primary, cx)
                        .child(icon(Icon::Plus, 16., t.on_accent))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, w, cx| this.ask_version(w, cx))),
                ),
        );
        let layout = div().flex().flex_wrap().items_start().gap(space::S4).child(self.versions_list(cx)).child(self.versions_comparison(&project.folder, cx));
        page.child(div().flex().child(back)).child(header).child(layout).into_any_element()
    }

    fn versions_list(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let mut out = card("versions-liste", "Versions", cx).w(px(340.)).flex_none().aria_label(tr("Points de retour", cx));
        let Some(st) = self.projets.versions.as_ref() else { return out };
        if st.versions.is_empty() {
            return out.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Aucun point de retour pour ce projet", cx)));
        }
        for (i, v) in st.versions.iter().enumerate() {
            let on = v.id == st.selected;
            let id = v.id.clone();
            out = out.child(
                div()
                    .id(("version", i))
                    .role(gpui::Role::Button)
                    .aria_label(v.name.clone())
                    .aria_selected(on)
                    .tab_index(0)
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(if on { t.hairline_strong } else { gpui::transparent_black() })
                    .when(on, |d| d.bg(t.raised))
                    .hover(|d| d.bg(t.raised_hover))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(v.name.clone()))
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!("{} · {}", kind_label(&v.kind), when(v.at))))
                    .child(meta(format!("{} · {} Mo", plural(v.count(), "fichier", "fichiers"), fr_number(v.size() as f64 / 1e6)), cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_version(&id, cx))),
            );
        }
        out
    }

    fn versions_comparison(&self, folder: &str, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let Some(st) = self.projets.versions.as_ref() else { return div().id("versions-comparaison") };
        let Some(version) = st.versions.iter().find(|v| v.id == st.selected) else {
            return card("versions-comparaison", "Comparaison", cx)
                .flex_1()
                .min_w(px(420.))
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Enregistre une version du projet pour comparer ses fichiers", cx)));
        };
        let short = |file: &str| file.get(folder.len() + 1..).unwrap_or(file).to_owned();
        let current = st.reference == "current";
        let mut out = card("versions-comparaison", &version.name, cx).flex_1().min_w(px(420.)).aria_label(tr("Comparaison des versions", cx));
        out = out.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(space::S2)
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(kind_label(&version.kind)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::S2)
                        .child(
                            button("verifier-copies", "Vérifier les copies", ButtonKind::Secondary, cx)
                                .child(icon(Icon::Check, 16., t.text_secondary))
                                .flex_row_reverse()
                                .on_click(cx.listener(|this, _, _, cx| this.verify_version(cx))),
                        )
                        .child(
                            button("exporter-zip", "Exporter le projet en ZIP", ButtonKind::Secondary, cx)
                                .child(icon(Icon::Download, 16., t.text_secondary))
                                .flex_row_reverse()
                                .on_click(cx.listener(|this, _, _, cx| this.export_version_archive(cx))),
                        ),
                ),
        );
        let mut refs = div().id("comparer-avec").flex().flex_wrap().gap(space::S2).aria_label(tr("Comparer avec", cx));
        let others = st.versions.iter().filter(|v| v.id != version.id);
        for (i, (id, label)) in
            std::iter::once(("current".to_owned(), "Fichiers actuels".to_owned())).chain(others.map(|v| (v.id.clone(), v.name.clone()))).enumerate()
        {
            let on = id == st.reference;
            refs = refs.child(
                button(("reference", i), label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_version_reference(&id, cx))),
            );
        }
        out = out.child(div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Comparer avec", cx))).child(refs));
        let any = !st.checked.is_empty();
        out = out.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(space::S2)
                .child(button("actualiser", "Actualiser les différences", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.load_versions(cx))))
                .when(current, |d| {
                    d.child(
                        button("restaurer", "Restaurer les fichiers choisis", if any { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                            .when(!any, |b| b.opacity(0.55))
                            .on_click(cx.listener(|this, _, w, cx| this.ask_restore(w, cx))),
                    )
                }),
        );
        let Some(rows) = st.rows.as_ref() else {
            return out.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Comparaison des fichiers…", cx)));
        };
        let different = rows.iter().filter(|r| r.state != "same").count();
        out = out.child(meta(format!("{different} fichiers différents sur {}", rows.len()), cx));
        if let Some(report) = &st.report {
            out = out.child(self.versions_report(report, folder, cx));
        }
        let mut list = div().flex().flex_col();
        for (i, row) in rows.iter().enumerate() {
            let name = short(&row.file);
            let restorable = current && row.before.is_some() && row.state != "same";
            let on = st.checked.contains(&row.file);
            let (file, open) = (row.file.clone(), row.file.clone());
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .py(space::S2)
                    .border_b_1()
                    .border_color(t.hairline)
                    .child(if restorable {
                        div()
                            .id(("restaurer-fichier", i))
                            .role(gpui::Role::CheckBox)
                            .aria_label(format!("Restaurer {name}"))
                            .aria_selected(on)
                            .tab_index(0)
                            .cursor_pointer()
                            .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 18., if on { t.accent } else { t.text_muted }))
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_restore_file(&file, cx)))
                            .into_any_element()
                    } else {
                        div().w(px(18.)).into_any_element()
                    })
                    .child(div().flex_1().min_w_0().flex().flex_col().child(div().text_size(px(14.)).text_color(t.text).child(name.clone())).child(
                        div().text_size(px(13.)).text_color(if row.state == "same" { t.text_muted } else { t.text_secondary }).child(state_label(row.state)),
                    ))
                    .when(row.state != "same", |d| {
                        d.child(
                            button(("comparer-fichier", i), "Comparer", ButtonKind::Ghost, cx)
                                .aria_label(format!("Comparer {name}"))
                                .child(icon(Icon::File, 16., t.text_secondary))
                                .flex_row_reverse()
                                .on_click(cx.listener(move |this, _, _, cx| this.show_version_diff(&open, cx))),
                        )
                    }),
            );
        }
        out.child(list)
    }

    fn versions_report(&self, report: &Report, folder: &str, cx: &Context<Self>) -> Div {
        let t = cx.theme();
        let short = |file: &str| file.get(folder.len() + 1..).unwrap_or(file).to_owned();
        let text = |s: String| div().text_size(px(14.)).text_color(t.text_secondary).child(s);
        let (title, body) = match report {
            Report::Verified(checked, problems) if problems.is_empty() => {
                ("Copies vérifiées".to_owned(), div().child(text(format!("{checked} fichiers vérifiés. Les empreintes correspondent."))))
            }
            Report::Verified(_, problems) => (
                "Copies à vérifier".to_owned(),
                div().flex().flex_col().gap(space::S1).children(problems.iter().map(|(f, m)| text(format!("{} · {m}", short(f))))),
            ),
            Report::Transfer((project, checked, problems)) => {
                let mut body = div().flex().flex_col().gap(space::S1).child(text(format!("{project} · {checked} fichiers vérifiés")));
                if problems.is_empty() {
                    body = body.child(text("Tous les fichiers attendus correspondent au manifeste.".into()));
                }
                for (path, kind) in problems {
                    body = body.child(text(format!("{path} · {}", if *kind == "missing" { "Manquant" } else { "Modifié" })));
                }
                ("Intégrité du transfert".to_owned(), body)
            }
            Report::Diff { file, state, before, after, text: texts } => {
                let side = |heading: &str, m: &Option<Meta>, content: Option<&String>| {
                    let size = m.as_ref().map_or("Fichier absent".to_owned(), |m| format!("{} octets · SHA-256 {}", fr_number(m.size as f64), m.hash));
                    let mut col = div()
                        .flex_1()
                        .min_w(px(240.))
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(heading.to_owned()))
                        .child(div().text_size(px(12.)).font_family(font::MONO).text_color(t.text_muted).child(size));
                    if let Some(content) = content {
                        let lines: Vec<&str> = content.lines().collect();
                        let mut shown = lines[..lines.len().min(SHOWN_LINES)].join("\n");
                        if lines.len() > SHOWN_LINES {
                            shown.push_str(&format!("\n… {} lignes de plus", lines.len() - SHOWN_LINES));
                        }
                        col = col.child(
                            div()
                                .p(space::S3)
                                .rounded(radius::CONTROL)
                                .bg(t.page)
                                .border_1()
                                .border_color(t.hairline)
                                .font_family(font::MONO)
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(t.text)
                                .child(shown),
                        );
                    }
                    col
                };
                let body = div().flex().flex_col().gap(space::S3).child(text(state_label(state).to_owned())).child(
                    div().flex().flex_wrap().gap(space::S4).child(side("Version choisie", before, texts.as_ref().map(|t| &t.0))).child(side(
                        "Référence de comparaison",
                        after,
                        texts.as_ref().map(|t| &t.1),
                    )),
                );
                (short(file), body)
            }
        };
        div()
            .p(space::S4)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(t.hairline_strong)
            .bg(t.raised)
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(title))
            .child(body)
    }
}

/// Carte d’une colonne de l’écran.
fn card(id: &'static str, heading: &str, cx: &Context<Shell>) -> gpui::Stateful<Div> {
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
        .child(div().text_size(px(20.)).text_color(t.text).child(heading.to_owned()))
}
