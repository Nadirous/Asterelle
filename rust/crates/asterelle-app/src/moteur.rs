//! « Unity et Unreal » (classe `w` du chunk `engine-project` de la 0.8.2) : prépare un projet
//! de moteur à partir des niveaux 2D ou de la scène 3D du jeu, en ZIP ou dans un dossier choisi, puis lance le moteur.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use asterelle_studios::engine::{self, ENGINES, Engine};
use asterelle_studios::levels::Level;
use asterelle_studios::projects::{Project, Template};
use asterelle_studios::scene3d;
use asterelle_studios::scene3d_view::Stage;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::{DOCK_ZONE, Shell, TOP_BAR};

pub struct EngineState {
    pub project: String,
    pub engine: Engine,
    /// Contenu choisi : la scène 3D plutôt que les niveaux 2D.
    scene: bool,
    /// Scène relue seulement quand le coffre change.
    loaded: RefCell<Option<Loaded>>,
    pub status: String,
    pub busy: bool,
}

struct Loaded {
    vault: Arc<asterelle_core::Vault>,
    text: String,
    scene: EngineScene,
}

/// Note vérifiée et maillages ; `None` sans volume à exporter.
type EngineScene = Option<Rc<(Value, Stage)>>;

/// Réglage où la 0.8.2 retient l’exécutable de chaque moteur (`settings.gameEditors`).
const EDITORS: &str = "gameEditors";

/// `checkedEngineExecutable` : fichier exécutable au nom attendu, sinon `None`.
pub fn checked_executable(engine: Engine, path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || !engine.executable_ok(path) || !path.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if std::fs::metadata(path).ok()?.permissions().mode() & 0o111 == 0 {
            return None;
        }
    }
    // Windows ne sait lancer qu’un `.exe` : un autre fichier échouerait à l’ouverture du projet.
    #[cfg(windows)]
    if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("exe")) {
        return None;
    }
    Some(path.to_path_buf())
}

/// `launchEngineProject` : lance le moteur détaché, dans le dossier du projet.
pub fn launch(engine: Engine, program: &Path, location: &Path) -> std::io::Result<()> {
    let mut command = std::process::Command::new(program);
    match engine {
        Engine::Unity => command.arg("-projectPath").arg(location),
        Engine::Unreal => command.arg(location.join("AsterelleGame.uproject")),
    };
    command.current_dir(location).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    command.spawn().map(drop)
}

impl Shell {
    pub fn open_engine(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        if Project::from_path(project).is_none_or(|p| p.template != Template::Game) {
            return;
        }
        self.projets.open = Some(project.to_owned());
        self.projets.engine = Some(EngineState { project: project.to_owned(), engine: Engine::Unity, scene: false, loaded: RefCell::default(), status: String::new(), busy: false });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_engine(&mut self, cx: &mut Context<Self>) {
        self.projets.engine = None;
        cx.notify();
    }

    pub fn set_engine(&mut self, engine: Engine, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.engine.as_mut().filter(|st| !st.busy) {
            st.engine = engine;
            cx.notify();
        }
    }

    pub fn set_engine_scene(&mut self, scene: bool, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.engine.as_mut().filter(|st| !st.busy) {
            st.scene = scene;
            cx.notify();
        }
    }

    /// Scène 3D du projet, si elle contient au moins un volume.
    pub fn engine_scene(&self) -> EngineScene {
        let st = self.projets.engine.as_ref()?;
        let mut cache = st.loaded.borrow_mut();
        if let Some(l) = cache.as_ref().filter(|l| Arc::ptr_eq(&l.vault, &self.vault)) {
            return l.scene.clone();
        }
        let (_, text) = self.scene_note_of(&st.project)?;
        let kept = cache.take().filter(|l| l.text == text).map(|l| l.scene);
        let scene = kept.unwrap_or_else(|| {
            let book = scene3d::read(&text).ok().filter(|b| b["objects"].as_array().is_some_and(|a| !a.is_empty()))?;
            let stage = Stage::new(&book);
            Some(Rc::new((book, stage)))
        });
        *cache = Some(Loaded { vault: self.vault.clone(), text, scene: scene.clone() });
        scene
    }

    /// Niveaux du projet, titre de la note et niveau relu (les notes illisibles sont écartées).
    pub fn engine_levels(&self) -> Vec<(String, Level)> {
        let Some(project) = self.projets.engine.as_ref().and_then(|st| Project::from_path(&st.project)) else { return Vec::new() };
        let notes = self.vault.notes();
        self.project_levels(&project)
            .into_iter()
            .filter_map(|(path, title)| {
                let text = &notes.iter().find(|n| n.path == path)?.text;
                Some((title, Level::parse(text)?))
            })
            .collect()
    }

    fn engine_status(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.engine.as_mut() {
            st.status = text.into();
        }
        cx.notify();
    }

    /// Fichiers du projet pour le moteur choisi, ou le message de la 0.8.2.
    fn engine_files(&self) -> Result<(Engine, String, engine::Files), String> {
        let st = self.projets.engine.as_ref().ok_or("Le projet actif a changé.")?;
        let project = Project::from_path(&st.project).filter(|_| self.vault.notes().iter().any(|n| n.path == st.project)).ok_or("Le projet actif a changé.")?;
        let (mut owned, mut scene) = (self.engine_levels(), self.engine_scene());
        // Un seul contenu par projet : celui choisi, ou le seul présent.
        if st.scene && scene.is_some() {
            owned.clear();
        } else if !owned.is_empty() {
            scene = None;
        }
        let refs: Vec<(String, &Level)> = owned.iter().map(|(t, l)| (t.clone(), l)).collect();
        let (name, files) = engine::export(Some(st.engine), &project.title, &refs, scene.as_deref().map(|(b, s)| (b, s))).map_err(str::to_owned)?;
        Ok((st.engine, name, files))
    }

    fn engine_start(&mut self, cx: &mut Context<Self>) -> Option<(Engine, String, engine::Files)> {
        if self.projets.engine.as_ref().is_none_or(|st| st.busy) {
            return None;
        }
        match self.engine_files() {
            Ok(out) => {
                if let Some(st) = self.projets.engine.as_mut() {
                    st.busy = true;
                    st.status = format!("Préparation du projet {}…", out.0.label());
                }
                cx.notify();
                Some(out)
            }
            Err(e) => {
                self.engine_status(e, cx);
                None
            }
        }
    }

    fn engine_done(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.engine.as_mut() {
            st.busy = false;
        }
        self.engine_status(text, cx);
    }

    /// « Télécharger le projet ZIP ».
    pub fn export_engine_zip(&mut self, cx: &mut Context<Self>) {
        let Some((_, name, _)) = self.engine_files().ok() else {
            if let Err(e) = self.engine_files() {
                self.engine_status(e, cx);
            }
            return;
        };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&format!("{name}.zip")));
        cx.spawn(async move |this, cx| {
            let path = match answer.await {
                Ok(Ok(Some(path))) => Some(path),
                _ => None,
            };
            let _ = this.update(cx, |this, cx| match path {
                Some(path) => this.export_engine_zip_to(path, cx),
                None => this.engine_status("Export annulé.", cx),
            });
        })
        .detach();
    }

    pub fn export_engine_zip_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some((_, name, files)) = self.engine_start(cx) else { return };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let files: Vec<(String, Vec<u8>)> = files.into_iter().map(|(p, b)| (format!("{name}/{p}"), b)).collect();
                    let zip = asterelle_core::zip::stored(&files)?;
                    anyhow::Ok(std::fs::write(&path, zip)?)
                })
                .await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.engine_done("Le ZIP du projet est prêt.", cx),
                Err(e) => this.engine_done(e.to_string(), cx),
            });
        })
        .detach();
    }

    /// « Créer et ouvrir le projet » : dossier de destination, puis le moteur.
    pub fn create_engine_project(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.engine_files() {
            return self.engine_status(e, cx);
        }
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choisir la destination du projet de jeu".into()),
        });
        cx.spawn(async move |this, cx| {
            let dir = match answer.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => Some(paths.remove(0)),
                _ => None,
            };
            let _ = this.update(cx, |this, cx| match dir {
                Some(dir) => this.create_engine_project_in(dir, cx),
                None => this.engine_status("Choix du dossier annulé.", cx),
            });
        })
        .detach();
    }

    /// Exécutable retenu pour ce moteur, s’il est toujours valable.
    pub fn engine_executable(&self, engine: Engine) -> Option<PathBuf> {
        let settings = self.settings()?;
        let s = settings.lock().unwrap();
        let path = s.values.get(EDITORS)?.get(engine.key())?.as_str()?.to_owned();
        drop(s);
        checked_executable(engine, Path::new(&path))
    }

    pub fn remember_engine_executable(&mut self, engine: Engine, path: &Path) -> bool {
        let Some(settings) = self.settings() else { return false };
        let mut s = settings.lock().unwrap();
        let mut editors = s.values.get(EDITORS).and_then(Value::as_object).cloned().unwrap_or_default();
        editors.insert(engine.key().into(), Value::from(path.to_string_lossy().into_owned()));
        s.values.insert(EDITORS.into(), Value::Object(editors));
        s.persist().is_ok()
    }

    pub fn create_engine_project_in(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        let Some((engine, name, files)) = self.engine_start(cx) else { return };
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { engine::write_project(&dir, engine, &name, &files) }).await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(location) => this.open_engine_project(engine, location, cx),
                Err(e) => this.engine_done(e.to_string(), cx),
            });
        })
        .detach();
    }

    /// Lance le moteur retenu, ou demande son exécutable ; sinon montre le dossier créé.
    fn open_engine_project(&mut self, engine: Engine, location: PathBuf, cx: &mut Context<Self>) {
        if let Some(program) = self.engine_executable(engine) {
            return self.launch_engine(engine, &program, location, cx);
        }
        let label = if engine == Engine::Unity { "Unity" } else { "UnrealEditor" };
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(format!("Choisir {label} dans le dossier du moteur installé").into()),
        });
        cx.spawn(async move |this, cx| {
            let chosen = match answer.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => checked_executable(engine, &paths.remove(0)),
                _ => None,
            };
            let _ = this.update(cx, |this, cx| match chosen {
                Some(program) => {
                    this.remember_engine_executable(engine, &program);
                    this.launch_engine(engine, &program, location, cx);
                }
                None => this.engine_created_elsewhere(location, cx),
            });
        })
        .detach();
    }

    pub fn launch_engine(&mut self, engine: Engine, program: &Path, location: PathBuf, cx: &mut Context<Self>) {
        match launch(engine, program, &location) {
            Ok(()) => self.engine_done("Projet créé. Le moteur s’ouvre.", cx),
            Err(_) => self.engine_created_elsewhere(location, cx),
        }
    }

    fn engine_created_elsewhere(&mut self, location: PathBuf, cx: &mut Context<Self>) {
        cx.reveal_path(&location);
        self.engine_done(format!("Projet créé dans {}. Ajoute-le depuis le moteur.", location.display()), cx);
    }

    pub(crate) fn render_engine(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_engine(cx)));
        let page = div().id("moteur").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.engine.as_ref() else { return div().into_any_element() };
        let (chosen, status, busy) = (st.engine, st.status.clone(), st.busy);
        let Some(project) = Project::from_path(&st.project) else { return page.child(div().flex().child(back)).into_any_element() };
        let count = self.engine_levels().len();
        let scene = self.engine_scene();
        let on_scene = scene.is_some() && (count == 0 || self.projets.engine.as_ref().is_some_and(|st| st.scene));
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(engine::TITLE);
        let page = page.child(div().flex().child(back)).child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)));
        let panel = div().max_w(px(640.)).flex().flex_col().gap(space::S4).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline);
        if count == 0 && scene.is_none() {
            let empty = div().text_size(px(14.)).line_height(px(22.)).text_color(t.text_secondary).child(engine::EMPTY);
            return page.child(panel.child(empty)).into_any_element();
        }
        let label = |text: &'static str| div().text_size(px(13.)).text_color(t.text_secondary).child(text);
        let mut choices = div().flex().gap(space::S3);
        for (i, e) in ENGINES.into_iter().enumerate() {
            let on = e == chosen;
            choices = choices.child(
                div()
                    .id(("moteur-choix", i))
                    .flex_1()
                    .flex()
                    .items_start()
                    .gap(space::S3)
                    .p(space::S3)
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(if on { t.accent } else { t.hairline })
                    .when(on, |d| d.bg(t.raised))
                    .cursor_pointer()
                    .aria_selected(on)
                    .child(
                        div()
                            .mt(px(3.))
                            .size(px(14.))
                            .flex_none()
                            .rounded_full()
                            .border_1()
                            .border_color(if on { t.accent } else { t.text_muted })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(on, |d| d.child(div().size(px(6.)).rounded_full().bg(t.accent))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(14.)).text_color(t.text).child(e.label()))
                            .child(div().text_size(px(12.)).text_color(t.text_muted).child(e.version())),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.set_engine(e, cx))),
            );
        }
        let mut content = div().flex().gap(space::S2);
        for (is_scene, label) in [(false, format!("Niveaux 2D · {count}")), (true, "Scène 3D".to_owned())] {
            if if is_scene { scene.is_none() } else { count == 0 } {
                continue;
            }
            let on = is_scene == on_scene;
            content = content.child(
                div()
                    .id(("moteur-contenu", usize::from(is_scene)))
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(if on { t.accent } else { t.hairline })
                    .when(on, |d| d.bg(t.raised))
                    .text_size(px(14.))
                    .text_color(if on { t.text } else { t.text_secondary })
                    .cursor_pointer()
                    .aria_selected(on)
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_engine_scene(is_scene, cx))),
            );
        }
        let terrain = on_scene && scene.as_ref().is_some_and(|s| !s.0["terrain"].is_null());
        let small = |text: String| div().text_size(px(13.)).line_height(px(20.)).text_color(t.text_secondary).child(text);
        let actions = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(space::S2)
            .child(
                button("moteur-zip", "Télécharger le projet ZIP", ButtonKind::Secondary, cx)
                    .when(busy, |b| b.opacity(0.5))
                    .on_click(cx.listener(|this, _, _, cx| this.export_engine_zip(cx))),
            )
            .child(
                button("moteur-ouvrir", "Créer et ouvrir le projet", ButtonKind::Primary, cx)
                    .when(busy, |b| b.opacity(0.5))
                    .on_click(cx.listener(|this, _, _, cx| this.create_engine_project(cx))),
            );
        let panel = panel
            .child(small(format!("Choisis le moteur et le contenu du projet {}.", project.title)))
            .child(div().flex().flex_col().gap(space::S2).child(label("Moteur du jeu")).child(choices))
            .child(div().flex().flex_col().gap(space::S2).child(label("Contenu")).child(content))
            .child(small(chosen.info(on_scene)))
            .when(terrain, |d| d.child(small("Le terrain sculpté reste dans la note : seuls les volumes sont exportés.".into())))
            .when(!status.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.text).child(status)))
            .child(actions);
        page.child(panel).into_any_element()
    }
}
