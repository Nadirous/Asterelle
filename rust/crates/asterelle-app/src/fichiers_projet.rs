//! « Fichiers du projet » : liste du dossier, corbeille, archive ZIP des notes et import d’un projet.

use std::path::Path;

use asterelle_studios::project_zip::{self, Bundle};
use asterelle_studios::projects::Project;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::actions::Op;
use crate::forms::{Form, FormEvent, Kind, Submit};
use crate::{Notice, Shell};

/// Notes montrées avant un import ; la 0.8.2 en montre autant.
const PREVIEW: usize = 20;
const UNSAVED: &str = "Enregistre tes modifications avant de déplacer cet élément.";

#[derive(Clone, Debug, PartialEq)]
pub enum Sheet {
    /// Chemins relatifs au dossier du projet.
    Files { project: Project, files: Vec<String> },
    TrashFile { project: Project, file: String },
    TrashProject { project: Project },
    Import { bundle: Bundle, vault: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Close,
    Open(String),
    AskFile { project: Project, file: String },
    File { project: Project, file: String },
    AskProject(Project),
    Project(Project),
    Export(Project),
    Import(Bundle),
}

fn is_note(path: &str) -> bool {
    path.to_lowercase().ends_with(".md")
}

impl Sheet {
    pub(crate) fn title(&self) -> SharedString {
        match self {
            Sheet::Files { .. } => "Fichiers du projet",
            Sheet::TrashFile { .. } => "Mettre à la corbeille",
            Sheet::TrashProject { .. } => "Mettre le projet à la corbeille",
            Sheet::Import { .. } => "Confirmer l’import",
        }
        .into()
    }

    pub(crate) fn confirm(&self) -> &'static str {
        match self {
            Sheet::Files { .. } => "Fermer",
            Sheet::TrashFile { .. } | Sheet::TrashProject { .. } => "Mettre à la corbeille",
            Sheet::Import { .. } => "Importer le projet",
        }
    }

    pub(crate) fn act(&self) -> Act {
        match self {
            Sheet::Files { .. } => Act::Close,
            Sheet::TrashFile { project, file } => Act::File { project: project.clone(), file: file.clone() },
            Sheet::TrashProject { project } => Act::Project(project.clone()),
            Sheet::Import { bundle, .. } => Act::Import(bundle.clone()),
        }
    }

    pub(crate) fn size(&self) -> (f32, f32) {
        match self {
            Sheet::Files { files, .. } => (680., (260. + 40. * files.len() as f32).clamp(320., 640.)),
            Sheet::Import { bundle, .. } => (560., 260. + 24. * bundle.notes.len().min(PREVIEW) as f32),
            _ => (520., 280.),
        }
    }

    pub(crate) fn body(&self, body: Div, cx: &mut Context<Form>) -> Div {
        let t = cx.theme().clone();
        let line = |text: String| div().text_size(px(14.)).text_color(t.text_secondary).child(text);
        match self {
            Sheet::TrashFile { file, .. } => {
                body.child(line(format!("Le fichier « {} » ira dans la corbeille.", file.rsplit('/').next().unwrap_or(file)))).child(line(BACK.into()))
            }
            Sheet::TrashProject { project } => {
                body.child(line(format!("Le projet « {} » et tout son dossier iront dans la corbeille.", project.title))).child(line(BACK.into()))
            }
            Sheet::Import { bundle, vault } => {
                let n = bundle.notes.len();
                let mut list = div().flex().flex_col().gap(space::S1);
                for (path, _) in bundle.notes.iter().take(PREVIEW) {
                    list = list.child(div().text_size(px(13.)).text_color(t.text).child(path[bundle.project.folder.len() + 1..].to_owned()));
                }
                body.child(div().text_size(px(16.)).text_color(t.text).child(bundle.project.title.clone()))
                    .child(line(format!("{n} {} dans le coffre « {vault} »", if n == 1 { "note sera ajoutée" } else { "notes seront ajoutées" })))
                    .child(list)
                    .when(n > PREVIEW, |d| d.child(div().text_size(px(13.)).text_color(t.text_muted).child(format!("et {} autres", n - PREVIEW))))
            }
            Sheet::Files { project, files } => {
                let mut rows = div().flex().flex_col();
                for (i, file) in files.iter().enumerate() {
                    let (path, asked) = (format!("{}/{file}", project.folder), Act::AskFile { project: project.clone(), file: file.clone() });
                    rows = rows.child(
                        div()
                            .id(("fichier-projet", i))
                            .role(Role::ListItem)
                            .aria_label(file.clone())
                            .h(px(40.))
                            .flex_none()
                            .px(space::S2)
                            .rounded(radius::ROW)
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .hover(|s| s.bg(t.raised))
                            .child(icon(Icon::File, 16., t.text_muted))
                            .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(14.)).text_color(t.text).child(file.clone()))
                            .when(is_note(file), |d| {
                                d.child(button(("ouvrir-fichier", i), "Ouvrir", ButtonKind::Ghost, cx).on_click(cx.listener(move |_, _, _, cx| send(Act::Open(path.clone()), cx))))
                            })
                            .child(
                                icon_button(SharedString::from(format!("jeter-fichier-{i}")), Icon::Trash, format!("Mettre {file} à la corbeille"), cx)
                                    .on_click(cx.listener(move |_, _, _, cx| send(asked.clone(), cx))),
                            ),
                    );
                }
                body.child(line(project.title.clone())).when(files.is_empty(), |d| d.child(line("Aucun fichier ajouté au projet".into()))).child(rows)
            }
        }
    }

    /// Actions du pied de la liste, à gauche de « Fermer ».
    pub(crate) fn extra(&self, cx: &mut Context<Form>) -> Vec<AnyElement> {
        let Sheet::Files { project, .. } = self else { return Vec::new() };
        let (kept, gone) = (project.clone(), project.clone());
        vec![
            button("jeter-projet", "Mettre le projet à la corbeille", ButtonKind::Ghost, cx)
                .on_click(cx.listener(move |_, _, _, cx| send(Act::AskProject(gone.clone()), cx)))
                .into_any_element(),
            button("exporter-projet", "Exporter les notes du projet en ZIP", ButtonKind::Secondary, cx)
                .on_click(cx.listener(move |_, _, _, cx| send(Act::Export(kept.clone()), cx)))
                .into_any_element(),
        ]
    }
}

const BACK: &str = if cfg!(windows) { "Tu pourras le retrouver dans la corbeille Windows." } else { "Tu pourras le retrouver dans la corbeille du système." };

fn send(act: Act, cx: &mut Context<Form>) {
    cx.emit(FormEvent::Submit(Submit::ProjectFiles(act)));
}

impl Shell {
    fn files_problem(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem: true });
        cx.notify();
    }

    /// Ouvre la liste des fichiers du projet, relue sur le disque.
    pub fn open_project_files(&mut self, project: &Project, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<String> = match &self.store {
            Some(s) => {
                asterelle_studios::game_assets::scan_files(s.root(), &project.folder).iter().filter_map(|f| f["path"].as_str().map(str::to_owned)).collect()
            }
            None => self.vault.notes().iter().filter(|n| project.contains(&n.path)).map(|n| n.path.clone()).collect(),
        };
        let files = paths.iter().filter(|p| **p != project.path).map(|p| p[project.folder.len() + 1..].to_owned()).collect();
        self.open_form(Kind::ProjectFiles(Box::new(Sheet::Files { project: project.clone(), files })), window, cx);
    }

    pub(crate) fn project_files_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let ask = |sheet| Kind::ProjectFiles(Box::new(sheet));
        match act {
            Act::Close => {}
            Act::Open(path) => self.open_path(&path, window, cx),
            Act::AskFile { project, file } => self.open_form(ask(Sheet::TrashFile { project, file }), window, cx),
            Act::AskProject(project) => self.open_form(ask(Sheet::TrashProject { project }), window, cx),
            Act::File { project, file } => {
                let path = format!("{}/{file}", project.folder);
                self.leave_editor(cx);
                if self.drafts.get(&path).is_some() {
                    return self.files_problem(UNSAVED, cx);
                }
                let rev = self.note_at(&path).map(|n| self.revs.get(n.0).cloned().unwrap_or_default());
                let op = match rev {
                    Some(rev) => Op::Trash { path, rev },
                    None => Op::TrashFile { path },
                };
                self.apply_op(op, None, "Fichier mis à la corbeille", window, cx);
            }
            Act::Project(project) => self.trash_project(&project, window, cx),
            Act::Export(project) => self.export_project(&project, cx),
            Act::Import(bundle) => {
                let main = bundle.project.path.clone();
                let opened = main.clone();
                self.apply_op_then(
                    Op::Import { main, notes: bundle.notes },
                    None,
                    "Projet importé",
                    Some(Box::new(move |this, ok, cx| {
                        if ok {
                            this.projets.open = Some(opened);
                            cx.notify();
                        }
                    })),
                    window,
                    cx,
                );
            }
        }
    }

    fn trash_project(&mut self, project: &Project, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_editor(cx);
        if self.vault.notes().iter().any(|n| project.contains(&n.path) && self.drafts.get(&n.path).is_some()) {
            return self.files_problem(UNSAVED, cx);
        }
        // Une mission peut écrire dans ce dossier : attendre sa fin, comme la 0.8.2.
        if self.coworking.as_ref().is_some_and(|c| c.read(cx).desk.busy()) {
            return self.files_problem("Attends la fin de la mission Claude avant de déplacer ce projet.", cx);
        }
        let Some(note) = self.note_at(&project.path) else { return self.files_problem("Ce projet n’est plus disponible.", cx) };
        if let (Some(bridge), Some(store)) = (&self.projets.bridge, &self.store) {
            bridge.stop_project(&store.root().to_string_lossy(), &project.path);
        }
        let rev = self.revs.get(note.0).cloned().unwrap_or_default();
        let path = project.path.clone();
        self.apply_op_then(
            Op::TrashProject { path: path.clone(), rev },
            None,
            "Projet mis à la corbeille",
            Some(Box::new(move |this, ok, cx| {
                if ok && this.projets.open.as_deref() == Some(path.as_str()) {
                    this.close_project(cx);
                }
            })),
            window,
            cx,
        );
    }

    /// Archive des notes, brouillons compris.
    pub fn project_archive(&self, project: &Project) -> Result<Vec<u8>, String> {
        let notes = self.vault.notes().iter().enumerate().filter(|(_, n)| project.contains(&n.path));
        project_zip::pack(&project.path, notes.map(|(i, n)| (n.path.clone(), self.written_text(asterelle_core::NoteId(i)))).collect())
    }

    fn export_project(&mut self, project: &Project, cx: &mut Context<Self>) {
        let bytes = match self.project_archive(project) {
            Ok(b) => b,
            Err(e) => return self.files_problem(e, cx),
        };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&format!("{} - Notes Asterelle.zip", project.title)));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = cx.background_spawn(async move { std::fs::write(path, bytes) }).await;
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: project_zip::EXPORTED.into(), problem: false },
                    Err(e) => Notice { text: format!("L’archive n’a pas pu être écrite : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn pick_project_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choisir le ZIP du projet".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| this.check_project_archive(&path, window, cx));
        })
        .detach();
    }

    /// Lit un ZIP de projet et montre ce qu’il ajouterait ; rien n’est écrit avant la confirmation.
    pub fn check_project_archive(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= project_zip::MAX_ARCHIVE);
        let read = if small { std::fs::read(path).map_err(|e| e.to_string()) } else { Err(project_zip::TOO_BIG.to_owned()) };
        match read.and_then(|bytes| project_zip::unpack(&bytes)) {
            Ok(bundle) => {
                let vault = self.store.as_ref().and_then(|s| s.root().file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "Démonstration".into());
                self.open_form(Kind::ProjectFiles(Box::new(Sheet::Import { bundle, vault })), window, cx);
            }
            Err(e) => self.files_problem(e, cx),
        }
    }
}
