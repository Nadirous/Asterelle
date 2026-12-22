//! Atelier 2D d’un projet de jeu : niveaux en cases (format de la 0.8.2), outils de dessin,
//! essai jouable d’un niveau à l’autre, rejeu et export. Les niveaux restent des notes de
//! `<projet>/Niveaux/`. L’affichage est dans `atelier2d_vue`, les fiches dans `atelier2d_fiches`.

use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use asterelle_studios::level_export;
use asterelle_studios::levels::{self, Facing, Layer, Level, Play, Score, Stamp, TILES, Tile, is_level_note, tile_of};
use asterelle_studios::play::{Balance, Journey, Replay, Stage, Stages, Trace};
use asterelle_studios::projects::Project;
use asterelle_ui::editor::TextEditor;
use gpui::{AppContext, Bounds, Context, Entity, FocusHandle, PathPromptOptions, Pixels, Point, Task, Window};
use serde_json::{Value, json};

use crate::actions::Op;
use crate::atelier2d_carte::Art;
use crate::atelier2d_fiches::{self as fiches, Done, Picked, Spots};
use crate::forms::Submit;
use crate::{Notice, Shell};

/// Pas du chrono d’un essai.
const TICK: Duration = Duration::from_millis(50);
/// Retouches que l’on peut annuler.
const PAST: usize = 32;
const MAX_STAMPS: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Brush,
    Erase,
    Segment,
    Cursor,
    Stamp,
}

impl Tool {
    pub const ALL: [(Tool, &'static str); 5] = [(Tool::Brush, "Pinceau"), (Tool::Erase, "Gomme"), (Tool::Segment, "Segment"), (Tool::Cursor, "Sélection"), (Tool::Stamp, "Tampon")];
}

/// Volet de droite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Check,
    Links,
    Logic,
    People,
    Sprites,
    Game,
}

impl Tab {
    pub const ALL: [(Tab, &'static str); 6] =
        [(Tab::Check, "Parcours"), (Tab::Links, "Sorties"), (Tab::Logic, "Règles"), (Tab::People, "Personnages"), (Tab::Sprites, "Sprites"), (Tab::Game, "Jeu")];
}

/// Vitesses de lecture d’un essai enregistré.
pub(crate) const SPEEDS: [(f64, &str); 3] = [(1., "Normale"), (0.5, "Demi-vitesse"), (0.25, "Quart de vitesse")];

pub(crate) struct LevelsState {
    /// Fiche du projet de jeu.
    pub project: String,
    pub selected: Option<String>,
    /// Niveau en cours d’édition, le texte de la note lu et s’il reste à enregistrer.
    pub draft: Option<(String, String, Level)>,
    pub dirty: bool,
    pub layer: Layer,
    pub tool: Tool,
    pub tile: &'static str,
    /// Orientation donnée au prochain départ posé.
    pub facing: Facing,
    pub collisions: bool,
    pub search: Entity<TextEditor>,
    pub cursor: usize,
    /// Première extrémité d’un segment.
    pub segment: Option<usize>,
    /// Départ marqué pour une zone, une plateforme, un personnage ou un motif.
    pub mark: Option<(&'static str, usize)>,
    /// Niveau avant le trait en cours et dernière case peinte.
    stroke: Option<(Level, usize)>,
    past: Vec<Level>,
    future: Vec<Level>,
    pub stamps: Vec<Stamp>,
    pub stamp: Option<String>,
    pub journey: Option<Journey>,
    pub replay: Option<Replay>,
    /// Essai enregistré le plus récent.
    pub trace: Option<Trace>,
    recording: Option<Trace>,
    /// Partie gardée au dernier repère.
    pub saved: Option<Value>,
    /// Temps simulé depuis la dernière commande.
    since: u64,
    pub running: bool,
    pub speed: usize,
    pub slot: Option<usize>,
    pub tab: Tab,
    pub balance: Option<(Score, Result<Balance, &'static str>)>,
    pub art: Rc<RefCell<Art>>,
    pub bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Police du jeu déjà chargée : empreinte et nom de famille.
    pub font: Option<(u64, Option<String>)>,
    stages: Option<(u64, Arc<Stages>)>,
    pub focus: FocusHandle,
    clock: Option<Task<()>>,
}

impl LevelsState {
    pub fn new(project: String, cx: &mut Context<Shell>) -> Self {
        let search = cx.new(|cx| TextEditor::new("", cx).single_line("Chercher une tuile"));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        Self {
            project,
            selected: None,
            draft: None,
            dirty: false,
            layer: Layer::Ground,
            tool: Tool::Brush,
            tile: "grass",
            facing: Facing::Down,
            collisions: false,
            search,
            cursor: 0,
            segment: None,
            mark: None,
            stroke: None,
            past: Vec::new(),
            future: Vec::new(),
            stamps: Vec::new(),
            stamp: None,
            journey: None,
            replay: None,
            trace: None,
            recording: None,
            saved: None,
            since: 0,
            running: false,
            speed: 0,
            slot: None,
            tab: Tab::Check,
            balance: None,
            art: Rc::default(),
            bounds: Rc::default(),
            font: None,
            stages: None,
            focus: cx.focus_handle(),
            clock: None,
        }
    }

    /// Partie affichée : l’essai en cours ou l’enregistrement relu.
    pub fn run(&self) -> Option<&Journey> {
        self.journey.as_ref().or(self.replay.as_ref().map(|r| &r.journey))
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    fn remember(&mut self, before: Level) {
        self.past.push(before);
        if self.past.len() > PAST {
            self.past.remove(0);
        }
        self.future.clear();
        self.dirty = true;
        self.balance = None;
    }

    /// Pose la tuile, ou l’efface, sur les cases données.
    fn dab(&mut self, cells: &[usize]) -> bool {
        let (layer, facing, erase) = (self.layer, self.facing, self.tool == Tool::Erase);
        let tile: Option<&'static Tile> = tile_of(self.tile).filter(|t| t.layer == layer && !erase);
        if tile.is_none() && !erase {
            return false;
        }
        self.draft.as_mut().is_some_and(|d| d.2.mark(layer, cells, tile, facing))
    }
}

pub(crate) fn first_tile(layer: Layer) -> &'static str {
    TILES.iter().find(|t| t.layer == layer).map_or("grass", |t| t.key)
}

impl Shell {
    /// Notes de niveau du projet, par titre.
    pub fn project_levels(&self, project: &Project) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> =
            self.vault.notes().iter().filter(|n| is_level_note(&project.folder, &n.path, &n.text)).map(|n| (n.path.clone(), n.title.clone())).collect();
        out.sort_by_key(|a| a.1.to_lowercase());
        out
    }

    /// Un essai de niveau est en cours.
    pub fn level_playing(&self) -> bool {
        self.projets.levels.as_ref().is_some_and(|s| s.journey.is_some())
    }

    pub fn open_levels(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let state = LevelsState::new(project.to_owned(), cx);
        self.projets.open = Some(project.to_owned());
        self.projets.levels = Some(state);
        self.load_level_memory();
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_levels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_level_play(cx);
        self.save_level(window, cx);
        self.projets.levels = None;
        cx.notify();
    }

    pub fn select_level(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_level_play(cx);
        self.save_level(window, cx);
        if let Some(s) = self.projets.levels.as_mut() {
            s.selected = Some(path.to_owned());
            s.draft = None;
            s.dirty = false;
            forget(s);
        }
        cx.notify();
    }

    /// Clé de ce que l’app garde pour un projet : `checkpoint`, `replay` ou `stamps`.
    fn level_memory_key(&self, what: &str) -> Option<String> {
        let project = &self.projets.levels.as_ref()?.project;
        Some(format!("{what}:{}", json!([self.vault_key, project])))
    }

    fn load_level_memory(&mut self) {
        let read = |what: &str| self.level_memory_key(what).and_then(|k| self.kv.lock().unwrap().raw(&k).cloned());
        let (saved, trace, stamps) = (read("checkpoint"), read("replay"), read("stamps"));
        let Some(s) = self.projets.levels.as_mut() else { return };
        s.saved = saved;
        s.trace = trace.as_ref().and_then(Trace::read);
        s.stamps = stamps.as_ref().and_then(Value::as_array).into_iter().flatten().filter_map(Stamp::read).take(MAX_STAMPS).collect();
        s.stamp = s.stamps.first().map(|x| x.id.clone());
    }

    fn write_level_memory(&self, what: &str, value: Value) {
        if let Some(k) = self.level_memory_key(what) {
            // Un repère perdu ne doit pas arrêter la partie.
            let _ = self.kv.lock().unwrap().write(&k, value);
        }
    }

    /// Relit le niveau choisi si la note a changé et qu’aucune retouche n’attend.
    pub(crate) fn sync_level(&mut self) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some(path) = s.selected.clone() else { return };
        let Some(note) = self.vault.notes().iter().find(|n| n.path == path) else {
            // Un niveau tout juste créé attend son écriture sur le disque.
            if !matches!(&s.draft, Some((p, ..)) if *p == path) {
                s.selected = None;
                s.draft = None;
            }
            return;
        };
        let fresh = !matches!(&s.draft, Some((p, text, _)) if *p == path && *text == note.text);
        if fresh && !s.dirty && s.stroke.is_none() {
            let level = Level::parse(&note.text);
            // Une version venue d’ailleurs rend l’historique d’annulation trompeur.
            if s.draft.as_ref().map(|d| &d.2) != level.as_ref() {
                s.past.clear();
                s.future.clear();
            }
            s.draft = level.map(|l| (path, note.text.clone(), l));
        }
        if let Some((_, _, l)) = &s.draft {
            s.cursor = s.cursor.min(l.width * l.height - 1);
        }
    }

    /// Enregistre le niveau retouché dans sa note.
    pub fn save_level(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        if !s.dirty {
            return;
        }
        let Some((path, _, level)) = s.draft.clone() else { return };
        s.dirty = false;
        self.rewrite_note(&path, |t| Ok(level.write_into(t)), "Niveau enregistré", window, cx);
        if let Some(s) = self.projets.levels.as_mut()
            && let Some(note) = self.vault.notes().iter().find(|n| n.path == path)
        {
            // En mémoire, l’écriture est faite : le brouillon suit la note.
            s.draft = Some((path, note.text.clone(), level));
        }
    }

    /// Retouche annulable du niveau ; `f` rend vrai si elle a changé quelque chose.
    pub(crate) fn edit_level(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut LevelsState) -> bool) -> bool {
        let Some(s) = self.projets.levels.as_mut().filter(|s| s.run().is_none()) else { return false };
        let Some(before) = s.draft.as_ref().map(|d| d.2.clone()) else { return false };
        if !f(s) {
            return false;
        }
        if let Some(d) = s.draft.as_mut() {
            d.2.settle();
        }
        s.remember(before);
        cx.notify();
        true
    }

    /// Applique l’outil choisi à une case (clic, Entrée ou Espace).
    pub fn paint_level(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut().filter(|s| s.run().is_none()) else { return };
        let Some(all) = s.draft.as_ref().map(|d| d.2.width * d.2.height).filter(|n| index < *n) else { return };
        s.cursor = index;
        match s.tool {
            Tool::Cursor => {}
            Tool::Brush | Tool::Erase => {
                self.edit_level(cx, |s| s.dab(&[index]));
            }
            Tool::Segment => match s.segment.take().filter(|a| *a < all) {
                None => s.segment = Some(index),
                Some(from) => {
                    self.edit_level(cx, |s| {
                        let cells = s.draft.as_ref().map(|d| d.2.segment(from, index)).unwrap_or_default();
                        s.dab(&cells)
                    });
                }
            },
            Tool::Stamp => match s.stamps.iter().find(|x| Some(&x.id) == s.stamp.as_ref()).cloned() {
                Some(stamp) => {
                    s.layer = stamp.layer;
                    self.edit_level(cx, |s| s.draft.as_mut().is_some_and(|d| d.2.place(&stamp, index)));
                }
                None => self.say("Enregistre un motif avant d’utiliser le tampon", true),
            },
        }
        cx.notify();
    }

    fn say(&mut self, text: &'static str, problem: bool) {
        self.notice = Some(Notice { text: text.into(), problem });
    }

    /// Case sous le pointeur.
    pub(crate) fn level_cell_at(&self, p: Point<Pixels>) -> Option<usize> {
        let s = self.projets.levels.as_ref()?;
        let (b, level) = (s.bounds.get()?, &s.draft.as_ref()?.2);
        let side = f32::from(b.size.width) / level.width as f32;
        let (x, y) = (f32::from(p.x - b.origin.x) / side, f32::from(p.y - b.origin.y) / side);
        (x >= 0. && y >= 0. && x < level.width as f32 && y < level.height as f32).then(|| y as usize * level.width + x as usize)
    }

    pub(crate) fn level_press(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut().filter(|s| s.run().is_none()) else { return };
        if !matches!(s.tool, Tool::Brush | Tool::Erase) {
            self.paint_level(index, cx);
            return;
        }
        s.cursor = index;
        let Some(before) = s.draft.as_ref().map(|d| d.2.clone()) else { return };
        s.stroke = Some((before, index));
        s.dab(&[index]);
        cx.notify();
    }

    /// Continue le trait, sans trou quand le pointeur va vite.
    pub(crate) fn level_drag(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some(last) = s.stroke.as_ref().map(|x| x.1).filter(|l| *l != index) else { return };
        let cells = s.draft.as_ref().map(|d| d.2.segment(last, index)).unwrap_or_default();
        s.dab(&cells);
        s.cursor = index;
        if let Some(x) = s.stroke.as_mut() {
            x.1 = index;
        }
        cx.notify();
    }

    /// Fin du trait : une seule retouche à annuler.
    pub(crate) fn level_release(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some((before, _)) = s.stroke.take() else { return };
        if s.draft.as_ref().is_some_and(|d| d.2 != before) {
            if let Some(d) = s.draft.as_mut() {
                d.2.settle();
            }
            s.remember(before);
        }
        cx.notify();
    }

    pub fn undo_level(&mut self, redo: bool, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut().filter(|s| s.run().is_none() && s.stroke.is_none()) else { return };
        let Some(now) = s.draft.as_mut().map(|d| &mut d.2) else { return };
        let (from, to) = if redo { (&mut s.future, &mut s.past) } else { (&mut s.past, &mut s.future) };
        if let Some(level) = from.pop() {
            to.push(std::mem::replace(now, level));
            s.dirty = true;
            s.balance = None;
            cx.notify();
        }
    }

    /// Niveaux lisibles du projet, le niveau ouvert avec ses retouches.
    pub(crate) fn level_stages(&mut self) -> Arc<Stages> {
        let Some(project) = self.projets.levels.as_ref().and_then(|s| Project::from_path(&s.project)) else { return Arc::default() };
        let mut hash = std::hash::DefaultHasher::new();
        let notes: Vec<_> = self.vault.notes().iter().filter(|n| is_level_note(&project.folder, &n.path, &n.text)).collect();
        for n in &notes {
            (&n.path, &n.title, &n.text).hash(&mut hash);
        }
        let s = self.projets.levels.as_mut().expect("atelier ouvert");
        if let Some((path, _, level)) = &s.draft {
            (path, level.to_json().to_string()).hash(&mut hash);
        }
        let key = hash.finish();
        if let Some((k, stages)) = &s.stages
            && *k == key
        {
            return stages.clone();
        }
        let mut all: Vec<Stage> = Vec::new();
        for n in notes {
            let level = match &s.draft {
                Some((path, _, level)) if *path == n.path => Some(level.clone()),
                _ => Level::parse(&n.text),
            };
            all.extend(level.map(|level| Stage { path: n.path.clone(), title: n.title.clone(), level }));
        }
        if let Some((path, _, level)) = &s.draft
            && !all.iter().any(|x| x.path == *path)
        {
            all.push(Stage { path: path.clone(), title: note_title(path), level: level.clone() });
        }
        all.sort_by_key(|x| x.title.to_lowercase());
        let stages = Arc::new(Stages(all));
        s.stages = Some((key, stages.clone()));
        stages
    }

    /// Lance l’essai (après enregistrement) ou l’arrête.
    pub fn toggle_level_play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.level_playing() {
            self.stop_level_play(cx);
        } else {
            self.start_level(None, window, cx);
        }
    }

    /// Essai depuis le premier départ, ou depuis la case `from`.
    pub fn start_level(&mut self, from: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_level_play(cx);
        self.save_level(window, cx);
        let stages = self.level_stages();
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some((path, _, level)) = s.draft.as_ref() else { return };
        let journey = from.or_else(|| Play::first_spawn(level)).and_then(|cell| Some((cell, stages.0.iter().position(|x| x.path == *path)?)));
        match journey.and_then(|(cell, at)| Some((cell, Journey::begin(stages, at, cell)?))) {
            Some((cell, j)) => {
                s.recording = Some(Trace::new(j.level(), cell));
                self.enter_journey(j, window, cx);
            }
            None if from.is_some() => self.say("Choisis une case praticable.", true),
            None => self.say("Place un point de départ praticable dans le calque Objets.", true),
        }
        cx.notify();
    }

    /// Reprend la partie au dernier repère gardé.
    pub fn resume_level(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_level_play(cx);
        self.save_level(window, cx);
        let stages = self.level_stages();
        let saved = self.projets.levels.as_ref().and_then(|s| s.saved.clone());
        match saved.and_then(|v| Journey::resume(stages, &v)) {
            // Une partie reprise n’a pas de début : elle n’est pas enregistrée.
            Some(j) => self.enter_journey(j, window, cx),
            None => self.say("Ce repère n’existe plus dans les niveaux.", true),
        }
        cx.notify();
    }

    fn enter_journey(&mut self, journey: Journey, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.levels.as_mut() {
            s.journey = Some(journey);
            s.since = 0;
            s.slot = None;
            s.segment = None;
            window.focus(&s.focus, cx);
        }
        self.run_level_clock(cx);
        cx.notify();
    }

    /// Relit le dernier essai enregistré, commande par commande.
    pub fn replay_level(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_level_play(cx);
        self.save_level(window, cx);
        let stages = self.level_stages();
        let Some(s) = self.projets.levels.as_mut() else { return };
        match s.trace.as_ref().and_then(|t| t.replay(stages)) {
            Some(r) => {
                s.replay = Some(r);
                s.running = true;
                s.since = 0;
                window.focus(&s.focus, cx);
                self.run_level_clock(cx);
            }
            None => self.say("Le niveau a changé depuis cet enregistrement. Lance un nouvel essai.", true),
        }
        cx.notify();
    }

    /// Commandes de lecture : `None` avance d’une commande, `Some(true)` revient au début.
    pub fn replay_seek(&mut self, restart: bool, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        s.running = false;
        s.since = 0;
        if let Some(r) = s.replay.as_mut() {
            if restart {
                if let Some(fresh) = r.trace.replay(r.journey.stages.clone()) {
                    *r = fresh;
                }
            } else {
                r.next();
            }
        }
        cx.notify();
    }

    pub fn replay_toggle(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        s.running = !s.running && s.replay.as_ref().is_some_and(|r| r.upcoming().is_some());
        if s.running {
            self.run_level_clock(cx);
        }
        cx.notify();
    }

    /// Quitte l’essai ou la lecture et garde l’enregistrement.
    pub fn stop_level_play(&mut self, cx: &mut Context<Self>) {
        self.keep_recording();
        if let Some(s) = self.projets.levels.as_mut() {
            s.journey = None;
            s.replay = None;
            s.running = false;
            s.clock = None;
        }
        cx.notify();
    }

    fn keep_recording(&mut self) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some(trace) = s.recording.take().filter(|t| !t.steps.is_empty()) else { return };
        let v = trace.to_json();
        s.trace = Some(trace);
        self.write_level_memory("replay", v);
    }

    /// Chrono de l’essai ou de la lecture, un seul à la fois.
    fn run_level_clock(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            let mut last: Option<Instant> = None;
            loop {
                cx.background_executor().timer(TICK).await;
                let now = cx.background_executor().now();
                // Après une mise en veille, on ne rattrape pas tout le temps passé.
                let ms = last.map_or(TICK, |l| now.duration_since(l)).min(Duration::from_millis(250)).as_millis() as u64;
                last = Some(now);
                if !this.update(cx, |this, cx| this.advance_level(ms, cx)).unwrap_or(false) {
                    break;
                }
            }
        });
        if let Some(s) = self.projets.levels.as_mut() {
            s.clock = Some(task);
        }
    }

    /// Fait passer `ms` ; faux quand il n’y a plus rien à animer.
    pub fn advance_level(&mut self, ms: u64, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.projets.levels.as_mut() else { return false };
        if let Some(j) = s.journey.as_mut() {
            if j.play.active() {
                j.tick(ms);
                s.since += ms;
                cx.notify();
            }
            return true;
        }
        let speed = SPEEDS[s.speed].0;
        let Some(r) = s.replay.as_mut().filter(|_| s.running) else { return false };
        let Some(wait) = r.upcoming().map(|(_, ms)| (*ms as f64 / speed).clamp(32., 8000.) as u64) else {
            s.running = false;
            cx.notify();
            return false;
        };
        s.since += ms;
        if s.since >= wait {
            s.since = 0;
            r.next();
            cx.notify();
        }
        true
    }

    /// Commande de jeu : direction, `interact`, `jump`, `return` ou `slots:a:b`.
    pub fn level_command(&mut self, command: &str, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.projets.levels.as_mut() else { return false };
        let Some(j) = s.journey.as_mut() else { return false };
        if command != "return" && !j.play.active() {
            return true;
        }
        let (stages, from) = (j.stages.clone(), j.at);
        let marked = match Facing::parse(command) {
            Some(f) => j.step(f),
            None => {
                j.obey(command);
                false
            }
        };
        if let Some(t) = s.recording.as_mut() {
            t.push(&stages.0[from].level, j.level(), command, s.since);
            s.since = 0;
        }
        let won = j.play.won;
        let save = if marked { j.save() } else { None };
        if let Some(v) = save {
            s.saved = Some(v.clone());
            self.write_level_memory("checkpoint", v);
        }
        if won {
            self.keep_recording();
        }
        cx.notify();
        true
    }

    pub fn pause_level(&mut self, cx: &mut Context<Self>) {
        if let Some(j) = self.projets.levels.as_mut().and_then(|s| s.journey.as_mut()) {
            j.play.paused = !j.play.paused;
            cx.notify();
        }
    }

    /// Premier clic : choisit une place du sac ; second : échange les deux.
    pub fn level_slot(&mut self, slot: usize, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        match s.slot.take() {
            Some(a) if a != slot => {
                self.level_command(&format!("slots:{a}:{slot}"), cx);
            }
            Some(_) => {}
            None => s.slot = Some(slot),
        }
        cx.notify();
    }

    pub fn level_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.projets.levels.as_mut() else { return false };
        let facing = match key {
            "up" | "w" | "z" => Some(Facing::Up),
            "down" | "s" => Some(Facing::Down),
            "left" | "a" | "q" => Some(Facing::Left),
            "right" | "d" => Some(Facing::Right),
            _ => None,
        };
        if s.replay.is_some() {
            match key {
                "space" => self.replay_toggle(cx),
                "right" => self.replay_seek(false, cx),
                "escape" => self.stop_level_play(cx),
                _ => return false,
            }
            return true;
        }
        if s.journey.is_some() {
            return match (facing, key) {
                (Some(f), _) => self.level_command(f.key(), cx),
                (None, "r") => self.level_command("return", cx),
                (None, "e") => self.level_command("interact", cx),
                (None, "space") => self.level_command("jump", cx),
                (None, "p") => {
                    self.pause_level(cx);
                    true
                }
                (None, "escape") => {
                    self.stop_level_play(cx);
                    true
                }
                _ => false,
            };
        }
        let Some(level) = s.draft.as_ref().map(|d| &d.2) else { return false };
        match key {
            "up" | "down" | "left" | "right" => {
                if let Some(n) = facing.and_then(|f| level.neighbour(s.cursor, f)) {
                    s.cursor = n;
                }
            }
            "enter" | "space" => {
                let at = s.cursor;
                self.paint_level(at, cx);
            }
            "escape" if s.segment.is_some() || s.mark.is_some() => {
                s.segment = None;
                s.mark = None;
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    // Fiches.

    pub fn open_level_form(&mut self, op: &'static str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_level_form_with(op, id, None, window, cx);
    }

    pub(crate) fn open_level_form_with(&mut self, op: &'static str, id: &str, file: Picked, window: &mut Window, cx: &mut Context<Self>) {
        let stages = self.level_stages();
        let Some(s) = self.projets.levels.as_ref() else { return };
        let Some((_, _, level)) = s.draft.as_ref() else { return };
        let from = s.mark.filter(|m| m.0 == op).map_or(s.cursor, |m| m.1);
        match fiches::form(level, &stages, op, id, Spots { from, to: s.cursor }, file) {
            Some(kind) => self.open_form(kind, window, cx),
            None if op == "platform" => self.say("Tu peux ajouter jusqu’à douze plateformes dans un niveau.", true),
            None if op == "sheet" => self.say("L’image est illisible.", true),
            None => self.say("Cette fiche n’est plus disponible.", true),
        }
        cx.notify();
    }

    /// Marque la case choisie comme départ d’une zone, d’un trajet ou d’un motif.
    pub fn mark_level(&mut self, op: &'static str, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.levels.as_mut() {
            s.mark = Some((op, s.cursor));
            s.tool = Tool::Cursor;
        }
        cx.notify();
    }

    /// Niveau ouvert, avec ses retouches.
    pub fn level_draft(&self) -> Option<&Level> {
        self.projets.levels.as_ref()?.draft.as_ref().map(|d| &d.2)
    }

    /// Remplace le niveau ouvert en une retouche annulable.
    pub fn replace_level(&mut self, level: Level, cx: &mut Context<Self>) {
        let changed = self.edit_level(cx, |s| {
            let Some(d) = s.draft.as_mut().filter(|d| d.2 != level) else { return false };
            d.2 = level;
            true
        });
        if changed && let Some(s) = self.projets.levels.as_mut() {
            s.mark = None;
        }
    }

    pub fn set_level_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.levels.as_mut() {
            s.tab = tab;
        }
        cx.notify();
    }

    pub(crate) fn submit_level(&mut self, base: &Level, done: Done, cx: &mut Context<Self>) {
        let same = self.projets.levels.as_ref().and_then(|s| s.draft.as_ref()).is_some_and(|d| d.2 == *base);
        if !same {
            self.say(fiches::REOPEN, true);
            cx.notify();
            return;
        }
        match done {
            Done::Level(level) => {
                self.replace_level(*level, cx);
            }
            Done::Stamp(label) => self.add_stamp(&label, cx),
            Done::Balance(score) => {
                let stages = self.level_stages();
                if let Some(s) = self.projets.levels.as_mut() {
                    let out = match &s.trace {
                        Some(t) => t.balance(stages, base, &[base.score.clone(), score.clone()]),
                        None => Err("Teste ce niveau une fois pour comparer ses barèmes."),
                    };
                    s.balance = Some((score, out));
                }
            }
        }
        cx.notify();
    }

    fn add_stamp(&mut self, label: &str, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some((_, _, level)) = s.draft.as_ref() else { return };
        let from = s.mark.map(|m| m.1);
        let old = s.stamps.iter().position(|x| x.label.to_lowercase() == label.to_lowercase());
        if old.is_none() && s.stamps.len() >= MAX_STAMPS {
            self.say("Ce projet contient déjà 30 motifs. Réutilise un nom pour remplacer un motif.", true);
            return;
        }
        match Stamp::cut(level, s.layer, from, s.cursor, label, &levels::fresh_id()) {
            Ok(stamp) => {
                s.stamp = Some(stamp.id.clone());
                match old {
                    Some(i) => s.stamps[i] = stamp,
                    None => s.stamps.push(stamp),
                }
                s.mark = None;
                s.tool = Tool::Stamp;
                let all = s.stamps.iter().map(Stamp::to_json).collect();
                self.write_level_memory("stamps", all);
                self.say("Motif enregistré", false);
            }
            Err(e) => self.say(e, true),
        }
        cx.notify();
    }

    pub fn remove_stamp(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        s.stamps.retain(|x| x.id != id);
        s.stamp = s.stamps.first().map(|x| x.id.clone());
        let all = s.stamps.iter().map(Stamp::to_json).collect();
        self.write_level_memory("stamps", all);
        cx.notify();
    }

    /// Fichier d’une feuille de sprites ou d’une police, puis sa fiche.
    pub(crate) fn pick_level_file(&mut self, op: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = if op == "sheet" { "Choisir une feuille" } else { "Choisir une police" };
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(prompt.into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| this.load_level_file(op, &path, window, cx));
        })
        .detach();
    }

    pub fn load_level_file(&mut self, op: &'static str, path: &std::path::Path, window: &mut Window, cx: &mut Context<Self>) {
        let (max, why) = match op {
            "sheet" => (2_000_000, "Choisis une image PNG, WebP ou JPEG de 2 Mo maximum."),
            _ => (500_000, "Choisis une police TTF, OTF, WOFF ou WOFF2 de moins de 500 Ko."),
        };
        let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= max);
        match small.then(|| std::fs::read(path).ok()).flatten() {
            Some(bytes) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.open_level_form_with(op, "", Some((name, Arc::new(bytes))), window, cx);
            }
            None => self.say(why, true),
        }
        cx.notify();
    }

    // Export.

    /// Contenu du jeu exporté : nom de fichier proposé et octets.
    pub fn level_game(&mut self, windows: bool) -> anyhow::Result<(String, Vec<u8>)> {
        let stages = self.level_stages();
        let s = self.projets.levels.as_ref().ok_or_else(|| anyhow::anyhow!("L’atelier est fermé."))?;
        let title = Project::from_path(&s.project).map(|p| p.title).unwrap_or_default();
        anyhow::ensure!(!stages.0.is_empty(), "Crée un niveau avant d’exporter le jeu.");
        let levels: Vec<(String, &Level)> = stages.0.iter().map(|x| (x.title.clone(), &x.level)).collect();
        let first = s.draft.as_ref().map(|d| d.2.id.as_str());
        let bytes = if windows { level_export::windows_zip(&title, &levels, first)? } else { level_export::html(&title, &levels, first).into_bytes() };
        Ok((level_export::file_name(&title, windows), bytes))
    }

    pub(crate) fn export_level_game(&mut self, windows: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.save_level(window, cx);
        let (name, bytes) = match self.level_game(windows) {
            Ok(x) => x,
            Err(e) => {
                self.notice = Some(Notice { text: e.to_string().into(), problem: true });
                cx.notify();
                return;
            }
        };
        let done = if windows { "Dossier de jeu Windows exporté" } else { "Jeu exporté" };
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, bytes);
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

    pub(crate) fn create_level(&mut self, title: &str, width: usize, height: usize, starter: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projets.levels.as_ref().and_then(|s| Project::from_path(&s.project)) else { return };
        let id = levels::fresh_id();
        let level = if starter { Level::starter(width, height, &id) } else { Level::empty(width, height, &id) };
        let taken = |p: &str| self.vault.notes().iter().any(|n| n.path.to_lowercase() == p.to_lowercase());
        match level.map_err(str::to_owned).and_then(|l| levels::new_level_note(&project.folder, title, &l, taken)) {
            Ok((path, text)) => {
                self.save_level(window, cx);
                self.apply_op(Op::Write { path: path.clone(), text: text.clone(), expected: None }, None, "Niveau créé", window, cx);
                self.adopt_level(path, text, cx);
            }
            Err(e) => self.notice = Some(Notice { text: e.into(), problem: true }),
        }
        cx.notify();
    }

    /// Prend un niveau tout juste écrit comme niveau choisi, sans attendre le disque.
    fn adopt_level(&mut self, path: String, text: String, cx: &mut Context<Self>) {
        self.stop_level_play(cx);
        if let Some(s) = self.projets.levels.as_mut() {
            s.selected = Some(path.clone());
            s.draft = Level::parse(&text).map(|l| (path, text, l));
            s.dirty = false;
            forget(s);
        }
    }

    /// « Essayer le parcours » : crée le parcours des cristaux s’il n’y a aucun niveau, puis lance l’essai.
    pub fn try_starter_level(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projets.levels.as_ref().and_then(|s| Project::from_path(&s.project)) else { return };
        let existing = self.project_levels(&project).first().map(|l| l.0.clone());
        let path = match existing {
            Some(p) => p,
            None => {
                let path = format!("{}/Niveaux/{}.md", project.folder, levels::STARTER_TITLE);
                let level = Level::starter(18, 12, &levels::fresh_id()).expect("taille valide");
                let text = level.write_into(&format!("# {}\n", levels::STARTER_TITLE));
                self.apply_op(
                    Op::Write { path: path.clone(), text: text.clone(), expected: None },
                    None,
                    "Le parcours est enregistré dans ton projet. Arrête l’essai pour le modifier.",
                    window,
                    cx,
                );
                self.adopt_level(path, text, cx);
                self.toggle_level_play(window, cx);
                return;
            }
        };
        self.select_level(&path, window, cx);
        self.sync_level();
        self.toggle_level_play(window, cx);
    }

    /// Fiche envoyée par le formulaire.
    pub(crate) fn run_level_submit(&mut self, submit: Submit, cx: &mut Context<Self>) {
        if let Submit::Level { base, done } = submit {
            self.submit_level(&base, done, cx);
        }
    }
}

/// Ce qui n’a de sens que pour le niveau quitté.
fn forget(s: &mut LevelsState) {
    s.cursor = 0;
    s.segment = None;
    s.mark = None;
    s.stroke = None;
    s.past.clear();
    s.future.clear();
    s.balance = None;
}

pub(crate) fn note_title(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).trim_end_matches(".md").to_owned()
}
