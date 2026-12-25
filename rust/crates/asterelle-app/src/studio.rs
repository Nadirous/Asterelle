//! « Atelier Roblox Studio » d’un projet Roblox (écran `roblox` de la 0.8.2) : places de test,
//! module Luau, liaison locale avec le plugin Studio, contrôle de la carte et scénarios rejoués.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use asterelle_studios::bridge::{AUDIT_LABELS, Bridge, Scope};
use asterelle_studios::game_tests;
use asterelle_studios::projects::Project;
use asterelle_studios::roblox::{self, Config, Place};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, meta};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::forms::Kind;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Atelier ouvert : place choisie et champs en cours d’édition.
pub(crate) struct StudioState {
    pub project: String,
    /// Place affichée (vide pour la principale).
    pub slot: String,
    /// Texte de la note quand les champs ont été remplis (repère des conflits).
    loaded: String,
    pub module: Entity<TextEditor>,
    pub title: Entity<TextEditor>,
    pub source: Entity<TextEditor>,
    pub label: Entity<TextEditor>,
    pub place: Entity<TextEditor>,
    pub audit: Entity<TextEditor>,
    /// Place Roblox existante (sinon place locale).
    pub linked: bool,
    /// Scénario choisi (identifiant).
    pub scenario: Option<String>,
    /// Parcours prêt déplié.
    pub starter: bool,
    pub busy: bool,
    scroll: gpui::ScrollHandle,
}

/// Champ de l’atelier (pour les captures et les tests).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioField {
    Module,
    Title,
    Source,
    Label,
    Place,
    Audit,
}

/// Action qui enregistre la configuration avant de parler à Studio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioSave {
    Draft,
    Start,
    Prepare,
}

const GUIDE: [&str; 4] = [
    "Dans Roblox Studio, ouvre une place de test existante ou crée un modèle Baseplate puis enregistre-le sur ton ordinateur.",
    "Enregistre le plugin depuis cet écran. Place le fichier dans le dossier des plugins locaux de Studio, puis relance Studio.",
    "Démarre la liaison ici, puis colle le code dans Plugins → Asterelle dans Studio. Accepte l’accès à l’adresse locale lorsque Studio le demande.",
    "Prépare une version ici puis ouvre Appliquer une version dans Studio. Le module apparaît dans ServerStorage → Asterelle_Test.",
];

const STARTER: [&str; 3] = [
    "Télécharge le modèle et ouvre une place de test dans Roblox Studio.",
    "Dans l’Explorateur, fais un clic droit sur Workspace, puis insère le modèle depuis son fichier.",
    "Clique sur Jouer, passe par les deux balises et rejoins l’arrivée.",
];

/// Date courte (`Yx`).
fn when(at: &Value) -> String {
    at.as_i64()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_default()
}

/// Nombre au format français, un chiffre après la virgule au plus (`Xx`).
pub(crate) fn number_fr(v: f64) -> String {
    let r = (v * 10.).round() / 10.;
    let neg = r < 0.;
    let int = r.abs().trunc() as u64;
    let digits = int.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('\u{202f}');
        }
        grouped.push(c);
    }
    let frac = ((r.abs() - r.abs().trunc()) * 10.).round() as u64;
    format!("{}{grouped}{}", if neg { "-" } else { "" }, if frac > 0 { format!(",{frac}") } else { String::new() })
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_owned()
}

impl Shell {
    /// Liaison Studio de l’application, créée à la première ouverture de l’atelier.
    pub(crate) fn studio_bridge(&mut self, cx: &mut Context<Self>) -> Bridge {
        if let Some(b) = &self.projets.bridge {
            return b.clone();
        }
        let file = match &self.profile {
            Some((dir, _)) => dir.join("roblox-studio.json"),
            None => std::env::temp_dir().join(format!("asterelle-roblox-studio-{}.json", std::process::id())),
        };
        // Les fils de la liaison ne réveillent pas l’interface : elle relit un compteur.
        let generation = Arc::new(AtomicU64::new(0));
        let bump = generation.clone();
        let bridge = Bridge::new(
            &file,
            Arc::new(move |_| {
                bump.fetch_add(1, Ordering::SeqCst);
            }),
        );
        cx.spawn(async move |this, cx| {
            let mut seen = 0;
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
                let now = generation.load(Ordering::SeqCst);
                if now == seen {
                    continue;
                }
                seen = now;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        self.projets.bridge = Some(bridge.clone());
        bridge
    }

    fn studio_root(&self) -> String {
        self.store.as_ref().map_or_else(|| "demo".to_owned(), |s| s.root().to_string_lossy().into_owned())
    }

    pub fn open_studio(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let make = |cx: &mut Context<Self>, placeholder: &str| cx.new(|cx| TextEditor::new("", cx).single_line(placeholder.to_owned()));
        let state = StudioState {
            project: project.to_owned(),
            slot: String::new(),
            loaded: String::new(),
            module: make(cx, "Prototype"),
            title: make(cx, "Ex. Premier parcours"),
            source: cx.new(|cx| TextEditor::new("", cx).placeholder("return {}").code()),
            label: make(cx, "Place de test"),
            place: make(cx, "Lien vers la place de test"),
            audit: make(cx, "Ex. Zone de départ"),
            linked: false,
            scenario: None,
            starter: false,
            busy: false,
            scroll: gpui::ScrollHandle::new(),
        };
        self.projets.open = Some(project.to_owned());
        self.projets.studio = Some(state);
        self.studio_bridge(cx);
        self.load_studio(cx);
        self.go(crate::View::Projets, window, cx);
    }

    /// Remplit un champ de l’atelier.
    pub fn set_studio_field(&mut self, which: StudioField, text: &str, cx: &mut Context<Self>) {
        let Some(st) = self.projets.studio.as_ref() else { return };
        let editor = match which {
            StudioField::Module => st.module.clone(),
            StudioField::Title => st.title.clone(),
            StudioField::Source => st.source.clone(),
            StudioField::Label => st.label.clone(),
            StudioField::Place => st.place.clone(),
            StudioField::Audit => st.audit.clone(),
        };
        editor.update(cx, |e, cx| e.set_text(text, cx));
    }

    /// Ferme la liaison Studio et son serveur local.
    pub fn shutdown_studio_bridge(&mut self) {
        if let Some(b) = self.projets.bridge.take() {
            b.shutdown();
        }
    }

    /// Fait défiler l’atelier jusqu’aux résultats (contrôle de la carte).
    pub fn scroll_studio_to_bottom(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.studio.as_ref() {
            st.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    pub fn close_studio(&mut self, cx: &mut Context<Self>) {
        self.projets.studio = None;
        cx.notify();
    }

    fn studio_folder(&self) -> Option<String> {
        let st = self.projets.studio.as_ref()?;
        Project::from_path(&st.project).map(|p| p.folder)
    }

    /// Note de la place affichée : chemin, texte (vide si absente) et configuration lue.
    pub fn studio_note(&self) -> Option<(String, String, Result<Config, &'static str>)> {
        let st = self.projets.studio.as_ref()?;
        let path = roblox::path(&self.studio_folder()?, &st.slot);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.clone()).unwrap_or_default();
        let config = roblox::read(&text);
        Some((path, text, config))
    }

    /// Places de test du projet.
    pub fn studio_places(&self) -> Vec<Place> {
        let Some(folder) = self.studio_folder() else { return Vec::new() };
        roblox::places(&folder, self.vault.notes().iter().map(|n| (n.path.as_str(), n.text.as_str())))
    }

    /// Remplit les champs depuis la note de la place affichée.
    fn load_studio(&mut self, cx: &mut Context<Self>) {
        let Some((_, text, config)) = self.studio_note() else { return };
        let config = config.unwrap_or_default();
        let Some(st) = self.projets.studio.as_mut() else { return };
        st.loaded = text;
        st.linked = config.place != "0";
        for (editor, value) in [(&st.module, config.module.clone()), (&st.source, config.source.clone()), (&st.label, config.label.clone())] {
            editor.update(cx, |e, cx| e.set_text(value, cx));
        }
        let place = if config.place == "0" { String::new() } else { config.place.clone() };
        st.place.update(cx, |e, cx| e.set_text(place, cx));
    }

    /// Configuration saisie (non vérifiée).
    fn studio_fields(&self, cx: &gpui::App) -> Option<Config> {
        let st = self.projets.studio.as_ref()?;
        let read = |e: &Entity<TextEditor>| e.read(cx).text().to_owned();
        let place = if !st.slot.is_empty() {
            st.slot.clone()
        } else if st.linked {
            read(&st.place)
        } else {
            "0".into()
        };
        Some(Config { place, label: read(&st.label), module: read(&st.module), source: read(&st.source) })
    }

    /// Place enregistrée de la place affichée (`None` si sa note est illisible).
    fn studio_place(&self) -> Option<String> {
        let st = self.projets.studio.as_ref()?;
        if !st.slot.is_empty() {
            return Some(st.slot.clone());
        }
        self.studio_note()?.2.ok().map(|c| c.place)
    }

    fn studio_scope(&self, place: &str) -> Option<Scope> {
        let st = self.projets.studio.as_ref()?;
        Some(Scope { root: self.studio_root(), path: st.project.clone(), place: place.to_owned() })
    }

    /// État de la liaison de la place affichée.
    pub fn studio_snapshot(&mut self, cx: &mut Context<Self>) -> Value {
        let Some(scope) = self.studio_place().and_then(|p| self.studio_scope(&p)) else { return Value::Null };
        self.studio_bridge(cx).snapshot(&scope).unwrap_or(Value::Null)
    }

    pub fn select_studio_place(&mut self, slot: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.studio.as_mut() {
            st.slot = slot.to_owned();
            st.title.update(cx, |e, cx| e.set_text("", cx));
        }
        self.load_studio(cx);
        cx.notify();
    }

    pub fn set_studio_linked(&mut self, linked: bool, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.studio.as_mut() {
            st.linked = linked;
        }
        cx.notify();
    }

    fn studio_problem(&mut self, text: impl Into<gpui::SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem: true });
        cx.notify();
    }

    /// La note a changé sur le disque pendant l’édition et les champs ont été modifiés.
    fn studio_conflict(&self, cx: &gpui::App) -> bool {
        let (Some(st), Some((_, text, _))) = (self.projets.studio.as_ref(), self.studio_note()) else { return false };
        st.loaded != text && !self.studio_untouched(cx)
    }

    /// Les champs reprennent la note telle qu’elle était à leur remplissage.
    fn studio_untouched(&self, cx: &gpui::App) -> bool {
        let Some(st) = self.projets.studio.as_ref() else { return true };
        let (Ok(loaded), Some(fields)) = (roblox::read(&st.loaded), self.studio_fields(cx)) else { return true };
        (fields.place.as_str(), fields.label.as_str(), fields.module.as_str(), fields.source.as_str())
            == (loaded.place.as_str(), loaded.label.as_str(), loaded.module.as_str(), loaded.source.as_str())
    }

    /// Recharge les champs depuis la note (après un conflit).
    pub fn reload_studio(&mut self, cx: &mut Context<Self>) {
        self.load_studio(cx);
        cx.notify();
    }

    /// `action('save' | 'start' | 'prepare')` : vérifie, enregistre la note puis agit sur la liaison.
    pub fn save_studio(&mut self, what: StudioSave, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.studio.as_ref().is_none_or(|st| st.busy) {
            return;
        }
        let Some((path, text, current)) = self.studio_note() else { return };
        if let Err(e) = current {
            return self.studio_problem(e, cx);
        }
        if self.studio_conflict(cx) {
            return self.studio_problem("Résous le conflit de la note Studio avant de poursuivre.", cx);
        }
        let Some(fields) = self.studio_fields(cx) else { return };
        let config = match roblox::validate(&fields.place, &fields.label, &fields.module, &fields.source) {
            Ok(c) => c,
            Err(e) => return self.studio_problem(e, cx),
        };
        let title = self.projets.studio.as_ref().map(|st| st.title.read(cx).text().trim().to_owned()).unwrap_or_default();
        let old_place = current.as_ref().ok().map(|c| c.place.clone());
        if what == StudioSave::Prepare {
            if title.is_empty() {
                return self.studio_problem("Donne un nom à cette version de test.", cx);
            }
            if old_place.as_deref() != Some(config.place.as_str()) {
                return self.studio_problem("Démarre la liaison avec la nouvelle place avant de préparer une version.", cx);
            }
            if self.studio_snapshot(cx)["state"] != "paired" {
                return self.studio_problem("Relie la place ouverte dans Studio avant de préparer une version.", cx);
            }
        }
        let slot = self.projets.studio.as_ref().map(|st| st.slot.clone()).unwrap_or_default();
        if self.studio_places().iter().any(|p| p.slot != slot && (p.place.as_deref() == Some(config.place.as_str()) || p.slot == config.place)) {
            return self.studio_problem(roblox::TAKEN, cx);
        }
        let next = match roblox::write(&text, &config) {
            Ok(n) => n,
            Err(e) => return self.studio_problem(e, cx),
        };
        // Une place changée ferme la liaison de l’ancienne.
        if let Some(old) = old_place.filter(|p| *p != config.place)
            && let Some(scope) = self.studio_scope(&old)
        {
            let _ = self.studio_bridge(cx).stop(&scope);
        }
        let place = config.place.clone();
        let after: AfterOp = Box::new(move |this: &mut Shell, ok, cx| {
            if let Some(st) = this.projets.studio.as_mut() {
                st.busy = false;
            }
            if !ok {
                return;
            }
            if let Some(st) = this.projets.studio.as_mut() {
                st.loaded = this
                    .vault
                    .notes()
                    .iter()
                    .find(|n| n.path == roblox::path(&Project::from_path(&st.project).map(|p| p.folder).unwrap_or_default(), &st.slot))
                    .map(|n| n.text.clone())
                    .unwrap_or_default();
            }
            let Some(scope) = this.studio_scope(&place) else { return };
            let bridge = this.studio_bridge(cx);
            let result = match what {
                StudioSave::Draft => Ok(Value::Null),
                StudioSave::Start => bridge.start(&scope),
                StudioSave::Prepare => bridge.prepare(&scope, &title, &config.module, &config.source),
            };
            match result {
                Err(e) => this.notice = Some(Notice { text: e.into(), problem: true }),
                Ok(_) if what == StudioSave::Draft => this.notice = Some(Notice { text: "Brouillon enregistré dans le coffre".into(), problem: false }),
                Ok(_) => {}
            }
            cx.notify();
        });
        if let Some(st) = self.projets.studio.as_mut() {
            st.busy = true;
        }
        if next == text {
            after(self, true, cx);
            return;
        }
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        let done = if what == StudioSave::Draft { "Brouillon enregistré dans le coffre" } else { "Note Studio enregistrée" };
        self.apply_op_then(Op::Write { path, text: next, expected }, None, done, Some(after), window, cx);
    }

    /// `roblox-place` : nouvelle place de test (note `Studio Roblox - <id>.md`).
    pub fn add_roblox_place(&mut self, label: &str, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.studio_folder() else {
            return self.studio_problem("Ouvre le projet Roblox à utiliser.", cx);
        };
        let places = self.studio_places();
        if places.len() >= roblox::MAX_PLACES {
            return self.studio_problem("Ce projet contient déjà 16 places de test.", cx);
        }
        if places.iter().any(|p| p.place.as_deref() == Some(place) || p.slot == place) {
            return self.studio_problem("Cette place est déjà dans le projet.", cx);
        }
        let config = Config { place: place.to_owned(), label: label.to_owned(), ..Config::default() };
        let text = match roblox::write(&format!("# {}\n", label.trim()), &config) {
            Ok(t) => t,
            Err(e) => return self.studio_problem(e, cx),
        };
        let slot = place.to_owned();
        let after: AfterOp = Box::new(move |this: &mut Shell, ok, cx| {
            if ok {
                this.select_studio_place(&slot, cx);
            }
        });
        self.apply_op_then(Op::Write { path: roblox::path(&folder, place), text, expected: None }, None, "Place de test ajoutée", Some(after), window, cx);
    }

    /// Actions de liaison qui ne touchent pas la note.
    pub fn studio_link(&mut self, action: &str, cx: &mut Context<Self>) {
        let Some(scope) = self.studio_place().and_then(|p| self.studio_scope(&p)) else { return };
        let bridge = self.studio_bridge(cx);
        let result = match action {
            "stop" => bridge.stop(&scope).map(|_| None),
            "withdraw" => bridge.withdraw(&scope).map(|_| None),
            "copy" => match bridge.snapshot(&scope).ok().and_then(|s| s["code"].as_str().map(str::to_owned)) {
                Some(code) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(code));
                    Ok(Some("Code copié pour Roblox Studio"))
                }
                None => Err("Démarre la liaison Roblox Studio.".to_owned()),
            },
            "audit" => {
                let title = self.projets.studio.as_ref().map(|st| st.audit.read(cx).text().trim().to_owned()).unwrap_or_default();
                if title.is_empty() {
                    Err("Donne un nom à la carte ou à la zone à vérifier.".into())
                } else {
                    bridge.prepare_audit(&scope, &title).map(|_| None)
                }
            }
            "scenario" => {
                let id = self.projets.studio.as_ref().and_then(|st| st.scenario.clone());
                match id {
                    None => Err("Choisis un scénario à rejouer.".into()),
                    Some(id) => {
                        let scenarios = self.studio_scenarios();
                        match scenarios {
                            Err(e) => Err(e.to_owned()),
                            Ok(list) => bridge.prepare_scenario(&scope, list.iter().find(|s| s["id"] == id.as_str())).map(|_| None),
                        }
                    }
                }
            }
            _ => Ok(None),
        };
        match result {
            Ok(Some(text)) => self.notice = Some(Notice { text: text.into(), problem: false }),
            Ok(None) => {}
            Err(e) => self.notice = Some(Notice { text: e.into(), problem: true }),
        }
        cx.notify();
    }

    /// Scénarios du carnet d’essais du projet.
    pub fn studio_scenarios(&self) -> Result<Vec<Value>, &'static str> {
        let Some(folder) = self.studio_folder() else { return Ok(Vec::new()) };
        let path = game_tests::book_path(&folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.as_str()).unwrap_or("");
        let book = game_tests::read(text, &game_tests::now_iso())?;
        Ok(book["scenarios"].as_array().cloned().unwrap_or_default())
    }

    pub fn select_studio_scenario(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.studio.as_mut() {
            st.scenario = Some(id.to_owned());
        }
        cx.notify();
    }

    pub fn toggle_studio_starter(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.studio.as_mut() {
            st.starter = !st.starter;
        }
        cx.notify();
    }

    /// `roblox-starter-scenario` : ajoute le scénario du parcours prêt au carnet d’essais.
    pub fn add_starter_scenario(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.studio_folder() else { return };
        let path = game_tests::book_path(&folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.clone());
        let base = text.clone().unwrap_or_else(|| "# Essais du jeu\n".into());
        let mut book = match game_tests::read(&base, &game_tests::now_iso()) {
            Ok(b) => b,
            Err(e) => return self.studio_problem(e, cx),
        };
        let Ok(scenario) = game_tests::scenario(&roblox::starter_scenario().as_object().cloned().unwrap_or_default()) else { return };
        let list = book["scenarios"].as_array_mut().expect("scénarios");
        if list.iter().any(|s| s["id"] == scenario["id"]) {
            self.notice = Some(Notice { text: "Le parcours figure déjà dans les essais du jeu.".into(), problem: false });
            cx.notify();
            return;
        }
        list.push(scenario);
        let next = game_tests::write(&base, &book);
        let expected = text.and_then(|_| self.note_at(&path)).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        self.apply_op(Op::Write { path, text: next, expected }, None, "Le scénario Parcours Asterelle est dans les essais du jeu", window, cx);
    }

    /// Enregistre un fichier choisi par la personne (plugin, modèle, rapport).
    pub(crate) fn export_studio_file(&mut self, name: &str, data: String, done: &'static str, cx: &mut Context<Self>) {
        let dir = crate::montage::dirs_home();
        let answer = cx.prompt_for_new_path(&dir, Some(name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, data);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: done.into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Rapport exporté (contrôle ou scénario) au format JSON de la 0.8.2.
    pub(crate) fn export_studio_result(&mut self, key: &str, cx: &mut Context<Self>) {
        let snap = self.studio_snapshot(cx);
        let Some(place) = self.studio_place() else { return };
        let result = snap[key].clone();
        if result.is_null() {
            return;
        }
        let data = serde_json::to_string_pretty(&serde_json::json!({"place": place, "result": result})).unwrap_or_default();
        let (name, done) = if key == "audit" {
            ("Contrôle de la carte Roblox.json", "Rapport exporté")
        } else {
            ("Scénario Roblox.json", "Résultat du scénario exporté")
        };
        self.export_studio_file(name, data, done, cx);
    }

    pub(crate) fn render_studio(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(project) = self.projets.studio.as_ref().and_then(|st| Project::from_path(&st.project)) else {
            return div().into_any_element();
        };
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_studio(cx)));
        let header = div()
            .flex()
            .items_center()
            .gap(space::S3)
            .child(
                div()
                    .size(px(40.))
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(Icon::Play, 18., t.text_secondary)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Roblox Studio", cx)))
                    .child(meta(project.title.clone(), cx)),
            );
        let scroll = self.projets.studio.as_ref().map(|st| st.scroll.clone()).unwrap_or_default();
        let page = div()
            .id("studio")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back))
            .child(header);
        let card = |id: &'static str, cx: &mut Context<Self>| {
            let t = cx.theme().clone();
            div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
        };
        let title = |text: &str, cx: &mut Context<Self>| div().text_size(px(18.)).text_color(cx.theme().text).child(text.to_owned());
        let small = |text: String, cx: &mut Context<Self>| div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(text);
        let muted = |text: String, cx: &mut Context<Self>| div().font_family(font::MONO).text_size(px(12.)).text_color(cx.theme().text_muted).child(text);

        let Some((path, _, config)) = self.studio_note() else { return page.into_any_element() };
        let places = self.studio_places();
        let Some(st) = self.projets.studio.as_ref() else { return page.into_any_element() };
        let (slot, linked, starter, busy) = (st.slot.clone(), st.linked, st.starter, st.busy);
        let editors = (st.module.clone(), st.title.clone(), st.source.clone(), st.label.clone(), st.place.clone(), st.audit.clone());
        let chosen_scenario = st.scenario.clone();

        // Places du projet, avec l’état de leur liaison.
        let bridge = self.studio_bridge(cx);
        let mut nav = div().id("places").flex().flex_wrap().gap(space::S2);
        for (i, p) in places.iter().enumerate() {
            let status = p
                .place
                .as_ref()
                .and_then(|place| self.studio_scope(place))
                .and_then(|scope| bridge.snapshot(&scope).ok())
                .map(|snap| {
                    if let Some(pending) = snap["pending"].as_object() {
                        if pending.get("taken") == Some(&Value::Bool(true)) { "Studio travaille" } else { "En attente dans Studio" }
                    } else {
                        match snap["state"].as_str() {
                            Some("paired") => "Studio relié",
                            Some("waiting") => "Liaison en attente",
                            _ => "",
                        }
                    }
                })
                .unwrap_or("");
            let target = p.slot.clone();
            let kind = if p.slot == slot { ButtonKind::Secondary } else { ButtonKind::Ghost };
            nav = nav.child(
                button(("place", i), p.label.clone(), kind, cx)
                    .aria_selected(p.slot == slot)
                    .when(!status.is_empty(), |b| b.child(div().text_size(px(12.)).text_color(t.text_muted).child(status)))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_studio_place(&target, cx))),
            );
        }
        nav = nav.child(
            button("ajouter-place", "Ajouter une place", ButtonKind::Ghost, cx)
                .child(icon(Icon::Plus, 16., t.text_secondary))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.open_form(Kind::RobloxPlace, w, cx))),
        );

        let config = match config {
            Ok(c) => c,
            Err(e) => {
                return page
                    .child(nav)
                    .child(div().text_size(px(15.)).text_color(t.negative).child(e))
                    .child(
                        div().flex().child(
                            button("ouvrir-note-studio", "Ouvrir la note Studio", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
        };
        let snap = self.studio_snapshot(cx);
        let state = snap["state"].as_str().unwrap_or("off").to_owned();
        let pending = snap["pending"].clone();
        let has_pending = pending.is_object();
        let step = match state.as_str() {
            "paired" if has_pending || !snap["last"].is_null() => 2,
            "paired" => 1,
            _ => 0,
        };
        let next_step = match (state.as_str(), step) {
            ("waiting", _) => "Dans Roblox Studio, ouvre Plugins → Asterelle et colle le code de liaison affiché plus bas.",
            (_, 0) => "Ouvre une place de test dans Studio, puis démarre la liaison dans le bloc Place de test.",
            (_, 1) => "Nomme ta version puis clique sur Vérifier et préparer la version.",
            _ if has_pending => "Passe dans le plugin Asterelle pour terminer l’action en attente.",
            _ => "Ouvre le carnet de scénarios pour tester la place reliée.",
        };

        // Tester dans Roblox Studio.
        let mut steps = div().flex().flex_wrap().gap(space::S2);
        for (i, label) in ["1. Relier la place", "2. Préparer une version", "3. Tester dans Studio"].into_iter().enumerate() {
            let current = i == step;
            steps = steps.child(
                div()
                    .px(space::S3)
                    .py(space::S1)
                    .rounded(px(8.))
                    .text_size(px(13.))
                    .when(current, |d| d.bg(t.raised).border_1().border_color(t.hairline_strong).text_color(t.text))
                    .when(!current, |d| d.text_color(t.text_muted))
                    .child(label),
            );
        }
        let mut start = card("tester-studio", cx).child(title("Tester dans Roblox Studio", cx)).child(steps).child(small(next_step.into(), cx)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(
                    button("parcours-pret", "Essayer un parcours prêt", ButtonKind::Primary, cx)
                        .child(icon(Icon::Play, 16., t.on_accent))
                        .flex_row_reverse()
                        .aria_expanded(starter)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_studio_starter(cx))),
                )
                .child(
                    button("plugin", "Enregistrer le plugin Roblox", ButtonKind::Secondary, cx)
                        .child(icon(Icon::Download, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(
                            cx.listener(|this, _, _, cx| this.export_studio_file("Asterelle-Studio.rbxmx", roblox::plugin_rbxmx(), "Plugin enregistré", cx)),
                        ),
                )
                .child(button("aller-place", "Aller à la place de test", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| {
                    if let Some(st) = this.projets.studio.as_ref() {
                        let handle = st.label.read(cx).focus_handle(cx);
                        w.focus(&handle, cx);
                    }
                }))),
        );
        if starter {
            let mut list = div().flex().flex_col().gap(space::S1);
            for (i, line) in STARTER.iter().enumerate() {
                list = list.child(small(format!("{}. {line}", i + 1), cx));
            }
            start = start.child(
                div()
                    .id("parcours")
                    .p(space::S4)
                    .rounded(px(12.))
                    .bg(t.raised)
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(div().text_size(px(15.)).text_color(t.text).child(tr("Essayer un premier parcours Roblox", cx)))
                    .child(small(
                        "Le parcours te donne un départ, deux balises et une arrivée. Tu peux modifier les pièces après les avoir ajoutées à ta place.".into(),
                        cx,
                    ))
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(space::S2)
                            .child(
                                button("parcours-modele", "Télécharger le modèle (.rbxmx)", ButtonKind::Primary, cx)
                                    .child(icon(Icon::Download, 16., t.on_accent))
                                    .flex_row_reverse()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_studio_file("Parcours Asterelle.rbxmx", roblox::starter_rbxmx(), "Modèle enregistré", cx)
                                    })),
                            )
                            .child(
                                button("parcours-scenario", "Ajouter le scénario au projet", ButtonKind::Secondary, cx)
                                    .child(icon(Icon::Check, 16., t.text_secondary))
                                    .flex_row_reverse()
                                    .on_click(cx.listener(|this, _, w, cx| this.add_starter_scenario(w, cx))),
                            ),
                    ),
            );
        }

        // Module de test.
        let (module, version, source, label, place_editor, audit_editor) = editors;
        // La note a changé sans modification des champs : ils la reprennent.
        if self.projets.studio.as_ref().is_some_and(|st| self.studio_note().is_some_and(|(_, text, _)| text != st.loaded)) && self.studio_untouched(cx) {
            self.load_studio(cx);
        }
        let conflict = self.studio_conflict(cx);
        let can_prepare = state == "paired" && !has_pending && !busy;
        let workbench = card("module", cx)
            .flex_1()
            .min_w(px(0.))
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
                            .child(title("Module de test", cx))
                            .child(small("Prépare un ModuleScript pour cette place.".into(), cx)),
                    )
                    .child(
                        button("brouillon", "Enregistrer le brouillon", ButtonKind::Ghost, cx)
                            .child(icon(Icon::Check, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.save_studio(StudioSave::Draft, w, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S3)
                    .child(div().flex_1().min_w(px(200.)).child(field("Nom du module", module, cx)))
                    .child(div().flex_1().min_w(px(200.)).child(field("Nom de la version", version, cx))),
            )
            .child(
                div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Code Luau", cx))).child(
                    div()
                        .id("code-luau")
                        .h(px(300.))
                        .overflow_y_scroll()
                        .p(space::S3)
                        .rounded(radius::CONTROL)
                        .border_1()
                        .border_color(t.hairline_strong)
                        .bg(t.raised)
                        .font_family(font::MONO)
                        .text_size(px(13.))
                        .child(source),
                ),
            )
            .child(
                div().flex().child(
                    button("preparer-version", "Vérifier et préparer la version", if can_prepare { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                        .child(icon(Icon::ArrowUpRight, 16., if can_prepare { t.on_accent } else { t.text_secondary }))
                        .flex_row_reverse()
                        .when(!can_prepare, |b| b.opacity(0.55).cursor_default().aria_description("Indisponible pour le moment"))
                        .when(can_prepare, |b| b.on_click(cx.listener(|this, _, w, cx| this.save_studio(StudioSave::Prepare, w, cx)))),
                ),
            )
            .when(conflict, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(space::S3)
                        .child(div().text_size(px(13.)).text_color(t.negative).child(tr("La note Studio a changé. Vérifie ton brouillon avant de le remplacer.", cx)))
                        .child(
                            button("recharger-studio", "Recharger la note", ButtonKind::Ghost, cx)
                                .on_click(cx.listener(|this, _, _, cx| this.reload_studio(cx))),
                        ),
                )
            });

        // Place de test et liaison.
        let code = snap["code"].as_str().map(str::to_owned);
        let link_text = match state.as_str() {
            "paired" => format!("Studio relié · {}", snap["studio"]["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&config.label)),
            "waiting" => "En attente de la place de test".into(),
            _ => "Liaison locale arrêtée".into(),
        };
        let tone = match state.as_str() {
            "paired" => t.positive,
            "waiting" => t.accent,
            _ => t.text_muted,
        };
        let mut place_card = card("place", cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(title("Place de test", cx))
                    .child(small("Choisis une place que tu peux éditer dans Studio.".into(), cx)),
            )
            .child(field("Nom de la place", label, cx));
        if slot.is_empty() {
            let mut kinds = div().flex().gap(space::S2);
            for (i, (text, value)) in [("Place locale", false), ("Place Roblox existante", true)].into_iter().enumerate() {
                kinds = kinds.child(
                    button(("type-place", i), text, if linked == value { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                        .aria_selected(linked == value)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_studio_linked(value, cx))),
                );
            }
            place_card = place_card
                .child(div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Type de place", cx))).child(kinds));
            if linked {
                place_card = place_card.child(field("Lien ou identifiant Roblox", place_editor, cx));
            }
        } else {
            place_card = place_card.child(muted(format!("Identifiant Roblox · {slot}"), cx));
        }
        place_card = place_card
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(div().size(px(8.)).rounded_full().bg(tone))
                    .child(div().text_size(px(14.)).text_color(t.text).child(link_text)),
            )
            .when_some(code.clone(), |d, code| {
                d.child(
                    div()
                        .px(space::S3)
                        .py(space::S2)
                        .rounded(px(8.))
                        .bg(t.raised)
                        .font_family(font::MONO)
                        .text_size(px(12.))
                        .text_color(t.text_secondary)
                        .child(code),
                )
            })
            .child(match code {
                Some(_) => div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(
                        button("copier-code", "Copier le code", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Copy, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, _, cx| this.studio_link("copy", cx))),
                    )
                    .child(button("deconnecter", "Déconnecter", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.studio_link("stop", cx)))),
                None => div().flex().child(
                    button("demarrer-liaison", "Démarrer la liaison", ButtonKind::Primary, cx)
                        .child(icon(Icon::Link, 16., t.on_accent))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, w, cx| this.save_studio(StudioSave::Start, w, cx))),
                ),
            });

        let mut guide = card("guide-studio", cx).child(title("Installer et relier Studio", cx));
        for (i, line) in GUIDE.iter().enumerate() {
            guide = guide.child(small(format!("{}. {line}", i + 1), cx));
        }

        let pending_text = pending.as_object().map(|p| {
            let (title, taken) = (p.get("title").and_then(Value::as_str).unwrap_or(""), p.get("taken") == Some(&Value::Bool(true)));
            match (p.get("kind").and_then(Value::as_str), taken) {
                (Some("scenario"), true) => format!("Studio rejoue « {title} »…"),
                (Some("scenario"), false) => format!("À lancer dans Studio · {title}"),
                (Some("audit"), true) => format!("Studio vérifie « {title} »…"),
                (Some("audit"), false) => format!("À vérifier dans Studio · {title}"),
                (_, true) => format!("Studio applique « {title} »…"),
                (_, false) => format!("À appliquer dans Studio · {title}"),
            }
        });
        let withdraw_label = match pending["kind"].as_str() {
            Some("scenario") => "Retirer le scénario",
            Some("audit") => "Retirer le contrôle",
            _ => "Retirer la version",
        };
        let error = s(&snap["error"]);
        let versions = card("versions", cx)
            .child(title("Versions de test", cx))
            .when_some(pending_text, |d, text| {
                d.child(div().text_size(px(14.)).text_color(t.text).child(text)).when(pending["taken"] != true, |d| {
                    d.child(div().flex().child(
                        button("retirer", withdraw_label, ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.studio_link("withdraw", cx))),
                    ))
                })
            })
            .child(match Some(&snap["last"]).filter(|v| v.is_object()) {
                Some(last) => div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Dernière version appliquée", cx)))
                    .child(div().text_size(px(14.)).text_color(t.text).child(format!("{} · {}", s(&last["title"]), when(&last["at"])))),
                None => small("Aucune version appliquée à cette place.".into(), cx),
            })
            .when(!error.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.negative).child(error.clone())));

        let aside = div().w(px(380.)).flex_none().flex().flex_col().gap(space::S4).child(place_card).child(guide).child(versions);
        let wide = f32::from(window.viewport_size().width) >= 1280.;
        let layout = if wide {
            div().flex().items_start().gap(space::S4).child(workbench).child(aside)
        } else {
            div().flex().flex_col().gap(space::S4).child(workbench).child(aside.w_full())
        };

        // Rejouer un scénario.
        let scenarios = self.studio_scenarios();
        let replay_ready = snap["replayReady"] == true;
        let project_path = self.projets.studio.as_ref().map(|st| st.project.clone()).unwrap_or_default();
        let scene_path = project_path.clone();
        let mut replay = card("scenario", cx).child(
            div().flex().flex_wrap().items_center().justify_between().gap(space::S3).child(title("Rejouer un scénario", cx)).child(
                button("ouvrir-essais", "Scénarios de test", ButtonKind::Ghost, cx)
                    .child(icon(Icon::ListChecks, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_essais(&project_path, w, cx))),
            ).child(button("ouvrir-scene-3d", "Ouvrir la scène 3D", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.open_scene(&scene_path, w, cx)))),
        );
        match &scenarios {
            Err(e) => replay = replay.child(div().text_size(px(13.)).text_color(t.negative).child(*e)),
            Ok(list) if list.is_empty() => {
                replay = replay.child(small("Dans le carnet, ajoute des vérifications Studio ou des commandes à un scénario.".into(), cx))
            }
            Ok(list) => {
                let selected = chosen_scenario.clone().filter(|id| list.iter().any(|s| s["id"] == id.as_str())).unwrap_or_else(|| s(&list[0]["id"]));
                let mut chips = div().flex().flex_wrap().gap(space::S2);
                for (i, sc) in list.iter().enumerate() {
                    let id = s(&sc["id"]);
                    let on = id == selected;
                    chips = chips.child(
                        button(("scenario-choix", i), s(&sc["name"]), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                            .aria_selected(on)
                            .on_click(cx.listener(move |this, _, _, cx| this.select_studio_scenario(&id, cx))),
                    );
                }
                let wants_replay = list.iter().find(|s| s["id"] == selected.as_str()).is_some_and(|s| s.get("replay").is_some());
                let can = state == "paired" && snap["scenarioReady"] == true && !has_pending && (!wants_replay || replay_ready);
                let help = if state != "paired" {
                    "Relie la place de test dans Studio."
                } else if snap["scenarioReady"] != true {
                    "Installe la dernière version du plugin Asterelle dans Studio."
                } else if wants_replay && !replay_ready {
                    "Mets à jour le plugin Asterelle pour rejouer les commandes du joueur."
                } else if pending["kind"] == "scenario" {
                    if pending["taken"] == true {
                        "Studio exécute les vérifications."
                    } else {
                        "Dans le plugin Asterelle, clique sur « Lancer ce scénario »."
                    }
                } else if wants_replay {
                    "Démarre le mode de jeu prévu dans Studio et relie sa fenêtre, puis lance le scénario depuis le plugin."
                } else {
                    "Sélectionne un scénario pour la place ouverte. Dans Studio, tu peux lancer les vérifications en édition ou pendant un test."
                };
                if self.projets.studio.as_ref().is_some_and(|st| st.scenario.as_deref() != Some(selected.as_str()))
                    && let Some(st) = self.projets.studio.as_mut()
                {
                    st.scenario = Some(selected.clone());
                }
                replay = replay.child(chips).child(small(help.into(), cx)).child(
                    div().flex().child(
                        button("envoyer-scenario", "Envoyer à Studio", if can { ButtonKind::Primary } else { ButtonKind::Secondary }, cx)
                            .child(icon(Icon::Play, 16., if can { t.on_accent } else { t.text_secondary }))
                            .flex_row_reverse()
                            .when(!can, |b| b.opacity(0.55).cursor_default().aria_description("Indisponible pour le moment"))
                            .when(can, |b| b.on_click(cx.listener(|this, _, _, cx| this.studio_link("scenario", cx)))),
                    ),
                );
            }
        }
        replay = replay.child(self.scenario_result(&snap, cx));

        // Contrôle de la carte.
        let audit_ready = state == "paired" && snap["auditReady"] == true;
        let can_audit = audit_ready && !has_pending;
        let audit = card("controle", cx)
            .child(title("Contrôle de la carte", cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap(space::S3)
                    .child(div().flex_1().min_w(px(240.)).child(field("Carte ou zone à vérifier", audit_editor, cx)))
                    .child(
                        button("preparer-controle", "Préparer le contrôle", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Eye, 16., t.text_secondary))
                            .flex_row_reverse()
                            .when(!can_audit, |b| b.opacity(0.55).cursor_default().aria_description("Indisponible pour le moment"))
                            .when(can_audit, |b| b.on_click(cx.listener(|this, _, _, cx| this.studio_link("audit", cx)))),
                    ),
            )
            .child(small(
                if audit_ready {
                    "Place la caméra sur la zone voulue dans Studio puis clique sur « Vérifier cette carte » dans le plugin."
                } else {
                    "Relie la place de test avec le plugin Asterelle pour lire les résultats ici."
                }
                .into(),
                cx,
            ))
            .child(self.audit_result(&snap, cx));

        page.child(start).child(nav).child(layout).child(replay).child(audit).into_any_element()
    }

    fn audit_result(&mut self, snap: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(report) = Some(&snap["audit"]).filter(|v| v.is_object()) else {
            return div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Aucun contrôle enregistré pour cette place", cx)).into_any_element();
        };
        let stats = &report["stats"];
        let fmt = |v: &Value| v.as_f64().map_or("Indisponible".to_owned(), number_fr);
        let coords = |v: &Value| v.as_array().map(|a| a.iter().map(fmt).collect::<Vec<_>>().join(" · ")).unwrap_or_default();
        let module = s(&report["module"]);
        let mut metrics = div().flex().flex_wrap().gap(space::S3);
        for (label, key) in [
            ("Objets", "objects"),
            ("Départs actifs", "spawns"),
            ("Pièces non ancrées", "unanchored"),
            ("Triangles visibles", "triangles"),
            ("Appels de rendu", "calls"),
            ("Temps d’image (ms)", "frameMs"),
        ] {
            metrics = metrics.child(
                div()
                    .min_w(px(140.))
                    .p(space::S3)
                    .rounded(px(10.))
                    .bg(t.raised)
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(label))
                    .child(div().font_family(font::MONO).text_size(px(18.)).text_color(t.text).child(fmt(&stats[key]))),
            );
        }
        let findings = report["findings"].as_array().cloned().unwrap_or_default();
        let mut list = div().flex().flex_col().gap(space::S2);
        if findings.is_empty() {
            list = list.child(div().text_size(px(14.)).text_color(t.text).child(tr("Aucun problème repéré par les contrôles de cette carte", cx)));
        }
        for f in &findings {
            let kind = AUDIT_LABELS.iter().find(|(k, _)| f["kind"] == *k).map_or("", |(_, l)| l);
            list = list.child(
                div()
                    .pt(space::S2)
                    .border_t_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(14.)).text_color(t.text).child(format!("{kind} · {}", s(&f["object"]))))
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(s(&f["message"])))
                    .when(f["position"].is_array(), |d| {
                        d.child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("Position · {}", coords(&f["position"]))))
                    }),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(space::S3)
                    .child(div().flex().flex_col().gap(space::S1).child(div().text_size(px(16.)).text_color(t.text).child(s(&report["title"]))).child(
                        div().text_size(px(12.)).text_color(t.text_muted).child(format!(
                            "Place Roblox v{}{} · {}",
                            report["placeVersion"],
                            if module.is_empty() { String::new() } else { format!(" · {module}") },
                            when(&report["at"])
                        )),
                    ))
                    .child(
                        button("exporter-controle", "Exporter le rapport", ButtonKind::Ghost, cx)
                            .child(icon(Icon::Download, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, _, cx| this.export_studio_result("audit", cx))),
                    ),
            )
            .child(metrics)
            .when(report["viewport"].is_array(), |d| {
                d.child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("Caméra dans Studio · {}", coords(&report["viewport"]))))
            })
            .when(report["partial"] == true, |d| {
                d.child(div().text_size(px(12.)).text_color(t.text_muted).child(tr("La carte dépasse le nombre d’objets examinés par contrôle", cx)))
            })
            .child(list)
            .into_any_element()
    }

    fn scenario_result(&mut self, snap: &Value, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(run) = Some(&snap["scenario"]).filter(|v| v.is_object()) else {
            return div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Aucun scénario exécuté pour cette place", cx)).into_any_element();
        };
        let verdict = |passed: bool| if passed { "Réussi" } else { "À corriger" };
        let mut steps = div().flex().flex_col().gap(space::S2);
        for step in run["steps"].as_array().into_iter().flatten() {
            let path = step["path"].as_array().map(|p| p.iter().map(s).collect::<Vec<_>>().join("/")).unwrap_or_default();
            steps = steps.child(
                div()
                    .pt(space::S2)
                    .border_t_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().text_size(px(14.)).text_color(t.text).child(path))
                    .child(div().text_size(px(13.)).text_color(if step["passed"] == true { t.text_secondary } else { t.negative }).child(format!(
                        "{} · {} · {}",
                        verdict(step["passed"] == true),
                        if step["found"] == true { "Objet trouvé" } else { "Objet absent" },
                        if step["absent"] == true { "Attendu absent" } else { "Attendu présent" }
                    ))),
            );
        }
        let mut body = div()
            .flex()
            .flex_col()
            .gap(space::S3)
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
                            .child(div().text_size(px(16.)).text_color(t.text).child(format!("{} · {}", s(&run["title"]), verdict(run["passed"] == true))))
                            .child(div().text_size(px(12.)).text_color(t.text_muted).child(format!(
                                "{} · Place Roblox v{} · {}",
                                if run["mode"] == "play" { "Pendant un test" } else { "En édition" },
                                run["placeVersion"],
                                when(&run["at"])
                            ))),
                    )
                    .child(
                        button("exporter-scenario", "Exporter le résultat", ButtonKind::Ghost, cx)
                            .child(icon(Icon::Download, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, _, cx| this.export_studio_result("scenario", cx))),
                    ),
            )
            .child(steps);
        if let Some(game) = Some(&run["gameplay"]).filter(|v| v.is_object()) {
            let count = game["playerCount"].as_i64().unwrap_or(0);
            let platform = game_tests::label(&game_tests::PLATFORMS, game["platform"].as_str().unwrap_or(""));
            let mut cmds = div().flex().flex_col().gap(space::S2);
            for c in game["steps"].as_array().into_iter().flatten() {
                let action = game_tests::label(&game_tests::ACTIONS, c["action"].as_str().unwrap_or(""));
                let path = c["path"].as_array().map(|p| p.iter().map(s).collect::<Vec<_>>().join("/")).unwrap_or_default();
                let head = [action.to_owned(), path].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                let player = c["player"].as_i64().unwrap_or(0);
                let detail = s(&c["detail"]);
                cmds = cmds.child(div().flex().flex_col().gap(space::S1).child(div().text_size(px(14.)).text_color(t.text).child(head)).child(
                    div().text_size(px(13.)).text_color(t.text_secondary).child(format!(
                        "{} · {}{}",
                        verdict(c["passed"] == true),
                        if player > 0 { format!("Joueur {player}") } else { "Tous les joueurs".into() },
                        if detail.is_empty() { String::new() } else { format!(" · {detail}") }
                    )),
                ));
            }
            body = body
                .child(div().text_size(px(15.)).text_color(t.text).child(tr("Commandes du joueur", cx)))
                .child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("{platform} · {count} joueur{}", if count == 1 { "" } else { "s" })))
                .child(cmds);
        }
        let logs = run["logs"].as_array().cloned().unwrap_or_default();
        let mut console = div().flex().flex_col().gap(space::S1).child(div().text_size(px(15.)).text_color(t.text).child(tr("Console du scénario", cx)));
        if logs.is_empty() {
            console = console.child(div().text_size(px(13.)).text_color(t.text_secondary).child(if run["consoleReady"] == true {
                "Aucune erreur ni aucun avertissement pendant les vérifications."
            } else {
                "La console était inaccessible dans cette fenêtre de Studio."
            }));
        }
        for l in &logs {
            console = console.child(div().text_size(px(13.)).text_color(if l["level"] == "error" { t.negative } else { t.text_secondary }).child(format!(
                "{} · {}",
                if l["level"] == "error" { "Erreur" } else { "Avertissement" },
                s(&l["text"])
            )));
        }
        let earlier: Vec<Value> = snap["scenarioHistory"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["scenario"] == run["scenario"] && r["id"] != run["id"])
            .take(7)
            .cloned()
            .collect();
        body = body.child(console);
        if !earlier.is_empty() {
            let mut list = div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(div().text_size(px(15.)).text_color(t.text).child(format!("Passages précédents ({})", earlier.len())));
            for r in &earlier {
                list = list.child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!(
                    "Place v{} · {} · {}",
                    r["placeVersion"],
                    when(&r["at"]),
                    verdict(r["passed"] == true)
                )));
            }
            body = body.child(list);
        }
        body.into_any_element()
    }
}
