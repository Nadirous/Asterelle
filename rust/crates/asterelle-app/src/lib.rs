//! Application Asterelle : un seul shell (barre du haut, dock, feuilles) pour toutes les vues.
//!
//! L’interface ne touche jamais au disque : lectures et écritures du coffre passent par
//! `asterelle_core::store`, sur l’exécuteur d’arrière-plan.

mod actions;
mod bibliotheque;
mod brouillons;
pub mod agenda;
pub mod agenda_outils;
pub mod agents;
pub mod assistant;
pub mod cours;
pub mod taches;
pub mod tri;
pub mod coworking;
mod atlas;
mod bureau;
mod chrome;
pub mod duo;
mod espaces;
mod fichiers_projet;
pub mod forms;
mod guide;
pub mod hotkey;
pub mod journal;
pub mod lecture;
pub mod memoire;
mod music;
mod notes;
pub mod outils_notes;
pub mod donnees;
pub mod manuscrit;
pub mod atelier2d;
mod atelier2d_carte;
mod atelier2d_fiches;
mod atelier2d_vue;
pub mod dessin;
pub mod dessin_fiches;
mod dessin_panneaux;
mod dessin_toile;
mod dessin_vue;
pub mod cahier;
pub mod montage;
pub mod tournage;
pub mod album;
mod curseur;
pub mod ecoute;
pub mod studio_son;
mod ocr;
pub mod portefeuille;
pub mod projets;
pub mod revisions;
pub mod revisions_fiches;
pub mod revisions_outils;
pub mod carnets;
pub mod ecrans;
pub mod guide_jeu;
pub mod recit;
pub mod ressources;
pub mod sortie;
pub mod versions;
pub mod voix;
pub mod tableau;
pub mod activite;
pub mod banque;
pub mod budget;
pub mod devoirs;
pub mod mise_en_page;
pub mod moteur;
pub mod scene3d;
pub mod accueil;
pub mod minuteur;
pub mod langue;
pub mod personnaliser;
pub mod equipe;
pub mod partage;
mod son;
pub mod stocks;
pub mod prevision;
pub mod essais;
pub mod studio;
pub mod suivi;
pub mod palette;
mod reglages;
pub use reglages::Secrets;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use asterelle_atlas::{Galaxy, GalaxyEvent};
use asterelle_core::{Note, NoteId, Vault};
use asterelle_search::Entry;
use asterelle_ui::editor::TextEditor;
use asterelle_ui::scene::{self, Scene};
use asterelle_ui::theme::{ActiveTheme, font, radius};
use asterelle_ui::{Matter, Theme};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyBinding,
    StatefulInteractiveElement,
    ParentElement, Pixels, Render, SharedString, Styled, Subscription, Window, actions, canvas, div, px,
};

use duo::{Duo, DuoEvent, Subject};
use memoire::{Memoire, MemoireEvent};
use assistant::{Assistant, AssistantEvent};
use coworking::{Coworking, CoworkingEvent};
use palette::{Catalog, Command, Palette, PaletteEvent};

actions!(
    asterelle,
    [OuvrirPalette, VueBureau, VueNotes, VueAtlas, VueAgenda, VueJournal, VueEspaces, VueProjets, VueReglages, ModeDuo, BasculerTheme, Suivant, Precedent, Enregistrer, NouvelleNote, CaptureRapide]
);

/// Message affiché sous la barre du haut (enregistrement, conflit, coffre introuvable).
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub text: SharedString,
    pub problem: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Bureau,
    Notes,
    Atlas,
    Agenda,
    Journal,
    Espaces,
    /// Mon atelier : projets et page projet.
    Projets,
    Reglages,
}

/// Rectangles mesurés au dernier dessin, pour vérifier la mise en page sans regarder.
#[derive(Clone, Copy, Debug, Default)]
pub struct Probe {
    pub viewport: gpui::Size<Pixels>,
    pub hero: Bounds<Pixels>,
    pub hero_content: Bounds<Pixels>,
    pub cards: Bounds<Pixels>,
    pub dock: Bounds<Pixels>,
    pub sheet: Bounds<Pixels>,
    pub sheet_footer: Bounds<Pixels>,
    pub note_body: Bounds<Pixels>,
}

pub type ProbeCell = Rc<RefCell<Probe>>;

/// Enfant invisible qui relève les bornes de son parent (à placer dans un parent `relative`).
pub(crate) fn probe(cell: &ProbeCell, set: fn(&mut Probe, Bounds<Pixels>)) -> impl IntoElement {
    let cell = cell.clone();
    canvas(move |b, _, _| set(&mut cell.borrow_mut(), b), |_, _, _, _| {}).absolute().inset_0()
}

/// Heure affichée : celle du système, ou une heure fixe pour les captures.
#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    pub date: chrono::NaiveDate,
    pub day: String,
    pub time: String,
    pub hour: u32,
}

impl Clock {
    pub fn now() -> Self {
        use chrono::{Datelike, Local, Timelike};
        let now = Local::now();
        let days = asterelle_core::date::days_from_civil(now.year() as i64, now.month(), now.day() as i64);
        Self { date: now.date_naive(), day: asterelle_core::date::day_label_fr(days), time: format!("{:02}:{:02}", now.hour(), now.minute()), hour: now.hour() }
    }

    pub fn fixed(year: i64, month: u32, day: i64, hour: u32, minute: u32) -> Self {
        let days = asterelle_core::date::days_from_civil(year, month, day);
        Self { date: chrono::NaiveDate::from_ymd_opt(year as i32, month, day as u32).unwrap_or_default(), day: asterelle_core::date::day_label_fr(days), time: format!("{hour:02}:{minute:02}"), hour }
    }

    pub fn greeting(&self) -> &'static str {
        if (5..18).contains(&self.hour) { "Bonjour" } else { "Bonsoir" }
    }
}

pub struct Options {
    pub vault: Vault,
    /// Agenda, journal en cours, préférences ; en mémoire sans profil.
    pub kv: asterelle_core::kv::Kv,
    /// Réglages et dossier du profil ; `None` pour la démonstration en mémoire.
    pub profile: Option<(PathBuf, asterelle_core::profile::Settings)>,
    /// Coffre sur disque et révision de chaque note ; `None` pour un coffre en mémoire.
    pub store: Option<(Arc<asterelle_core::store::Store>, Vec<String>)>,
    pub notice: Option<Notice>,
    pub first_name: String,
    pub scene_cache: Option<PathBuf>,
    pub clock: Option<Clock>,
    pub reduced_motion: bool,
    /// Protection des secrets (sauvegardes) ; le système par défaut.
    pub secrets: reglages::Secrets,
    /// Ouvre le guide de premier démarrage s’il n’a pas été vu (lancement normal seulement).
    pub first_launch_guide: bool,
    /// Clients des consultations : installés, ou simulés (tests, captures).
    pub clients: agents::Clients,
}

/// Message de démarrage : coffre introuvable, arrêt brutal, réglages repris de la 0.8.3.
pub fn startup_notice(start: &asterelle_core::store::Startup) -> Option<Notice> {
    if let Some(root) = &start.unavailable {
        return Some(Notice {
            text: format!("Ton coffre {} est introuvable (disque débranché ou dossier déplacé). La démonstration est ouverte.", root.display()).into(),
            problem: true,
        });
    }
    if let Some(problem) = &start.settings.problem {
        let text = if problem.locked {
            "Les réglages sont illisibles et n’ont pas pu être copiés : ils ne seront pas modifiés.".to_owned()
        } else {
            format!("Les réglages étaient illisibles. Copie gardée : {}", problem.copy.display())
        };
        return Some(Notice { text: text.into(), problem: true });
    }
    if start.crashed {
        return Some(Notice {
            text: "Asterelle ne s’est pas fermée correctement. Les notes non enregistrées sont dans le dossier Recupérations du profil.".into(),
            problem: true,
        });
    }
    if !start.imported.is_empty() {
        return Some(Notice { text: format!("Repris de la 0.8.3 : {}", start.imported.join(", ")).into(), problem: false });
    }
    if start.loaded.demo {
        return Some(Notice { text: "Coffre de démonstration : tes modifications sont gardées sur ce PC".into(), problem: false });
    }
    None
}

impl Options {
    /// Coffre en mémoire, sans profil : tests, captures, démonstration de secours.
    pub fn memory(vault: Vault) -> Self {
        Self {
            vault,
            kv: asterelle_core::kv::Kv::memory(),
            profile: None,
            store: None,
            notice: None,
            first_name: "Nadir".into(),
            scene_cache: None,
            clock: None,
            reduced_motion: false,
            secrets: reglages::Secrets::system(),
            first_launch_guide: false,
            clients: agents::Clients::Simulated,
        }
    }
}

pub fn catalog(vault: &Vault) -> Catalog {
    let notes = vault.notes();
    Catalog {
        entries: Arc::new(notes.iter().map(|n| Entry::new(&n.path, &n.text)).collect()),
        titles: Arc::new(notes.iter().map(|n| SharedString::from(n.title.clone())).collect()),
        folders: Arc::new(notes.iter().map(|n| SharedString::from(n.folder.clone())).collect()),
        recent: Arc::new(vault.recent()),
    }
}

/// Raccourcis globaux. Échap ne ferme que dans une palette ou une feuille.
pub fn init(cx: &mut App) {
    asterelle_ui::editor::bind_keys(cx);
    cx.bind_keys([
        // GPUI ne lie pas Tab : sans ces deux lignes, rien ne se parcourt au clavier.
        KeyBinding::new("tab", Suivant, None),
        KeyBinding::new("shift-tab", Precedent, None),
        KeyBinding::new("ctrl-k", OuvrirPalette, None),
        // L’ancien Ctrl+J (assistant) ouvre la même palette.
        KeyBinding::new("ctrl-j", OuvrirPalette, None),
        KeyBinding::new("ctrl-1", VueBureau, None),
        KeyBinding::new("ctrl-2", VueNotes, None),
        KeyBinding::new("ctrl-3", VueAtlas, None),
        KeyBinding::new("ctrl-shift-d", ModeDuo, None),
        KeyBinding::new("ctrl-s", Enregistrer, None),
        KeyBinding::new("ctrl-4", VueAgenda, None),
        KeyBinding::new("ctrl-5", VueJournal, None),
        KeyBinding::new("ctrl-6", VueEspaces, None),
        KeyBinding::new("ctrl-7", VueProjets, None),
        KeyBinding::new("ctrl-,", VueReglages, None),
        KeyBinding::new("ctrl-n", NouvelleNote, None),
        KeyBinding::new("ctrl-alt-n", CaptureRapide, None),
        KeyBinding::new("escape", palette::Fermer, Some("Palette")),
        KeyBinding::new("escape", palette::Fermer, Some("Feuille")),
    ]);
}

pub struct Shell {
    pub(crate) vault: Arc<Vault>,
    pub(crate) store: Option<Arc<asterelle_core::store::Store>>,
    /// Réglages Obsidian de la note du jour.
    pub(crate) daily: Option<asterelle_core::disk::Daily>,
    pub(crate) secrets: reglages::Secrets,
    /// Révision sur disque de chaque note (vide pour un coffre en mémoire).
    pub(crate) revs: Vec<String>,
    pub notice: Option<Notice>,
    pub(crate) vault_name: SharedString,
    /// Clé du coffre pour l’agenda et le journal, comme `vault.root` dans la 0.8.3.
    pub(crate) vault_key: String,
    /// Coffre de l’état actuel de `vault` : un changement de coffre ne remplit pas l’historique.
    applied: String,
    pub(crate) kv: Arc<std::sync::Mutex<asterelle_core::kv::Kv>>,
    pub(crate) profile: Option<(PathBuf, Arc<std::sync::Mutex<asterelle_core::profile::Settings>>)>,
    pub form: Option<Entity<forms::Form>>,
    form_subscription: Option<Subscription>,
    pub(crate) agenda: agenda::AgendaState,
    /// Accueil « Mon atelier » : disposition ouverte, projets tous affichés.
    pub(crate) home: accueil::HomeState,
    /// Outil ouvert à la place du jour dans l’agenda (import, semaine, minuteur, Google).
    pub(crate) agenda_tool: Option<agenda_outils::Tool>,
    /// Minuteur de concentration (`focus-clock`).
    pub(crate) focus: minuteur::Focus,
    pub(crate) focus_clock: Option<i64>,
    pub(crate) focus_watching: bool,
    /// « Relier Google Agenda ».
    pub calendar: asterelle_agents::calendar::CalendarOAuth,
    pub(crate) journal: journal::JournalState,
    pub(crate) atlas: atlas::AtlasState,
    pub(crate) music: music::MusicState,
    pub(crate) guide: guide::GuideState,
    pub(crate) projets: projets::ProjetsState,
    galaxy_subscription: Subscription,
    pub(crate) first_name: String,
    catalog: Catalog,
    pub view: View,
    pub(crate) scene: Entity<Scene>,
    pub(crate) galaxy: Entity<Galaxy>,
    pub(crate) galaxy_large: Option<Entity<Galaxy>>,
    pub large_atlas: bool,
    pub(crate) note: NoteId,
    pub(crate) editor: Option<Entity<TextEditor>>,
    /// Textes tapés qui ne sont pas encore dans le coffre.
    pub(crate) drafts: brouillons::Drafts,
    /// Séance de cartes d’un cours, posée par-dessus la vue.
    pub course: Option<cours::CourseReview>,
    /// Outils de lecture de la note ouverte.
    pub lecture: lecture::LectureState,
    pub(crate) more_open: bool,
    pub palette: Option<Entity<Palette>>,
    pub duo: Entity<Duo>,
    pub duo_open: bool,
    pub memoire: Option<Entity<Memoire>>,
    /// Assistant : gardé entre deux ouvertures pour qu’une réponse en cours continue.
    pub assistant: Option<Entity<Assistant>>,
    pub assistant_open: bool,
    assistant_ends: asterelle_agents::providers::Endpoints,
    pub coworking: Option<Entity<Coworking>>,
    pub coworking_open: bool,
    coworking_simulated: bool,
    /// Écriture demandée par une feuille, faite au prochain dessin (il faut la fenêtre).
    /// Fiche à ouvrir au prochain dessin, demandée sans fenêtre sous la main.
    pub(crate) pending_form: Option<forms::Kind>,
    pub(crate) pending_op: Option<(actions::Op, Option<String>, &'static str)>,
    pub(crate) agents: agents::AgentsState,
    /// Focus de la feuille : posé au prochain dessin, rendu au Shell à la fermeture.
    sheet_focus: FocusHandle,
    focus_sheet: bool,
    pub(crate) reduced_motion: bool,
    pub prefs: personnaliser::PrefState,
    pub(crate) clock: Clock,
    fixed_clock: bool,
    pub probe: ProbeCell,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) content_focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Shell {
    pub fn new(options: Options, cx: &mut Context<Self>) -> Self {
        let Options { vault, kv, profile, store, notice, first_name, scene_cache, clock, reduced_motion, secrets, first_launch_guide, clients } = options;
        let vault = Arc::new(vault);
        let (store, revs) = store.map_or((None, Vec::new()), |(s, r)| (Some(s), r));
        // Apparence choisie dans l’aperçu (nuit par défaut).
        if kv.read::<String>(reglages::MATTER_KEY).as_deref() == Some("papier") {
            cx.set_global(Theme::for_matter(Matter::Papier));
        }
        let vault_name = store
            .as_ref()
            .filter(|s| !s.is_demo())
            .and_then(|s| s.root().file_name().map(|n| SharedString::from(n.to_string_lossy().into_owned())))
            .unwrap_or_else(|| "Démonstration".into());
        let catalog = catalog(&vault);
        let galaxy = cx.new(|cx| {
            let mut g = Galaxy::new(&vault, 60_000, cx);
            g.reduced_motion = reduced_motion;
            g
        });
        let vault_key = store.as_ref().map(|s| s.root().to_string_lossy().into_owned()).unwrap_or_else(|| "demo".into());
        let (mut agents, phases) = agents::AgentsState::with_events(vault.clone(), revs.clone(), store.clone(), vault_key.clone(), clients);
        let memory = agents.memory();
        let desk = agents.desk.clone();
        let simulated = clients == agents::Clients::Simulated;
        // Clients simulés : un serveur local joue les fournisseurs, aucun service n’est appelé.
        let assistant_ends = if simulated {
            let (base, _) = asterelle_agents::providers::simulated::serve(asterelle_agents::providers::simulated::assistant(30));
            asterelle_agents::providers::Endpoints::all(&base)
        } else {
            asterelle_agents::providers::Endpoints::default()
        };
        let key = vault_key.clone();
        let duo = cx.new(move |_| Duo::new(desk, memory, key, simulated));
        Self::forward_phases(phases, duo.clone(), cx);
        let galaxy_subscription = cx.subscribe(&galaxy, Self::on_galaxy);
        let voice = voix::shared(cx);
        let subscriptions = vec![cx.subscribe(&duo, Self::on_duo), cx.observe(&voice, |this: &mut Self, voice, cx| this.voice_moved(&voice, cx))];
        if let Some(store) = store.clone() {
            Self::watch(store, cx);
        }
        if profile.is_some() {
            Self::schedule_backups(cx);
        }
        let note = vault.notes().iter().position(|n| n.title == "Optique").map_or(NoteId(0), NoteId);
        let fixed_clock = clock.is_some();
        if !fixed_clock {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(std::time::Duration::from_secs(20)).await;
                    let updated = this.update(cx, |this, cx| {
                        let now = Clock::now();
                        if now != this.clock {
                            this.clock = now;
                            cx.notify();
                        }
                    });
                    if updated.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        let daily = store.as_ref().and_then(|s| s.snapshot().ok()).and_then(|s| s.daily);
        let favorites = kv.read::<Vec<serde_json::Value>>(music::FAVORITES_KEY);
        let pace = kv.raw(lecture::PACE_KEY).cloned();
        let atlas_mode = kv.read::<String>(atlas::MODE_KEY).and_then(|m| atlas::projection_from_key(&m));
        let mut shell = Self {
            vault,
            daily,
            secrets,
            store,
            revs,
            vault_name,
            applied: vault_key.clone(),
            vault_key,
            kv: Arc::new(std::sync::Mutex::new(kv)),
            profile: profile.map(|(dir, settings)| (dir, Arc::new(std::sync::Mutex::new(settings)))),
            form: None,
            form_subscription: None,
            agenda: agenda::AgendaState::today(),
            home: accueil::HomeState::default(),
            agenda_tool: None,
            focus: minuteur::Focus::default(),
            focus_clock: None,
            focus_watching: false,
            calendar: agenda_outils::calendar_client(Default::default(), None, secrets),
            journal: journal::JournalState::today(),
            atlas: atlas::AtlasState::new(cx),
            music: music::MusicState::new(favorites, cx),
            guide: guide::GuideState::new(cx),
            projets: projets::ProjetsState::default(),
            notice,
            galaxy_subscription,
            first_name,
            catalog,
            view: View::Bureau,
            scene: cx.new(|_| Scene::new(scene_cache)),
            galaxy,
            galaxy_large: None,
            large_atlas: false,
            note,
            editor: None,
            drafts: brouillons::Drafts::default(),
            course: None,
            lecture: lecture::LectureState::new(pace),
            more_open: false,
            palette: None,
            duo,
            duo_open: false,
            memoire: None,
            assistant: None,
            assistant_open: false,
            assistant_ends,
            coworking: None,
            coworking_open: false,
            coworking_simulated: simulated,
            pending_op: None,
            pending_form: None,
            agents,
            sheet_focus: cx.focus_handle(),
            focus_sheet: false,
            reduced_motion,
            prefs: personnaliser::PrefState::new(reduced_motion),
            clock: clock.unwrap_or_else(Clock::now),
            fixed_clock,
            probe: ProbeCell::default(),
            focus_handle: cx.focus_handle(),
            content_focus: cx.focus_handle().tab_stop(false),
            _subscriptions: subscriptions,
        };
        // Projection de l’Atlas retenue par la 0.8.3 (`atlas-mode`) ou par l’aperçu.
        if let Some(projection) = atlas_mode {
            shell.atlas.projection = projection;
            shell.galaxy.update(cx, |g, cx| g.set_projection(projection, cx));
        }
        if first_launch_guide {
            shell.guide_first_launch(cx);
        }
        shell.calendar = agenda_outils::calendar_client(Default::default(), shell.settings(), shell.secrets);
        shell.load_focus();
        shell.watch_focus(cx);
        shell.load_preferences(cx);
        shell.load_language(cx);
        shell.load_drafts(cx);
        cx.on_app_quit(|this, cx| {
            this.flush_drafts(cx);
            async {}
        })
        .detach();
        shell
    }

    pub fn scene(&self) -> &Entity<Scene> {
        &self.scene
    }

    pub fn galaxy(&self) -> &Entity<Galaxy> {
        if self.large_atlas { self.galaxy_large.as_ref().unwrap_or(&self.galaxy) } else { &self.galaxy }
    }

    pub fn has_fixed_clock(&self) -> bool {
        self.fixed_clock
    }

    pub fn go(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if view != View::Agenda {
            self.agenda.project = None;
        }
        // Aller vers un projet ou un de ses ateliers ferme les écrans du coffre entier.
        if view == View::Projets {
            self.projets.close_screens();
        }
        self.view = view;
        self.more_open = false;
        if view == View::Atlas {
            let galaxy = self.galaxy().clone();
            window.focus(&galaxy.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// Dock et raccourcis : revenir à l’Atelier retrouve l’écran laissé ; y être déjà mène à
    /// l’accueil de l’Atelier.
    pub fn go_back_to(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        let p = &mut self.projets;
        let kept = (view == View::Projets && self.view != View::Projets).then(|| (p.library.take(), p.tools.take(), p.tables.take(), p.manuscript.take(), p.sorting.take()));
        self.go(view, window, cx);
        if let Some(kept) = kept {
            (self.projets.library, self.projets.tools, self.projets.tables, self.projets.manuscript, self.projets.sorting) = kept;
        }
    }

    pub fn open_note(&mut self, id: NoteId, window: &mut Window, cx: &mut Context<Self>) {
        if id != self.note || self.editor.is_none() {
            self.leave_editor(cx);
        }
        self.note = id;
        self.go(View::Notes, window, cx);
    }

    pub fn vault_note_titled(&self, title: &str) -> Option<NoteId> {
        let key = asterelle_search::fold(title);
        self.vault.notes().iter().position(|n| asterelle_search::fold(&n.title) == key).map(NoteId)
    }

    pub fn open_note_titled(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        let key = asterelle_search::fold(title);
        if let Some(i) = self.vault.notes().iter().position(|n| asterelle_search::fold(&n.title) == key) {
            self.open_note(NoteId(i), window, cx);
        }
    }

    /// Bascule l’Atlas entre le coffre de démonstration et 10 000 notes synthétiques.
    pub fn set_large_atlas(&mut self, large: bool, cx: &mut Context<Self>) {
        if large && self.galaxy_large.is_none() {
            let vault = asterelle_core::synthetic::vault(10_000, 7);
            let reduced = self.reduced_motion;
            let large = cx.new(|cx| {
                let mut g = Galaxy::new(&vault, 60_000, cx);
                g.reduced_motion = reduced;
                g
            });
            cx.subscribe(&large, Self::on_galaxy).detach();
            self.galaxy_large = Some(large);
        }
        self.large_atlas = large;
        cx.notify();
    }

    pub fn open_palette(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        let paper = cx.theme().matter == Matter::Papier;
        let catalog = self.catalog.clone();
        let palette = cx.new(|cx| Palette::new(catalog, query, paper, cx));
        cx.subscribe_in(&palette, window, Self::on_palette).detach();
        window.focus(&palette.focus_handle(cx), cx);
        self.palette = Some(palette);
        cx.notify();
    }

    pub fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn open_duo(&mut self, subject: Option<Subject>, cx: &mut Context<Self>) {
        let subject = match subject {
            Some(s) => s,
            None if self.vault.is_empty() => {
                self.notice = Some(Notice { text: "Crée d’abord une note à faire relire".into(), problem: false });
                cx.notify();
                return;
            }
            None => {
                let n = self.vault.note(self.note);
                Subject::note(self.note, &n.path, &n.title)
            }
        };
        let memory = self.agents.memory();
        let key = self.agents.key();
        self.duo.update(cx, |d, cx| d.set_subject(subject, memory, key, cx));
        self.memoire = None;
        self.duo_open = true;
        self.assistant_open = false;
        self.coworking_open = false;
        self.focus_sheet = true;
        cx.notify();
    }

    /// Feuille « Ma mémoire », ouverte sur la note affichée.
    pub fn open_memoire(&mut self, tab: memoire::Tab, cx: &mut Context<Self>) {
        let memory = self.agents.memory();
        let selected = self.vault.notes().get(self.note.0).map(|n| n.path.clone());
        let entity = cx.new(|cx| {
            let mut m = Memoire::new(memory, selected, cx);
            m.set_tab(tab, cx);
            m
        });
        self._subscriptions.push(cx.subscribe(&entity, Self::on_memoire));
        self.memoire = Some(entity);
        self.assistant_open = false;
        self.coworking_open = false;
        self.duo_open = false;
        self.focus_sheet = true;
        cx.notify();
    }

    fn on_memoire(&mut self, _: Entity<Memoire>, event: &MemoireEvent, cx: &mut Context<Self>) {
        match event.clone() {
            MemoireEvent::Close => self.memoire = None,
            MemoireEvent::OpenNote(path) => {
                if let Some(i) = self.vault.notes().iter().position(|n| n.path == path) {
                    self.leave_editor(cx);
                    self.note = NoteId(i);
                    self.view = View::Notes;
                    self.memoire = None;
                }
            }
            MemoireEvent::AskDuo { paths, goal } => self.open_duo(Some(Subject::sources(paths, goal)), cx),
            MemoireEvent::Bridge { title, text } => {
                self.memoire = None;
                let path = asterelle_core::store::free_path(&self.vault, "Mémoire/Passerelles", &title);
                self.pending_op = Some((actions::Op::Write { path: path.clone(), text: format!("# {title}\n\n{text}"), expected: None }, Some(path), "Note-pont créée"));
            }
        }
        cx.notify();
    }

    /// Feuille Assistant, créée au premier appel puis gardée.
    pub fn open_assistant(&mut self, cx: &mut Context<Self>) {
        let current = self.vault.notes().get(self.note.0).map(|n| n.path.clone());
        let entity = match self.assistant.clone() {
            Some(a) => a,
            None => {
                let keys = assistant::Keys::new(self.secrets, self.settings());
                let (kv, ends, vault, reduced) = (self.kv.clone(), self.assistant_ends.clone(), self.vault.clone(), self.reduced_motion);
                let a = cx.new(move |cx| {
                    let mut a = Assistant::new(kv, keys, ends, vault, cx);
                    a.reduced_motion = reduced;
                    a
                });
                self._subscriptions.push(cx.subscribe(&a, Self::on_assistant));
                self.assistant = Some(a.clone());
                a
            }
        };
        let (vault, key) = (self.vault.clone(), self.vault_key.clone());
        entity.update(cx, |a, cx| a.set_vault(vault, &key, current, cx));
        self.memoire = None;
        self.duo_open = false;
        self.assistant_open = true;
        self.coworking_open = false;
        self.focus_sheet = true;
        cx.notify();
    }

    /// « Conversation du projet » : l’Assistant ouvert sur la conversation propre au projet
    /// (sauf pendant une réponse, comme la 0.8.2).
    pub fn open_project_conversation(&mut self, project: &str, cx: &mut Context<Self>) {
        if self.assistant.as_ref().is_some_and(|a| a.read(cx).job.is_some()) {
            return;
        }
        self.open_assistant(cx);
        if let Some(a) = self.assistant.clone() {
            a.update(cx, |a, cx| a.switch_conversation(project, cx));
        }
    }

    /// Feuille Coworking : missions Claude Code, gardée d’une ouverture à l’autre.
    pub fn open_coworking(&mut self, cx: &mut Context<Self>) {
        let root = self.store.as_ref().map(|s| s.root().to_path_buf());
        if self.coworking.is_none() {
            let (launch, connection) = if self.coworking_simulated {
                (coworking::simulated(), None)
            } else {
                let preferred = self.settings().and_then(|s| s.lock().unwrap().claude_executable());
                let connection = asterelle_agents::connection::Connection::new(preferred, root.clone());
                (coworking::installed(connection.clone()), Some(connection))
            };
            let (reduced, kv) = (self.reduced_motion, self.kv.clone());
            let c = cx.new(move |cx| {
                let mut c = Coworking::new(launch, connection, kv, root, cx);
                c.reduced_motion = reduced;
                c
            });
            self._subscriptions.push(cx.subscribe(&c, Self::on_coworking));
            self.coworking = Some(c);
        }
        self.memoire = None;
        self.duo_open = false;
        self.assistant_open = false;
        self.coworking_open = true;
        self.focus_sheet = true;
        if let Some(c) = self.coworking.clone() {
            c.update(cx, |c, cx| c.check(cx));
        }
        cx.notify();
    }

    fn on_coworking(&mut self, c: Entity<Coworking>, event: &CoworkingEvent, cx: &mut Context<Self>) {
        match event {
            CoworkingEvent::Close => self.coworking_open = false,
            CoworkingEvent::SaveResult(text) => {
                // Comme la 0.8.2 : destination, titre et texte se relisent avant l’écriture.
                let title = format!("Réponse Claude Code {}", chrono::Local::now().format("%Y-%m-%d %Hh%M"));
                let mut options = vec![(actions::INBOX.to_owned(), actions::INBOX.to_owned())];
                options.extend(self.project_cards().iter().map(|c| (c.project.folder.clone(), c.project.title.clone())));
                let open = self.projets.open.as_deref().and_then(asterelle_studios::projects::Project::from_path);
                let selected = open.and_then(|p| options.iter().position(|o| o.0 == p.folder)).unwrap_or(0);
                let place = forms::Choice { title: "Destination".into(), options, selected };
                self.pending_form = Some(forms::Kind::ClaudeResult { title, reply: text.trim().to_owned(), place });
            }
            CoworkingEvent::PickExecutable => {
                let paths = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choisir le fichier Claude Code".into()) });
                let (c, settings) = (c.downgrade(), self.settings());
                cx.spawn(async move |_, cx| {
                    if let Ok(Ok(Some(mut paths))) = paths.await
                        && let Some(file) = paths.pop()
                        && let Ok(Some(chosen)) = c.update(cx, |c, cx| c.use_executable(file, cx))
                        && let Some(settings) = settings
                    {
                        let mut s = settings.lock().unwrap();
                        s.set_claude_executable(Some(&chosen));
                        let _ = s.persist();
                    }
                })
                .detach();
            }
            CoworkingEvent::PickFolder => {
                let paths = cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Choisir ce dossier".into()) });
                let c = c.downgrade();
                cx.spawn(async move |_, cx| {
                    if let Ok(Ok(Some(mut paths))) = paths.await
                        && let Some(folder) = paths.pop()
                    {
                        let _ = c.update(cx, |c, cx| c.choose(folder, cx));
                    }
                })
                .detach();
            }
        }
        cx.notify();
    }

    fn on_assistant(&mut self, a: Entity<Assistant>, event: &AssistantEvent, cx: &mut Context<Self>) {
        match event.clone() {
            AssistantEvent::Close => self.assistant_open = false,
            AssistantEvent::Export(markdown) => {
                let title = format!("Conversation {}", chrono::Local::now().format("%Y-%m-%d %Hh%M"));
                let path = asterelle_core::store::free_path(&self.vault, "Assistant", &title);
                self.pending_op = Some((actions::Op::Write { path: path.clone(), text: markdown, expected: None }, None, "Conversation exportée dans le coffre"));
            }
            AssistantEvent::Attach => {
                let paths = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Joindre ce fichier".into()) });
                let a = a.downgrade();
                cx.spawn(async move |_, cx| {
                    if let Ok(Ok(Some(mut paths))) = paths.await
                        && let Some(file) = paths.pop()
                    {
                        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let bytes = std::fs::metadata(&file)
                            .ok()
                            .filter(|m| m.len() <= 1_000_000)
                            .and_then(|_| std::fs::read(&file).ok())
                            .unwrap_or_default();
                        let _ = a.update(cx, |a, cx| {
                            if bytes.is_empty() {
                                a.error = Some("Fichier illisible ou trop lourd : 1 Mo au plus".into());
                                cx.notify();
                            } else {
                                a.attach(name, &bytes, cx);
                            }
                        });
                    }
                })
                .detach();
            }
        }
        cx.notify();
    }

    /// Transmet au Duo les phases envoyées par le bureau des consultations.
    fn forward_phases(mut phases: futures::channel::mpsc::UnboundedReceiver<asterelle_agents::jobs::Event>, duo: Entity<Duo>, cx: &mut Context<Self>) {
        use futures::StreamExt;
        let duo = duo.downgrade();
        cx.spawn(async move |_, cx| {
            while let Some(event) = phases.next().await {
                if duo.update(cx, |d, cx| d.on_event(&event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Le coffre a changé : le bureau et la mémoire voient le nouvel état.
    pub(crate) fn sync_agents(&mut self, cx: &mut Context<Self>) {
        self.agents.sync(self.vault.clone(), self.revs.clone(), self.store.clone(), &self.vault_key);
        if let Some(m) = self.memoire.clone() {
            let memory = self.agents.memory();
            m.update(cx, |m, cx| m.set_memory(memory, cx));
        }
        if let Some(a) = self.assistant.clone() {
            let (vault, current) = (self.vault.clone(), self.vault.notes().get(self.note.0).map(|n| n.path.clone()));
            let key = self.vault_key.clone();
            a.update(cx, |a, cx| a.set_vault(vault, &key, current, cx));
        }
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = if cx.theme().matter == Matter::Nuit { Matter::Papier } else { Matter::Nuit };
        self.set_matter(next, cx);
    }

    fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(window, cx);
        match command {
            Command::Go(view) => self.go_back_to(view, window, cx),
            Command::Duo => self.open_duo(None, cx),
            Command::Assistant => self.open_assistant(cx),
            Command::Coworking => self.open_coworking(cx),
            Command::Invitation => self.open_invitation(window, cx),
            Command::Library => self.open_library(window, cx),
            Command::NoteTools => self.open_note_tools(None, window, cx),
            Command::Sorting => self.open_sorting(window, cx),
            Command::Manuscript => self.open_manuscript(window, cx),
            Command::Tables => self.open_tables(window, cx),
            Command::Article => self.ask_article(window, cx),
            Command::FocusClock => self.open_focus_clock(window, cx),
            Command::Memoire(tab) => self.open_memoire(tab, cx),
            Command::ToggleTheme => self.toggle_theme(cx),
            Command::NewNote => self.open_form(forms::Kind::NewNote, window, cx),
            Command::NewProject => self.open_form(forms::Kind::NewProject { template: None }, window, cx),
            Command::Capture => self.open_capture(window, cx),
            Command::Guide => self.open_guide(cx),
            Command::Music => {
                if !self.music.open {
                    self.toggle_music(window, cx)
                }
            }
            Command::Note(id) => self.open_note(id, window, cx),
            Command::Ask(q) => self.open_duo(Some(Subject::question(&q)), cx),
        }
    }

    fn on_palette(&mut self, _: &Entity<Palette>, event: &PaletteEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            PaletteEvent::Run(command) => self.run(command.clone(), window, cx),
            PaletteEvent::Dismiss => self.close_palette(window, cx),
        }
    }

    fn on_galaxy(&mut self, _: Entity<Galaxy>, event: &GalaxyEvent, cx: &mut Context<Self>) {
        if let GalaxyEvent::Open(id) = event
            && !self.large_atlas
        {
            self.leave_editor(cx);
            self.note = *id;
            self.view = View::Notes;
            cx.notify();
        } else {
            match event {
                GalaxyEvent::Projection(p) => self.remember_projection(*p),
                GalaxyEvent::Cinema => self.atlas.cinema = !self.atlas.cinema,
                _ => {}
            }
            cx.notify();
        }
    }

    fn on_duo(&mut self, _: Entity<Duo>, event: &DuoEvent, cx: &mut Context<Self>) {
        match event {
            DuoEvent::Close => self.duo_open = false,
            DuoEvent::OpenNote(title) => {
                if let Some(id) = self.vault.resolve(title, "", true).or_else(|| {
                    let key = asterelle_search::fold(title);
                    self.vault.notes().iter().position(|n| asterelle_search::fold(&n.title) == key).map(NoteId)
                }) {
                    self.note = id;
                    self.view = View::Notes;
                    self.duo_open = false;
                }
            }
            DuoEvent::Keep { note: Some(note), markdown, .. } => {
                let n = self.vault.note(*note);
                let text = format!("{}{markdown}", n.text);
                let expected = self.store.is_some().then(|| self.revs.get(note.0).cloned().unwrap_or_default());
                self.pending_op = Some((actions::Op::Write { path: n.path.clone(), text, expected }, None, "Relecture ajoutée à la note"));
            }
            DuoEvent::Keep { note: None, markdown, title } => {
                let path = asterelle_core::store::free_path(&self.vault, "Mémoire/Réponses", title);
                self.pending_op = Some((actions::Op::Write { path: path.clone(), text: markdown.clone(), expected: None }, Some(path), "Réponses gardées dans tes notes"));
            }
        }
        cx.notify();
    }

    /// Remplace le texte d’une note dans l’index en mémoire.
    pub(crate) fn replace_note_text(&mut self, id: NoteId, text: String) {
        let notes: Vec<Note> = self
            .vault
            .notes()
            .iter()
            .enumerate()
            .map(|(i, n)| if i == id.0 { Note::new(n.path.clone(), text.clone(), n.modified) } else { n.clone() })
            .collect();
        self.vault = Arc::new(Vault::new(notes));
        self.catalog = catalog(&self.vault);
        let (vault, revs, store) = (self.vault.clone(), self.revs.clone(), self.store.clone());
        self.agents.sync(vault, revs, store, &self.vault_key);
    }

    /// Relit le coffre quand le système signale un changement, au plus deux fois par seconde.
    pub(crate) fn watch(store: Arc<asterelle_core::store::Store>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
                if !store.take_dirty() {
                    let current = this.read_with(cx, |this, _| this.store.as_ref().is_some_and(|s| Arc::ptr_eq(s, &store)));
                    if !current.unwrap_or(false) {
                        break;
                    }
                    continue;
                }
                let s = store.clone();
                let loaded = cx.background_spawn(async move { s.refresh().map(|l| l.map(|l| (catalog(&l.vault), l))) }).await;
                let current = this.update(cx, |this, cx| {
                    // Un autre coffre a été ouvert : cette surveillance s’arrête.
                    let current = this.store.as_ref().is_some_and(|s| Arc::ptr_eq(s, &store));
                    if current && let Ok(Some((catalog, loaded))) = loaded {
                        this.apply(loaded, catalog, cx);
                    }
                    current
                });
                if !current.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Recharge le coffre tout de suite (après un conflit).
    /// Relit le coffre depuis le disque (outils de capture).
    pub fn reload_vault(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.store.clone() else { return };
        cx.spawn(async move |this, cx| {
            let loaded = cx.background_spawn(async move { store.refresh().map(|l| l.map(|l| (catalog(&l.vault), l))) }).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(Some((catalog, loaded))) = loaded {
                    this.apply(loaded, catalog, cx);
                }
            });
        })
        .detach();
    }

    /// Remplace l’index par un nouvel état du coffre en gardant la note ouverte.
    /// L’index de recherche est construit en arrière-plan avant d’arriver ici.
    pub(crate) fn apply(&mut self, loaded: asterelle_core::store::Loaded, catalog: Catalog, cx: &mut Context<Self>) {
        let current = self.vault.notes().get(self.note.0).map(|n| n.path.clone());
        let written = self.writing_on_disk();
        let old = std::mem::replace(&mut self.vault, Arc::new(loaded.vault));
        let revs = std::mem::replace(&mut self.revs, loaded.revs);
        if self.applied == self.vault_key {
            self.remember_replaced(old, revs, cx);
        } else {
            self.applied = self.vault_key.clone();
        }
        self.daily = loaded.daily;
        self.catalog = catalog;
        self.note = current
            .and_then(|p| self.vault.notes().iter().position(|n| n.path == p))
            .map_or(NoteId(0), NoteId);
        self.follow_disk(written, cx);
        if self.vault.is_empty() {
            self.editor = None;
        }
        let reduced = self.reduced_motion;
        let vault = self.vault.clone();
        let galaxy = cx.new(|cx| {
            let mut g = Galaxy::new(&vault, 60_000, cx);
            g.reduced_motion = reduced;
            g
        });
        self.galaxy_subscription = cx.subscribe(&galaxy, Self::on_galaxy);
        self.galaxy = galaxy;
        self.restore_atlas(cx);
        self.sync_agents(cx);
        cx.notify();
    }

    fn on_open_palette(&mut self, _: &OuvrirPalette, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        } else {
            self.open_palette("", window, cx);
        }
    }

    fn on_close_sheet(&mut self, _: &palette::Fermer, window: &mut Window, cx: &mut Context<Self>) {
        if self.guide.page.is_some() {
            self.close_guide(window, cx);
        } else if self.form.is_some() {
            self.close_form(window, cx);
        } else if self.duo_open || self.memoire.is_some() || self.assistant_open || self.coworking_open {
            self.duo_open = false;
            self.memoire = None;
            self.assistant_open = false;
        self.coworking_open = false;
            window.focus(&self.focus_handle, cx);
            cx.notify();
        } else {
            cx.propagate();
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_space(cx);
        self.hush(cx);
        if let Some(tone) = self.alert_tone() {
            son::beep(tone);
        }
        let t = cx.theme().clone();
        let viewport = window.viewport_size();
        self.probe.borrow_mut().viewport = viewport;
        // La scène est demandée pour toutes les vues : revenir au Bureau ne la recalcule pas.
        let scale = window.scale_factor();
        self.scene.update(cx, |s, cx| s.request((f32::from(viewport.width), f32::from(viewport.height)), scale, cx));

        if let Some(kind) = self.pending_form.take() {
            self.open_form(kind, window, cx);
        }
        if let Some((op, open, done)) = self.pending_op.take() {
            self.apply_op(op, open, done, window, cx);
        }
        let over_scene = self.view == View::Bureau;
        let content = match self.view {
            View::Bureau => self.render_bureau(window, cx).into_any_element(),
            View::Notes => self.render_notes(window, cx).into_any_element(),
            View::Atlas => self.render_atlas(window, cx).into_any_element(),
            View::Agenda => self.render_agenda(window, cx).into_any_element(),
            View::Journal => self.render_journal(window, cx).into_any_element(),
            View::Espaces => self.render_espaces(window, cx).into_any_element(),
            View::Projets => self.render_projets(window, cx),
            View::Reglages => self.render_reglages(window, cx).into_any_element(),
        };

        let mut root = div()
            .id("asterelle")
            .key_context("Asterelle")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_open_palette))
            .on_action(cx.listener(|this, _: &VueBureau, w, cx| this.go(View::Bureau, w, cx)))
            .on_action(cx.listener(|this, _: &VueNotes, w, cx| this.go(View::Notes, w, cx)))
            .on_action(cx.listener(|this, _: &VueAtlas, w, cx| this.go(View::Atlas, w, cx)))
            .on_action(cx.listener(|this, _: &VueAgenda, w, cx| this.go(View::Agenda, w, cx)))
            .on_action(cx.listener(|this, _: &VueJournal, w, cx| this.go(View::Journal, w, cx)))
            .on_action(cx.listener(|this, _: &VueEspaces, w, cx| this.go(View::Espaces, w, cx)))
            .on_action(cx.listener(|this, _: &VueProjets, w, cx| this.go_back_to(View::Projets, w, cx)))
            .on_action(cx.listener(|this, _: &VueReglages, w, cx| this.go(View::Reglages, w, cx)))
            .on_action(cx.listener(|this, _: &NouvelleNote, w, cx| this.open_form(forms::Kind::NewNote, w, cx)))
            .on_action(cx.listener(|this, _: &CaptureRapide, w, cx| this.open_capture(w, cx)))
            .on_action(cx.listener(|this, _: &ModeDuo, _, cx| this.open_duo(None, cx)))
            .on_action(cx.listener(|this, _: &BasculerTheme, _, cx| this.toggle_theme(cx)))
            .on_action(cx.listener(Self::on_close_sheet))
            .on_action(cx.listener(|this, _: &Suivant, w, cx| this.tab_within_guide(true, w, cx)))
            .on_action(cx.listener(|this, _: &Precedent, w, cx| this.tab_within_guide(false, w, cx)))
            .on_action(cx.listener(|this, _: &Enregistrer, _, cx| this.save_editing(cx)))
            .capture_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && this.reading_alone() && this.palette.is_none() && this.form.is_none() {
                    this.set_reading_alone(false, cx);
                    cx.stop_propagation();
                } else if this.space_shortcut(&e.keystroke, w, cx) {
                    cx.stop_propagation();
                }
            }))
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(if over_scene { t.deep } else { t.page })
            .font_family(font::UI)
            .text_color(t.text);
        root = root.child(self.skip_link(cx));
        if over_scene {
            root = root.child(scene::backdrop(&self.scene, cx));
        }
        if !matches!(self.view, View::Bureau | View::Atlas) && t.look.surface != asterelle_ui::theme::Surface::Solid {
            root = root.child(scene::ruled(t.look.surface, t.hairline));
        }
        root = root.child(div().absolute().inset_0().child(content));
        let bare = self.journal_focused() || self.reading_alone();
        if !bare {
            root = root.child(self.top_bar(over_scene, cx));
        }
        if let Some(notice) = self.notice.clone() {
            root = root.child(self.notice_pill(notice, over_scene, cx));
        }
        if !bare {
            root = root.child(self.dock(over_scene, cx));
        }

        if self.music.open {
            root = root.child(self.render_music(cx));
        }
        if let Some(form) = self.form.clone() {
            root = root.child(self.form_sheet(form, over_scene, cx));
        }
        let sheet_open = self.duo_open || self.memoire.is_some() || self.assistant_open || self.coworking_open;
        if !sheet_open && self.sheet_focus.contains_focused(window, cx) {
            // Feuille fermée par un bouton ou le voile : le clavier revient au Shell.
            window.focus(&self.focus_handle, cx);
        }
        if sheet_open {
            if std::mem::take(&mut self.focus_sheet) {
                window.focus(&self.sheet_focus, cx);
            }
            root = root.child(self.sheet(over_scene, cx));
        }
        if let Some(course) = self.render_course(cx) {
            root = root.child(course);
        }
        if let Some(page) = self.guide.page {
            root = root.child(self.render_guide(page, over_scene, window, cx));
        }
        if let Some(palette) = self.palette.clone() {
            let scrim = t.scrim;
            root = root.child(
                div()
                    .id("palette-voile")
                    .absolute()
                    .inset_0()
                    .bg(scrim)
                    .flex()
                    .justify_center()
                    .pt(px((f32::from(viewport.height) * 0.14).max(56.)))
                    .on_click(cx.listener(|this, _, w, cx| this.close_palette(w, cx)))
                    .child(
                        div()
                            .id("palette")
                            .relative()
                            .w(px(640.).min(viewport.width - px(32.)))
                            .h_auto()
                            .max_h(viewport.height - px(96.))
                            .rounded(radius::PANEL)
                            .border_1()
                            .border_color(t.hairline_strong)
                            .overflow_hidden()
                            .when(over_scene, |d| d.child(scene::frost_layer(&self.scene, radius::PANEL, t.glass_tint, cx)))
                            .when(!over_scene, |d| d.bg(t.card))
                            .shadow_lg()
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(palette),
                    ),
            );
        }
        root.when(self.reduced_motion, |r| r)
    }
}

impl Shell {
    /// Feuille Mode Duo ou Mémoire : verre sur la scène, surface pleine ailleurs. Pied toujours visible.
    fn sheet(&self, over_scene: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let viewport = self.probe.borrow().viewport;
        let width = px(960.).min(viewport.width - px(48.));
        let height = px(680.).min(viewport.height - px(56. + 24.));
        div()
            .id("feuille-voile")
            .absolute()
            .inset_0()
            .bg(t.scrim)
            .flex()
            .justify_center()
            .items_end()
            .on_click(cx.listener(|this, _, _, cx| {
                this.duo_open = false;
                this.memoire = None;
                this.assistant_open = false;
                this.coworking_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("feuille")
                    .key_context("Feuille")
                    .track_focus(&self.sheet_focus)
                    .relative()
                    .w(width)
                    .h(height)
                    .mb(px(12.))
                    .rounded(radius::PANEL)
                    .border_1()
                    .border_color(t.hairline_strong)
                    .overflow_hidden()
                    .when(over_scene, |d| d.child(scene::frost_layer(&self.scene, radius::PANEL, t.glass_tint, cx)))
                    .when(!over_scene, |d| d.bg(t.page))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(probe(&self.probe, |p, b| p.sheet = b))
                    .child(div().absolute().inset_0().child(match (&self.memoire, &self.assistant, &self.coworking) {
                        (Some(m), _, _) => m.clone().into_any_element(),
                        (None, Some(a), _) if self.assistant_open => a.clone().into_any_element(),
                        (None, _, Some(c)) if self.coworking_open => c.clone().into_any_element(),
                        _ => self.duo.clone().into_any_element(),
                    }))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(72.))
                            .child(probe(&self.probe, |p, b| p.sheet_footer = b)),
                    ),
            )
    }
}

pub(crate) fn section_label(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let t = cx.theme();
    div().text_size(px(13.)).text_color(t.text_secondary).child(text.into())
}

pub(crate) const TOP_BAR: f32 = 56.;
/// Hauteur réservée au dock, marge comprise.
pub(crate) const DOCK_ZONE: f32 = 64. + 12. * 2.;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    fn shell(cx: &mut TestAppContext) -> (Entity<Shell>, &mut gpui::VisualTestContext) {
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(
                Options { clock: Some(Clock::fixed(2026, 12, 15, 21, 4)), reduced_motion: true, ..Options::memory(asterelle_core::demo::vault()) },
                cx,
            )
        });
        shell.update_in(cx, |s, w, cx| w.focus(&s.focus_handle, cx));
        (shell, cx)
    }

    #[gpui::test]
    fn skip_link_is_the_first_tab_stop_and_reaches_the_note(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        shell.update_in(cx, |s, w, cx| s.go(View::Notes, w, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("tab");
        // Le lien d’évitement, maintenant ciblé, écoute Entrée au prochain dessin.
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let reached = shell.update_in(cx, |s, w, _| s.content_focus.is_focused(w));
        assert!(reached, "Tab puis Entrée doit mener au texte de la note");
    }

    #[gpui::test]
    fn ctrl_j_opens_the_same_palette_as_ctrl_k(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-j");
        assert!(shell.read_with(cx, |s, _| s.palette.is_some()));
        cx.simulate_keystrokes("escape");
        assert!(shell.read_with(cx, |s, _| s.palette.is_none()));
        cx.simulate_keystrokes("ctrl-k");
        assert!(shell.read_with(cx, |s, _| s.palette.is_some()));
    }

    #[gpui::test]
    fn duo_results_survive_closing_the_sheet(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        shell.update(cx, |s, cx| {
            s.open_duo(None, cx);
            s.duo.update(cx, |d, cx| d.confirm(cx));
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        shell.update(cx, |s, cx| {
            assert!(!s.duo_open);
            s.open_duo(None, cx);
            assert!(matches!(s.duo.read(cx).stage, duo::Stage::Jobs(_)), "les réponses attendent Garder ou Effacer");
        });
    }

    /// Duo et Mémoire sur un vrai dossier : relecture gardée dans la note, note-pont créée,
    /// source modifiée hors d’Asterelle refusée avant tout envoi.
    #[gpui::test]
    fn duo_and_memory_write_through_the_vault_and_refuse_a_changed_source(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Optique.md"), "# Optique\n\nLa lentille convergente forme une image\n").unwrap();
        std::fs::write(dir.path().join("Télescope.md"), "# Télescope\n\nUne lentille convergente et un miroir\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-duo")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        shell.update(cx, |s, cx| {
            s.note = NoteId(s.vault.notes().iter().position(|n| n.path == "Optique.md").unwrap());
            s.open_duo(None, cx);
            s.duo.update(cx, |d, cx| d.confirm(cx));
        });
        cx.run_until_parked();
        shell.update(cx, |s, cx| s.duo.update(cx, |d, cx| d.keep(cx)));
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let text = std::fs::read_to_string(dir.path().join("Optique.md")).unwrap();
        assert!(text.starts_with("# Optique") && text.contains("## Relecture Duo") && text.contains("### Claude Code"), "{text}");

        shell.update(cx, |s, cx| s.open_memoire(memoire::Tab::Correspondances, cx));
        cx.run_until_parked();
        shell.update(cx, |s, cx| {
            let m = s.memoire.clone().expect("feuille Mémoire");
            m.update(cx, |m, cx| {
                assert_eq!(m.hits.as_ref().and_then(|h| h.first()).map(|h| h.path.as_str()), Some("Télescope.md"));
                m.bridge_from_match(cx);
            });
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let bridge = std::fs::read_to_string(dir.path().join("Mémoire").join("Passerelles").join("Optique et Télescope.md")).unwrap();
        assert!(bridge.contains("- [[Optique]]") && bridge.contains("- [[Télescope]]"));

        // Une source modifiée sur le disque après la vérification ne part pas.
        shell.update(cx, |s, cx| {
            s.note = NoteId(s.vault.notes().iter().position(|n| n.path == "Télescope.md").unwrap());
            s.open_duo(None, cx);
            s.duo.update(cx, |d, cx| d.ask(cx));
        });
        std::fs::write(dir.path().join("Télescope.md"), "# Télescope\n\nModifié ailleurs\n").unwrap();
        shell.update(cx, |s, cx| s.duo.update(cx, |d, cx| d.confirm(cx)));
        cx.run_until_parked();
        shell.update(cx, |s, cx| {
            let jobs = s.duo.read(cx).jobs.clone();
            assert!(jobs.iter().all(|j| j.error.as_deref().is_some_and(|e| e.contains("disque"))), "{jobs:?}");
        });
    }

    #[gpui::test]
    fn the_assistant_opens_from_the_palette_and_exports_into_the_vault(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Optique.md"), "# Optique\n\nLentilles\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-assistant")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        shell.update_in(cx, |s, w, cx| s.run(Command::Assistant, w, cx));
        shell.update(cx, |s, cx| {
            assert!(s.assistant_open && !s.duo_open && s.memoire.is_none());
            let a = s.assistant.clone().expect("feuille Assistant");
            a.update(cx, |a, cx| {
                assert_eq!(a.current.as_deref(), Some("Optique.md"), "la note ouverte est proposée comme contexte");
                a.history.push(asterelle_agents::conversation::Entry::user("Question sur l’optique", 0.0));
                a.export(cx);
            });
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let folder = dir.path().join("Assistant");
        let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 1);
        let text = std::fs::read_to_string(&files[0]).unwrap();
        assert!(text.contains("# Conversation Asterelle") && text.contains("Question sur l’optique"), "{text}");
        // La feuille se ferme, la conversation reste pour la prochaine ouverture.
        shell.update(cx, |s, cx| {
            s.assistant.clone().unwrap().update(cx, |_, cx| cx.emit(AssistantEvent::Close));
        });
        cx.run_until_parked();
        shell.update(cx, |s, cx| {
            assert!(!s.assistant_open);
            assert_eq!(s.assistant.clone().unwrap().read(cx).history.len(), 1);
        });
    }

    #[gpui::test]
    fn coworking_opens_on_the_vault_folder_and_replaces_the_other_sheets(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Optique.md"), "# Optique\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-coworking")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        shell.update_in(cx, |s, w, cx| s.run(Command::Assistant, w, cx));
        shell.update_in(cx, |s, w, cx| s.run(Command::Coworking, w, cx));
        let root = dir.path().canonicalize().unwrap();
        shell.update(cx, |s, cx| {
            assert!(s.coworking_open && !s.assistant_open && !s.duo_open && s.memoire.is_none());
            let c = s.coworking.clone().expect("feuille Coworking");
            c.update(cx, |c, cx| {
                assert_eq!(c.vault_root.as_ref().map(|p| p.canonicalize().unwrap()), Some(root.clone()));
                let folder = c.vault_root.clone().unwrap();
                c.choose(folder, cx);
                assert!(c.snapshot.folder.is_some() && c.error.is_none());
            });
        });
        // « Garder la dernière réponse dans une note » : Boîte de réception, comme la 0.8.2.
        shell.update(cx, |s, cx| {
            s.coworking.clone().unwrap().update(cx, |_, cx| cx.emit(CoworkingEvent::SaveResult("Plan proposé : lire, puis réviser".into())));
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        assert!(!dir.path().join("Boîte de réception").exists(), "rien avant la relecture");
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche de la réponse"));
        form.update(cx, |f, cx| f.set_field(0, "a/b", cx));
        submit(&shell, cx);
        assert!(shell.read_with(cx, |s, _| s.form.is_some()), "une barre oblique est refusée");
        form.update(cx, |f, cx| f.set_field(0, "Plan de révision", cx));
        submit(&shell, cx);
        cx.run_until_parked();
        let saved: Vec<_> = std::fs::read_dir(dir.path().join("Boîte de réception")).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(saved.len(), 1);
        let text = std::fs::read_to_string(&saved[0]).unwrap();
        assert!(text == "# Plan de révision\n\nPlan proposé : lire, puis réviser\n", "{text}");
        // Échap ferme la feuille ; la session reste pour la prochaine ouverture.
        cx.dispatch_action(palette::Fermer);
        shell.update(cx, |s, cx| {
            assert!(!s.coworking_open);
            assert!(s.coworking.clone().unwrap().read(cx).snapshot.folder.is_some());
        });
    }

    #[gpui::test]
    fn ctrl_s_writes_the_note_to_disk_and_external_edits_reload(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Optique.md"), "\u{feff}# Optique\r\nAvant\r\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-app")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(
                Options {
                    store: Some((store, loaded.revs)),
                    clock: Some(Clock::fixed(2026, 12, 15, 21, 4)),
                    reduced_motion: true,
                    ..Options::memory(loaded.vault)
                },
                cx,
            )
        });
        shell.update_in(cx, |s, w, cx| {
            s.open_note(NoteId(0), w, cx);
            s.start_editing(w, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("end");
        cx.simulate_input(" et après");
        cx.simulate_keystrokes("ctrl-s");
        cx.run_until_parked();
        let written = std::fs::read_to_string(dir.path().join("Optique.md")).unwrap();
        assert!(written.starts_with('\u{feff}') && written.contains("\r\n"), "BOM et CRLF gardés : {written:?}");
        assert!(written.contains(" et après"), "{written:?}");
        assert!(shell.read_with(cx, |s, _| s.editor.is_some()), "Ctrl+S ne quitte pas l’édition");
        assert_eq!(shell.read_with(cx, |s, _| s.notice.clone().unwrap().text), "Enregistré");

        std::fs::write(dir.path().join("Lumière.md"), "[[Optique]]").unwrap();
        for _ in 0..40 {
            cx.executor().advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
            if shell.read_with(cx, |s, _| s.vault.len()) == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        shell.read_with(cx, |s, _| {
            assert_eq!(s.vault.len(), 2, "la note créée ailleurs apparaît");
            assert_eq!(s.vault.note(s.note).title, "Optique", "la note ouverte reste ouverte");
        });
    }

    #[gpui::test]
    fn atlas_projections_filter_and_reload_keep_their_state(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("coffre/Études")).unwrap();
        std::fs::create_dir_all(dir.path().join("coffre/Création")).unwrap();
        std::fs::write(dir.path().join("coffre/Études/Optique.md"), "# Optique\n#physique [[Spectre]] [[Atelier]]").unwrap();
        std::fs::write(dir.path().join("coffre/Études/Spectre.md"), "#physique [[Optique]]").unwrap();
        std::fs::write(dir.path().join("coffre/Création/Atelier.md"), "Un atelier").unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.go(View::Atlas, w, cx));
        // Le bouton « Réseau » de la barre de projections.
        shell.update(cx, |s, cx| s.set_projection(asterelle_atlas::model::Projection::Reseau, cx));
        cx.run_until_parked();
        let galaxy = shell.read_with(cx, |s, _| s.galaxy.clone());
        galaxy.read_with(cx, |g, _| assert!(g.network_ready()));
        // Le filtre se tape comme un texte et éteint les autres étoiles.
        let filter = shell.read_with(cx, |s, _| s.atlas.filter.clone());
        filter.update(cx, |f, cx| f.set_text("#physique -titre:spectre", cx));
        galaxy.read_with(cx, |g, _| assert_eq!(g.filtered_count(), 1));
        // Une note ajoutée ailleurs recharge le coffre : projection et filtre restent.
        std::fs::write(dir.path().join("coffre/Études/Prisme.md"), "#physique [[Optique]]").unwrap();
        for _ in 0..40 {
            cx.executor().advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
            if shell.read_with(cx, |s, _| s.vault.len()) == 4 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        cx.run_until_parked();
        let galaxy = shell.read_with(cx, |s, _| s.galaxy.clone());
        galaxy.read_with(cx, |g, _| {
            assert_eq!(g.model().note_count, 4);
            assert_eq!(g.projection(), asterelle_atlas::model::Projection::Reseau);
            assert!(g.network_ready());
            assert_eq!(g.filtered_count(), 2, "Optique et Prisme");
        });
        // Au clavier, dans l’Atlas : 2 passe en Univers.
        galaxy.update_in(cx, |g, w, cx| w.focus(&g.focus_handle(cx), cx));
        cx.simulate_keystrokes("2");
        assert_eq!(shell.read_with(cx, |s, _| s.atlas.projection), asterelle_atlas::model::Projection::Univers);
    }

    /// Shell en mémoire avec un stockage local déjà rempli (repris de la 0.8.3).
    fn kv_shell(cx: &mut TestAppContext, kv: asterelle_core::kv::Kv) -> (Entity<Shell>, &mut gpui::VisualTestContext) {
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(
                Options { kv, clock: Some(Clock::fixed(2026, 12, 15, 21, 4)), reduced_motion: true, ..Options::memory(asterelle_core::demo::vault()) },
                cx,
            )
        });
        shell.update_in(cx, |s, w, cx| w.focus(&s.focus_handle, cx));
        cx.run_until_parked();
        (shell, cx)
    }

    #[gpui::test]
    fn music_favorites_follow_the_0_8_3_rules_and_storage(cx: &mut TestAppContext) {
        let mut kv = asterelle_core::kv::Kv::memory();
        // Favoris de la 0.8.3 : un valide, un d’une source inconnue, un illisible.
        kv.write(
            music::FAVORITES_KEY,
            serde_json::json!([
                {"url": "https://www.deezer.com/fr/playlist/3135558?utm_source=share", "title": "Soirée calme"},
                {"url": "https://example.com/morceau", "title": "Inconnu"},
                {"titre": "illisible"}
            ]),
        )
        .unwrap();
        kv.write(atlas::MODE_KEY, "network").unwrap();
        let (shell, cx) = kv_shell(cx, kv);
        shell.read_with(cx, |s, _| {
            let items = s.music_items();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].link.url, "https://www.deezer.com/playlist/3135558");
            assert_eq!(items[0].title, "Soirée calme");
            // La projection de l’Atlas choisie en 0.8.3 est reprise au démarrage.
            assert_eq!(s.atlas.projection, asterelle_atlas::model::Projection::Reseau);
        });

        // Le bouton de la barre du haut ouvre le panneau.
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let button = cx.debug_bounds("musique-bouton").expect("bouton Musique dans la barre du haut");
        cx.simulate_click(button.center(), gpui::Modifiers::none());
        assert!(shell.read_with(cx, |s, _| s.music_open()));

        // Adresse invalide : message, rien d’enregistré.
        let (url, title) = shell.read_with(cx, |s, _| s.music_fields());
        url.update(cx, |e, cx| e.set_text("https://open.spotify.com/track/court", cx));
        shell.update(cx, |s, cx| s.add_favorite(cx));
        shell.read_with(cx, |s, _| {
            assert!(s.music_status().unwrap().starts_with("Copie l’adresse complète"));
            assert_eq!(s.music_items().len(), 1);
        });

        // Adresse Spotify valide sans titre : titre par défaut, ajout en tête, stockage au format 0.8.3.
        url.update(cx, |e, cx| e.set_text("https://open.spotify.com/intl-fr/track/11dFghVXANMlKmJXsNCbNl?si=abc", cx));
        shell.update(cx, |s, cx| s.add_favorite(cx));
        let saved = shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw(music::FAVORITES_KEY).cloned().unwrap());
        assert_eq!(
            saved,
            serde_json::json!([
                {"url": "https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl", "title": "Morceau · Spotify"},
                {"url": "https://www.deezer.com/playlist/3135558", "title": "Soirée calme"}
            ])
        );
        assert_eq!(url.read_with(cx, |e, _| e.text().to_owned()), "");

        // Doublon refusé, même écrit autrement.
        url.update(cx, |e, cx| e.set_text("https://open.spotify.com/embed/track/11dFghVXANMlKmJXsNCbNl", cx));
        title.update(cx, |e, cx| e.set_text("Autre titre", cx));
        shell.update(cx, |s, cx| s.add_favorite(cx));
        shell.read_with(cx, |s, _| {
            assert_eq!(s.music_status(), Some("Ce lien figure déjà dans tes favoris"));
            assert_eq!(s.music_items().len(), 2);
        });

        // « Écouter » confie l’adresse officielle au système, puis on retire le favori en écoute.
        shell.update(cx, |s, cx| s.play_favorite(1, cx));
        shell.read_with(cx, |s, _| {
            assert_eq!(s.music.opened.as_deref(), Some("https://www.deezer.com/playlist/3135558"));
            assert_eq!(s.music.playing.as_deref(), Some("https://www.deezer.com/playlist/3135558"));
        });
        shell.update(cx, |s, cx| s.remove_favorite(1, cx));
        shell.read_with(cx, |s, _| {
            assert_eq!(s.music_items().len(), 1);
            assert_eq!(s.music.playing, None);
            assert_eq!(s.kv.lock().unwrap().raw(music::FAVORITES_KEY).unwrap().as_array().unwrap().len(), 1);
        });

        // Échap ferme le panneau et rend la main au shell.
        cx.simulate_keystrokes("escape");
        assert!(!shell.read_with(cx, |s, _| s.music_open()));
    }

    #[gpui::test]
    fn first_launch_guide_opens_once_and_works_with_the_keyboard(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(
                Options {
                    first_launch_guide: true,
                    clock: Some(Clock::fixed(2026, 12, 15, 21, 4)),
                    reduced_motion: true,
                    ..Options::memory(asterelle_core::demo::vault())
                },
                cx,
            )
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |s, _| s.guide_page()), Some(0));
        assert_eq!(shell.read_with(cx, |s, _| s.kv.lock().unwrap().read::<String>(guide::SEEN_KEY)), Some(guide::EDITION.into()));

        // Flèches : suivant et précédent, sans sortir des bornes.
        cx.simulate_keystrokes("left");
        assert_eq!(shell.read_with(cx, |s, _| s.guide_page()), Some(0));
        cx.simulate_keystrokes("right right");
        assert_eq!(shell.read_with(cx, |s, _| s.guide_page()), Some(2));
        cx.simulate_keystrokes("left");
        assert_eq!(shell.read_with(cx, |s, _| s.guide_page()), Some(1));

        // Tab mène au bouton de l’étape, Entrée l’active : « Choisir mon dossier » ouvre Réglages.
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        // Maj+Tab depuis le guide ne sort pas vers la barre du haut, Tab non plus après le dernier bouton.
        for keys in ["shift-tab", "tab tab tab tab tab", "shift-tab shift-tab"] {
            cx.simulate_keystrokes(keys);
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
            assert!(shell.update_in(cx, |s, w, cx| s.guide.focus.contains_focused(w, cx) && !s.guide.focus.is_focused(w)), "{keys} reste dans le guide");
        }
        shell.update(cx, |s, cx| {
            s.guide.focus_next = true;
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("tab");
        assert!(shell.update_in(cx, |s, w, cx| s.guide.focus.contains_focused(w, cx)), "Tab reste dans le guide");
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        // Entrée enfoncée puis relâchée : c’est le relâchement qui active le bouton.
        cx.simulate_keystrokes("enter");
        cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
        cx.run_until_parked();
        shell.read_with(cx, |s, _| {
            assert_eq!(s.guide_page(), None);
            assert_eq!(s.view, View::Reglages);
        });

        // La palette rouvre le guide ; Terminer à la dernière étape le ferme, Échap aussi.
        shell.update_in(cx, |s, w, cx| s.run(palette::Command::Guide, w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.guide_page()), Some(0));
        for _ in 0..guide::STEPS.len() {
            shell.update_in(cx, |s, w, cx| s.guide_next(w, cx));
        }
        assert_eq!(shell.read_with(cx, |s, _| s.guide_page()), None);
        shell.update(cx, |s, cx| s.open_guide(cx));
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        assert_eq!(shell.read_with(cx, |s, _| s.guide_page()), None);
        assert!(shell.update_in(cx, |s, w, _| s.focus_handle.is_focused(w)), "le clavier revient au shell");

        // Déjà vu : un nouveau lancement ne l’ouvre plus.
        let mut kv = asterelle_core::kv::Kv::memory();
        kv.write(guide::SEEN_KEY, guide::EDITION).unwrap();
        let (again, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { kv, first_launch_guide: true, reduced_motion: true, ..Options::memory(asterelle_core::demo::vault()) }, cx)
        });
        assert_eq!(again.read_with(cx, |s, _| s.guide_page()), None);
    }

    #[gpui::test]
    fn global_shortcut_opens_quick_capture_from_anywhere(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        // Palette ouverte dans l’Atlas : le raccourci la ferme et ouvre la capture.
        shell.update_in(cx, |s, w, cx| {
            s.go(View::Atlas, w, cx);
            s.open_palette("opt", w, cx);
            s.global_capture(w, cx);
        });
        let form = shell.read_with(cx, |s, _| {
            assert!(s.palette.is_none());
            s.form.clone().expect("capture ouverte")
        });
        assert!(matches!(form.read_with(cx, |f, _| f.kind.clone()), forms::Kind::Capture { .. }));
        // Pressé une seconde fois : la capture en cours reste, rien n’est perdu.
        shell.update_in(cx, |s, w, cx| s.global_capture(w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.form.as_ref().map(|f| f.entity_id())), Some(form.entity_id()));
    }

    #[gpui::test]
    fn atlas_projection_is_written_with_the_0_8_3_key(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        shell.update(cx, |s, cx| s.set_projection(asterelle_atlas::model::Projection::Cerveau, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.kv.lock().unwrap().read::<String>(atlas::MODE_KEY)), Some("brain".into()));
        // Palette : « Musique » ouvre le panneau.
        shell.update_in(cx, |s, w, cx| s.run(palette::Command::Music, w, cx));
        assert!(shell.read_with(cx, |s, _| s.music_open()));
    }

    /// Shell sur un coffre temporaire ; la corbeille est un dossier à côté.
    fn disk_shell<'a>(cx: &'a mut TestAppContext, dir: &std::path::Path) -> (Entity<Shell>, &'a mut gpui::VisualTestContext) {
        let (store, loaded) = asterelle_core::store::Store::open(&dir.join("coffre"), &dir.join("recup")).unwrap();
        store.set_trash_folder(dir.join("corbeille"));
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(
                Options {
                    store: Some((store, loaded.revs)),
                    clock: Some(Clock::fixed(2026, 12, 15, 21, 4)),
                    reduced_motion: true,
                    ..Options::memory(loaded.vault)
                },
                cx,
            )
        });
        shell.update_in(cx, |s, w, cx| w.focus(&s.focus_handle, cx));
        cx.run_until_parked();
        (shell, cx)
    }

    fn submit(shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext) {
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
        form.update(cx, |f, cx| f.submit(cx));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn ctrl_n_creates_a_note_on_disk_and_opens_it_for_editing(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("coffre/Études")).unwrap();
        std::fs::write(dir.path().join("coffre/Études/Optique.md"), "# Optique\n").unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        cx.simulate_keystrokes("ctrl-n");
        cx.run_until_parked();
        cx.simulate_input("Ondes");
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| f.set_field(1, "Études", cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(std::fs::read_to_string(dir.path().join("coffre/Études/Ondes.md")).unwrap(), "# Ondes\n\n");
        shell.read_with(cx, |s, _| {
            assert!(s.form.is_none());
            assert_eq!(s.view, View::Notes);
            assert_eq!(s.vault.note(s.note).path, "Études/Ondes.md");
            assert!(s.editor.is_some(), "la note vide s’ouvre en édition");
        });

        // Le même titre ne remplace jamais la note existante.
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::NewNote, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| {
            f.set_field(0, "Optique", cx);
            f.set_field(1, "Études", cx);
        });
        submit(&shell, cx);
        assert!(dir.path().join("coffre/Études/Optique 2.md").exists(), "un nom libre est choisi");
        assert_eq!(std::fs::read_to_string(dir.path().join("coffre/Études/Optique.md")).unwrap(), "# Optique\n");
    }

    #[gpui::test]
    fn an_empty_title_is_refused_with_a_message(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        cx.simulate_keystrokes("ctrl-n");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("le formulaire reste ouvert"));
        assert_eq!(form.read_with(cx, |f, _| f.error.clone()).as_deref(), Some("Donne un titre à la note"));
        cx.simulate_keystrokes("escape");
        assert!(shell.read_with(cx, |s, _| s.form.is_none()), "Échap ferme le formulaire");
    }

    #[gpui::test]
    fn rename_moves_the_file_and_trash_keeps_a_copy(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("coffre")).unwrap();
        std::fs::write(dir.path().join("coffre/Brouillon.md"), "# Brouillon\ntexte\n").unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| {
            s.open_note(NoteId(0), w, cx);
            s.open_form(forms::Kind::Rename { note: NoteId(0), path: "Brouillon.md".into() }, w, cx);
        });
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| f.set_field(0, "Projets/Plan", cx));
        submit(&shell, cx);
        assert!(!dir.path().join("coffre/Brouillon.md").exists());
        assert_eq!(std::fs::read_to_string(dir.path().join("coffre/Projets/Plan.md")).unwrap(), "# Brouillon\ntexte\n");
        assert_eq!(shell.read_with(cx, |s, _| s.vault.note(s.note).path.clone()), "Projets/Plan.md");

        // Un nom refusé par Windows reste dans le formulaire.
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::Rename { note: NoteId(0), path: "Projets/Plan.md".into() }, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| f.set_field(0, "Projets/aux", cx));
        submit(&shell, cx);
        assert!(shell.read_with(cx, |s, _| s.form.is_some()), "aux est un nom réservé");
        cx.simulate_keystrokes("escape");

        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::Trash { note: NoteId(0), title: "Plan".into() }, w, cx));
        submit(&shell, cx);
        assert!(!dir.path().join("coffre/Projets/Plan.md").exists());
        let trashed: Vec<_> = std::fs::read_dir(dir.path().join("corbeille")).unwrap().collect();
        assert_eq!(trashed.len(), 1, "le fichier est dans la corbeille");
        let copies = std::fs::read_dir(dir.path().join("recup")).unwrap().count();
        assert_eq!(copies, 2, "comme la 0.8.3, déplacer et jeter gardent chacun une copie de récupération");
        assert_eq!(shell.read_with(cx, |s, _| s.vault.len()), 0);
    }

    #[gpui::test]
    fn project_files_go_to_the_trash_and_travel_in_a_zip(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("coffre/Projets/Jeux/Lune");
        std::fs::create_dir_all(folder.join("Images")).unwrap();
        std::fs::write(folder.join("Lune.md"), "# Lune\n\n- [ ] Dessiner\n").unwrap();
        std::fs::write(folder.join("Règles.md"), "# Règles\nSauter deux fois\n").unwrap();
        std::fs::write(folder.join("Images/sol.png"), b"png").unwrap();
        std::fs::write(dir.path().join("coffre/Autre.md"), "# Autre\n").unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        let project = asterelle_studios::projects::Project::from_path("Projets/Jeux/Lune/Lune.md").unwrap();
        let sheet = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| {
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("feuille ouverte"));
            let forms::Kind::ProjectFiles(sheet) = form.read_with(cx, |f, _| f.kind.clone()) else { panic!("autre feuille") };
            *sheet
        };
        let act = |shell: &Entity<Shell>, act, cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::ProjectFiles(act), w, cx));
            cx.run_until_parked();
        };
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()).unwrap_or_default());
        use fichiers_projet::{Act, Sheet};
        shell.update_in(cx, |s, w, cx| {
            s.open_project(&project.path, w, cx);
            s.open_project_files(&project, w, cx);
        });
        let Sheet::Files { files, .. } = sheet(&shell, cx) else { panic!() };
        assert_eq!(files, ["Images/sol.png", "Règles.md"], "sans la fiche principale");

        // Un fichier demande une confirmation, puis part à la corbeille.
        let ask = Act::AskFile { project: project.clone(), file: "Images/sol.png".into() };
        act(&shell, ask, cx);
        assert!(folder.join("Images/sol.png").exists(), "rien avant la confirmation");
        submit(&shell, cx);
        cx.run_until_parked();
        assert!(!folder.join("Images/sol.png").exists());
        assert_eq!(notice(&shell, cx), "Fichier mis à la corbeille");
        assert_eq!(std::fs::read_dir(dir.path().join("corbeille")).unwrap().count(), 1);

        // L’archive refuse d’écraser le projet, puis le remet une fois parti.
        let archive = dir.path().join("lune.zip");
        std::fs::write(&archive, shell.read_with(cx, |s, _| s.project_archive(&project)).unwrap()).unwrap();
        let import = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.check_project_archive(&archive, w, cx));
            submit(shell, cx);
            cx.run_until_parked();
        };
        import(&shell, cx);
        assert_eq!(notice(&shell, cx), "Un projet porte déjà ce nom dans le coffre.");
        act(&shell, Act::AskProject(project.clone()), cx);
        assert!(folder.exists());
        submit(&shell, cx);
        cx.run_until_parked();
        assert!(!folder.exists(), "{}", notice(&shell, cx));
        assert_eq!(shell.read_with(cx, |s, _| (s.vault.len(), s.projets.open.clone())), (1, None), "seule l’autre note reste");
        import(&shell, cx);
        assert_eq!(notice(&shell, cx), "Projet importé");
        assert_eq!(std::fs::read_to_string(folder.join("Règles.md")).unwrap(), "# Règles\nSauter deux fois\n");
        assert_eq!(shell.read_with(cx, |s, _| s.projets.open.clone()).as_deref(), Some("Projets/Jeux/Lune/Lune.md"));

        std::fs::write(&archive, b"pas un zip").unwrap();
        shell.update_in(cx, |s, w, cx| s.check_project_archive(&archive, w, cx));
        assert!(notice(&shell, cx).starts_with("Impossible de lire ce ZIP"));
    }

    #[gpui::test]
    fn quick_capture_writes_to_the_inbox(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("coffre")).unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        cx.simulate_keystrokes("ctrl-alt-n");
        cx.run_until_parked();
        cx.simulate_input("Relire le chapitre 3");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let inbox: Vec<_> = std::fs::read_dir(dir.path().join("coffre/Boîte de réception")).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(inbox.len(), 1);
        let name = inbox[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("Capture ") && name.ends_with(".md") && !name.contains(':'), "{name}");
        assert_eq!(std::fs::read_to_string(&inbox[0]).unwrap(), "# Capture rapide\n\nRelire le chapitre 3\n");
        assert_eq!(shell.read_with(cx, |s, _| s.view), View::Bureau, "la capture ne change pas de vue");
    }

    #[gpui::test]
    fn captures_follow_the_sorting_rules(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(coffre.join("Cours")).unwrap();
        std::fs::write(coffre.join("Cours/Suites.md"), "# Suites\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        shell.update_in(cx, |s, w, cx| {
            s.open_sorting(w, cx);
            s.add_sorting_rule("rush", "Boîte de réception", cx);
            s.add_sorting_rule("Contrôle", "Cours", cx);
            s.add_sorting_rule(" , ", "Cours", cx);
        });
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().unwrap().text.to_string()), asterelle_studios::inbox::INCOMPLETE);
        let rules = shell.read_with(cx, |s, _| s.capture_rules());
        assert_eq!(rules.len(), 2);
        shell.update_in(cx, |s, w, cx| {
            s.raise_sorting_rule(&rules[1].id, cx);
            s.open_capture(w, cx);
        });
        assert_eq!(shell.read_with(cx, |s, _| s.capture_rules()[0].terms.clone()), "Contrôle");
        cx.run_until_parked();
        cx.simulate_input("controle de maths, rush");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().unwrap().text.to_string()), "Idée ajoutée à Cours");
        let kept: Vec<_> = std::fs::read_dir(coffre.join("Cours")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.starts_with("Capture ")).collect();
        assert_eq!(kept.len(), 1);
        shell.update(cx, |s, cx| {
            s.remove_sorting_rule(&rules[0].id, cx);
            s.remove_sorting_rule(&rules[1].id, cx);
        });
        assert!(shell.read_with(cx, |s, _| s.capture_rules()).is_empty());
    }

    #[gpui::test]
    fn the_manuscript_is_reordered_varied_checked_and_exported(cx: &mut TestAppContext) {
        use manuscrit::{Export, Tab};
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        let start = "# Phare\n\nAnna M. arrive.\n\n## Nuit\n\nIl fait noir.\n\n## Jour\n\nSelon une étude, 80 % des marins dorment.\n";
        std::fs::write(coffre.join("Phare.md"), start).unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let note = || std::fs::read_to_string(coffre.join("Phare.md")).unwrap();
        shell.update_in(cx, |s, w, cx| {
            s.open_path("Phare.md", w, cx);
            s.open_manuscript(w, cx);
        });
        settle(cx);
        // Plan : « Jour » passe avant « Nuit », avec son texte.
        shell.update_in(cx, |s, w, cx| s.move_manuscript_chapter(2, false, w, cx));
        settle(cx);
        let moved = note();
        assert!(moved.find("## Jour").unwrap() < moved.find("dorment").unwrap() && moved.find("dorment").unwrap() < moved.find("## Nuit").unwrap(), "{moved}");
        // Variante : gardée dans l’atelier, puis mise dans la note ; l’ancien texte reste repris.
        shell.update(cx, |s, cx| {
            s.pick_manuscript_tab(Tab::Variants, cx);
            s.pick_manuscript_chapter(2, cx);
            s.type_manuscript_variant("Claire", "La lune éclaire tout.", cx);
            s.save_manuscript_variant(cx);
        });
        settle(cx);
        assert_eq!(note(), moved, "garder une variante ne touche pas la note");
        let id = shell.read_with(cx, |s, _| s.manuscript_notebook().versions[0].id.clone());
        shell.update_in(cx, |s, w, cx| s.insert_manuscript_variant(&id, w, cx));
        settle(cx);
        assert!(note().contains("La lune éclaire tout.") && !note().contains("Il fait noir."));
        assert!(shell.read_with(cx, |s, _| s.manuscript_notebook().versions.iter().any(|v| v.text.contains("Il fait noir."))));
        // Vérifications : la source se note, un lien douteux est refusé, un nom se retire.
        shell.update(cx, |s, cx| {
            s.pick_manuscript_tab(Tab::Checks, cx);
            s.add_manuscript_name("Anna Morel", "Anna M.", cx);
        });
        settle(cx);
        let claim = asterelle_studios::manuscript::claims(&note()).into_iter().find(|c| c.sentence.contains("80 %")).unwrap();
        shell.update(cx, |s, cx| {
            s.ask_manuscript_source(Some(&claim.key), cx);
            s.save_manuscript_source("javascript:alert(1)", cx);
        });
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().unwrap().text.to_string()), asterelle_studios::manuscript::BAD_LINK);
        shell.update(cx, |s, cx| s.save_manuscript_source("https://exemple.fr/etude", cx));
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.manuscript_notebook());
        assert_eq!((book.claims[&claim.key].as_str(), book.names.len()), ("https://exemple.fr/etude", 1));
        shell.update(cx, |s, cx| s.remove_manuscript_name("Anna Morel", cx));
        // Exports : deux archives lisibles, la note reste la même.
        let before = note();
        for (kind, name) in [(Export::Epub, "livre.epub"), (Export::Docx, "livre.docx")] {
            shell.update(cx, |s, cx| {
                s.pick_manuscript_tab(Tab::Exports, cx);
                s.export_manuscript_to(kind, dir.path().join(name), cx);
            });
            settle(cx);
            assert!(std::fs::read(dir.path().join(name)).unwrap().starts_with(b"PK"), "{name}");
        }
        assert_eq!(note(), before);
        // Revenir ramène à la note ; le carnet a survécu.
        shell.update_in(cx, |s, w, cx| s.close_manuscript(w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.view), View::Notes);
    }

    #[gpui::test]
    fn agenda_events_are_stored_in_the_0_8_3_format(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        shell.update_in(cx, |s, w, cx| {
            s.go(View::Agenda, w, cx);
            s.open_form(forms::Kind::Event { existing: None, day: "2026-12-15".into() }, w, cx);
        });
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| {
            f.set_field(0, "Partiel d’optique", cx);
            f.set_field(2, "9:00", cx);
            f.set_field(3, "120", cx);
        });
        submit(&shell, cx);
        let raw = shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw("events:demo").cloned().expect("rendez-vous enregistré"));
        let event = &raw[0];
        assert_eq!(event["title"], "Partiel d’optique");
        assert_eq!(event["day"], "2026-12-15");
        assert_eq!(event["time"], "09:00", "l’heure est normalisée comme dans la 0.8.3");
        assert_eq!(event["duration"], 120);
        let today = shell.read_with(cx, |s, _| s.occurrences("2026-12-15", "2026-12-15"));
        assert_eq!(today.len(), 1);

        let existing = shell.read_with(cx, |s, _| s.events()[0].clone());
        let id = existing.id.clone();
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::Event { existing: Some(Box::new(existing)), day: "2026-12-15".into() }, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| f.set_field(0, "Partiel d’optique, salle B", cx));
        submit(&shell, cx);
        let events = shell.read_with(cx, |s, _| s.events());
        assert_eq!(events.len(), 1, "modifier ne duplique pas");
        assert_eq!(events[0].title, "Partiel d’optique, salle B");
        shell.update(cx, |s, cx| s.delete_event(&id, cx));
        cx.run_until_parked();
        assert!(shell.read_with(cx, |s, _| s.events().is_empty()));
    }

    #[gpui::test]
    fn journal_answers_go_into_the_daily_note(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("coffre/.obsidian")).unwrap();
        std::fs::write(dir.path().join("coffre/.obsidian/daily-notes.json"), r#"{"folder":"Quotidien","format":"YYYY-MM-DD"}"#).unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| {
            s.journal.day = "2026-12-15".into();
            s.go(View::Journal, w, cx);
        });
        cx.run_until_parked();
        shell.update(cx, |s, cx| {
            let first = s.journal.answers[1].clone();
            first.update(cx, |e, cx| e.set_text("Finir le TP", cx));
            s.journal.mood = 4;
        });
        shell.update_in(cx, |s, w, cx| s.save_journal(w, cx));
        cx.run_until_parked();
        let text = std::fs::read_to_string(dir.path().join("coffre/Quotidien/2026-12-15.md")).unwrap();
        assert!(text.starts_with("# 2026-12-15\n\n<!-- Asterelle journal début -->"), "{text}");
        assert!(text.contains("Humeur : 4/5") && text.contains("### Quelle est ma priorité de la journée ?\n\n> Finir le TP"), "{text}");
        let record = asterelle_core::journal::get_journal(&text);
        assert_eq!(record["focus"], "Finir le TP");
    }

    #[gpui::test]
    fn the_journal_keeps_morning_evening_drafts_and_streak_like_0_8_2(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("coffre")).unwrap();
        let today = asterelle_core::agenda::day_key(chrono::Local::now().date_naive());
        let yesterday = asterelle_core::agenda::shift_day(&today, -1);
        // Hier : une humeur enregistrée par la 0.8.2.
        let old = asterelle_core::journal::write_journal(&format!("# {yesterday}\n"), serde_json::json!({"mood": 2}).as_object().unwrap());
        std::fs::create_dir_all(dir.path().join("coffre/Journal")).unwrap();
        std::fs::write(dir.path().join(format!("coffre/Journal/{yesterday}.md")), old).unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.go(View::Journal, w, cx));
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let (n, bars) = shell.read_with(cx, |s, _| s.journal_overview());
        assert_eq!(n, 1, "hier compte quand aujourd’hui est vide");
        assert_eq!(bars.len(), 30);
        assert_eq!(bars[28], (yesterday.clone(), 2));
        // Le soir, puis un autre jour : la réponse non enregistrée reste.
        shell.update(cx, |s, cx| {
            s.journal_phase(journal::Phase::Evening, cx);
            s.journal.answers[2].update(cx, |e, cx| e.set_text("Le TP est rendu", cx));
            s.journal_mood(4, cx);
            s.journal_date(&yesterday, cx);
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |s, _| s.journal.mood), 2);
        shell.update(cx, |s, cx| s.journal_date(&today, cx));
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        shell.update(cx, |s, cx| {
            assert_eq!(s.journal.answers[2].read(cx).text(), "Le TP est rendu");
            assert_eq!(s.journal.mood, 4);
            // Le matin est montré ; la réponse du soir part quand même avec l’enregistrement.
            s.journal_phase(journal::Phase::Morning, cx);
            s.journal.answers[1].update(cx, |e, cx| e.set_text("Réviser l’optique", cx));
        });
        shell.update_in(cx, |s, w, cx| s.save_journal(w, cx));
        cx.run_until_parked();
        let text = std::fs::read_to_string(dir.path().join(format!("coffre/Journal/{today}.md"))).unwrap();
        assert!(text.starts_with(&format!("# {today}\n\n<!-- Asterelle journal début -->")), "{text}");
        let record = asterelle_core::journal::get_journal(&text);
        assert_eq!(serde_json::Value::Object(record.clone()), serde_json::json!({"good": "Le TP est rendu", "energy": "", "focus": "Réviser l’optique", "mood": 4}));
        assert!(shell.read_with(cx, |s, _| s.journal.edits.is_empty()));
        assert_eq!(shell.read_with(cx, |s, _| s.journal_overview().0), 2);
        // Se concentrer : barre du haut et dock masqués.
        shell.update(cx, |s, cx| s.toggle_journal_focus(cx));
        assert!(shell.read_with(cx, |s, _| s.journal_focused()));
        shell.update_in(cx, |s, w, cx| s.go(View::Agenda, w, cx));
        assert!(!shell.read_with(cx, |s, _| s.journal_focused()));
    }

    #[gpui::test]
    fn ticking_a_bureau_task_writes_the_checkbox(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("coffre")).unwrap();
        std::fs::write(dir.path().join("coffre/À faire.md"), "# À faire\r\n- [x] lu\r\n- [ ] Réviser\r\n  - [ ] Ranger\r\n").unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.toggle_task(NoteId(0), 2, w, cx));
        cx.run_until_parked();
        let text = std::fs::read_to_string(dir.path().join("coffre/À faire.md")).unwrap();
        assert_eq!(text, "# À faire\r\n- [x] lu\r\n- [ ] Réviser\r\n  - [x] Ranger\r\n", "seule la bonne case change, CRLF gardé");
    }

    fn fake_secrets() -> reglages::Secrets {
        reglages::Secrets {
            available: || true,
            protect: |plain| Ok(format!("test:{}", String::from_utf8_lossy(plain))),
            unprotect: |value| Ok(value.trim_start_matches("test:").as_bytes().to_vec()),
        }
    }

    /// Shell avec un vrai profil dans un dossier temporaire.
    fn profile_shell<'a>(cx: &'a mut TestAppContext, dir: &std::path::Path) -> (Entity<Shell>, &'a mut gpui::VisualTestContext) {
        let start = asterelle_core::store::startup(&dir.join("profils")).unwrap();
        start.store.set_trash_folder(dir.join("corbeille"));
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(
                Options {
                    store: Some((start.store, start.loaded.revs)),
                    kv: start.kv,
                    profile: Some((start.profile, start.settings)),
                    clock: Some(Clock::fixed(2026, 12, 15, 21, 4)),
                    reduced_motion: true,
                    secrets: fake_secrets(),
                    ..Options::memory(start.loaded.vault)
                },
                cx,
            )
        });
        cx.run_until_parked();
        (shell, cx)
    }

    #[gpui::test]
    fn the_interface_language_is_kept_imported_and_exported(cx: &mut TestAppContext) {
        use asterelle_ui::langue::{Language, tr};
        let dir = tempfile::tempdir().unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let close = |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| tr("Fermer", cx).to_string());
        assert_eq!(close(cx), "Fermer");
        shell.update(cx, |s, cx| s.show_language("en", cx));
        assert_eq!(close(cx), "Close");
        // Les réglages montrent la langue et retiennent les libellés rencontrés.
        shell.update_in(cx, |s, w, cx| s.go(View::Reglages, w, cx));
        cx.run_until_parked();
        assert!(cx.update(|_, cx| Language::labels(cx).iter().any(|l| l.0 == "Langue de l’interface" && l.1.is_some())));

        let file = dir.path().join("pt.json");
        std::fs::write(&file, r#"{"locale":"pt","name":"Português","strings":{"Fermer":"Fechar"}}"#).unwrap();
        shell.update(cx, |s, cx| s.import_language(&file, cx));
        assert_eq!(close(cx), "Fechar");
        shell.read_with(cx, |s, _| assert!(!s.notice.as_ref().unwrap().problem));
        // Un fichier refusé laisse la langue en place.
        std::fs::write(&file, r#"{"locale":"fr","name":"x","strings":{}}"#).unwrap();
        shell.update(cx, |s, cx| s.import_language(&file, cx));
        assert!(shell.read_with(cx, |s, _| s.notice.as_ref().unwrap().problem));
        assert_eq!(close(cx), "Fechar");

        let out = dir.path().join("Asterelle-langue.json");
        shell.update(cx, |s, cx| s.export_language_to(out.clone(), cx));
        let template: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(template["strings"]["Fermer"], "Fechar");
        // Au lancement suivant, la langue choisie revient.
        shell.update(cx, |s, cx| {
            Language::show(None, cx);
            s.load_language(cx);
            assert_eq!(s.language_packs().len(), 1);
        });
        assert_eq!(close(cx), "Fechar");
        shell.update(cx, |s, cx| s.show_language("fr", cx));
        assert_eq!(close(cx), "Fermer");
    }

    #[gpui::test]
    fn switching_vault_is_remembered_and_backups_follow_the_0_8_3_settings(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("Mes notes");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Été.md"), "# Été\n").unwrap();
        std::fs::create_dir_all(dir.path().join("copies")).unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        assert_eq!(shell.read_with(cx, |s, _| s.vault_name.clone()), "Démonstration");

        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        shell.read_with(cx, |s, _| {
            assert_eq!(s.vault_name, "Mes notes");
            assert_eq!(s.vault.len(), 1);
            assert_eq!(s.view, View::Bureau);
        });
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("profils/Asterelle Rust Aperçu/settings.json")).unwrap()).unwrap();
        let kept = std::path::Path::new(settings["root"].as_str().unwrap());
        assert_eq!(kept.canonicalize().unwrap(), coffre.canonicalize().unwrap(), "le coffre est retenu");
        assert!(!settings["root"].as_str().unwrap().starts_with(r"\\?\"), "chemin lisible sous Windows");

        // Formulaire : deux phrases différentes sont refusées.
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::Backup, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| {
            f.set_field(0, "phrase secrète longue", cx);
            f.set_field(1, "phrase secrete longue", cx);
            f.submit(cx);
        });
        assert_eq!(form.read_with(cx, |f, _| f.error.clone()).as_deref(), Some("Les deux phrases ne sont pas identiques"));
        cx.simulate_keystrokes("escape");

        // Le dossier choisi est passé directement (la boîte de dialogue est celle du système).
        shell.update(cx, |s, cx| s.enable_backups(dir.path().join("copies"), "phrase secrète longue".into(), 6, cx));
        cx.run_until_parked();
        let notice = shell.read_with(cx, |s, _| s.notice.clone().unwrap());
        assert!(!notice.problem && notice.text.starts_with("Sauvegarde chiffrée faite : 1 notes"), "{notice:?}");
        let copies: Vec<_> = std::fs::read_dir(dir.path().join("copies")).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(copies.len(), 1);
        let content = asterelle_core::backup::read(&std::fs::read(&copies[0]).unwrap(), "phrase secrète longue").unwrap();
        assert_eq!(content.name, "Mes notes");
        let config = shell.read_with(cx, |s, _| s.backup_config().expect("réglage backup du coffre"));
        assert!(config.enabled && config.hours == 6.0 && config.last > 0.0 && config.key.starts_with("test:"));

        // Restauration dans un nouveau dossier, sans toucher au coffre.
        shell.update(cx, |s, cx| s.restore_into(copies[0].clone(), dir.path().to_path_buf(), "phrase secrète longue".into(), cx));
        cx.run_until_parked();
        let notice = shell.read_with(cx, |s, _| s.notice.clone().unwrap());
        assert!(notice.text.starts_with("1 notes restaurées dans"), "{notice:?}");
        let restored = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).find(|n| n.starts_with("Asterelle-Restauration-"));
        let restored = dir.path().join(restored.expect("dossier restauré"));
        assert_eq!(std::fs::read_to_string(restored.join("Été.md")).unwrap(), "# Été\n");
        shell.update(cx, |s, cx| s.restore_into(copies[0].clone(), dir.path().to_path_buf(), "mauvaise phrase".into(), cx));
        cx.run_until_parked();
        assert!(shell.read_with(cx, |s, _| s.notice.clone().unwrap().problem), "mauvaise phrase signalée");

        // L’apparence est gardée pour le prochain lancement.
        shell.update(cx, |s, cx| s.toggle_theme(cx));
        assert_eq!(shell.read_with(cx, |s, _| s.kv.lock().unwrap().read::<String>("rust:matiere")), Some("papier".into()));
        shell.update(cx, |s, cx| s.toggle_theme(cx));
    }

    #[test]
    fn bureau_cards_shrink_but_stay_readable() {
        assert!((176.0..=248.0).contains(&bureau::card_height(700.)));
        assert_eq!(bureau::card_height(600.), 176.);
        assert!(bureau::card_height(1440.) <= 248.);
    }

    /// A10.03 : un projet modifié montre les mêmes données dans la recherche, la page, la note et sur le disque.
    #[gpui::test]
    fn an_edited_project_shows_the_same_data_everywhere(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("coffre")).unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Optique".into(), template: Template::Study }, w, cx));
        settle(cx);
        let path = "Projets/Révisions/Optique/Optique.md".to_owned();
        let task = forms::Submit::AddTask { path: path.clone(), title: "Calibrer le spectromètre".into(), due: None };
        shell.update_in(cx, |s, w, cx| s.run_submit(task, w, cx));
        settle(cx);
        let disk = std::fs::read_to_string(dir.path().join("coffre").join(&path)).unwrap();
        assert!(disk.contains("- [ ] Calibrer le spectromètre"), "{disk}");
        let found = shell.read_with(cx, |s, _| {
            let hits = asterelle_search::search(&s.catalog.entries, "calibrer spectrometre");
            assert_eq!(hits.len(), 1, "la recherche connaît la nouvelle tâche");
            s.vault.notes()[hits[0].index()].path.clone()
        });
        assert_eq!(found, path);
        shell.update_in(cx, |s, w, cx| s.open_project(&found, w, cx));
        settle(cx);
        let open = shell.read_with(cx, |s, _| {
            assert_eq!((s.view, s.projets.open.as_deref()), (View::Projets, Some(path.as_str())));
            assert_eq!(s.vault.note(s.note_at(&path).unwrap()).text.trim_end(), disk.trim_end(), "note et disque identiques");
            s.project_cards()[0].overview.open.iter().find(|t| t.label == "Calibrer le spectromètre").cloned().expect("tâche sur la page")
        });
        // Cochée depuis la page : la note, la recherche et le disque suivent.
        shell.update_in(cx, |s, w, cx| s.toggle_project_task(&open, w, cx));
        settle(cx);
        let disk = std::fs::read_to_string(dir.path().join("coffre").join(&path)).unwrap();
        assert!(disk.contains("- [x] Calibrer le spectromètre"), "{disk}");
        shell.read_with(cx, |s, _| {
            assert_eq!(s.vault.note(s.note_at(&path).unwrap()).text.trim_end(), disk.trim_end());
            assert!(s.project_cards()[0].overview.open.iter().all(|t| t.label != "Calibrer le spectromètre"));
        });
        // Dossier déplacé hors d’Asterelle : le projet devient indisponible, rien n’est recréé.
        let folder = dir.path().join("coffre/Projets/Révisions/Optique");
        std::fs::rename(&folder, dir.path().join("ailleurs")).unwrap();
        let start = std::time::Instant::now();
        while shell.read_with(cx, |s, _| s.note_at(&path).is_some()) && start.elapsed() < std::time::Duration::from_secs(5) {
            std::thread::sleep(std::time::Duration::from_millis(50));
            cx.executor().advance_clock(std::time::Duration::from_millis(500));
            settle(cx);
        }
        shell.read_with(cx, |s, _| {
            assert!(s.note_at(&path).is_none() && s.project_cards().is_empty());
            assert_eq!(s.projets.open.as_deref(), Some(path.as_str()), "la page reste, marquée indisponible");
        });
        assert!(!folder.exists(), "aucun projet vide à l’ancien chemin");
    }

    /// A10.05 : deux projets du même modèle ; modifier l’un ne touche ni l’autre ni le modèle.
    #[gpui::test]
    fn projects_from_one_template_stay_independent(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("coffre")).unwrap();
        let (shell, cx) = disk_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let make = |title: &str, cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: title.into(), template: Template::Study }, w, cx));
            settle(cx);
            dir.path().join(format!("coffre/Projets/Révisions/{title}/{title}.md"))
        };
        let (one, two) = (make("Optique", cx), make("Algèbre", cx));
        let fresh = std::fs::read_to_string(&one).unwrap();
        let other = std::fs::read(&two).unwrap();
        assert_eq!(fresh.replace("Optique", "Algèbre").into_bytes(), other, "même modèle au départ");
        let task = forms::Submit::AddTask { path: "Projets/Révisions/Optique/Optique.md".into(), title: "Rendre le TP".into(), due: None };
        shell.update_in(cx, |s, w, cx| s.run_submit(task, w, cx));
        settle(cx);
        assert_ne!(std::fs::read_to_string(&one).unwrap(), fresh, "le premier projet a changé");
        assert_eq!(std::fs::read(&two).unwrap(), other, "le second est intact");
        let three = make("Chimie", cx);
        assert_eq!(std::fs::read_to_string(three).unwrap(), fresh.replace("Optique", "Chimie"), "le modèle est intact");
    }

    #[gpui::test]
    fn projects_live_in_the_vault_like_the_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-projets")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        // Le formulaire refuse un projet sans modèle, avec le texte de la 0.8.2.
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::NewProject { template: None }, w, cx));
        let refused = shell.update(cx, |s, cx| s.form.clone().unwrap().read(cx).build(cx));
        assert_eq!(refused, Err("Choisis un modèle de projet.".to_owned()));
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(forms::Submit::NewProject { title: "Optique".into(), template: Template::Study }, w, cx);
        });
        settle(cx);
        let fiche = dir.path().join("Projets/Révisions/Optique/Optique.md");
        assert_eq!(
            std::fs::read_to_string(&fiche).unwrap(),
            "# Optique\n\n## Objectif de révision\n\n## Notions à comprendre\n\n## Questions pour me tester\n\n## Exercices\n\n- [ ] Relire le cours\n- [ ] Répondre aux questions sans aide\n- [ ] Reprendre les erreurs\n"
        );
        shell.read_with(cx, |s, _| {
            assert_eq!(s.view, View::Projets);
            assert_eq!(s.projets.open.as_deref(), Some("Projets/Révisions/Optique/Optique.md"));
            let cards = s.project_cards();
            assert_eq!(cards.len(), 1);
            assert_eq!(cards[0].overview.progress(), "0 sur 3 terminées");
        });
        // Même nom dans le même modèle : refusé, rien n’est écrasé.
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Optique".into(), template: Template::Study }, w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some("Il y a déjà un projet de ce nom dans ce modèle."));

        // Tâche datée en tête, étapes découpées, case cochée.
        let path = "Projets/Révisions/Optique/Optique.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::AddTask { path: path.clone(), title: "Rendre le TP".into(), due: Some("2026-12-18".into()) }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::Steps { path: path.clone() }, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| {
            f.set_field(0, "Lire le chapitre 3. Faire les exercices 4 et 5. Ranger le bureau", cx);
            f.submit(cx);
        });
        settle(cx);
        // Relecture : une étape reformulée, une retirée ; rien n’est encore écrit.
        assert!(!std::fs::read_to_string(&fiche).unwrap().contains("chapitre 3"));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        assert!(form.read_with(cx, |f, _| matches!(&f.kind, forms::Kind::StepsReview { steps, .. } if steps.len() == 3)));
        form.update(cx, |f, cx| {
            f.set_field(1, "Faire les exercices 4 et 5", cx);
            f.set_field(2, " ", cx);
            f.submit(cx);
        });
        settle(cx);
        // Une fiche modifiée entre-temps n’est pas touchée.
        let stale = forms::Submit::Steps { path: path.clone(), steps: vec!["Étape périmée".into()], rev: Some("ancienne".into()) };
        shell.update_in(cx, |s, w, cx| s.run_submit(stale, w, cx));
        settle(cx);
        assert_eq!(
            shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(),
            Some("La fiche du projet a changé. Relis la consigne dans le projet à jour.")
        );
        let first = shell.read_with(cx, |s, _| s.project_cards()[0].overview.open.iter().find(|t| t.label == "Relire le cours").cloned().unwrap());
        shell.update_in(cx, |s, w, cx| s.toggle_project_task(&first, w, cx));
        settle(cx);
        let text = std::fs::read_to_string(&fiche).unwrap();
        assert!(
            text.starts_with("# Optique\n\n- [ ] Lire le chapitre 3.\n- [ ] Faire les exercices 4 et 5\n- [ ] Rendre le TP @2026-12-18\n\n## Objectif de révision"),
            "{text}"
        );
        assert!(text.contains("- [x] Relire le cours\n"), "{text}");
        shell.read_with(cx, |s, _| {
            let o = &s.project_cards()[0].overview;
            assert_eq!(o.open[0].label, "Rendre le TP", "l’échéance passe devant");
            assert_eq!(o.progress(), "1 sur 6 terminée");
        });

        // Archiver range le projet sous « Archives » sans rien toucher d’autre.
        shell.update_in(cx, |s, w, cx| s.toggle_archive(&path, w, cx));
        settle(cx);
        let archived = std::fs::read_to_string(&fiche).unwrap();
        assert_eq!(archived, format!("{text}<!-- Asterelle projet archivé -->\n"));
        shell.read_with(cx, |s, _| {
            let card = &s.project_cards()[0];
            assert!(card.overview.archived);
            assert!(asterelle_studios::projects::Family::Archive.shows(&card.project, true));
            assert_eq!(s.notice.as_ref().map(|n| n.text.to_string()).as_deref(), Some("Projet rangé dans Mes projets → Archives."));
        });

        // Une fiche changée ailleurs n’est pas écrasée : la révision ne correspond plus.
        std::fs::write(&fiche, "# Optique\n\nModifié ailleurs\n- [ ] Une\n").unwrap();
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::AddTask { path: path.clone(), title: "Perdue".into(), due: None }, w, cx));
        settle(cx);
        assert_eq!(std::fs::read_to_string(&fiche).unwrap(), "# Optique\n\nModifié ailleurs\n- [ ] Une\n");
    }

    #[gpui::test]
    fn revision_cards_are_written_reviewed_and_rated_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use asterelle_studios::study::{CardForm, Deck, Rating};
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-cartes")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Optique".into(), template: Template::Study }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.open_study("Projets/Révisions/Optique/Optique.md", w, cx);
            s.set_study_today("2026-12-17");
        });
        settle(cx);
        // Le formulaire refuse une question sans réponse, avec le message de la 0.8.2.
        shell.update_in(cx, |s, w, cx| s.new_study_card(w, cx));
        let refused = shell.update(cx, |s, cx| {
            let form = s.form.clone().unwrap();
            form.update(cx, |f, cx| f.set_field(1, "Foyer d’une lentille ?", cx));
            form.read(cx).build(cx)
        });
        assert_eq!(refused, Err("Écris une réponse de 4 000 caractères maximum.".to_owned()));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));

        let qa = CardForm { prompt: "Foyer d’une lentille ?".into(), answer: "Le point où convergent les rayons".into(), chapter: "Lentilles".into(), hints: "Pense au soleil".into(), ..Default::default() };
        let cloze = CardForm { cloze: true, prompt: "La lumière va à {{300 000}} km/s.".into(), ..Default::default() };
        for card in [qa, cloze] {
            shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::StudyCard { id: None, card: Box::new(card) }, w, cx));
            settle(cx);
        }
        let file = dir.path().join("Projets/Révisions/Optique/Révisions/Cartes de révision.md");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Cartes de révision\n\n```asterelle-study\n{\"version\":1,\"intervals\":{\"again\":1,\"known\":3,\"easy\":7},\"cards\":[{\"kind\":\"qa\""), "{text}");
        let deck = Deck::parse(&text).unwrap();
        assert_eq!(deck.cards.len(), 2);
        assert_eq!(deck.cards[1].chapter(), "Général");
        assert!(deck.cards.iter().all(|c| c.due() == "2026-12-17" && c.interval() == 0));

        // Séance du jour : réponse révélée puis évaluée, échéance et historique écrits.
        shell.update_in(cx, |s, w, cx| s.start_study(false, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.rate_study(Rating::Known, w, cx);
            assert_eq!(s.study_session().unwrap().index, 0, "pas d’évaluation avant la réponse");
            s.reveal_study(cx);
            s.rate_study(Rating::Known, w, cx);
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            assert_eq!(s.study_session().unwrap().index, 1);
            s.reveal_study(cx);
            s.rate_study(Rating::Again, w, cx);
        });
        settle(cx);
        let deck = Deck::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((deck.cards[0].due(), deck.cards[0].interval()), ("2026-12-20", 3));
        assert_eq!((deck.cards[1].due(), deck.cards[1].interval()), ("2026-12-18", 1));
        assert_eq!(deck.history.as_ref().map(Vec::len), Some(2));
        shell.read_with(cx, |s, _| {
            let session = s.study_session().unwrap();
            assert_eq!(session.index, 2, "bilan de séance");
            assert_eq!(session.results.iter().map(|r| r.rating).collect::<Vec<_>>(), [Rating::Known, Rating::Again]);
            assert_eq!(session.results[1].question, "La lumière va à […] km/s.");
        });

        // Modifier la réponse remet la carte à aujourd’hui ; changer le chapitre la garde.
        let id = shell.read_with(cx, |s, _| s.study_cards()[0].id().to_owned());
        shell.update_in(cx, |s, w, cx| {
            s.end_study(cx);
            let card = CardForm { prompt: "Foyer d’une lentille ?".into(), answer: "Le point où convergent les rayons".into(), chapter: "Optique".into(), ..Default::default() };
            s.run_submit(forms::Submit::StudyCard { id: Some(id.clone()), card: Box::new(card) }, w, cx);
        });
        settle(cx);
        let deck = Deck::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((deck.cards[0].chapter(), deck.cards[0].due()), ("Optique", "2026-12-20"));

        // Un paquet abîmé n’est jamais réécrit : la carte est refusée.
        let broken = "# Cartes de révision\n\n```asterelle-study\n{abîmé\n```\n";
        shell.update_in(cx, |s, w, cx| {
            let path = "Projets/Révisions/Optique/Révisions/Cartes de révision.md".to_owned();
            let id = s.note_at(&path).unwrap();
            let expected = Some(s.revs.get(id.0).cloned().unwrap_or_default());
            s.apply_op(actions::Op::Write { path, text: broken.into(), expected }, None, "ok", w, cx);
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            let card = CardForm { prompt: "Q".into(), answer: "R".into(), ..Default::default() };
            s.run_submit(forms::Submit::StudyCard { id: None, card: Box::new(card) }, w, cx);
        });
        settle(cx);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some("Résous le conflit dans le fichier de cartes avant de le modifier."));
    }

    /// Ouvre un formulaire de révision, remplit ses champs dans l’ordre et l’envoie ; rend l’erreur affichée.
    fn fill_study(shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext, op: &'static str, index: Option<usize>, texts: &[&str]) -> Option<String> {
        shell.update_in(cx, |s, w, cx| s.open_study_form(op, index, None, w, cx));
        send_study(shell, cx, texts)
    }

    fn send_study(shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext, texts: &[&str]) -> Option<String> {
        cx.run_until_parked();
        let sent = shell.update_in(cx, |s, w, cx| {
            let form = s.form.clone().expect("formulaire ouvert");
            form.update(cx, |f, cx| {
                for (i, text) in texts.iter().enumerate() {
                    f.set_field(i, text, cx);
                }
            });
            let sent = form.read(cx).build(cx);
            match sent {
                Ok(x) => {
                    s.close_form(w, cx);
                    s.run_submit(x, w, cx);
                    None
                }
                Err(e) => {
                    s.close_form(w, cx);
                    Some(e)
                }
            }
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        sent
    }

    /// Outils de la 0.8.2 autour des cartes, écrits sur le disque : import, intervalles, examen, retard,
    /// QCM, paires, durée limitée, schéma masqué, carte audio et préparation d’une épreuve.
    #[gpui::test]
    fn study_tools_work_on_disk(cx: &mut TestAppContext) {
        use crate::revisions_outils::Panel;
        use asterelle_studios::study::{CardForm, Deck, Rating};
        use std::time::Duration;
        let dir = tempfile::tempdir().unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| {
            s.run_submit(forms::Submit::NewProject { title: "Optique".into(), template: asterelle_studios::projects::Template::Study }, w, cx);
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.open_study("Projets/Révisions/Optique/Optique.md", w, cx);
            s.set_study_today("2026-12-17");
        });
        settle(cx);
        let root = shell.read_with(cx, |s, _| s.store.as_ref().unwrap().root().to_path_buf());
        let file = root.join("Projets/Révisions/Optique/Révisions/Cartes de révision.md");
        let deck = || Deck::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let notice = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()).unwrap_or_default());

        // Import : tableau collé, puis fichier ; les doublons sont ignorés.
        let table = "Question\tRéponse\tChapitre\nFoyer ?\tPoint\tLentilles\nVergence ?\tDioptrie\tLentilles\nVitesse ?\t300 000 km/s\tLumière";
        assert_eq!(fill_study(&shell, cx, "import", None, &[table]), None);
        assert_eq!(deck().cards.len(), 3);
        assert_eq!(notice(cx), asterelle_studios::study_tools::import_line(3, 0));
        let csv = dir.path().join("cartes.csv");
        std::fs::write(&csv, "Question;Réponse;Chapitre\nFoyer ?;Point;Lentilles\nIndice ?;n;Lentilles\n").unwrap();
        shell.update_in(cx, |s, w, cx| {
            s.open_study_form("import", None, None, w, cx);
            s.form.clone().unwrap().update(cx, |f, cx| f.load_card_table(&csv, cx));
        });
        assert_eq!(send_study(&shell, cx, &["aussi du texte"]).as_deref(), Some("Choisis le fichier ou le tableau collé."));
        shell.update_in(cx, |s, w, cx| {
            s.open_study_form("import", None, None, w, cx);
            s.form.clone().unwrap().update(cx, |f, cx| f.load_card_table(&csv, cx));
        });
        assert_eq!(send_study(&shell, cx, &[]), None);
        assert_eq!(deck().cards.len(), 4);

        // Intervalles : refusés s’ils décroissent, puis écrits.
        assert_eq!(fill_study(&shell, cx, "intervals", None, &["5", "3", "7"]).as_deref(), Some("Saisis des intervalles croissants, de 1 à 365 jours."));
        assert_eq!(fill_study(&shell, cx, "intervals", None, &["2", "4", "9"]), None);
        assert_eq!((deck().intervals.again, deck().intervals.known, deck().intervals.easy), (2, 4, 9));

        // Examen : date passée ou capacité refusées, puis planning montré.
        assert_eq!(fill_study(&shell, cx, "exam", None, &["2026-12-01", "6"]).as_deref(), Some("Choisis une date d’examen valide."));
        assert_eq!(fill_study(&shell, cx, "exam", None, &["2026-12-20", "0"]).as_deref(), Some("Choisis entre 1 et 100 cartes par jour."));
        assert_eq!(fill_study(&shell, cx, "exam", None, &["2026-12-20", "2"]), None);
        assert_eq!(deck().exam(), Some(("2026-12-20", 2)));
        assert!(shell.read_with(cx, |s, _| matches!(s.study_panel(), Some(Panel::Schedule))));

        // Retard : deux cartes par jour à partir du nouveau jour.
        shell.update(cx, |s, _| s.set_study_today("2026-12-22"));
        assert_eq!(fill_study(&shell, cx, "catch-up", None, &["2"]), None);
        let mut due: Vec<String> = deck().cards.iter().map(|c| c.due().to_owned()).collect();
        due.sort();
        assert_eq!(due, ["2026-12-22", "2026-12-22", "2026-12-23", "2026-12-23"]);

        // Séance : réponse, confiance, erreur et temps gardés ; bilan exportable.
        shell.update_in(cx, |s, w, cx| {
            s.start_study(true, w, cx);
            s.set_study_response("point", "high", cx);
        });
        cx.executor().advance_clock(Duration::from_secs(3));
        shell.update_in(cx, |s, w, cx| {
            s.reveal_study(cx);
            assert_eq!(s.study_session().unwrap().answer, "point");
            s.rate_study(Rating::Known, w, cx);
        });
        settle(cx);
        shell.update(cx, |s, cx| {
            let x = s.study_session().unwrap();
            assert_eq!((x.index, x.results[0].ms, x.results[0].confidence, x.answer.as_str()), (1, 3000, "high", ""));
            assert!(s.projets.study.as_ref().unwrap().response.read(cx).text().is_empty(), "champ vidé pour la carte suivante");
            let (name, text) = s.study_report().unwrap();
            assert_eq!(name, "Bilan de révision — Optique.md");
            assert!(text.contains("3 s") && text.contains("Très sûr"), "{text}");
            s.end_study(cx);
        });

        // Durée : à zéro la séance passe au bilan.
        shell.update_in(cx, |s, w, cx| {
            s.projets.study.as_mut().unwrap().minutes = 5;
            s.start_study(true, w, cx);
        });
        cx.executor().advance_clock(Duration::from_secs(290));
        cx.run_until_parked();
        shell.read_with(cx, |s, _| assert_eq!(s.study_session().unwrap().index, 0));
        for _ in 0..50 {
            cx.executor().advance_clock(Duration::from_millis(250));
            cx.run_until_parked();
        }
        shell.update(cx, |s, cx| {
            let x = s.study_session().unwrap();
            assert_eq!(x.index, x.cards.len(), "temps écoulé");
            s.end_study(cx);
            s.projets.study.as_mut().unwrap().minutes = 0;
        });

        // QCM : trois propositions, réponse choisie au clavier.
        shell.update_in(cx, |s, w, cx| {
            let card = CardForm { prompt: "Capitale ?".into(), answer: "Paris".into(), choices: "Lyon | Ce n’est pas la capitale\nMarseille".into(), ..Default::default() };
            s.run_submit(forms::Submit::StudyCard { id: None, card: Box::new(card) }, w, cx);
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.start_quiz(w, cx);
            let x = s.study_session().unwrap();
            assert_eq!((x.cards.len(), x.choices.len(), x.practice), (1, 3, true));
            let right = x.choices.iter().position(|c| c.2).unwrap();
            assert!(!s.study_key("space", w, cx) || !s.study_session().unwrap().revealed, "un QCM se répond en choisissant");
            assert!(s.study_key(&(right + 1).to_string(), w, cx));
            assert_eq!((s.study_session().unwrap().revealed, s.study_session().unwrap().answer.as_str()), (true, "Paris"));
            s.end_study(cx);
        });

        // Paires : une réponse ne sert qu’une fois.
        shell.update(cx, |s, cx| {
            s.open_pairs(cx);
            let Some(Panel::Pairs(p)) = s.study_panel() else { panic!("paires") };
            let n = p.cards.len();
            s.pick_pair(1, cx);
            s.pick_pair(1, cx);
            let Some(Panel::Pairs(p)) = s.study_panel() else { panic!("paires") };
            assert_eq!(p.picks.iter().flatten().count(), 1);
            assert_eq!(p.picks[1], Some(1));
            assert_eq!(n, 5);
            s.check_pairs(cx);
        });
        settle(cx);

        // Schéma masqué : deux zones donnent deux cartes et une seule image.
        let png = dir.path().join("oeil.png");
        image::RgbaImage::from_pixel(60, 40, image::Rgba([200, 180, 160, 255])).save(&png).unwrap();
        shell.update_in(cx, |s, w, cx| {
            s.load_study_file("mask", &png, w, cx);
            s.keep_mask_zone(cx);
            s.set_mask_zone([10., 10., 20., 20.], "Cornée", cx);
            s.keep_mask_zone(cx);
            s.set_mask_zone([50., 40., 200., 20.], "Trop large", cx);
            s.keep_mask_zone(cx);
            s.set_mask_zone([50., 40., 20., 20.], "Rétine", cx);
            s.keep_mask_zone(cx);
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.create_mask_cards(w, cx));
        settle(cx);
        assert_eq!(notice(cx), "2 cartes créées");
        assert_eq!((deck().cards.len(), deck().media.len()), (7, 1));
        assert!(deck().card_media(&deck().cards[6]).is_some());

        // Un fichier qui n’est pas une image est refusé sans rien écrire.
        shell.update_in(cx, |s, w, cx| s.load_study_file("mask", &csv, w, cx));
        assert!(shell.read_with(cx, |s, _| s.notice.as_ref().unwrap().problem));

        // Carte audio.
        let wav = dir.path().join("mot.wav");
        std::fs::write(&wav, b"RIFF\0\0\0\0WAVEfmt ").unwrap();
        shell.update_in(cx, |s, w, cx| s.load_study_file("audio", &wav, w, cx));
        assert_eq!(send_study(&shell, cx, &["Anglais", "Écoute", "through"]), None);
        assert_eq!((deck().cards.len(), deck().media.len(), notice(cx).as_str()), (8, 2, "Carte créée"));

        // Épreuve : passage chronométré, question, exercice, durée, retrait.
        assert_eq!(fill_study(&shell, cx, "parts", None, &["", "60", ""]).as_deref(), Some("Écris un nom."));
        assert_eq!(fill_study(&shell, cx, "parts", None, &["Accroche", "30", ""]), None);
        assert_eq!(fill_study(&shell, cx, "questions", None, &["Pourquoi ce sujet ?", "Une réponse"]), None);
        assert_eq!(fill_study(&shell, cx, "exercises", None, &["Problème", "40", "D’abord"]), None);
        assert_eq!(fill_study(&shell, cx, "limit", None, &["60"]), None);
        assert_eq!(deck().oral.as_ref().map(|o| (o.limit, o.planned(), o.questions.len())), Some((60, 40, 1)));
        shell.update(cx, |s, cx| {
            s.open_rehearsal(0, cx);
            s.rehearse("start", cx);
        });
        cx.executor().advance_clock(Duration::from_secs(20));
        shell.update(cx, |s, cx| s.rehearse("pause", cx));
        cx.executor().advance_clock(Duration::from_secs(100));
        shell.update(cx, |s, cx| s.rehearse("start", cx));
        cx.executor().advance_clock(Duration::from_secs(12));
        shell.update_in(cx, |s, w, cx| s.keep_rehearsal(w, cx));
        settle(cx);
        assert_eq!(deck().oral.unwrap().parts[0].actual, 32, "la pause ne compte pas");
        shell.update_in(cx, |s, w, cx| {
            s.open_study_form("parts", Some(0), None, w, cx);
            let sent = s.form.clone().unwrap().read(cx).build_study(true, cx).unwrap();
            s.close_form(w, cx);
            s.run_submit(sent, w, cx);
        });
        settle(cx);
        assert!(deck().oral.unwrap().parts.is_empty());

        // Un formulaire ouvert avant un changement extérieur n’écrase rien.
        shell.update_in(cx, |s, w, cx| s.open_study_form("intervals", None, None, w, cx));
        let old = shell.update_in(cx, |s, w, cx| {
            let sent = s.form.clone().unwrap().read(cx).build(cx).unwrap();
            s.close_form(w, cx);
            sent
        });
        assert_eq!(fill_study(&shell, cx, "limit", None, &["75"]), None);
        shell.update_in(cx, |s, w, cx| s.run_submit(old, w, cx));
        settle(cx);
        assert_eq!(notice(cx), "Le paquet a changé pendant l’édition. Rouvre ce formulaire.");
        assert_eq!(deck().oral.unwrap().limit, 75);
    }

    /// Remplit la fiche ouverte de l’Atelier 2D par ses clés, l’envoie et rend le message d’erreur.
    fn fill_level(shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext, op: &'static str, id: &str, texts: &[(&str, &str)], picks: &[(&str, &str)]) -> Option<String> {
        shell.update_in(cx, |s, w, cx| s.open_level_form(op, id, w, cx));
        let sent = shell.update(cx, |s, cx| {
            let form = s.form.clone().unwrap_or_else(|| panic!("pas de fiche {op} : {:?}", s.notice.as_ref().map(|n| n.text.clone())));
            form.update(cx, |f, cx| {
                let forms::Kind::Level { values, choices, .. } = f.kind.clone() else { panic!("autre fiche") };
                for (k, v) in texts {
                    let i = values.iter().position(|x| x.0 == *k).unwrap_or_else(|| panic!("champ {k}"));
                    f.set_field(i, v, cx);
                }
                for (k, v) in picks {
                    let i = choices.iter().position(|x| x.0 == *k).unwrap_or_else(|| panic!("choix {k}"));
                    let at = choices[i].1.options.iter().position(|o| o.0 == *v || o.1 == *v).unwrap_or_else(|| panic!("option {v} : {:?}", choices[i].1.options));
                    f.set_pick(i, at);
                }
            });
            form.read(cx).build(cx)
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        match sent {
            Ok(submit) => {
                shell.update_in(cx, |s, w, cx| {
                    s.close_form(w, cx);
                    s.run_submit(submit, w, cx);
                });
                cx.run_until_parked();
                None
            }
            Err(e) => {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
                Some(e)
            }
        }
    }

    #[gpui::test]
    fn the_2d_workshop_edits_mechanics_and_plays_across_levels(cx: &mut TestAppContext) {
        use crate::atelier2d::{Tab, Tool};
        use asterelle_studios::levels::{Facing, Layer, Level, tile_of};
        use asterelle_studios::mechanics::Act;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Projets/Jeux/Lucioles/Niveaux");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.parent().unwrap().join("Lucioles.md"), "---\ntype: game\n---\n# Lucioles\n").unwrap();
        // Deux couloirs : départ à gauche, sortie à droite, porte et repère dans le premier.
        let corridor = |id: &str, gate: bool| {
            let mut l = Level::empty(8, 6, id).unwrap();
            for y in 0..6 {
                for x in 0..8 {
                    if y != 2 {
                        l.mark(Layer::Walls, &[y * 8 + x], tile_of("wall"), Facing::Down);
                    }
                }
            }
            l.mark(Layer::Objects, &[16], tile_of("spawn"), Facing::Right);
            l.mark(Layer::Objects, &[23], tile_of("exit"), Facing::Down);
            if gate {
                l.mark(Layer::Objects, &[18], tile_of("checkpoint"), Facing::Down);
                l.mark(Layer::Walls, &[20], tile_of("gate"), Facing::Down);
            }
            l.settle();
            l
        };
        for (name, l) in [("Aube", corridor("aube", true)), ("Brume", corridor("brume", false))] {
            std::fs::write(root.join(format!("{name}.md")), l.write_into(&format!("# {name}\n"))).unwrap();
        }
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join(".recup")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        cx.simulate_resize(gpui::size(px(1440.), px(900.)));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let fiche = "Projets/Jeux/Lucioles/Lucioles.md";
        shell.update_in(cx, |s, w, cx| s.open_levels(fiche, w, cx));
        settle(cx);
        macro_rules! state {
            ($f:expr) => {
                shell.read_with(cx, |s, _| $f(s.projets.levels.as_ref().unwrap()))
            };
        }
        let level = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.projets.levels.as_ref().unwrap().draft.as_ref().unwrap().2.clone());
        assert_eq!(state!(|s: &crate::atelier2d::LevelsState| s.selected.clone()).as_deref(), Some("Projets/Jeux/Lucioles/Niveaux/Aube.md"));

        // La sortie mène au second niveau.
        assert_eq!(fill_level(&shell, cx, "link", "23", &[], &[("target", "brume|16")]), None);
        assert_eq!(level(cx).links[&23].level_id, "brume");
        // Une variable, une zone et une règle qui ouvre la porte.
        assert!(fill_level(&shell, cx, "variable", "", &[("name", "")], &[]).is_some(), "un nom est obligatoire");
        assert_eq!(fill_level(&shell, cx, "variable", "", &[("name", "Clés"), ("initial", "2,5")], &[("scope", "game")]), None);
        shell.update(cx, |s, cx| {
            let st = s.projets.levels.as_mut().unwrap();
            st.cursor = 17;
            s.mark_level("zone", cx);
            s.projets.levels.as_mut().unwrap().cursor = 18;
        });
        assert_eq!(fill_level(&shell, cx, "zone", "", &[("name", "Perron")], &[]), None);
        assert_eq!(fill_level(&shell, cx, "rule", "", &[], &[("trigger", "enter"), ("zone", "Perron"), ("action", "open"), ("gate", "20")]), None);
        let logic = level(cx).mechanics.logic.unwrap();
        assert_eq!((logic.variables[0].initial, logic.zones[0].min, logic.zones[0].max), (2.5, [1, 2], [2, 2]));
        assert_eq!((logic.rules[0].action, logic.rules[0].gate), (Act::Open, Some(20)));
        // Annuler puis rétablir la règle.
        shell.update(cx, |s, cx| s.undo_level(false, cx));
        assert!(level(cx).mechanics.logic.unwrap().rules.is_empty());
        shell.update(cx, |s, cx| s.undo_level(true, cx));
        assert_eq!(level(cx).mechanics.logic.unwrap().rules.len(), 1);
        // Saut, caméra, plateforme refusée puis personnage immobile.
        assert_eq!(fill_level(&shell, cx, "jump", "", &[], &[]), None);
        assert_eq!(fill_level(&shell, cx, "camera", "", &[], &[]), None);
        assert_eq!(fill_level(&shell, cx, "hud", "", &[("objective", "Atteindre la brume"), ("crystal", "50")], &[]), None);
        assert_eq!(level(cx).hud.objective, "Atteindre la brume");

        // Un trait à la souris ne fait qu’une retouche, même quand le pointeur saute des cases.
        shell.update(cx, |s, _| {
            let st = s.projets.levels.as_mut().unwrap();
            (st.tool, st.layer, st.tile) = (Tool::Brush, Layer::Ground, "clay");
        });
        settle(cx);
        let board = shell.read_with(cx, |s, _| s.projets.levels.as_ref().unwrap().bounds.get()).unwrap();
        let side = board.size.width / 8.;
        let at = |x: f32, y: f32| board.origin + gpui::point(side * (x + 0.5), side * (y + 0.5));
        cx.simulate_mouse_down(at(0., 0.), gpui::MouseButton::Left, Default::default());
        cx.simulate_mouse_move(at(5., 0.), gpui::MouseButton::Left, Default::default());
        cx.simulate_mouse_up(at(5., 0.), gpui::MouseButton::Left, Default::default());
        let l = level(cx);
        assert!((0..6).all(|c| l.cell(Layer::Ground, c) == Some("clay")), "trait complet");
        shell.update(cx, |s, cx| s.undo_level(false, cx));
        assert_ne!(level(cx).cell(Layer::Ground, 3), Some("clay"), "un seul retour en arrière");
        shell.update(cx, |s, cx| s.undo_level(true, cx));

        // Un motif copié puis posé ailleurs ; il reste après la fermeture.
        shell.update(cx, |s, cx| {
            s.projets.levels.as_mut().unwrap().cursor = 0;
            s.mark_level("stamp", cx);
            s.projets.levels.as_mut().unwrap().cursor = 1;
        });
        assert_eq!(fill_level(&shell, cx, "stamp", "", &[("label", "Plage")], &[]), None);
        shell.update(cx, |s, cx| s.paint_level(40, cx));
        assert_eq!((level(cx).cell(Layer::Ground, 40), level(cx).cell(Layer::Ground, 41)), (Some("clay"), Some("clay")));

        // Chaque volet s’affiche, à deux largeurs de fenêtre.
        for tab in Tab::ALL {
            shell.update(cx, |s, _| s.projets.levels.as_mut().unwrap().tab = tab.0);
            settle(cx);
        }
        cx.simulate_resize(gpui::size(px(1024.), px(700.)));
        settle(cx);

        // Essai : la règle ouvre la porte, le repère est gardé, la sortie mène au second niveau.
        shell.update_in(cx, |s, w, cx| s.start_level(None, w, cx));
        settle(cx);
        let saved = Level::parse(&std::fs::read_to_string(root.join("Aube.md")).unwrap()).unwrap();
        assert_eq!(saved.hud.objective, "Atteindre la brume", "l’essai enregistre d’abord");
        cx.executor().advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
        assert!(state!(|s: &crate::atelier2d::LevelsState| s.journey.as_ref().unwrap().play.elapsed) >= 400, "le chrono avance");
        for _ in 0..2 {
            shell.update(cx, |s, cx| s.level_key("right", cx));
        }
        assert!(state!(|s: &crate::atelier2d::LevelsState| s.saved.is_some()), "repère gardé");
        for _ in 0..5 {
            shell.update(cx, |s, cx| s.level_key("right", cx));
            settle(cx);
        }
        assert_eq!(state!(|s: &crate::atelier2d::LevelsState| s.journey.as_ref().unwrap().level().id.clone()), "brume", "la sortie mène au second niveau");
        for _ in 0..7 {
            shell.update(cx, |s, cx| s.level_key("d", cx));
        }
        assert!(state!(|s: &crate::atelier2d::LevelsState| s.journey.as_ref().unwrap().play.won));
        shell.update(cx, |s, cx| s.level_key("escape", cx));

        // Le dernier essai se relit tout seul jusqu’à la victoire, puis le barème se compare.
        shell.update_in(cx, |s, w, cx| s.replay_level(w, cx));
        for _ in 0..60 {
            cx.executor().advance_clock(std::time::Duration::from_millis(50));
            cx.run_until_parked();
        }
        assert!(state!(|s: &crate::atelier2d::LevelsState| s.replay.as_ref().unwrap().journey.play.won), "relecture complète");
        shell.update(cx, |s, cx| s.replay_seek(true, cx));
        assert_eq!(state!(|s: &crate::atelier2d::LevelsState| s.replay.as_ref().unwrap().index), 0);
        shell.update(cx, |s, cx| s.stop_level_play(cx));
        // Le repère reprend dans le premier niveau.
        shell.update_in(cx, |s, w, cx| s.resume_level(w, cx));
        assert_eq!(state!(|s: &crate::atelier2d::LevelsState| (s.journey.as_ref().unwrap().level().id.clone(), s.journey.as_ref().unwrap().play.index)), ("aube".to_owned(), 18));
        shell.update(cx, |s, cx| s.stop_level_play(cx));

        // Export : la page contient les deux niveaux.
        let (name, page) = shell.update(cx, |s, _| s.level_game(false)).unwrap();
        let page = String::from_utf8(page).unwrap();
        assert!(name == "Lucioles.html" && page.contains("\"title\":\"Aube\"") && page.contains("\"title\":\"Brume\""));

        // Un niveau retouché rend l’enregistrement caduc.
        shell.update(cx, |s, cx| {
            let st = s.projets.levels.as_mut().unwrap();
            (st.tool, st.layer, st.tile) = (Tool::Brush, Layer::Walls, "wall");
            s.paint_level(19, cx);
        });
        shell.update_in(cx, |s, w, cx| s.replay_level(w, cx));
        assert_eq!(
            shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(),
            Some("Le niveau a changé depuis cet enregistrement. Lance un nouvel essai.")
        );

        // Fermer puis rouvrir : motif, repère et essai sont toujours là.
        shell.update_in(cx, |s, w, cx| {
            s.close_levels(w, cx);
            s.open_levels(fiche, w, cx);
        });
        assert!(state!(|s: &crate::atelier2d::LevelsState| s.stamps.len() == 1 && s.saved.is_some() && s.trace.is_some()));
    }

    #[gpui::test]
    fn the_2d_workshop_animates_a_sprite_sheet(cx: &mut TestAppContext) {
        use asterelle_studios::levels::Level;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Projets/Jeux/Lucioles/Niveaux");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.parent().unwrap().join("Lucioles.md"), "---\ntype: game\n---\n# Lucioles\n").unwrap();
        std::fs::write(root.join("Aube.md"), Level::starter(18, 12, "aube").unwrap().write_into("# Aube\n")).unwrap();
        let sheet = dir.path().join("lina.webp");
        image::RgbaImage::from_fn(64, 16, |x, _| image::Rgba([(x * 3) as u8, 120, 200, 255])).save(&sheet).unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join(".recup")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        shell.update_in(cx, |s, w, cx| s.open_levels("Projets/Jeux/Lucioles/Lucioles.md", w, cx));
        cx.run_until_parked();
        shell.update_in(cx, |s, w, cx| s.load_level_file("sheet", &sheet, w, cx));
        let submit = shell.update(cx, |s, cx| s.form.clone().expect("fiche de la feuille").read(cx).build(cx)).unwrap();
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(submit, w, cx);
        });
        assert!(fill_level(&shell, cx, "clip", "", &[("name", "Marche"), ("frames", "1-9")], &[]).is_some(), "image absente de la feuille");
        assert_eq!(fill_level(&shell, cx, "clip", "", &[("name", "Marche"), ("frames", "1-4")], &[]), None);
        assert_eq!(fill_level(&shell, cx, "pose", "walk", &[], &[("clip", "Marche")]), None);
        shell.update(cx, |s, _| s.projets.levels.as_mut().unwrap().tab = crate::atelier2d::Tab::Sprites);
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        shell.read_with(cx, |s, _| {
            let st = s.projets.levels.as_ref().unwrap();
            let sprites = st.draft.as_ref().unwrap().2.mechanics.sprites.as_ref().unwrap();
            assert_eq!((sprites.sheet.as_ref().unwrap().count(), sprites.clips[0].frames.clone()), (4, vec![0, 1, 2, 3]));
            assert!(st.art.borrow().frame(0, 3).is_some(), "les images sont découpées");
        });
        // Un fichier trop lourd ou absent est refusé avec sa règle.
        shell.update_in(cx, |s, w, cx| s.load_level_file("font", &dir.path().join("absente.ttf"), w, cx));
        assert_eq!(
            shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(),
            Some("Choisis une police TTF, OTF, WOFF ou WOFF2 de moins de 500 Ko.")
        );
    }

    #[gpui::test]
    fn the_2d_workshop_paints_saves_and_plays_levels_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::levels::{Layer, Level};
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-niveaux")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Lucioles".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux/Lucioles/Lucioles.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.open_levels(&fiche, w, cx));
        settle(cx);

        // Aucun niveau : « Essayer le parcours » écrit le parcours de la 0.8.2 et lance l’essai.
        shell.update_in(cx, |s, w, cx| s.try_starter_level(w, cx));
        settle(cx);
        let course = dir.path().join("Projets/Jeux/Lucioles/Niveaux/Parcours des cristaux.md");
        let text = std::fs::read_to_string(&course).unwrap();
        assert!(text.starts_with("# Parcours des cristaux\n\n```asterelle-level\n"), "{text}");
        let level = Level::parse(&text).unwrap();
        assert_eq!((level.width, level.height), (18, 12));
        shell.read_with(cx, |s, _| assert!(s.level_playing(), "l’essai est lancé"));

        // Au clavier : flèches et ZQSD jusqu’à la sortie.
        let keys = ["right"].iter().chain(["d"; 14].iter()).chain(["down"; 4].iter()).chain(["s"; 5].iter()).copied().collect::<Vec<_>>();
        for key in keys {
            shell.update(cx, |s, cx| assert!(s.level_key(key, cx)));
        }
        shell.read_with(cx, |s, _| {
            let play = &s.projets.levels.as_ref().unwrap().journey.as_ref().unwrap().play;
            assert!(play.won, "{}", play.reason);
            assert_eq!(play.reason, "Sortie atteinte");
        });
        shell.update(cx, |s, cx| assert!(s.level_key("escape", cx)));

        // Nouveau niveau libre, puis une case de mur peinte et enregistrée.
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::NewLevel, w, cx));
        let refused = shell.update(cx, |s, cx| {
            let form = s.form.clone().unwrap();
            form.update(cx, |f, cx| f.set_field(1, "3", cx));
            form.read(cx).build(cx)
        });
        assert_eq!(refused, Err("Choisis une taille de 6 à 40 cases.".to_owned()));
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(forms::Submit::NewLevel { title: "Caverne".into(), width: 8, height: 6, starter: false }, w, cx);
        });
        settle(cx);
        // Même nom : refusé, rien n’est écrasé.
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewLevel { title: "caverne".into(), width: 8, height: 6, starter: false }, w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some("Ce nom est déjà utilisé dans les niveaux."));
        let cave = dir.path().join("Projets/Jeux/Lucioles/Niveaux/Caverne.md");
        let before = std::fs::read_to_string(&cave).unwrap();
        assert_eq!(Level::parse(&before).unwrap().count("crystal"), 0, "terrain libre");
        shell.update(cx, |s, cx| {
            let st = s.projets.levels.as_mut().unwrap();
            assert_eq!(st.selected.as_deref(), Some("Projets/Jeux/Lucioles/Niveaux/Caverne.md"));
            st.layer = Layer::Walls;
            st.tile = "wall";
            s.paint_level(10, cx);
            s.paint_level(10, cx);
            assert!(s.projets.levels.as_ref().unwrap().dirty);
        });
        settle(cx);
        // Lancer l’essai enregistre d’abord : le mur bloque le passage.
        shell.update_in(cx, |s, w, cx| s.toggle_level_play(w, cx));
        settle(cx);
        let after = std::fs::read_to_string(&cave).unwrap();
        let saved = Level::parse(&after).unwrap();
        assert_eq!(saved.cell(Layer::Walls, 10), Some("wall"));
        assert_eq!(saved.id, Level::parse(&before).unwrap().id, "le niveau garde son identité");
        shell.read_with(cx, |s, _| assert!(!s.projets.levels.as_ref().unwrap().dirty));

        // Arrêter l’essai puis revenir à la page du projet.
        shell.update_in(cx, |s, w, cx| {
            s.toggle_level_play(w, cx);
            s.close_levels(w, cx);
        });
        settle(cx);
        shell.read_with(cx, |s, _| assert!(s.projets.levels.is_none() && s.projets.open.as_deref() == Some(fiche.as_str())));
    }

    #[gpui::test]
    fn the_drawing_workshop_draws_undoes_and_redoes_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::drawing::Drawing;
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-dessin")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Carnet".into(), template: Template::Art }, w, cx));
        settle(cx);
        let fiche = "Projets/Dessin/Carnet/Carnet.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.open_drawing(&fiche, w, cx));
        settle(cx);
        shell.read_with(cx, |s, _| assert!(s.current_drawing().is_none(), "aucune toile au départ"));

        // Formulaire : une taille hors limites est refusée avec le message de la 0.8.2.
        shell.update_in(cx, |s, w, cx| s.open_form(forms::Kind::NewDrawing, w, cx));
        let refused = shell.update(cx, |s, cx| {
            let form = s.form.clone().unwrap();
            form.update(cx, |f, cx| {
                f.set_field(0, "Lune", cx);
                f.set_field(1, "4000", cx);
            });
            form.read(cx).build(cx)
        });
        assert_eq!(refused, Err("Choisis des dimensions entre 16 et 2048 pixels.".to_owned()));
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(forms::Submit::NewDrawing { title: "Lune".into(), width: 400, height: 300, dpi: 96 }, w, cx);
        });
        settle(cx);
        let file = dir.path().join("Projets/Dessin/Carnet/Toiles/Lune.md");
        let blank = Drawing::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((blank.width, blank.height, blank.dpi, blank.cursor), (400, 300, 96, 0));

        // Deux traits, puis annuler et rétablir : chaque geste est écrit dans la note.
        shell.update_in(cx, |s, w, cx| s.draw_stroke(&[(10., 10.), (120.456, 80.), (500., -3.)], w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.projets.drawing.as_mut().unwrap().brush.erase = true;
            s.draw_stroke(&[(60., 40.)], w, cx);
        });
        settle(cx);
        let two = Drawing::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((two.cursor, two.edits.len()), (2, 2));
        assert_eq!(two.edits[0]["points"], serde_json::json!([[10, 10, 1], [120.46, 80, 1], [400, 0, 1]]), "points arrondis et gardés dans la toile");
        assert_eq!(two.edits[1]["tool"], "erase");
        assert_eq!(two.scene(2).layers[0].strokes.len(), 2);
        shell.update_in(cx, |s, w, cx| s.undo_drawing(w, cx));
        settle(cx);
        let undone = Drawing::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((undone.cursor, undone.edits.len()), (1, 2), "annuler garde le geste pour le rétablir");
        shell.update_in(cx, |s, w, cx| s.redo_drawing(w, cx));
        settle(cx);
        assert_eq!(Drawing::parse(&std::fs::read_to_string(&file).unwrap()).unwrap().cursor, 2);

        // Un nouveau calque reçoit les traits suivants ; caché, il les refuse.
        shell.update_in(cx, |s, w, cx| s.add_drawing_layer(w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.projets.drawing.as_mut().unwrap().brush.erase = false;
            s.draw_stroke(&[(5., 5.), (9., 9.)], w, cx);
        });
        settle(cx);
        let layered = Drawing::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let scene = layered.scene(layered.cursor);
        assert_eq!(scene.layers.len(), 2);
        assert_eq!(scene.layers[1].name, "Calque 2");
        assert_eq!(scene.layers[1].strokes.len(), 1);
        let hidden = layered.edits.len();
        let id = scene.layers[1].id.clone();
        shell.update_in(cx, |s, w, cx| s.toggle_drawing_layer(&id, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.draw_stroke(&[(5., 5.)], w, cx));
        settle(cx);
        assert_eq!(Drawing::parse(&std::fs::read_to_string(&file).unwrap()).unwrap().edits.len(), hidden + 1, "seule la visibilité est écrite");
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some("Choisis un calque visible et disponible."));

        // Une toile abîmée n’est jamais réécrite.
        let broken = "# Lune\n\n```asterelle-drawing\n{abîmé\n```\n";
        let id = shell.read_with(cx, |s, _| s.note_at("Projets/Dessin/Carnet/Toiles/Lune.md").unwrap());
        let rev = shell.read_with(cx, |s, _| s.revs.get(id.0).cloned());
        shell.update_in(cx, |s, w, cx| {
            s.apply_op(actions::Op::Write { path: "Projets/Dessin/Carnet/Toiles/Lune.md".into(), text: broken.into(), expected: rev }, None, "", w, cx)
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.draw_stroke(&[(1., 1.)], w, cx));
        settle(cx);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        assert_eq!(
            shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(),
            Some("Cette toile ne peut pas être lue. Le fichier du coffre est conservé.")
        );
        shell.update(cx, |s, cx| s.close_drawing(cx));
        shell.read_with(cx, |s, _| assert!(s.projets.drawing.is_none() && s.projets.open.as_deref() == Some(fiche.as_str())));
    }

    #[gpui::test]
    fn the_drawing_studio_selects_blends_compares_and_exports_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::drawing::Drawing;
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-atelier-dessin")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        cx.simulate_resize(gpui::size(px(1440.), px(900.)));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Carnet".into(), template: Template::Art }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.open_drawing("Projets/Dessin/Carnet/Carnet.md", w, cx);
            s.create_drawing("Lune", 400, 300, 144, w, cx);
        });
        settle(cx);
        let file = dir.path().join("Projets/Dessin/Carnet/Toiles/Lune.md");
        let read = || Drawing::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let notice = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        let drag = |cx: &mut gpui::VisualTestContext, points: &[(f64, f64)]| {
            let spots: Vec<_> = shell.read_with(cx, |s, _| {
                let art = s.projets.drawing.as_ref().unwrap().art.borrow();
                points.iter().map(|p| art.spot(p.0, p.1)).collect()
            });
            cx.simulate_mouse_down(spots[0], gpui::MouseButton::Left, gpui::Modifiers::default());
            for p in &spots[1..] {
                cx.simulate_mouse_move(*p, Some(gpui::MouseButton::Left), gpui::Modifiers::default());
            }
            cx.simulate_mouse_up(spots[spots.len() - 1], gpui::MouseButton::Left, gpui::Modifiers::default());
        };
        let pixel = |cx: &mut gpui::VisualTestContext, x: usize, y: usize| {
            shell.read_with(cx, |s, _| {
                let art = s.projets.drawing.as_ref().unwrap().art.borrow();
                let flat = art.flat().unwrap();
                flat.px[y * flat.w + x]
            })
        };

        // Deux traits à la souris sans attendre : le second part dès que le premier est écrit.
        drag(cx, &[(60., 60.), (120., 60.), (180., 60.)]);
        drag(cx, &[(60., 120.), (180., 120.)]);
        settle(cx);
        let two = read();
        assert_eq!((two.cursor, two.edits.len()), (2, 2), "les deux gestes sont dans la note");
        assert_eq!(pixel(cx, 120, 60), [0x25, 0x24, 0x3a, 255], "la toile montre le trait");
        assert_eq!(pixel(cx, 120, 90), [0; 4]);
        assert!(shell.read_with(cx, |s, _| s.notice.is_none()), "un trait n’affiche pas d’avis");

        // Échap abandonne le trait en cours, sans rien écrire.
        shell.update_in(cx, |s, w, cx| {
            let at = s.projets.drawing.as_ref().unwrap().art.borrow().spot(200., 200.);
            s.drawing_down(at, w, cx);
            s.cancel_stroke(cx);
        });
        settle(cx);
        assert_eq!((pixel(cx, 200, 200), read().edits.len()), ([0; 4], 2));

        // Lasso gardé dans la note, copie miroir sur son calque, puis maillage.
        shell.update(cx, |s, _| s.projets.drawing.as_mut().unwrap().tool = dessin::Tool::Lasso);
        drag(cx, &[(50., 50.), (190., 50.), (190., 130.), (50., 130.)]);
        settle(cx);
        assert_eq!(notice(cx).as_deref(), Some("Sélection conservée avec la toile"));
        assert_eq!(read().selection.map(|s| s.len()), Some(4));
        shell.update_in(cx, |s, w, cx| s.mirror_selection(true, w, cx));
        settle(cx);
        let scene = read().scene(4);
        assert_eq!((scene.layers.len(), scene.layers[1].name.as_str(), scene.layers[1].strokes.len()), (2, "Copie miroir", 1));
        shell.update_in(cx, |s, w, cx| {
            s.set_drawing_dial("maille-x", 70., w, cx);
            s.apply_drawing_mesh(w, cx);
        });
        settle(cx);
        let meshed = read();
        assert_eq!((meshed.edits[4]["type"].as_str(), meshed.edits[4]["x"].as_f64()), (Some("warp"), Some(0.7)));

        // Réglages du calque : opacité écrite une seule fois, au relâchement.
        let top = scene.layers[1].id.clone();
        shell.update_in(cx, |s, w, cx| {
            s.set_drawing_dial("opacite-calque", 40., w, cx);
            s.change_drawing_layer(&top, |l| "multiply".clone_into(&mut l.blend), w, cx);
            s.change_drawing_layer(&top, |l| "multiply".clone_into(&mut l.blend), w, cx);
        });
        settle(cx);
        let set = read();
        let layer = set.scene(set.cursor).layers[1].clone();
        assert_eq!((layer.opacity, layer.blend.as_str(), set.edits.len()), (0.4, "multiply", 7), "rien n’est écrit pour un réglage inchangé");

        // Fiches : groupe, calque rangé dedans, puis fiche refusée si la toile a bougé.
        let fill = |cx: &mut gpui::VisualTestContext, op: &'static str, file: Option<String>, texts: &[&str], pick: Option<usize>| {
            shell.update_in(cx, |s, w, cx| {
                s.open_drawing_form(op, file, w, cx);
                s.form.clone().unwrap().update(cx, |f, cx| {
                    for (i, v) in texts.iter().enumerate() {
                        f.set_field(i, v, cx);
                    }
                    if let Some(p) = pick {
                        f.set_pick(0, p);
                    }
                });
            });
        };
        let send = |cx: &mut gpui::VisualTestContext| {
            let sent = shell.update_in(cx, |s, w, cx| match s.form.clone().unwrap().read(cx).build(cx) {
                Ok(submit) => {
                    s.close_form(w, cx);
                    s.run_submit(submit, w, cx);
                    None
                }
                Err(e) => {
                    s.close_form(w, cx);
                    Some(e)
                }
            });
            settle(cx);
            sent
        };
        fill(cx, "new-group", None, &["Décor"], None);
        assert_eq!(send(cx), None);
        fill(cx, "new-layer", None, &["Ciel"], Some(1));
        assert_eq!(send(cx), None);
        let now = read();
        let scene = now.scene(now.cursor);
        assert_eq!((scene.groups[1].name.as_str(), scene.layers[2].name.as_str(), scene.layers[2].group == scene.groups[1].id), ("Décor", "Ciel", true));
        fill(cx, "edit-layer", None, &["Ciel du soir"], None);
        shell.update_in(cx, |s, w, cx| s.draw_stroke(&[(300., 200.), (360., 240.)], w, cx));
        settle(cx);
        assert_eq!(send(cx), None);
        assert_eq!(notice(cx).as_deref(), Some("La toile a changé. Rouvre ce formulaire."));
        assert_eq!(read().scene(read().cursor).layers[2].name, "Ciel");

        // Exports : toile entière, puis groupe seul.
        let group = scene.groups[1].id.clone();
        let (all, one) = shell.read_with(cx, |s, _| (s.drawing_png(None).unwrap(), s.drawing_png(Some(&group)).unwrap()));
        assert_eq!((all.0.as_str(), one.0.as_str()), ("Lune", "Lune — Décor"));
        let (all, one) = (image::load_from_memory(&all.1).unwrap().to_rgba8(), image::load_from_memory(&one.1).unwrap().to_rgba8());
        assert_eq!(all.dimensions(), (400, 300));
        assert!(one.get_pixel(330, 220).0[3] == 255 && one.get_pixel(60, 120).0[3] == 0 && all.get_pixel(60, 120).0[3] > 0);

        // Historique : comparer une étape, y revenir, puis rétablir la suite.
        let total = read().edits.len();
        shell.update_in(cx, |s, w, cx| {
            s.compare_drawing(Some(1), cx);
            s.projets.drawing.as_mut().unwrap().vanishing = 2;
            s.set_drawing_dial("rotation", 20., w, cx);
        });
        settle(cx);
        assert_eq!(read().cursor, total, "comparer ne change rien");
        shell.update_in(cx, |s, w, cx| s.seek_drawing(1, "", w, cx));
        settle(cx);
        assert_eq!((read().cursor, read().edits.len()), (1, total));
        assert_eq!(pixel(cx, 120, 120), [0; 4], "le deuxième trait n’est plus montré");
        shell.update_in(cx, |s, w, cx| s.seek_drawing(total, "", w, cx));
        settle(cx);

        // Atelier des couleurs : harmonie, image, couleurs gardées dans le profil.
        shell.update(cx, |s, cx| {
            s.open_color_board(cx);
            s.explore_harmony("triad", cx);
        });
        settle(cx);
        let photo = dir.path().join("..").join("asterelle-dessin-photo.png");
        image::RgbaImage::from_fn(128, 128, |x, _| image::Rgba(if x < 64 { [200, 40, 40, 255] } else { [30, 60, 160, 255] })).save(&photo).unwrap();
        shell.update(cx, |s, cx| s.load_palette_image(&photo, cx));
        settle(cx);
        assert_eq!(notice(cx).as_deref(), Some("2 couleurs prélevées"));
        shell.update(cx, |s, cx| s.keep_drawing_colors(&["#c82828".into()], cx));
        assert_eq!(shell.read_with(cx, |s, _| s.kv.lock().unwrap().read::<Vec<String>>("drawing-colors")), Some(vec!["#c82828".to_owned()]));

        // Références, cadrages, tailles et tranches.
        shell.update_in(cx, |s, w, cx| {
            s.open_references(cx);
            s.load_drawing_reference(&photo, w, cx);
        });
        shell.update(cx, |s, cx| {
            s.form.clone().unwrap().update(cx, |f, cx| {
                f.set_field(0, "Profil", cx);
                f.set_field(1, "90", cx);
            });
        });
        assert_eq!(send(cx), None);
        fill(cx, "crop", None, &["Carré", "0", "0", "300", "301"], None);
        assert_eq!(send(cx).as_deref(), Some("Le cadrage doit tenir dans la toile. Dix cadrages peuvent être comparés."));
        fill(cx, "crop", None, &["Carré", "0", "0", "300", "300"], None);
        assert_eq!(send(cx), None);
        fill(cx, "size", None, &["Bannière", "400", "300"], None);
        assert_eq!(send(cx), None);
        let kept = read().references.unwrap();
        assert_eq!((kept.refs[0].angle, kept.crops[0].w, kept.sizes[0].target.as_str()), (90, 300., "Projets/Dessin/Carnet/Toiles/Lune.md"));
        for tab in 0..4 {
            shell.update(cx, |s, cx| s.show_references(tab, cx));
            settle(cx);
        }
        let (name, zip) = shell.update(cx, |s, _| s.slice_archive().unwrap());
        assert_eq!(name, "Lune - tranches");
        let text = String::from_utf8_lossy(&zip);
        assert!(text.contains("ligne-2-colonne-2.png") && text.contains("ligne-1-colonne-2.png;200;0;200;150"));
        let id = kept.refs[0].id.clone();
        shell.update_in(cx, |s, w, cx| s.float_reference(&id, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.remove_reference(&id, w, cx));
        settle(cx);
        assert!(read().references.unwrap().refs.is_empty() && shell.read_with(cx, |s, _| s.projets.drawing.as_ref().unwrap().float.is_none()));

        // La note change ailleurs pendant un trait : le trait est perdu, pas la version récente.
        let text = std::fs::read_to_string(&file).unwrap();
        let mut newer = Drawing::parse(&text).unwrap();
        newer.cursor = 1;
        let rev = shell.read_with(cx, |s, _| s.revs.get(s.note_at("Projets/Dessin/Carnet/Toiles/Lune.md").unwrap().0).cloned());
        shell.update_in(cx, |s, w, cx| {
            let at = s.projets.drawing.as_ref().unwrap().art.borrow().spot(200., 200.);
            s.projets.drawing.as_mut().unwrap().tool = dessin::Tool::Brush;
            s.drawing_down(at, w, cx);
            s.apply_op(actions::Op::Write { path: "Projets/Dessin/Carnet/Toiles/Lune.md".into(), text: newer.write_into(&text), expected: rev }, None, "", w, cx);
        });
        settle(cx);
        assert_eq!(notice(cx).as_deref(), Some("La toile a changé pendant le geste. Recommence le trait sur la version à jour."));
        assert_eq!(read(), newer);

        // Fermer juste après un trait ne le perd pas.
        shell.update_in(cx, |s, w, cx| {
            s.draw_stroke(&[(10., 10.), (30., 30.)], w, cx);
            s.close_drawing(cx);
        });
        settle(cx);
        assert_eq!((read().cursor, shell.read_with(cx, |s, _| s.projets.drawing.is_none())), (2, true));
        let _ = std::fs::remove_file(photo);
    }

    #[gpui::test]
    fn the_montage_book_keeps_markers_shots_cuts_and_subtitles_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::montage::{Book, Kind as Lane};
        use asterelle_studios::projects::Template;
        use forms::{Kind, Submit, Track};
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-montage")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Clip".into(), template: Template::Video }, w, cx));
        settle(cx);
        let fiche = "Projets/Montage vidéo/Clip/Clip.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.open_montage(&fiche, w, cx));
        settle(cx);
        let file = dir.path().join("Projets/Montage vidéo/Clip/Montage.md");
        assert!(!file.exists(), "aucun carnet tant que rien n’est noté");

        // Formulaire du repère : la position est vérifiée comme dans la 0.8.2.
        shell.update_in(cx, |s, w, cx| s.edit_montage_item(Track::Markers, None, w, cx));
        let refused = shell.update(cx, |s, cx| {
            let form = s.form.clone().unwrap();
            form.update(cx, |f, cx| {
                f.set_field(0, "Intro", cx);
                f.set_field(1, "90000", cx);
            });
            form.read(cx).build(cx)
        });
        assert_eq!(refused, Err("Indique un temps en secondes entre 0 et 86 400.".to_owned()));
        let submit = |s: &mut Shell, fields: &[&str], cx: &mut gpui::Context<Shell>| {
            let form = s.form.clone().unwrap();
            form.update(cx, |f, cx| {
                for (i, v) in fields.iter().enumerate() {
                    f.set_field(i, v, cx);
                }
            });
            form.read(cx).build(cx).unwrap()
        };
        let run = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, track: Track, id: Option<&str>, fields: &[&str]| {
            shell.update_in(cx, |s, w, cx| s.edit_montage_item(track, id, w, cx));
            let submit = shell.update(cx, |s, cx| submit(s, fields, cx));
            shell.update_in(cx, |s, w, cx| {
                s.close_form(w, cx);
                s.run_submit(submit, w, cx);
            });
            settle(cx);
        };
        run(&shell, cx, Track::Markers, None, &["Refrain", "45"]);
        run(&shell, cx, Track::Markers, None, &["Intro <début>", "0"]);
        run(&shell, cx, Track::Markers, None, &["Doublon", "45"]);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some("Un repère existe déjà à ce moment."));
        run(&shell, cx, Track::Shots, None, &["Plan large du toit", "5,5", "Toit", "aube"]);
        run(&shell, cx, Track::Cuts, None, &["Ouverture", "0", "10"]);
        run(&shell, cx, Track::Cuts, None, &["Final", "20", "30"]);
        run(&shell, cx, Track::Subtitles, None, &["Bonjour", "1", "4"]);
        run(&shell, cx, Track::Subtitles, None, &["Au revoir", "21", "25"]);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Montage\n\n```asterelle-montage\n{\"version\":1,\"shots\":[{\"id\":"), "{text}");
        let book = Book::parse(&text).unwrap();
        assert_eq!(book.markers.iter().map(|m| (m.title.as_str(), m.at)).collect::<Vec<_>>(), [("Refrain", 45000), ("Intro <début>", 0)]);
        assert_eq!((book.shots[0].length, book.shots[0].place.as_str()), (5500, "Toit"));
        assert_eq!(book.list(Lane::Cuts).iter().map(|c| (c.title.as_str(), c.variant.as_str())).collect::<Vec<_>>(), [("Ouverture", "A"), ("Final", "A")]);

        // Modifier garde l’identifiant ; « Reculer » change l’ordre ; « Retirer » enlève.
        let refrain = book.markers[0].id.clone();
        run(&shell, cx, Track::Markers, Some(&refrain), &["Refrain final", "50"]);
        let first = book.list(Lane::Cuts)[0].id.clone();
        shell.update_in(cx, |s, w, cx| s.move_montage_cut(&first, false, w, cx));
        settle(cx);
        let shot = book.shots[0].id.clone();
        shell.update_in(cx, |s, w, cx| s.edit_montage_item(Track::Shots, Some(&shot), w, cx));
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(Submit::Montage { track: Track::Shots, id: Some(shot.clone()), item: serde_json::Value::Null, remove: true }, w, cx);
        });
        settle(cx);
        let book = Book::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((book.markers[0].id.as_str(), book.markers[0].title.as_str(), book.markers[0].at), (refrain.as_str(), "Refrain final", 50000));
        assert_eq!(book.list(Lane::Cuts).iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Final", "Ouverture"]);
        assert!(book.shots.is_empty());

        // Exports WebVTT : chapitres et sous-titres recalés sur la coupe A.
        let chapters = shell.read_with(cx, |s, _| s.montage_export(true, 60000)).unwrap();
        assert_eq!(chapters, "WEBVTT\n\n00:00:00.000 --> 00:00:50.000\nIntro &lt;début&gt;\n\n00:00:50.000 --> 00:01:00.000\nRefrain final\n");
        let subtitles = shell.read_with(cx, |s, _| s.montage_export(false, 60000)).unwrap();
        assert_eq!(subtitles, "WEBVTT\n\n00:00:01.000 --> 00:00:05.000\nAu revoir\n\n00:00:11.000 --> 00:00:14.000\nBonjour\n");
        assert_eq!(shell.read_with(cx, |s, _| s.montage_export(true, 40000)), Err("Chaque repère doit être placé à un moment distinct, avant la fin de la vidéo.".to_owned()));
        shell.update_in(cx, |s, w, cx| s.open_form(Kind::MontageExport { chapters: true, duration: "0".into() }, w, cx));
        assert_eq!(shell.update(cx, |s, cx| s.form.clone().unwrap().read(cx).build(cx)), Err("Indique un temps en secondes entre 0 et 86 400.".to_owned()));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));

        // Un carnet abîmé n’est jamais réécrit.
        let broken = "# Montage\n\n```asterelle-montage\n{abîmé\n```\n";
        let id = shell.read_with(cx, |s, _| s.note_at("Projets/Montage vidéo/Clip/Montage.md").unwrap());
        let rev = shell.read_with(cx, |s, _| s.revs.get(id.0).cloned());
        shell.update_in(cx, |s, w, cx| {
            s.apply_op(actions::Op::Write { path: "Projets/Montage vidéo/Clip/Montage.md".into(), text: broken.into(), expected: rev }, None, "", w, cx)
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::Montage { track: Track::Markers, id: None, item: serde_json::json!({ "id": "x", "title": "Neuf", "at": 1 }), remove: false }, w, cx));
        settle(cx);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        assert_eq!(
            shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(),
            Some("Le carnet de montage est illisible. Ouvre la note Montage pour vérifier son contenu.")
        );
        shell.update(cx, |s, cx| s.close_montage(cx));
        shell.read_with(cx, |s, _| assert!(s.projets.montage.is_none() && s.projets.open.as_deref() == Some(fiche.as_str())));
    }
    #[gpui::test]
    fn the_roblox_studio_links_a_place_and_prepares_a_version_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use asterelle_studios::roblox;
        use forms::Submit;
        use std::io::{Read, Write};
        use studio::StudioSave;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-studio")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let notice = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Obby des lucioles".into(), template: Template::Roblox }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.open_studio(&fiche, w, cx));
        settle(cx);
        let folder = dir.path().join("Projets/Jeux Roblox/Obby des lucioles");
        let note = folder.join("Studio Roblox.md");
        assert!(!note.exists(), "aucune note Studio tant que rien n’est enregistré");
        let set = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, module: &str, title: &str, source: &str| {
            shell.update(cx, |s, cx| {
                let st = s.projets.studio.as_ref().unwrap();
                let (m, t, src) = (st.module.clone(), st.title.clone(), st.source.clone());
                m.update(cx, |e, cx| e.set_text(module, cx));
                t.update(cx, |e, cx| e.set_text(title, cx));
                src.update(cx, |e, cx| e.set_text(source, cx));
            });
        };

        // Les champs sont vérifiés comme dans la 0.8.2 avant toute écriture.
        set(&shell, cx, "1abc", "", "return {}");
        shell.update_in(cx, |s, w, cx| s.save_studio(StudioSave::Draft, w, cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some(roblox::BAD_MODULE));
        assert!(!note.exists());
        set(&shell, cx, "Lucioles", "", "local Lucioles = {}\nreturn Lucioles\n");
        shell.update_in(cx, |s, w, cx| s.save_studio(StudioSave::Draft, w, cx));
        settle(cx);
        let saved = roblox::read(&std::fs::read_to_string(&note).unwrap()).unwrap();
        assert_eq!((saved.place.as_str(), saved.module.as_str()), ("0", "Lucioles"));

        // Liaison : le faux plugin se relie, prend la version et rend son résultat.
        shell.update_in(cx, |s, w, cx| s.save_studio(StudioSave::Start, w, cx));
        settle(cx);
        let snap = shell.update(cx, |s, cx| s.studio_snapshot(cx));
        assert_eq!(snap["state"], "waiting");
        let (port, secret) = snap["code"].as_str().unwrap().split_once('.').map(|(p, s)| (p.to_owned(), s.to_owned())).unwrap();
        let send = |route: &str, extra: serde_json::Value| -> serde_json::Value {
            let mut body = serde_json::json!({"client": "0f8fad5b-d9cb-469f-a165-70867728950e", "place": "0", "universe": "0", "name": "Obby", "audit": true, "scenario": true, "replay": true});
            for (k, v) in extra.as_object().unwrap() {
                body[k] = v.clone();
            }
            let text = body.to_string();
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap())).unwrap();
            write!(stream, "POST /asterelle/v1/{route} HTTP/1.1\r\nX-Asterelle-Link: {secret}\r\nContent-Length: {}\r\n\r\n{text}", text.len()).unwrap();
            let mut out = String::new();
            stream.read_to_string(&mut out).unwrap();
            serde_json::from_str(out.split_once("\r\n\r\n").unwrap().1).unwrap()
        };
        send("ping", serde_json::json!({}));
        settle(cx);
        assert_eq!(shell.update(cx, |s, cx| s.studio_snapshot(cx))["state"], "paired");
        shell.update_in(cx, |s, w, cx| s.save_studio(StudioSave::Prepare, w, cx));
        assert_eq!(notice(&shell, cx).as_deref(), Some("Donne un nom à cette version de test."));
        set(&shell, cx, "Lucioles", "Premier parcours", "local Lucioles = {}\nreturn Lucioles\n");
        shell.update_in(cx, |s, w, cx| s.save_studio(StudioSave::Prepare, w, cx));
        settle(cx);
        let pending = shell.update(cx, |s, cx| s.studio_snapshot(cx))["pending"].clone();
        assert_eq!(pending["title"], "Premier parcours");
        let id = pending["id"].as_str().unwrap().to_owned();
        let job = send("take", serde_json::json!({"id": id}));
        assert_eq!(job["module"], "Lucioles");
        assert_eq!(job["source"], "local Lucioles = {}\nreturn Lucioles\n");
        assert_eq!(send("result", serde_json::json!({"id": id, "ok": true})), serde_json::json!({"ok": true}));
        settle(cx);
        assert_eq!(shell.update(cx, |s, cx| s.studio_snapshot(cx))["last"]["title"], "Premier parcours");

        // Une autre place de test : sa propre note, choisie aussitôt ; pas de doublon.
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::RobloxPlace { label: "Monde 2".into(), place: "4242".into() }, w, cx));
        settle(cx);
        let second = folder.join("Studio Roblox - 4242.md");
        assert_eq!(roblox::read(&std::fs::read_to_string(&second).unwrap()).unwrap().label, "Monde 2");
        shell.read_with(cx, |s, _| assert_eq!(s.projets.studio.as_ref().unwrap().slot, "4242"));
        assert_eq!(shell.read_with(cx, |s, _| s.studio_places().len()), 2);
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::RobloxPlace { label: "Encore".into(), place: "4242".into() }, w, cx));
        assert_eq!(notice(&shell, cx).as_deref(), Some("Cette place est déjà dans le projet."));

        // Le parcours prêt ajoute son scénario au carnet d’essais une seule fois.
        shell.update_in(cx, |s, w, cx| s.add_starter_scenario(w, cx));
        settle(cx);
        let tests_note = std::fs::read_to_string(folder.join("Essais du jeu.md")).unwrap();
        assert!(tests_note.contains("\"id\":\"asterelle-parcours\""));
        shell.update_in(cx, |s, w, cx| s.add_starter_scenario(w, cx));
        assert_eq!(notice(&shell, cx).as_deref(), Some("Le parcours figure déjà dans les essais du jeu."));
        assert_eq!(shell.read_with(cx, |s, _| s.studio_scenarios().unwrap().len()), 1);

        // Une note abîmée n’est jamais réécrite.
        shell.update(cx, |s, cx| s.select_studio_place("", cx));
        let broken = "# Studio\n\n```asterelle-roblox\n{abîmé\n```\n";
        let path = "Projets/Jeux Roblox/Obby des lucioles/Studio Roblox.md";
        let id = shell.read_with(cx, |s, _| s.note_at(path).unwrap());
        let rev = shell.read_with(cx, |s, _| s.revs.get(id.0).cloned());
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: path.into(), text: broken.into(), expected: rev }, None, "", w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.save_studio(StudioSave::Draft, w, cx));
        settle(cx);
        assert_eq!(std::fs::read_to_string(&note).unwrap(), broken);
        assert_eq!(notice(&shell, cx).as_deref(), Some(roblox::UNREADABLE));
        shell.update(cx, |s, cx| {
            if let Some(b) = s.projets.bridge.clone() {
                b.shutdown();
            }
            s.close_studio(cx);
        });
    }
    #[gpui::test]
    fn the_progression_book_simulates_drops_and_checks_challenges(cx: &mut TestAppContext) {
        use asterelle_studios::game_progression as gp;
        use asterelle_studios::projects::Template;
        use carnets::Carnet;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-progression")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Lucioles".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux/Lucioles/Lucioles.md";
        let note = dir.path().join("Projets/Jeux/Lucioles/Progression du jeu.md");
        shell.update_in(cx, |s, w, cx| s.open_carnet(fiche, Carnet::Progression, w, cx));
        settle(cx);
        let book = || gp::read(&std::fs::read_to_string(&note).unwrap()).unwrap();
        let fill = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, key: &'static str, values: &[(usize, &str)], pick: &[(usize, usize)]| -> Option<String> {
            shell.update_in(cx, |s, w, cx| s.edit_carnet(key, None, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
            form.update(cx, |f, cx| {
                if let forms::Kind::Carnet { choices, .. } = &mut f.kind {
                    for (i, n) in pick {
                        choices[*i].1.selected = *n;
                    }
                }
                f.reset_picks();
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };
        assert_eq!(fill(&shell, cx, "levels", &[(0, "Niveau 1"), (1, "0"), (2, "Bottes")], &[]), None);
        assert_eq!(fill(&shell, cx, "levels", &[(0, "Bis"), (1, "0"), (2, "Cape")], &[]).as_deref(), Some("Ce palier d’expérience existe déjà."));
        assert_eq!(fill(&shell, cx, "resources", &[(0, "Forêt"), (1, "Luciole"), (2, "150"), (3, "2")], &[]).as_deref(), Some("Renseigne « Chance par essai (%) » avec une valeur valide."));
        assert_eq!(fill(&shell, cx, "resources", &[(0, "Forêt"), (1, "Luciole"), (2, "35"), (3, "2")], &[]), None);
        // Défi : au moins 50 ressources (choix 2 = Ressources, 0 = au moins).
        assert_eq!(fill(&shell, cx, "challenges", &[(0, "Riche"), (1, "50")], &[(0, 2), (1, 0)]), None);
        let b = book();
        assert_eq!(b["challenges"][0]["metric"], "coins");
        let res: Vec<&serde_json::Value> = b["resources"].as_array().unwrap().iter().collect();
        let st_draws = shell.read_with(cx, |s, cx| s.projets.carnet.as_ref().unwrap().draws(cx));
        assert_eq!(st_draws, (20, "Météore".to_owned()), "valeurs de départ de la 0.8.2");
        assert_eq!(gp::simulate(&res, 20, "Météore")[0].1, 14.);
        // Ressources saisies : 61 rend le défi réussi.
        let coins = shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().sim[2].clone());
        coins.update(cx, |e, cx| e.set_text("61", cx));
        let sample = shell.read_with(cx, |s, cx| s.projets.carnet.as_ref().unwrap().sample(cx));
        assert!(gp::reached(&b["challenges"][0], &sample));
        for tab in 0..gp::TABS.len() {
            shell.update_in(cx, |s, _, cx| s.set_carnet_tab(tab, cx));
            settle(cx);
        }
    }
    #[gpui::test]
    fn the_assets_book_lists_project_files_and_keeps_credits(cx: &mut TestAppContext) {
        use asterelle_studios::game_assets as ga;
        use asterelle_studios::projects::Template;
        use carnets::Carnet;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-ressources")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        let folder = dir.path().join("Projets/Jeux/Phare");
        std::fs::create_dir_all(folder.join("sons")).unwrap();
        std::fs::write(folder.join("titre.png"), b"x").unwrap();
        std::fs::write(folder.join("sons/vague.ogg"), b"x").unwrap();
        let note = folder.join("Ressources du jeu.md");
        shell.update_in(cx, |s, w, cx| s.open_carnet("Projets/Jeux/Phare/Phare.md", Carnet::Assets, w, cx));
        settle(cx);
        let found = shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().files.len());
        assert_eq!(found, 2, "image et son du dossier du projet");
        let book = || ga::read(&std::fs::read_to_string(&note).unwrap()).unwrap();
        let submit = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, values: &[(usize, &str)], pick: &[(usize, usize)]| -> Option<String> {
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
            form.update(cx, |f, cx| {
                if let forms::Kind::Carnet { choices, .. } = &mut f.kind {
                    for (i, n) in pick {
                        choices[*i].1.selected = *n;
                    }
                }
                f.reset_picks();
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };
        // « Renseigner » un fichier : nom, type et état « À relire » préremplis.
        shell.update_in(cx, |s, w, cx| s.add_asset_file("Projets/Jeux/Phare/titre.png", w, cx));
        assert_eq!(submit(&shell, cx, &[(3, "http://exemple.fr")], &[]).as_deref(), Some(ga::BAD_LINK));
        shell.update_in(cx, |s, w, cx| s.add_asset_file("Projets/Jeux/Phare/titre.png", w, cx));
        assert_eq!(submit(&shell, cx, &[(2, "Mira"), (4, "CC BY 4.0")], &[]), None);
        let b = book();
        let it = &b["items"][0];
        assert_eq!(
            (it["title"].as_str(), it["type"].as_str(), it["stage"].as_str(), it["path"].as_str(), it["kind"].as_str()),
            (Some("titre.png"), Some("image"), Some("review"), Some("Projets/Jeux/Phare/titre.png"), Some("file"))
        );
        // Ressource à créer, puis convention « nom-avec-tirets ».
        shell.update_in(cx, |s, w, cx| s.edit_carnet("items", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "Cri du hibou"), (1, "Forêt"), (6, "À l’ouverture de la porte")], &[(0, 2)]), None);
        shell.update_in(cx, |s, w, cx| s.edit_carnet("convention", None, w, cx));
        assert_eq!(submit(&shell, cx, &[], &[(0, 2)]), None);
        let b = book();
        assert_eq!(b["scheme"], "kebab");
        let conform: Vec<bool> = b["items"].as_array().unwrap().iter().map(|x| ga::conforms(x, &b)).collect();
        assert_eq!(conform, vec![true, false]);
        // Le filtre Voix garde les sons ; le fichier déjà renseigné quitte « Fichiers trouvés ».
        shell.update_in(cx, |s, _, cx| s.set_asset_kind("voice", cx));
        let filter = shell.read_with(cx, |s, cx| s.asset_filter(cx));
        let kept: Vec<&str> = ga::groups(&b, &filter).iter().flat_map(|(_, l)| l.iter().map(|x| x["title"].as_str().unwrap())).collect();
        assert_eq!(kept, vec!["Cri du hibou"]);
        let files = shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().files.clone());
        assert_eq!(ga::loose(&b, &files, &ga::Filter::default()).len(), 1);
        assert!(ga::credits(&b, "Phare").contains("## titre.png\n\nType et état · Image · À relire\n\nAttribution · Mira"));
        settle(cx);
    }
    #[gpui::test]
    fn the_task_board_moves_times_and_keeps_routines_for_any_project(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        // Un projet de cours, pas un jeu : le tableau vaut pour tous les projets.
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Bac".into(), template: Template::Study }, w, cx));
        settle(cx);
        let main = "Projets/Révisions/Bac/Bac.md";
        let file = std::fs::canonicalize(&coffre).unwrap().join(main);
        assert!(file.exists(), "{file:?}");
        std::fs::write(&file, "# Bac\n- [ ] Réviser la chimie @2026-12-20\n- [ ] Fiche histoire\n- [x] Inscription\n").unwrap();
        shell.update(cx, |s, cx| s.reload(cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_task_board(main, w, cx));
        settle(cx);
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        assert_eq!(shell.read_with(cx, |s, _| s.board_counts()), [2, 0, 0, 1]);
        // Limite d’une tâche en cours : la seconde est refusée.
        shell.update(cx, |s, cx| s.set_board_limit(1, 1, cx));
        shell.update_in(cx, |s, w, cx| s.move_board_card(main, 1, "doing", w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.board_counts()), [1, 1, 0, 1]);
        shell.update_in(cx, |s, w, cx| s.move_board_card(main, 2, "doing", w, cx));
        assert_eq!(notice(&shell, cx).as_deref(), Some("La colonne « En cours » a atteint sa limite."));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("- [ ] Réviser la chimie @2026-12-20 <!-- asterelle-task %7B%22column%22%3A%22doing%22%7D -->"), "{text}");
        // Chrono : identifiant ajouté, pause, reprise, séance enregistrée dans la ligne.
        shell.update_in(cx, |s, w, cx| s.start_board_timer(main, 1, w, cx));
        settle(cx);
        assert!(std::fs::read_to_string(&file).unwrap().contains("%22id%22"));
        shell.update_in(cx, |s, w, cx| s.start_board_timer(main, 2, w, cx));
        assert_eq!(notice(&shell, cx).as_deref(), Some("Enregistre la séance en cours avant de lancer un autre chrono."));
        shell.update(cx, |s, cx| s.pause_board_timer(cx));
        assert_eq!(shell.read_with(cx, |s, _| s.board_session()), Some(("Réviser la chimie".into(), false)));
        shell.update(cx, |s, cx| s.resume_board_timer(cx));
        std::thread::sleep(std::time::Duration::from_millis(1100));
        shell.update_in(cx, |s, w, cx| s.finish_board_timer(w, cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Temps de travail enregistré."));
        assert!(shell.read_with(cx, |s, _| s.board_session()).is_none());
        let cards = shell.read_with(cx, |s, _| s.board_cards());
        assert!(cards[0].worked >= 1 && cards[0].meta.id.is_some() && cards[0].column == "doing", "{:?}", cards[0]);
        // Terminé coche la case et retire la colonne.
        shell.update_in(cx, |s, w, cx| s.move_board_card(main, 1, "done", w, cx));
        settle(cx);
        assert!(std::fs::read_to_string(&file).unwrap().contains("- [x] Réviser la chimie"));
        // Routines : cochées pour le jour, listes personnalisées et gardées dans le profil.
        shell.update(cx, |s, cx| s.toggle_routine(0, "Choisir la priorité du jour", cx));
        shell.update_in(cx, |s, w, cx| s.ask_routines(w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
        form.update(cx, |f, cx| {
            f.set_field(0, " Relire l’agenda ; Boire un verre d’eau ; Relire l’agenda ", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Routines enregistrées."));
        shell.update(cx, |s, cx| s.close_task_board(cx));
        shell.update_in(cx, |s, w, cx| s.open_task_board(main, w, cx));
        settle(cx);
        shell.read_with(cx, |s, _| {
            let b = s.projets.board.as_ref().unwrap();
            assert_eq!(b.routines[0], ["Relire l’agenda", "Boire un verre d’eau"]);
            assert_eq!(b.limits, [0, 1, 0, 0]);
            assert_eq!(b.checked.len(), 1);
        });
        // « Voir dans l’agenda » : seules les tâches datées du projet, filtre retiré en quittant l’agenda.
        std::fs::write(coffre.join("Ailleurs.md"), "- [ ] Payer le loyer @2026-12-22\n").unwrap();
        std::fs::write(&file, "# Bac\n- [ ] Réviser la chimie @2026-12-20\n- [ ] Oral blanc @2026-12-22\n").unwrap();
        shell.update(cx, |s, cx| s.reload(cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_project_agenda(main, w, cx));
        settle(cx);
        shell.read_with(cx, |s, _| {
            assert_eq!(s.view, View::Agenda);
            let due: Vec<String> = s.due_tasks("2026-12-01", "2026-12-31").into_iter().map(|t| t.label).collect();
            assert_eq!(due, ["Réviser la chimie", "Oral blanc"]);
        });
        shell.update_in(cx, |s, w, cx| s.go(View::Bureau, w, cx));
        shell.read_with(cx, |s, _| assert_eq!(s.due_tasks("2026-12-22", "2026-12-22").len(), 2));
    }
    #[gpui::test]
    fn the_budget_plans_envelopes_recurring_costs_and_cash_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Stand".into(), template: Template::Business }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_budget("Projets/Business/Stand/Stand.md", w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.budget_book()), Some(Some(asterelle_studios::budget::Book::default())));
        shell.update(cx, |s, cx| s.set_budget_month("2026-12", cx));
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        let fill = |shell: &Entity<Shell>, op: &'static str, id: &str, due: &str, values: &[&str], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_budget(op, id, due, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            form.update(cx, |f, cx| {
                for (i, v) in values.iter().enumerate() {
                    f.set_field(i, v, cx);
                }
                f.submit(cx);
            });
            form
        };
        let error = |form: &Entity<forms::Form>, cx: &mut gpui::VisualTestContext| form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
        // Solde de départ : un montant mal saisi reste dans le formulaire.
        let form = fill(&shell, "opening", "", "", &["2026-11-20", "15,505", "200"], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Saisis un montant avec deux décimales au maximum."));
        form.update(cx, |f, cx| {
            f.set_field(1, "1500,50", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Budget enregistré."));
        fill(&shell, "envelope", "", "", &["Courses", "300"], cx);
        settle(cx);
        // Changer le montant d’une enveloppe demande une raison.
        let form = fill(&shell, "envelope", "courses", "", &["350"], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Indique pourquoi le montant prévu change."));
        form.update(cx, |f, cx| {
            f.set_field(1, "Fêtes", cx);
            f.submit(cx);
        });
        settle(cx);
        fill(&shell, "entry", "", "", &["Marché", "2026-12-10", "45,5", "courses"], cx);
        settle(cx);
        // Récurrence mensuelle : l’échéance du mois apparaît comme prévue, à pointer.
        fill(&shell, "recurring", "", "", &["Loyer", "800", "Logement", "2026-12-03", ""], cx);
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.budget_book().unwrap().unwrap());
        assert_eq!(book.entries[0].category, "Courses");
        assert_eq!(book.envelopes[0].current(), 35000);
        let view = shell.read_with(cx, |s, _| s.budget_view().unwrap());
        assert_eq!(view.movements.iter().map(|m| (m.title.as_str(), m.label())).collect::<Vec<_>>(), [("Loyer", "Prévu"), ("Marché", "Prévu")]);
        let loyer = book.recurring[0].id.clone();
        fill(&shell, "settle", &loyer, "2026-12-03", &["2026-12-04", "800"], cx);
        settle(cx);
        let view = shell.read_with(cx, |s, _| s.budget_view().unwrap());
        assert_eq!(view.movements[0].label(), "Réglé");
        assert_eq!(view.rows.iter().map(|r| (r.category.as_str(), r.left())).collect::<Vec<_>>(), [("Courses", Some(30450)), ("Logement", None)]);
        // Simulation : 25 € dans les courses, la fin de mois baisse sans rien enregistrer.
        fill(&shell, "simulate", "", "", &["2026-12-20", "25"], cx);
        settle(cx);
        let f = shell.read_with(cx, |s, _| s.budget_view().unwrap().forecast.unwrap());
        assert_eq!((f.opening, f.closing, f.alert), (150050, 150050 - 80000 - 4550 - 2500, false));
        shell.update(cx, |s, cx| s.set_budget_month("2027-01", cx));
        assert!(shell.read_with(cx, |s, _| s.projets.budget.as_ref().unwrap().simulation.is_empty()));
        // Un formulaire ouvert sur un budget qui a changé ne l’écrase pas.
        shell.update(cx, |s, cx| s.set_budget_month("2026-12", cx));
        shell.update_in(cx, |s, w, cx| s.ask_budget("entry", "", "", w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        let mut other = shell.read_with(cx, |s, _| s.budget_book().unwrap().unwrap());
        other.opening.as_mut().unwrap().reserve = Some(50000);
        shell.update_in(cx, |s, w, cx| s.save_budget_public(other, w, cx));
        settle(cx);
        form.update(cx, |f, cx| {
            for (i, v) in ["Salaire", "2026-12-05", "2000", ""].iter().enumerate() {
                f.set_field(i, v, cx);
            }
            if let forms::Kind::Budget { choices, .. } = &mut f.kind {
                choices[0].1.selected = 1;
            }
            f.reset_picks();
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some(asterelle_studios::budget::CHANGED));
        let text = std::fs::read_to_string(coffre.join("Projets/Business/Stand/Budget.md")).unwrap();
        assert!(text.starts_with("# Budget\n\n```asterelle-budget\n{\"version\":1,\"currency\":\"EUR\""), "{text}");
        assert_eq!(asterelle_studios::budget::read(&text).unwrap().entries.len(), 2);
    }
    #[gpui::test]
    fn the_3d_scene_edits_exports_and_imports_volumes_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::{projects::Template, scene3d as model};
        use forms::{Kind, Submit};
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Île".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = shell.read_with(cx, |s, _| s.vault.notes().iter().find(|n| n.path.ends_with("Île/Île.md")).expect("fiche").path.clone());
        let note = coffre.join(fiche.replace("Île.md", model::FILE));
        shell.update_in(cx, |s, w, cx| s.open_scene(&fiche, w, cx));
        settle(cx);
        let book = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.scene_model().unwrap().map(|b| b.0.clone()));
        assert_eq!(book(cx), Ok(model::fresh()));
        assert!(!note.exists(), "ouvrir la scène n’écrit rien");
        // Remplit les champs par libellé et les choix par clé, puis envoie.
        let send = |op: &'static str, id: &str, values: &[(&str, &str)], picks: &[(&str, &str)], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_scene(op, id, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            form.update(cx, |f, cx| {
                for (label, v) in values {
                    let i = f.fields.iter().position(|(l, _)| l.as_ref() == *label).unwrap_or_else(|| panic!("champ {label}"));
                    f.set_field(i, v, cx);
                }
                let Kind::Scene { choices, .. } = &mut f.kind else { panic!() };
                for (key, v) in picks {
                    let c = &mut choices.iter_mut().find(|(k, _)| k == key).expect("choix").1;
                    c.selected = c.options.iter().position(|(k, _)| k == v).expect("option");
                }
                f.reset_picks();
                f.submit(cx);
            });
            settle(cx);
            form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()))
        };
        let selected = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.scene_selected().unwrap());
        assert_eq!(send("new", "", &[("Échelle", "beaucoup")], &[], cx).as_deref(), Some("Échelle : indique un nombre entre 0,05 et 20"));
        assert!(!note.exists());
        assert_eq!(send("new", "", &[("Nom du volume", "Phare"), ("Position Y", "2,5"), ("Hauteur", "5"), ("Besoin", "Visible de loin")], &[("shape", "column")], cx), None);
        let phare = selected(cx);
        assert_eq!((phare["name"].as_str(), &phare["point"]), (Some("Phare"), &serde_json::json!([0, 2.5, 0])));
        assert!(std::fs::read_to_string(&note).unwrap().starts_with("# Scène 3D\n\n```asterelle-scene-3d\n"));
        // Une instance partage la forme : la changer change les deux.
        shell.update_in(cx, |s, w, cx| s.instance_scene_object(w, cx));
        settle(cx);
        let copy = selected(cx);
        assert_eq!(copy["name"], "Phare · instance");
        assert_eq!(send("edit", copy["id"].as_str().unwrap(), &[("Couleur", "ff8800")], &[], cx), None);
        let b = book(cx).unwrap();
        assert_eq!((b["forms"].as_array().unwrap().len(), &b["forms"][0]["color"]), (1, &serde_json::json!("#ff8800")));
        assert_eq!(b["objects"][1]["requirement"], "Visible de loin");
        let id = |v: &serde_json::Value| v["id"].as_str().unwrap().to_owned();
        assert_eq!(send("snap", &id(&copy), &[], &[("target", &id(&phare)), ("side", "+y")], cx), None);
        assert_eq!(selected(cx)["point"], serde_json::json!([0, 7.5, 0]));
        assert_eq!(send("note", &id(&phare), &[], &[], cx).as_deref(), Some(model::EMPTY_NOTE));
        assert_eq!(send("note", &id(&phare), &[("Remarque", "Lampe à placer")], &[], cx), None);
        assert_eq!(send("new-light", "", &[("Nom de l’ambiance", "Crépuscule"), ("Hauteur (°)", "4")], &[], cx), None);
        assert_eq!(send("budget", "", &[("Nombre de triangles", "100")], &[], cx), None);
        assert_eq!(send("pose", "", &[("Orientation (°)", "-30")], &[], cx), None);
        let b = book(cx).unwrap();
        assert_eq!((&b["budget"], &b["player"]["angle"], b["lights"].as_array().unwrap().len()), (&serde_json::json!(100), &serde_json::json!(-30), 2));
        assert_eq!(b["light"], b["lights"][1]["id"]);
        shell.update_in(cx, |s, w, cx| s.use_scene_light("day", w, cx));
        settle(cx);
        assert_eq!(book(cx).unwrap()["light"], "day");
        // L’aperçu tourne, zoome et se dessine dans chaque vue sans toucher à la note.
        let before = std::fs::read(&note).unwrap();
        let orbit = shell.read_with(cx, |s, _| s.projets.scene.as_ref().unwrap().orbit);
        shell.update(cx, |s, cx| {
            s.scene_down(gpui::point(px(300.), px(300.)), gpui::MouseButton::Left, cx);
            s.scene_move(gpui::point(px(360.), px(280.)), cx);
            s.scene_up(cx);
            s.zoom_scene(-300., cx);
            s.toggle_scene_section("sun", cx);
            s.toggle_scene_section("gallery", cx);
        });
        let turned = shell.read_with(cx, |s, _| s.projets.scene.as_ref().unwrap().orbit);
        assert!(turned.theta < orbit.theta && turned.radius < orbit.radius);
        for (view, _) in asterelle_studios::scene3d_view::VIEWS {
            shell.update(cx, |s, cx| s.set_scene_view(view, cx));
            settle(cx);
        }
        shell.update(cx, |s, cx| s.frame_scene(cx));
        assert_eq!(std::fs::read(&note).unwrap(), before);
        // Export GLB, puis retour du même modèle dans la scène.
        let glb = dir.path().join("Tour.glb");
        shell.update(cx, |s, cx| s.export_scene_to(&glb, cx));
        shell.update_in(cx, |s, w, cx| s.import_scene_model_from(&glb, w, cx));
        settle(cx);
        let b = book(cx).unwrap();
        assert_eq!((selected(cx)["name"].as_str(), &b["forms"][1]["shape"]), (Some("Tour"), &serde_json::json!("model")));
        shell.read_with(cx, |s, _| {
            let sc = s.scene_model().unwrap().unwrap();
            assert_eq!((sc.1.error, sc.1.stats.triangles), (None, 192));
        });
        std::fs::write(dir.path().join("faux.glb"), b"pas un modele").unwrap();
        shell.update_in(cx, |s, w, cx| s.import_scene_model_from(&dir.path().join("faux.glb"), w, cx));
        assert!(shell.read_with(cx, |s, _| s.notice.as_ref().unwrap().problem));
        // Retirer un volume, puis une note.
        assert_eq!(send("remove", &id(&copy), &[], &[], cx), None);
        assert_eq!(book(cx).unwrap()["objects"].as_array().unwrap().len(), 2);
        let n = id(&book(cx).unwrap()["notes"][0]);
        shell.update_in(cx, |s, w, cx| s.ask_scene("edit-note", &n, w, cx));
        let submit = shell.read_with(cx, |s, cx| s.form.clone().unwrap().read(cx).build_scene(true, cx)).unwrap();
        shell.update_in(cx, |s, w, cx| s.run_submit(submit, w, cx));
        settle(cx);
        assert_eq!(book(cx).unwrap()["notes"], serde_json::json!([]));
        // Un formulaire resté ouvert n’écrase pas une scène changée entre-temps.
        shell.update_in(cx, |s, w, cx| s.ask_scene("budget", "", w, cx));
        let stale = shell.read_with(cx, |s, cx| s.form.clone().unwrap().read(cx).build_scene(false, cx)).unwrap();
        shell.update_in(cx, |s, w, cx| s.instance_scene_object(w, cx));
        settle(cx);
        let kept = std::fs::read(&note).unwrap();
        shell.update_in(cx, |s, w, cx| s.run_submit(stale, w, cx));
        settle(cx);
        assert_eq!(std::fs::read(&note).unwrap(), kept);
    }

    #[gpui::test]
    fn homework_tracks_works_steps_rubrics_and_receipts_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::{homework, projects::Template};
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Bac".into(), template: Template::Study }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_homework("Projets/Révisions/Bac/Bac.md", w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.homework_book()), Some(Some(homework::empty())));
        let error = |form: &Entity<forms::Form>, cx: &mut gpui::VisualTestContext| form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
        let fill = |shell: &Entity<Shell>, op: &'static str, kind: &str, id: &str, values: &[&str], picks: &[usize], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_homework(op, kind, id, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            form.update(cx, |f, cx| {
                for (i, v) in values.iter().enumerate() {
                    f.set_field(i, v, cx);
                }
                if let forms::Kind::Homework { choices, .. } = &mut f.kind {
                    for (c, p) in choices.iter_mut().zip(picks) {
                        c.1.selected = *p;
                    }
                }
                f.reset_picks();
                f.submit(cx);
            });
            form
        };
        let statement = "Consignes :\n- Rédigez une dissertation de quatre pages.\n- Citez deux auteurs.";
        // Une charge non entière reste dans le formulaire, avec le message de la 0.8.2.
        let form = fill(&shell, "work", "", "", &["Dissertation", "Philosophie", "La liberté", statement, "2026-12-18", "4,5", "Copie double"], &[0, 1], cx);
        assert_eq!(error(&form, cx).as_deref(), Some(homework::INVALID));
        form.update(cx, |f, cx| {
            f.set_field(5, "240", cx);
            f.submit(cx);
        });
        settle(cx);
        let work = shell.read_with(cx, |s, _| s.homework_selected().expect("devoir choisi"));
        assert_eq!(work["method"], "essay");
        assert_eq!(work["steps"].as_array().unwrap().len(), 4);
        assert_eq!(work["parts"][0]["title"], "Copie rédigée");
        let id = work["id"].as_str().unwrap().to_owned();
        // Consignes repérées : les deux, cochées d’office.
        shell.update_in(cx, |s, w, cx| s.ask_homework("extract", "", "", w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        let picked = form.read_with(cx, |f, _| match &f.kind {
            forms::Kind::Homework { toggles, .. } => toggles.iter().map(|t| t.1.clone()).collect::<Vec<_>>(),
            _ => vec![],
        });
        assert_eq!(picked, ["Rédigez une dissertation de quatre pages.", "Citez deux auteurs."]);
        form.update(cx, |f, cx| f.submit(cx));
        settle(cx);
        // Une grille collée, puis une case cochée et une remise.
        fill(&shell, "rubric", "", "", &["Problématique\t4\nOrthographe\t2,5", ""], &[], cx);
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some("Grille importée."));
        let step = shell.read_with(cx, |s, _| s.homework_selected().unwrap()["steps"][0]["id"].as_str().unwrap().to_owned());
        shell.update_in(cx, |s, w, cx| s.toggle_homework_line("steps", &step, w, cx));
        settle(cx);
        fill(&shell, "receipt", "", "", &["2026-12-17", "Version finale", "Remise en classe"], &[], cx);
        settle(cx);
        let work = shell.read_with(cx, |s, _| s.homework_selected().unwrap());
        assert_eq!(work["id"], id.as_str());
        assert_eq!(work["instructions"].as_array().unwrap().len(), 2);
        assert_eq!(work["criteria"][1]["points"], 2.5);
        assert_eq!(work["criteria"][0]["source"], "Grille collée");
        assert_eq!(work["steps"][0]["done"], true);
        assert!(homework::handed_in(&work));
        // Le filtre « À faire » n’affiche plus le devoir rendu ; la charge par semaine est vide.
        shell.update(cx, |s, cx| s.set_homework_filter(devoirs::Filter::Todo, cx));
        assert!(shell.read_with(cx, |s, _| s.homework_works()).is_empty());
        let text = std::fs::read_to_string(coffre.join("Projets/Révisions/Bac/Devoirs.md")).unwrap();
        assert!(text.starts_with("# Devoirs\n\n```asterelle-homework\n"));
        assert!(homework::weeks(&homework::read(&text).unwrap()).is_empty());
        shell.update(cx, |s, cx| s.set_homework_filter(devoirs::Filter::All, cx));
        // Une grille vient aussi d’un fichier ; un fichier trop gros est refusé.
        let grid = dir.path().join("grille.tsv");
        std::fs::write(&grid, "Expression\t3\n").unwrap();
        std::fs::write(dir.path().join("gros.tsv"), "x".repeat(64_001)).unwrap();
        shell.update_in(cx, |s, w, cx| s.ask_homework("rubric", "", "", w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| f.load_rubric(&dir.path().join("gros.tsv"), cx));
        assert_eq!(error(&form, cx).as_deref(), Some("La grille dépasse 64 Ko."));
        form.update(cx, |f, cx| {
            f.load_rubric(&grid, cx);
            f.submit(cx);
        });
        settle(cx);
        let work = shell.read_with(cx, |s, _| s.homework_selected().unwrap());
        assert_eq!((work["criteria"][2]["title"].as_str(), work["criteria"][2]["source"].as_str()), (Some("Expression"), Some("grille.tsv")));
        // Entraînement : un indice reste caché jusqu’à la demande, une idée reprise est repérée.
        fill(&shell, "practice", "hints", "", &["Le plan", "Oppose deux thèses"], &[], cx);
        settle(cx);
        fill(&shell, "practice", "rephrase", "", &["La liberté exige un choix", "Le choix exige la liberté"], &[], cx);
        settle(cx);
        shell.update(cx, |s, cx| {
            s.toggle_homework_panel("practice", cx);
            s.toggle_homework_panel("writing", cx);
            s.reveal_homework_hint(&id, true, cx);
        });
        settle(cx);
        let work = shell.read_with(cx, |s, _| s.homework_selected().unwrap());
        assert_eq!(work["practice"]["hints"][0]["title"], "Le plan");
        assert_eq!(work["practice"]["rephrase"]["points"][0], "La liberté exige un choix");
        let hint = work["practice"]["hints"][0]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.ask_homework("practice", "hints", &hint, w, cx));
        shell.read_with(cx, |s, _| s.form.clone().unwrap()).update(cx, |f, cx| f.remove_homework(cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.homework_selected().unwrap())["practice"]["hints"], serde_json::json!([]));
        // Cahier de suivi : une fiche par rubrique, recherche sans accents.
        shell.update(cx, |s, cx| s.open_school_journal(cx));
        for (section, values, picks) in [
            ("glossary", vec!["Philosophie", "Éthique", "Étude de la morale", "Kant"], vec![]),
            ("timeline", vec!["Révolution", "1789", "1799", ""], vec![]),
            ("scores", vec!["Maths", "Calcul", "DS 1", "2026-10-02", "12,5", "20"], vec![]),
            ("sessions", vec!["Maths", "2026-12-14", "45", ""], vec![2]),
        ] {
            shell.update(cx, |s, cx| s.set_school_section(section, cx));
            fill(&shell, "school", section, "", &values, &picks, cx);
            settle(cx);
            assert_eq!(shell.read_with(cx, |s, cx| s.school_entries(cx)).len(), 1, "{section}");
        }
        shell.update(cx, |s, cx| {
            s.set_school_section("glossary", cx);
            s.set_school_search("ethique", cx);
        });
        assert_eq!(shell.read_with(cx, |s, cx| s.school_entries(cx))[0]["title"], "Éthique");
        shell.update(cx, |s, cx| s.close_school_journal(cx));
        let text = std::fs::read_to_string(coffre.join("Projets/Révisions/Bac/Devoirs.md")).unwrap();
        // Un cahier changé ailleurs bloque l’enregistrement du formulaire ouvert.
        shell.update_in(cx, |s, w, cx| s.ask_homework("correction", "", "", w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        let other = homework::write(&text, &homework::empty()).unwrap();
        shell.update_in(cx, |s, w, cx| {
            let path = "Projets/Révisions/Bac/Devoirs.md".to_owned();
            let expected = s.vault.notes().iter().position(|n| n.path == path).and_then(|i| s.revs.get(i).cloned());
            s.apply_op(actions::Op::Write { path, text: other, expected }, None, "", w, cx)
        });
        settle(cx);
        form.update(cx, |f, cx| {
            f.set_field(0, "Corrigé", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(devoirs::CHANGED));
    }
    #[gpui::test]
    fn the_workshop_home_keeps_its_layout_and_widgets_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("Coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            s.apply_op(
                actions::Op::Write { path: "Cours/Optique.md".into(), text: "# Optique\n\n- [ ] Rendre le TP @2020-01-02\n- [x] Lire le chapitre\n".into(), expected: None },
                None,
                "",
                w,
                cx,
            )
        });
        settle(cx);
        let data = shell.read_with(cx, |s, _| s.home_data());
        assert_eq!(data.due.first().map(|t| t.label.as_str()), Some("Rendre le TP"), "échéance passée en tête");
        assert_eq!(data.recent.first().map(|r| (r.1.as_str(), r.2.as_str())), Some(("Optique", "Cours")), "fiches de projet écartées");
        assert_eq!(data.metrics.iter().map(|m| m.label).collect::<Vec<_>>(), ["Projets", "Notes", "Liens", "Tâches terminées"]);
        assert_eq!(shell.read_with(cx, |s, _| s.home_resume().map(|p| p.title)), Some("Phare".into()));

        // Disposition : la même clé et le même format que la 0.8.2.
        shell.update_in(cx, |s, w, cx| {
            s.projets.open = None;
            s.go(View::Projets, w, cx);
            s.toggle_arranging(cx);
            s.arrange_home("music", "hide", cx);
            s.arrange_home("recent", "up", cx);
            s.arrange_home("today", "wide", cx);
        });
        settle(cx);
        let saved = shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw(accueil::LAYOUT_KEY).cloned().unwrap());
        let layout = accueil::layout(Some(&saved));
        assert!(layout.iter().find(|w| w.id == "music").unwrap().hidden);
        assert_eq!(layout.iter().position(|w| w.id == "recent"), Some(5));
        assert_eq!(layout.iter().find(|w| w.id == "today").unwrap().size, "wide");
        shell.update_in(cx, |s, _, cx| s.arrange_home("", "reset", cx));
        assert_eq!(shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw(accueil::LAYOUT_KEY).cloned()), Some(serde_json::json!([])));
        settle(cx);
    }

    /// Faux Google pour l’agenda : chaque requête reçoit la réponse suivante de la liste.
    fn fake_google(answers: Vec<serde_json::Value>) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (stream, answer) in listener.incoming().zip(answers) {
                let Ok(mut stream) = stream else { continue };
                let mut data = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    data.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&data).to_string();
                    let len = text.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                    if n == 0 || text.find("\r\n\r\n").is_some_and(|end| data.len() >= end + 4 + len) {
                        break;
                    }
                }
                let body = answer.to_string();
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        base
    }

    #[gpui::test]
    fn personalisation_is_kept_applied_and_exported_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_core::preferences as prefs;
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let stored = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw(prefs::KEY).cloned().unwrap_or_default());
        // L’aperçu s’ouvre de nuit et dans l’Atelier.
        assert_eq!(shell.read_with(cx, |s, _| (s.prefs.values["appearance"].clone(), s.view)), (json!("night"), View::Bureau));
        shell.update_in(cx, |s, w, cx| s.go(View::Reglages, w, cx));
        settle(cx);

        // Apparence, couleur principale et contraste s’appliquent au thème.
        shell.update_in(cx, |s, _, cx| {
            s.set_preference("appearance", json!("day"), cx);
            s.set_preference("accent", json!("#F09AB2"), cx);
            s.set_preference("contrast", json!(true), cx);
            s.set_preference("leading", json!(9), cx);
            s.set_preference("start", json!("journal"), cx);
            s.set_preference("motion", json!("full"), cx);
        });
        settle(cx);
        let (matter, accent, secondary, text) = cx.update(|_, cx| {
            let t = cx.theme();
            (t.matter, t.accent, t.text_secondary, t.text)
        });
        assert_eq!(matter, asterelle_ui::Matter::Papier);
        assert_eq!(accent, gpui::Hsla::from(gpui::rgb(0xf09ab2)));
        assert_eq!(secondary, text);
        assert!(!shell.read_with(cx, |s, _| s.reduced_motion), "« Standard » passe avant le système");
        let saved = stored(&shell, cx);
        assert_eq!((saved["accent"].clone(), saved["leading"].clone(), saved["start"].clone()), (json!("#f09ab2"), json!(2.4), json!("journal")));
        assert_eq!(shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw("appearance").cloned()), Some(json!("day")));

        // Raccourci d’espace : refusé s’il prend celui de la capture rapide, gardé sinon.
        shell.update_in(cx, |s, _, _| s.prefs.space = "notes");
        let open_text = |shell: &Entity<Shell>, target: &str, cx: &mut gpui::VisualTestContext| {
            let target = target.to_owned();
            shell.update_in(cx, |s, w, cx| s.pref_text_form(target, "Raccourci", String::new(), w, cx));
            shell.read_with(cx, |s, _| s.form.clone().expect("feuille ouverte"))
        };
        let form = open_text(&shell, "shortcut:notes:search", cx);
        form.update(cx, |f, cx| {
            f.set_field(0, "ctrl+alt+n", cx);
            f.submit(cx);
        });
        assert_eq!(form.read_with(cx, |f, _| f.error.clone()).as_deref(), Some(prefs::SHORTCUT_TAKEN));
        form.update(cx, |f, cx| {
            f.set_field(0, "alt+shift+j", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(stored(&shell, cx)["shortcuts"]["notes"], json!({ "search": "Alt+Shift+J" }));

        // Profil nommé, puis retour à cette configuration.
        let form = open_text(&shell, "profile", cx);
        form.update(cx, |f, cx| {
            f.set_field(0, "  Lecture du soir  ", cx);
            f.submit(cx);
        });
        settle(cx);
        shell.update_in(cx, |s, _, cx| s.set_preference("appearance", json!("night"), cx));
        shell.update_in(cx, |s, _, cx| s.use_profile("Lecture du soir", cx));
        assert_eq!(shell.read_with(cx, |s, _| s.prefs.values["appearance"].clone()), json!("day"));
        let profils = shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw(prefs::PROFILES_KEY).cloned().unwrap());
        assert_eq!(profils.as_object().unwrap().keys().collect::<Vec<_>>(), ["Lecture du soir"]);

        // Export puis import : même fichier que la 0.8.2, mêmes refus.
        let file = dir.path().join(prefs::FILE_NAME);
        shell.update_in(cx, |s, _, cx| s.export_preferences_to(file.clone(), cx));
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, prefs::export(&shell.read_with(cx, |s, _| s.prefs.values.clone())));
        shell.update_in(cx, |s, _, cx| s.set_preference("font", json!("mono"), cx));
        let bad = dir.path().join("autre.json");
        std::fs::write(&bad, "{\"format\":\"autre\",\"version\":1,\"values\":{}}").unwrap();
        shell.update_in(cx, |s, _, cx| s.import_preferences_from(bad, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(prefs::INCOMPATIBLE));
        shell.update_in(cx, |s, _, cx| s.import_preferences_from(file.clone(), cx));
        assert_eq!(shell.read_with(cx, |s, _| (s.prefs.values["font"].clone(), s.notice.as_ref().map(|n| n.text.to_string()))), (json!("default"), Some(prefs::IMPORTED.to_owned())));

        // « Confirmer la suppression des rendez-vous » : une feuille avant d’effacer.
        shell.update_in(cx, |s, _, cx| {
            s.set_preference("confirmDelete", json!(true), cx);
            s.save_event(asterelle_core::agenda::Event { id: "r1".into(), title: "Dentiste".into(), day: "2026-12-16".into(), ..Default::default() }, cx);
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::DeleteEvent("r1".into()), w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("confirmation"));
        assert!(matches!(form.read_with(cx, |f, _| f.kind.clone()), forms::Kind::EventDelete { .. }));
        assert_eq!(shell.read_with(cx, |s, _| s.events().len()), 1, "rien n’est effacé avant la confirmation");
        form.update(cx, |f, cx| f.submit(cx));
        settle(cx);
        assert!(shell.read_with(cx, |s, _| s.events().is_empty()));

        // Au lancement suivant : l’espace d’ouverture et l’apparence de la 0.8.3.
        let mut kv = asterelle_core::kv::Kv::memory();
        kv.write(prefs::KEY, json!({ "start": "agenda", "accent": "#a4d9bc" })).unwrap();
        kv.write("appearance", "day").unwrap();
        let (again, cx) = cx.add_window_view(|_, cx| Shell::new(Options { kv, reduced_motion: true, ..Options::memory(asterelle_core::demo::vault()) }, cx));
        assert_eq!(again.read_with(cx, |s, _| (s.view, s.matter_of_preferences())), (View::Agenda, asterelle_ui::Matter::Papier));
    }

    #[gpui::test]
    fn the_agenda_tools_import_export_time_and_link_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_agents::calendar::Endpoints;
        use std::io::{Read, Write};
        let dir = tempfile::tempdir().unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.go(View::Agenda, w, cx));
        settle(cx);
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()).unwrap_or_default());

        // Exporter sans rendez-vous : refusé comme la 0.8.2.
        let ics = dir.path().join("Rendez-vous Asterelle.ics");
        shell.update_in(cx, |s, _, cx| s.export_calendar_to(ics.clone(), cx));
        assert_eq!(notice(&shell, cx), agenda_outils::NOTHING);
        assert!(!ics.exists());

        // Importer : vérification d’abord, import ensuite si le texte n’a pas changé.
        let file = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:cours-1\r\nSUMMARY:Cours d’optique\r\nCATEGORIES:Cours\r\nDTSTART:20261216T090000\r\nDTEND:20261216T103000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:sport-1\r\nSUMMARY:Escalade\r\nDTSTART;VALUE=DATE:20261219\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        shell.update_in(cx, |s, _, cx| s.open_calendar_import(cx));
        let editor = |s: &Shell| match s.agenda_tool.as_ref() {
            Some(agenda_outils::Tool::Import(st)) => st.editor.clone(),
            _ => panic!("import ouvert"),
        };
        shell.update_in(cx, |s, _, cx| {
            editor(s).update(cx, |e, cx| e.set_text("pas un agenda", cx));
            s.submit_calendar_import(cx);
        });
        let status = shell.read_with(cx, |s, _| match s.agenda_tool.as_ref() {
            Some(agenda_outils::Tool::Import(st)) => st.status.clone(),
            _ => String::new(),
        });
        assert_eq!(status, "Choisis un agenda ICS de moins de 2 Mo.");
        let src = dir.path().join("cours.ics");
        std::fs::write(&src, file).unwrap();
        shell.update_in(cx, |s, _, cx| {
            s.load_calendar_file(src.clone(), cx);
            s.submit_calendar_import(cx);
        });
        settle(cx);
        let (checked, count) = shell.read_with(cx, |s, _| match s.agenda_tool.as_ref() {
            Some(agenda_outils::Tool::Import(st)) => (st.checked.is_some(), st.preview.as_ref().map(|p| p.entries.len())),
            _ => (false, None),
        });
        assert_eq!((checked, count), (true, Some(2)), "aperçu avant l’import");
        assert!(shell.read_with(cx, |s, _| s.events().is_empty()), "rien n’est écrit à la vérification");
        shell.update_in(cx, |s, _, cx| s.submit_calendar_import(cx));
        settle(cx);
        let events = shell.read_with(cx, |s, _| s.events());
        assert_eq!(events.iter().map(|e| (e.title.as_str(), e.day.as_str(), e.uid.as_str())).collect::<Vec<_>>(), [("Cours d’optique", "2026-12-16", "cours-1"), ("Escalade", "2026-12-19", "sport-1")]);
        assert_ne!(events[0].id, events[1].id);
        assert_eq!(shell.read_with(cx, |s, _| (s.agenda_tool.is_none(), s.agenda.day.clone())), (true, "2026-12-16".to_owned()));
        // Le même fichier une deuxième fois : deux doublons, rien à importer.
        shell.update_in(cx, |s, _, cx| {
            s.open_calendar_import(cx);
            editor(s).update(cx, |e, cx| e.set_text(file, cx));
            s.submit_calendar_import(cx);
        });
        let dup = shell.read_with(cx, |s, _| match s.agenda_tool.as_ref() {
            Some(agenda_outils::Tool::Import(st)) => st.preview.as_ref().map(|p| (p.entries.len(), p.duplicates, st.checked.is_some())),
            _ => None,
        });
        assert_eq!(dup, Some((0, 2, false)));
        shell.update_in(cx, |s, _, cx| s.close_agenda_tool(cx));

        // Exporter : fichier ICS de la 0.8.2.
        shell.update_in(cx, |s, _, cx| s.export_calendar_to(ics.clone(), cx));
        assert_eq!(notice(&shell, cx), agenda_outils::EXPORTED);
        let written = std::fs::read_to_string(&ics).unwrap();
        assert!(written.starts_with("BEGIN:VCALENDAR") && written.contains("SUMMARY:Escalade") && written.contains("UID:cours-1"));

        // Emploi du temps : semaine du jour choisi et catégories triées.
        shell.update_in(cx, |s, _, cx| s.open_timetable(cx));
        let (rows, cats) = shell.read_with(cx, |s, _| s.timetable(agenda_outils::monday("2026-12-16")));
        assert_eq!((rows.len(), cats), (2, vec!["Cours".to_owned(), "Sans catégorie".to_owned()]));
        shell.update_in(cx, |s, _, cx| s.shift_timetable(7, cx));
        assert!(matches!(shell.read_with(cx, |s, _| match s.agenda_tool { Some(agenda_outils::Tool::Week { start, .. }) => Some(start), _ => None }), Some(d) if d == chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()));
        settle(cx);

        // Minuteur : session, pause, fin et historique dans `focus-clock`.
        shell.update_in(cx, |s, w, cx| {
            s.set_focus_clock(1_000, cx);
            s.open_focus_clock(w, cx);
            if let Some(agenda_outils::Tool::Clock { title, minutes }) = s.agenda_tool.as_ref() {
                title.update(cx, |e, cx| e.set_text("Réviser l’optique", cx));
                minutes.update(cx, |e, cx| e.set_text("2", cx));
            }
            s.start_focus(cx);
        });
        settle(cx);
        let stored = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.kv.lock().unwrap().raw(minuteur::KEY).cloned().unwrap());
        let key = shell.read_with(cx, |s, _| s.vault_key.clone());
        assert_eq!(stored(&shell, cx)["active"], serde_json::json!({"title": "Réviser l’optique", "duration": 120_000, "end": 121_000, "vault": key}));
        shell.update_in(cx, |s, _, cx| {
            s.set_focus_clock(31_000, cx);
            s.toggle_focus(cx);
        });
        assert_eq!(stored(&shell, cx)["active"]["remaining"], 90_000);
        shell.update_in(cx, |s, _, cx| {
            s.set_focus_clock(500_000, cx);
            s.toggle_focus(cx);
            s.set_focus_clock(590_000, cx);
        });
        assert_eq!(notice(&shell, cx), "Session terminée · Réviser l’optique");
        assert_eq!(stored(&shell, cx)["history"][0]["finished"], 590_000);
        assert!(stored(&shell, cx)["active"].is_null());
        settle(cx);

        // Google Agenda : liaison PKCE, jeton protégé dans les réglages, import sans doublon.
        let base = fake_google(vec![
            serde_json::json!({"access_token": "a1", "refresh_token": "r1", "expires_in": 3600}),
            serde_json::json!({"items": [
                {"id": "g1", "summary": "Concert", "start": {"dateTime": "2026-12-18T19:00:00Z"}, "end": {"dateTime": "2026-12-18T21:00:00Z"}},
                {"id": "g2", "summary": "Vacances", "start": {"date": "2026-12-22"}}
            ]}),
        ]);
        shell.update_in(cx, |s, _, cx| {
            s.calendar = agenda_outils::calendar_client(
                Endpoints { consent: "https://accounts.example/auth".into(), token: format!("{base}/token"), events: format!("{base}/events") },
                s.settings(),
                s.secrets,
            );
            s.open_calendar_link(cx);
            s.connect_calendar(serde_json::json!({"web": {}}), cx);
        });
        let line = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| {
            shell.read_with(cx, |s, _| match s.agenda_tool.as_ref() {
                Some(agenda_outils::Tool::Google(g)) => g.line.clone(),
                _ => String::new(),
            })
        };
        assert_eq!(line(&shell, cx), asterelle_agents::calendar::BAD_CLIENT);
        shell.update_in(cx, |s, _, cx| s.connect_calendar(serde_json::json!({"installed": {"client_id": "1-a.apps.googleusercontent.com", "client_secret": "secret"}}), cx));
        assert_eq!(line(&shell, cx), agenda_outils::WAITING);
        // Le navigateur revient sur l’adresse locale avec le bon état.
        assert!(shell.read_with(cx, |s, _| s.calendar.status().connecting));
        let opened = shell.read_with(cx, |s, _| match s.agenda_tool.as_ref() {
            Some(agenda_outils::Tool::Google(g)) => g.opened.clone(),
            _ => String::new(),
        });
        assert!(opened.starts_with("https://accounts.example/auth?"));
        let q: std::collections::HashMap<String, String> = url::Url::parse(&opened).unwrap().query_pairs().into_owned().collect();
        let (redirect, state) = (q["redirect_uri"].clone(), q["state"].clone());
        let target = url::Url::parse(&redirect).unwrap();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", target.port().unwrap())).unwrap();
        write!(stream, "GET {}?code=abc&state={state} HTTP/1.1\r\nHost: x\r\n\r\n", target.path()).unwrap();
        let mut page = String::new();
        stream.read_to_string(&mut page).unwrap();
        assert!(page.ends_with(asterelle_agents::calendar::LINKED_PAGE), "{page}");
        shell.update_in(cx, |s, _, cx| assert!(!s.calendar_poll(cx)));
        let saved = shell.read_with(cx, |s, _| s.settings().unwrap().lock().unwrap().values["calendarOAuth"].as_str().unwrap().to_owned());
        assert!(saved.starts_with("test:") && saved.contains("\"refresh\":\"r1\""), "protégé par le système");
        assert!(shell.read_with(cx, |s, _| matches!(s.agenda_tool.as_ref(), Some(agenda_outils::Tool::Google(g)) if g.status.linked)));
        shell.update_in(cx, |s, w, cx| s.list_calendar_events(w, cx));
        settle(cx);
        let listed = shell.read_with(cx, |s, _| match s.agenda_tool.as_ref() {
            Some(agenda_outils::Tool::Google(g)) => g.events.iter().map(|e| (e.day.clone(), e.title.clone())).collect::<Vec<_>>(),
            _ => Vec::new(),
        });
        assert_eq!(listed.len(), 2);
        shell.update_in(cx, |s, _, cx| s.commit_calendar_events(cx));
        assert_eq!(line(&shell, cx), "2 événements importés.");
        shell.update_in(cx, |s, _, cx| s.commit_calendar_events(cx));
        assert_eq!(line(&shell, cx), "0 événements importés.");
        settle(cx);
        let uids: Vec<String> = shell.read_with(cx, |s, _| s.events().into_iter().map(|e| e.uid).collect());
        assert_eq!(uids, ["cours-1", "sport-1", "google:g1", "google:g2"]);
        shell.update_in(cx, |s, _, cx| s.disconnect_calendar(cx));
        assert!(!shell.read_with(cx, |s, _| s.settings().unwrap().lock().unwrap().values.contains_key("calendarOAuth")));
        settle(cx);
    }

    #[gpui::test]
    fn a_project_is_shared_on_the_private_network_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_core::share;
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("Coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        std::fs::write(coffre.join("Privé.md"), "secret").unwrap();
        let fiche = "Projets/Jeux/Phare/Phare.md";
        shell.update_in(cx, |s, w, cx| s.open_share(fiche, w, cx));
        settle(cx);
        let interfaces = shell.read_with(cx, |s, _| s.projets.share.as_ref().unwrap().interfaces.clone());
        assert_eq!(interfaces[0], "127.0.0.1");
        let invite = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext, title: &str, role: usize| -> Option<String> {
            shell.update_in(cx, |s, w, cx| s.ask_invitation(w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            let title = title.to_owned();
            form.update(cx, |f, cx| {
                if let forms::Kind::Team { choices, .. } = &mut f.kind {
                    assert_eq!(choices[1].1.title, "Adresse réseau");
                    choices[0].1.selected = role;
                    choices[1].1.selected = 0;
                }
                f.reset_picks();
                f.set_field(0, &title, cx);
                f.submit(cx);
            });
            settle(cx);
            shell.read_with(cx, |s, _| s.projets.share.as_ref().unwrap().status.clone()).into()
        };
        // Sans nom : le message de la 0.8.2.
        assert_eq!(invite(&shell, cx, "   ", 0).as_deref(), Some(share::NO_TITLE));
        // Lecture seule, puis export du fichier.
        invite(&shell, cx, "Relecture", 0);
        let file = dir.path().join("Invitation Asterelle.json");
        shell.update_in(cx, |s, _, cx| s.export_invitation_to(file.clone(), cx));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.share.as_ref().unwrap().status.clone()), partage::EXPORTED);
        let exported: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((exported["role"].as_str(), exported["title"].as_str(), exported["version"].as_i64()), (Some("reader"), Some("Relecture"), Some(1)));
        let listed = shell.read_with(cx, |s, _| s.projets.share.as_ref().unwrap().invitations.clone());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].role, "reader");

        // La personne invitée ouvre le fichier : seules les notes du projet.
        shell.update_in(cx, |s, w, cx| s.join_invitation_file(file.clone(), w, cx));
        settle(cx);
        let notes = shell.read_with(cx, |s, _| s.projets.guest.as_ref().map(|g| g.joined.notes.clone()).expect("partage ouvert"));
        assert_eq!(notes.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["Phare.md"]);
        shell.update_in(cx, |s, w, cx| s.read_shared("Phare.md", w, cx));
        settle(cx);
        let read = shell.read_with(cx, |s, _| s.projets.guest.as_ref().unwrap().note.clone().unwrap());
        assert!(read.text.starts_with("---") || read.text.contains("Phare"), "{}", read.text);
        shell.update_in(cx, |s, w, cx| s.save_shared(w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.projets.guest.as_ref().unwrap().status.clone()), share::READ_ONLY);

        // Droits de modification : la note est réécrite dans le coffre.
        shell.update_in(cx, |s, _, cx| s.close_guest(cx));
        invite(&shell, cx, "Écriture", 1);
        assert_eq!(shell.read_with(cx, |s, _| s.projets.share.as_ref().unwrap().last.clone().unwrap()["role"].clone()), "editor");
        shell.update_in(cx, |s, _, cx| s.export_invitation_to(file.clone(), cx));
        shell.update_in(cx, |s, w, cx| s.join_invitation_file(file.clone(), w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.read_shared("Phare.md", w, cx));
        settle(cx);
        let editor = shell.read_with(cx, |s, _| s.projets.guest.as_ref().unwrap().editor.clone().unwrap());
        editor.update(cx, |e, cx| e.set_text("# Phare\n\nÉcrit par l’invitée\n", cx));
        // Changement non enregistré : pas d’autre note.
        shell.update_in(cx, |s, w, cx| s.read_shared("Phare.md", w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.guest.as_ref().unwrap().status.clone()), partage::UNSAVED);
        shell.update_in(cx, |s, w, cx| s.save_shared(w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.projets.guest.as_ref().unwrap().status.clone()), partage::SAVED);
        assert_eq!(std::fs::read_to_string(coffre.join("Projets/Jeux/Phare/Phare.md")).unwrap(), "# Phare\n\nÉcrit par l’invitée\n");
        assert_eq!(std::fs::read_to_string(coffre.join("Privé.md")).unwrap(), "secret");

        // Autre coffre ouvert : le partage ne répond plus.
        let live = shell.read_with(cx, |s, _| s.projets.live.clone());
        let before = live.lock().unwrap().take();
        shell.update_in(cx, |s, w, cx| s.read_shared("Phare.md", w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.projets.guest.as_ref().unwrap().status.clone()), share::GONE);
        *live.lock().unwrap() = before;

        // Révoquer retire l’invitation de la liste.
        let ids: Vec<String> = shell.read_with(cx, |s, _| s.projets.share.as_ref().unwrap().invitations.iter().map(|i| i.id.clone()).collect());
        assert_eq!(ids.len(), 2);
        shell.update_in(cx, |s, _, cx| s.revoke_invitation(&ids[1], cx));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.share.as_ref().unwrap().invitations.len()), 1);
        shell.update_in(cx, |s, w, cx| s.read_shared("Phare.md", w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.projets.guest.as_ref().unwrap().status.clone()), share::GONE);

        // Fichier qui n’est pas une invitation.
        std::fs::write(dir.path().join("faux.json"), "pas du json").unwrap();
        shell.update_in(cx, |s, w, cx| s.join_invitation_file(dir.path().join("faux.json"), w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(partage::BAD_FILE));
        shell.read_with(cx, |s, _| s.projets.sharing.shutdown());
    }

    #[gpui::test]
    fn team_work_keeps_threads_votes_steps_and_faq_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use asterelle_studios::team;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("Coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux/Phare/Phare.md";
        let note = coffre.join("Projets/Jeux/Phare/Équipe.md");
        shell.update_in(cx, |s, w, cx| s.open_team(fiche, w, cx));
        settle(cx);
        let book = || team::read(&std::fs::read_to_string(&note).unwrap(), 0.).unwrap();
        // Sans bloc ancré, pas de fil possible.
        shell.update_in(cx, |s, w, cx| s.ask_team("edit", "", w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(team::NO_BLOCK));
        let idees = "Projets/Jeux/Phare/Idées.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: idees.clone(), text: "# Idées\n\nUn phare dans la brume ^phare\n".into(), expected: None }, None, "", w, cx));
        settle(cx);
        let fill = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext, op: &'static str, id: &str, values: &[(usize, &str)], picks: &[(usize, usize)]| -> Option<String> {
            let id = id.to_owned();
            shell.update_in(cx, |s, w, cx| s.ask_team(op, &id, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            form.update(cx, |f, cx| {
                if let forms::Kind::Team { choices, .. } = &mut f.kind {
                    for (i, n) in picks {
                        choices[*i].1.selected = *n;
                    }
                }
                f.reset_picks();
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };
        assert_eq!(fill(&shell, cx, "edit", "", &[(0, "Lina"), (1, "")], &[]).as_deref(), Some("Indique ton nom et ton commentaire."));
        assert_eq!(fill(&shell, cx, "edit", "", &[(0, "Lina"), (1, "La brume cache trop le phare")], &[]), None);
        let b = book();
        let th = b["threads"][0].clone();
        assert_eq!((th["path"].as_str(), th["block"].as_str(), th["author"].as_str()), (Some(idees.as_str()), Some("phare"), Some("Lina")));
        let tid = th["id"].as_str().unwrap().to_owned();
        assert_eq!(fill(&shell, cx, "reply", &tid, &[(0, "Marc"), (1, "Je baisse la brume")], &[]), None);
        assert_eq!(book()["threads"][0]["replies"][0]["author"], "Marc");
        shell.update_in(cx, |s, w, cx| s.resolve_team_thread(&tid, w, cx));
        settle(cx);
        assert_eq!(book()["threads"][0]["closed"], true);
        shell.update_in(cx, |s, w, cx| s.ask_team("reply", &tid, w, cx));
        assert!(shell.read_with(cx, |s, _| s.form.is_none()), "un fil résolu ne prend plus de réponse");
        // Ordre du jour : sujet, durée vérifiée, votes uniques.
        shell.update_in(cx, |s, _, cx| s.set_team_tab("agenda", cx));
        let topic = [(0, "Budget"), (1, "Lina"), (3, "600"), (4, "Marc"), (5, "Valider le budget")];
        assert_eq!(fill(&shell, cx, "edit", "", &topic, &[]).as_deref(), Some("Choisis une durée de 1 à 480 minutes."));
        let topic = [(0, "Budget"), (1, "Lina"), (2, "2027-01-12"), (3, "30"), (4, "Marc"), (5, "Valider le budget")];
        assert_eq!(fill(&shell, cx, "edit", "", &topic, &[(0, 1)]), None);
        let a = book()["agenda"][0].clone();
        assert_eq!((a["duration"].as_i64(), a["note"].as_str(), a["day"].as_str()), (Some(30), Some(idees.as_str()), Some("2027-01-12")));
        let aid = a["id"].as_str().unwrap().to_owned();
        assert_eq!(fill(&shell, cx, "vote", &aid, &[(0, "Zoé")], &[]), None);
        assert_eq!(fill(&shell, cx, "vote", &aid, &[(0, "zoé")], &[]).as_deref(), Some("Cette personne a déjà voté ou son nom est vide."));
        assert_eq!(book()["agenda"][0]["votes"], serde_json::json!(["Zoé"]));
        // Modifier garde les votes.
        assert_eq!(fill(&shell, cx, "edit", &aid, &[(3, "45")], &[]), None);
        assert_eq!((book()["agenda"][0]["duration"].as_i64(), book()["agenda"][0]["votes"].clone()), (Some(45), serde_json::json!(["Zoé"])));
        // Guide d’accueil coché étape par étape.
        shell.update_in(cx, |s, _, cx| s.set_team_tab("onboarding", cx));
        assert_eq!(fill(&shell, cx, "edit", "", &[(0, "Accueil de Zoé"), (1, "Lina"), (2, "Bienvenue"), (3, "Lire le guide\nInstaller")], &[]), None);
        let oid = book()["onboarding"][0]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.toggle_team_step(&oid, 1, w, cx));
        settle(cx);
        assert_eq!(book()["onboarding"][0]["done"], serde_json::json!(["Installer"]));
        // FAQ validée sans validateur refusée.
        shell.update_in(cx, |s, _, cx| s.set_team_tab("faq", cx));
        assert_eq!(fill(&shell, cx, "edit", "", &[(0, "Où ?"), (1, "Ici")], &[(0, 1)]).as_deref(), Some("Indique qui a validé cette réponse."));
        // Un changement extérieur fait refuser le formulaire ouvert avant lui.
        shell.update_in(cx, |s, w, cx| s.ask_team("edit", "", w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        let text = std::fs::read_to_string(&note).unwrap();
        let other = team::write(&text, &team::put(&book(), "faq", serde_json::json!({"id": "x", "title": "Autre", "body": "b", "reviewer": "", "state": "draft", "note": ""})).unwrap());
        let rev = shell.read_with(cx, |s, _| s.note_at("Projets/Jeux/Phare/Équipe.md").map(|i| s.revs[i.0].clone()));
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: "Projets/Jeux/Phare/Équipe.md".into(), text: other, expected: rev }, None, "", w, cx));
        settle(cx);
        form.update(cx, |f, cx| {
            f.set_field(0, "Question", cx);
            f.set_field(1, "Réponse", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(team::CHANGED));
        assert_eq!(book()["faq"].as_array().unwrap().len(), 1);
        for (tab, _) in team::tabs() {
            shell.update_in(cx, |s, _, cx| s.set_team_tab(tab, cx));
            settle(cx);
        }
    }

    #[gpui::test]
    fn unity_and_unreal_projects_are_zipped_written_and_launched_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::engine::{self, Engine};
        use asterelle_studios::levels::{Level, new_level_note};
        use asterelle_studios::projects::Template;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("Coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Forêt d’Élise".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux/Forêt d’Élise/Forêt d’Élise.md";
        shell.update_in(cx, |s, w, cx| s.open_engine(fiche, w, cx));
        settle(cx);
        let status = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.projets.engine.as_ref().unwrap().status.clone());
        let before = shell.read_with(cx, |s, _| s.engine_levels().len());
        let zip = dir.path().join("projet.zip");
        if before == 0 {
            shell.update_in(cx, |s, _, cx| s.export_engine_zip_to(zip.clone(), cx));
            settle(cx);
            assert_eq!(status(&shell, cx), engine::NOTHING);
            assert!(!zip.exists());
        }
        let level = Level::starter(18, 12, "parcours-1").unwrap();
        let (path, text) = new_level_note("Projets/Jeux/Forêt d’Élise", "Parcours", &level, |_| false).unwrap();
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path, text, expected: None }, None, "", w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.engine_levels().len()), before + 1);
        shell.update_in(cx, |s, _, cx| s.export_engine_zip_to(zip.clone(), cx));
        settle(cx);
        assert_eq!(status(&shell, cx), "Le ZIP du projet est prêt.");
        let bytes = std::fs::read(&zip).unwrap();
        let needle = b"Foret-d-Elise-Unity/Assets/Asterelle/Projet.json";
        assert!(bytes.windows(needle.len()).any(|w| w == needle));
        // Unreal avec un exécutable retenu : le projet est créé dans un dossier neuf puis lancé.
        let bin = dir.path().join("moteur");
        std::fs::create_dir_all(&bin).unwrap();
        let program = bin.join(if cfg!(windows) { "UnrealEditor.exe" } else { "UnrealEditor" });
        let trace = dir.path().join("lance.txt");
        std::fs::write(&program, format!("#!/bin/sh\necho \"$@\" > '{}'\n", trace.display())).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // Un vrai programme qui s’arrête aussitôt : Windows refuse un script.
        #[cfg(windows)]
        std::fs::copy(std::path::Path::new(&std::env::var("SystemRoot").unwrap()).join(r"System32\where.exe"), &program).unwrap();
        let wrong = bin.join("Unity");
        std::fs::write(&wrong, "pas un programme").unwrap();
        assert_eq!(moteur::checked_executable(Engine::Unity, &wrong), None, "un fichier non exécutable est refusé");
        shell.update_in(cx, |s, _, cx| {
            s.set_engine(Engine::Unreal, cx);
            assert!(s.remember_engine_executable(Engine::Unreal, &program));
        });
        assert_eq!(shell.read_with(cx, |s, _| s.engine_executable(Engine::Unreal)), Some(program.clone()));
        let dest = dir.path().join("Jeux exportés");
        std::fs::create_dir_all(&dest).unwrap();
        shell.update_in(cx, |s, _, cx| s.create_engine_project_in(dest.clone(), cx));
        settle(cx);
        assert_eq!(status(&shell, cx), "Projet créé. Le moteur s’ouvre.");
        let made: Vec<std::path::PathBuf> = std::fs::read_dir(&dest).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(made.len(), 1);
        assert!(made[0].file_name().unwrap().to_str().unwrap().starts_with("Foret-d-Elise-Unreal-"));
        assert!(made[0].join("AsterelleGame.uproject").is_file());
        #[cfg(unix)]
        {
            let mut seen = String::new();
            for _ in 0..100 {
                seen = std::fs::read_to_string(&trace).unwrap_or_default();
                if !seen.is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(seen.trim(), made[0].join("AsterelleGame.uproject").display().to_string());
        }
        // La scène 3D devient un second contenu dès qu’elle a un volume.
        assert!(shell.read_with(cx, |s, _| s.engine_scene().is_none()));
        let mut book = asterelle_studios::scene3d::fresh();
        book["forms"] = serde_json::json!([{ "id": "f", "shape": "box", "dimensions": [2, 1, 1] }]);
        book["objects"] = serde_json::json!([{ "id": "o", "form": "f", "name": "Socle", "point": [0, 0.5, 0] }]);
        let book = asterelle_studios::scene3d::check(&book).unwrap();
        let text = asterelle_studios::scene3d::write("# Scène 3D\n", &book).unwrap();
        let path = "Projets/Jeux/Forêt d’Élise/Scène 3D.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path, text, expected: None }, None, "", w, cx));
        settle(cx);
        assert!(shell.read_with(cx, |s, _| s.engine_scene().is_some()));
        let has = |cx: &mut gpui::VisualTestContext, name: &str, needle: &[u8]| {
            let file = dir.path().join(name);
            shell.update_in(cx, |s, _, cx| s.export_engine_zip_to(file.clone(), cx));
            settle(cx);
            assert_eq!(status(&shell, cx), "Le ZIP du projet est prêt.");
            std::fs::read(&file).unwrap().windows(needle.len()).any(|w| w == needle)
        };
        assert!(!has(cx, "niveaux.zip", b"Foret-d-Elise-Unreal/Content/AsterelleData/Decor.glb"), "les niveaux restent le contenu proposé");
        shell.update_in(cx, |s, _, cx| s.set_engine_scene(true, cx));
        settle(cx);
        assert!(has(cx, "scene.zip", b"Foret-d-Elise-Unreal/Content/AsterelleData/Decor.glb"));
        shell.update_in(cx, |s, _, cx| s.close_engine(cx));
        assert!(shell.read_with(cx, |s, _| s.projets.engine.is_none()));
    }

    #[gpui::test]
    fn developing_the_activity_keeps_cards_pipeline_quotes_and_signups_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use forms::{Kind, Submit};
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Stand".into(), template: Template::Business }, w, cx));
        settle(cx);
        // Un cahier de la 0.8.2 avec une hypothèse et un élément observé, et une clé inconnue.
        let path = "Projets/Business/Stand/Cahier de tests.md".to_owned();
        let cahier = "# Cahier de tests\n\n```asterelle-business\n{\"version\":1,\"hypotheses\":[{\"id\":\"h1\",\"title\":\"Les artisans paieraient\",\"missing\":\"Cinq clients\",\"state\":\"todo\"}],\"proofs\":[{\"id\":\"p1\",\"hypothesis\":\"h1\",\"kind\":\"said\",\"detail\":\"Trois artisans intéressés\",\"source\":\"Salon\",\"on\":\"2026-12-01\",\"note\":\"\"}],\"trials\":[],\"decisions\":[],\"futur\":{\"garde\":true}}\n```\n";
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: path.clone(), text: cahier.into(), expected: None }, None, "", w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_business("Projets/Business/Stand/Stand.md", w, cx));
        shell.update(cx, |s, _| s.set_business_today("2026-12-20"));
        shell.update(cx, |s, cx| s.open_venture(cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.venture_tool()), Some("problems"));
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        let form_of = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
        let fill = |shell: &Entity<Shell>, op: &'static str, id: &str, values: &[&str], picks: &[usize], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_venture(op, id, w, cx));
            let form = form_of(shell, cx);
            form.update(cx, |f, cx| {
                for (i, v) in values.iter().enumerate() {
                    f.set_field(i, v, cx);
                }
                if let Kind::Venture { choices, .. } = &mut f.kind {
                    for (c, p) in choices.iter_mut().zip(picks) {
                        c.1.selected = *p;
                    }
                }
                f.reset_picks();
                f.submit(cx);
            });
            form
        };
        let error = |form: &Entity<forms::Form>, cx: &mut gpui::VisualTestContext| form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
        let data = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.venture_data().unwrap().1);
        let close = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.update_in(cx, |s, w, cx| s.close_form(w, cx));

        // Problème client relié à l’élément observé du cahier.
        let form = fill(&shell, "edit", "", &["", "Artisans", "Le soir", "Fatigue"], &[], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Renseigne « Frustration »."));
        let options = form.read_with(cx, |f, _| match &f.kind {
            Kind::Venture { choices, .. } => choices[0].1.options.clone(),
            _ => vec![],
        });
        assert_eq!(options, vec![(String::new(), "Sélectionner".into()), ("p1".into(), "Salon · Trois artisans intéressés".into())]);
        close(&shell, cx);
        fill(&shell, "edit", "", &["Trop de paperasse", "Artisans", "Le soir", "Fatigue"], &[1], cx);
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Fiche enregistrée"));
        let d = data(&shell, cx);
        assert_eq!((d["problems"][0]["title"].as_str(), d["problems"][0]["proof"].as_str()), (Some("Trop de paperasse"), Some("p1")));
        let text = std::fs::read_to_string(coffre.join(&path)).unwrap();
        assert!(text.contains("\"futur\":{\"garde\":true},\"venture\":{\"problems\":[{\"id\":"), "{text}");
        assert!(text.contains("\"hypotheses\":[{\"id\":\"h1\""), "le reste du cahier est gardé");

        // Opportunité : l’étape est obligatoire, puis le pipeline change d’étapes.
        shell.update(cx, |s, cx| s.set_venture_group("sales", cx));
        assert_eq!(shell.read_with(cx, |s, _| s.venture_tool()), Some("contacts"));
        shell.update(cx, |s, cx| s.set_venture_tool("deals", cx));
        let form = fill(&shell, "edit", "", &["Boulangerie", "1200,5", "2027-01-02", ""], &[0, 0, 0], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Renseigne « Étape »."));
        form.update(cx, |f, cx| {
            if let Kind::Venture { choices, .. } = &mut f.kind {
                choices[1].1.selected = 2;
            }
            f.reset_picks();
            f.submit(cx);
        });
        settle(cx);
        let d = data(&shell, cx);
        assert_eq!((d["deals"][0]["stage"].as_str(), d["deals"][0]["amount"].as_f64()), (Some("proposition"), Some(1200.5)));
        fill(&shell, "stages", "", &["Découverte\nSignature"], &[], cx);
        settle(cx);
        let d = data(&shell, cx);
        let stages = d["stages"].as_array().unwrap();
        assert_eq!((stages[0]["id"].as_str(), stages[1]["label"].as_str()), (Some("decouverte"), Some("Signature")));
        assert_eq!(stages[1]["id"], d["deals"][0]["stage"], "l’opportunité suit l’étape renommée à sa place");

        // Devis : dates dans l’ordre, lignes ajoutées et retirées.
        shell.update(cx, |s, cx| s.set_venture_tool("quotes", cx));
        let form = fill(&shell, "edit", "", &["Devis 1", "Mairie", "2026-12-10", "2026-12-01", "30 jours", "20"], &[0], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("La validité précède la création du devis."));
        form.update(cx, |f, cx| {
            f.set_field(3, "2027-01-10", cx);
            f.submit(cx);
        });
        settle(cx);
        let quote = data(&shell, cx)["quotes"][0]["id"].as_str().unwrap().to_owned();
        let form = fill(&shell, "line", &quote, &["Atelier", "0", "1"], &[], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Vérifie le libellé et le prix."));
        close(&shell, cx);
        fill(&shell, "line", &quote, &["Atelier", "2", "150,005"], &[], cx);
        settle(cx);
        fill(&shell, "line", &quote, &["Déplacement", "1", "45,5"], &[], cx);
        settle(cx);
        let d = data(&shell, cx);
        assert_eq!(asterelle_studios::venture::quote_markdown(&d["quotes"][0]).lines().nth(6), Some("- Atelier · 2 × 150,01\u{a0}€ · 300,02\u{a0}€"));
        let t = asterelle_studios::venture::totals(&d["quotes"][0]);
        assert_eq!((t.net, t.tax, t.total), (345.52, 69.1, 414.62));
        let line = d["quotes"][0]["lines"][1]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.remove_venture_line(&quote, &line, w, cx));
        settle(cx);
        assert_eq!(data(&shell, cx)["quotes"][0]["lines"].as_array().unwrap().len(), 1);

        // Accueil : les étapes se cochent.
        shell.update(cx, |s, cx| s.set_venture_tool("onboarding", cx));
        fill(&shell, "edit", "", &["Client A", "Léo", "Contrat\nAccès", "Drive", "Kbis"], &[], cx);
        settle(cx);
        let card = data(&shell, cx)["onboarding"][0]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.tick_venture(&card, 1, w, cx));
        settle(cx);
        assert_eq!(data(&shell, cx)["onboarding"][0]["done"], serde_json::json!(["Accès"]));

        // Maquette : chaque ouverture compte une vue ; une adresse ne s’inscrit qu’une fois.
        shell.update(cx, |s, cx| s.set_venture_group("test", cx));
        shell.update(cx, |s, cx| s.set_venture_tool("pages", cx));
        fill(&shell, "edit", "", &["Page", "Gagne une heure", "Je m’inscris", ""], &[], cx);
        settle(cx);
        let page = data(&shell, cx)["pages"][0]["id"].as_str().unwrap().to_owned();
        // La vue est comptée dès l’ouverture ; le formulaire part du cahier à jour.
        shell.update_in(cx, |s, w, cx| s.ask_venture("landing", &page, w, cx));
        settle(cx);
        assert_eq!(notice(&shell, cx), None, "pas de bulle vide");
        assert_eq!(data(&shell, cx)["pages"][0]["views"].as_i64(), Some(1));
        form_of(&shell, cx).update(cx, |f, cx| {
            f.set_field(0, " Lea@Mail.fr ", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Demande enregistrée."));
        shell.update_in(cx, |s, w, cx| s.ask_venture("landing", &page, w, cx));
        settle(cx);
        let form = form_of(&shell, cx);
        form.update(cx, |f, cx| {
            f.set_field(0, "lea@mail.fr", cx);
            f.submit(cx);
        });
        assert_eq!(error(&form, cx).as_deref(), Some("Cette adresse a déjà laissé une demande."));
        close(&shell, cx);
        let d = data(&shell, cx);
        assert_eq!((d["pages"][0]["views"].as_i64(), d["pages"][0]["signups"][0]["contact"].as_str()), (Some(2), Some("lea@mail.fr")));

        // Fiche retirée ; un cahier changé entre-temps n’est pas écrasé.
        shell.update(cx, |s, cx| s.set_venture_tool("problems", cx));
        let problem = data(&shell, cx)["problems"][0]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.ask_venture("edit", &problem, w, cx));
        let form = form_of(&shell, cx);
        let rev = shell.read_with(cx, |s, _| s.revs.get(s.note_at(&path).unwrap().0).cloned());
        let outside = std::fs::read_to_string(coffre.join(&path)).unwrap().replace("Les artisans paieraient", "Les artisans paieront");
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: path.clone(), text: outside, expected: rev }, None, "", w, cx));
        settle(cx);
        let submit = form.read_with(cx, |f, cx| f.build_venture(true, cx)).unwrap();
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(submit, w, cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some(activite::CHANGED));
        assert_eq!(data(&shell, cx)["problems"].as_array().unwrap().len(), 1);
        shell.update_in(cx, |s, w, cx| s.ask_venture("edit", &problem, w, cx));
        let submit = form_of(&shell, cx).read_with(cx, |f, cx| f.build_venture(true, cx)).unwrap();
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(submit, w, cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Fiche retirée"));
        assert!(data(&shell, cx)["problems"].as_array().unwrap().is_empty());
    }

    #[gpui::test]
    fn bank_and_administration_keep_reserves_statements_and_sheets_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use forms::{Kind, Submit};
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Stand".into(), template: Template::Business }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_budget("Projets/Business/Stand/Stand.md", w, cx));
        settle(cx);
        // Budget avec des mouvements réglés, comme la 0.8.2 les écrit.
        let budget = "# Budget\n\n```asterelle-budget\n{\"version\":1,\"currency\":\"EUR\",\"opening\":null,\"envelopes\":[],\"entries\":[{\"id\":\"e1\",\"title\":\"Marché\",\"on\":\"2026-12-10\",\"kind\":\"expense\",\"category\":\"Courses\",\"amount\":4000,\"state\":\"settled\",\"series\":\"\",\"due\":\"\"},{\"id\":\"e2\",\"title\":\"Club\",\"on\":\"2026-12-10\",\"kind\":\"expense\",\"category\":\"Loisirs\",\"amount\":550,\"state\":\"settled\",\"series\":\"\",\"due\":\"\"}],\"recurring\":[]}\n```\n";
        let path = "Projets/Business/Stand/Budget.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: path.clone(), text: budget.into(), expected: None }, None, "", w, cx));
        settle(cx);
        shell.update(cx, |s, cx| s.open_finance(cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.finance_tab()), Some("reserve"));
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        let form_of = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
        let fill = |shell: &Entity<Shell>, op: &'static str, id: &str, values: &[&str], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_finance(op, id, w, cx));
            let form = form_of(shell, cx);
            form.update(cx, |f, cx| {
                for (i, v) in values.iter().enumerate() {
                    f.set_field(i, v, cx);
                }
                f.submit(cx);
            });
            form
        };
        let error = |form: &Entity<forms::Form>, cx: &mut gpui::VisualTestContext| form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
        let data = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.finance_data().unwrap().1);
        // Réserve : la réserve déjà faite ne dépasse pas le montant.
        let form = fill(&shell, "edit", "", &["Assurance", "1200", "1300", "2026-12", "2027-06"], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Vérifie le montant et la réserve déjà disponible."));
        form.update(cx, |f, cx| {
            f.set_field(2, "200", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Budget enregistré."));
        let d = data(&shell, cx);
        assert_eq!((d["reserve"][0]["amount"].as_i64(), d["reserve"][0]["saved"].as_i64()), (Some(120000), Some(20000)));
        // Relevé collé : contrôle, aperçu, puis import ; un second import ne garde que les doublons.
        shell.update(cx, |s, cx| s.set_finance_tab("bank", cx));
        let csv = "Date;Libellé;Montant\n10/12/2026;CB Marché;-45,50\n2026-12-11;Virement;120\n";
        shell.update_in(cx, |s, w, cx| s.import_finance_text(csv.into(), w, cx));
        form_of(&shell, cx).update(cx, |f, cx| f.submit(cx));
        settle(cx);
        let preview = form_of(&shell, cx);
        preview.read_with(cx, |f, _| match &f.kind {
            Kind::Finance { op, confirm, notes, staged, .. } => {
                assert_eq!((*op, *confirm, staged.len()), ("confirm", "Valider l’import", 2));
                assert_eq!(notes[0], "2 transactions nouvelles · 0 doublons");
            }
            _ => panic!("aperçu attendu"),
        });
        preview.update(cx, |f, cx| f.submit(cx));
        settle(cx);
        assert_eq!(data(&shell, cx)["bank"].as_array().unwrap().len(), 2);
        shell.update_in(cx, |s, w, cx| s.import_finance_text(csv.into(), w, cx));
        form_of(&shell, cx).update(cx, |f, cx| f.submit(cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("0 transactions nouvelles · 2 doublons"));
        // Rapprochement : les mouvements cochés doivent expliquer le montant exact.
        let card = data(&shell, cx)["bank"].as_array().unwrap().iter().find(|b| b["amount"] == -4550).unwrap()["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.ask_finance("match", &card, w, cx));
        let form = form_of(&shell, cx);
        form.update(cx, |f, cx| {
            if let Kind::Finance { toggles, .. } = &mut f.kind {
                assert_eq!(toggles.len(), 2);
                toggles[0].2 = true;
            }
            f.submit(cx);
        });
        assert_eq!(error(&form, cx).as_deref(), Some("Les mouvements choisis doivent expliquer le montant exact."));
        form.update(cx, |f, cx| {
            if let Kind::Finance { toggles, .. } = &mut f.kind {
                toggles[1].2 = true;
            }
            f.submit(cx);
        });
        settle(cx);
        let tx = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| data(shell, cx)["bank"].as_array().unwrap().iter().find(|b| b["id"] == card.as_str()).unwrap().clone();
        assert_eq!(tx(&shell, cx)["links"], serde_json::json!(["e1", "e2"]));
        let linked = tx(&shell, cx);
        let book = shell.read_with(cx, |s, _| s.budget_book().unwrap().unwrap());
        assert_eq!(asterelle_studios::finance::reconciled(&linked, &book.entries).0, "Rapproché");
        // Répartition : le total des lignes suit le montant.
        let form = fill(&shell, "split", &card, &["Courses | | 40\nLoisirs | Club | 5"], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Le total des lignes doit correspondre au montant de la transaction."));
        form.update(cx, |f, cx| {
            f.set_field(0, "Courses | | 40\nLoisirs | Club | 5,50", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(tx(&shell, cx)["parts"][1]["project"], "Club");
        // Échéance administrative : champs requis, état choisi dans la liste.
        shell.update(cx, |s, cx| s.set_finance_tab("deadlines", cx));
        let form = fill(&shell, "edit", "", &["", "2027-01-15", "Nadia", "https://impots.gouv.fr"], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Renseigne « Formalité ou renouvellement »."));
        form.update(cx, |f, cx| {
            f.set_field(0, "Déclaration TVA", cx);
            f.submit(cx);
        });
        settle(cx);
        let deadline = data(&shell, cx)["deadlines"][0].clone();
        assert_eq!((deadline["status"].as_str(), deadline["source"].as_str()), (Some("todo"), Some("https://impots.gouv.fr")));
        // Dossier : pièces cochées une à une.
        shell.update(cx, |s, cx| s.set_finance_tab("cases", cx));
        fill(&shell, "edit", "", &["Dossier banque", "2027-01-02", "Léo", "RIB\nKbis", "Dossier.md"], cx);
        settle(cx);
        let case = data(&shell, cx)["cases"][0]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.toggle_finance_piece(&case, 1, w, cx));
        settle(cx);
        assert_eq!(data(&shell, cx)["cases"][0]["done"], serde_json::json!(["Kbis"]));
        // Retirer une fiche.
        shell.update_in(cx, |s, w, cx| s.ask_finance("edit", &case, w, cx));
        let form = form_of(&shell, cx);
        let removed = form.read_with(cx, |f, cx| f.build_finance(true, cx)).unwrap();
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.run_submit(removed, w, cx)
        });
        settle(cx);
        assert!(data(&shell, cx)["cases"].as_array().unwrap().is_empty());
        // Le fichier a changé entre-temps : rien n’est écrasé.
        shell.update(cx, |s, cx| s.set_finance_tab("profiles", cx));
        shell.update_in(cx, |s, w, cx| s.ask_finance("edit", "", w, cx));
        let form = form_of(&shell, cx);
        let current = shell.read_with(cx, |s, _| s.vault.notes().iter().find(|n| n.path == path).unwrap().text.clone());
        let rev = shell.read_with(cx, |s, _| {
            let i = s.vault.notes().iter().position(|n| n.path == path).unwrap();
            s.revs.get(i).cloned()
        });
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: path.clone(), text: current.replace("\"Marché\"", "\"Marché couvert\""), expected: rev }, None, "", w, cx));
        settle(cx);
        form.update(cx, |f, cx| {
            for (i, v) in ["Atelier Nuit", "1 rue des Étoiles", "contact@atelier.fr", "01 02", "SIRET 123"].iter().enumerate() {
                f.set_field(i, v, cx);
            }
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some(banque::CHANGED));
        assert!(data(&shell, cx)["profiles"].as_array().unwrap().is_empty());
        // Le budget modifié ailleurs garde la partie « Banque et administration ».
        shell.update(cx, |s, cx| s.close_finance(cx));
        shell.update(cx, |s, cx| s.set_budget_month("2026-12", cx));
        shell.update_in(cx, |s, w, cx| s.ask_budget("envelope", "", "", w, cx));
        form_of(&shell, cx).update(cx, |f, cx| {
            f.set_field(0, "Courses", cx);
            f.set_field(1, "300", cx);
            f.submit(cx);
        });
        settle(cx);
        let text = shell.read_with(cx, |s, _| s.vault.notes().iter().find(|n| n.path == path).unwrap().text.clone());
        assert!(text.contains("\"envelopes\":[{\"month\":\"2026-12\""), "{text}");
        assert!(text.contains("\"finance\":{\"reserve\":[{"), "{text}");
        assert_eq!(data(&shell, cx)["bank"].as_array().unwrap().len(), 2);
    }

    #[gpui::test]
    fn layout_studio_edits_boards_elements_keys_and_contents_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_studios::{layout, projects::Template};
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Affiche".into(), template: Template::Art }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_layout("Projets/Dessin/Affiche/Affiche.md", w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.layout_book()), Some(Ok(layout::Book::default())));
        let error = |form: &Entity<forms::Form>, cx: &mut gpui::VisualTestContext| form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
        let fill = |shell: &Entity<Shell>, op: &'static str, target: &str, values: &[(usize, &str)], picks: &[(usize, usize)], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_layout(op, target, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            form.update(cx, |f, cx| {
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                if let forms::Kind::Layout { choices, .. } = &mut f.kind {
                    for (i, p) in picks {
                        choices[*i].1.selected = *p;
                    }
                }
                f.reset_picks();
                f.submit(cx);
            });
            form
        };
        // Le dernier plan ne peut pas être retiré.
        shell.update_in(cx, |s, w, cx| s.ask_layout("board-current", "", w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        let refused = form.read_with(cx, |f, cx| f.build_layout(true, cx).err());
        assert_eq!(refused.as_deref(), Some("Un document doit garder au moins un plan de travail."));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        // Nouveau plan recto verso, puis un élément texte sans nom refusé.
        fill(&shell, "board", "", &[(0, "Recto"), (1, "600"), (2, "800")], &[(0, 1)], cx);
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.layout_book().unwrap().unwrap());
        assert_eq!(book.boards.len(), 2);
        assert_eq!((book.boards[1].name.as_str(), book.boards[1].mode.as_str(), book.boards[1].width), ("Recto", "spread", 600.));
        let form = fill(&shell, "object", "", &[(7, "Bonjour le monde")], &[(0, 3)], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Renseigne le nom de l’élément."));
        form.update(cx, |f, cx| {
            f.set_field(0, "Titre", cx);
            f.set_field(1, "40", cx);
            f.set_field(2, "60", cx);
            f.submit(cx);
        });
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.layout_book().unwrap().unwrap());
        let el = book.boards[1].elements[0].clone();
        assert_eq!((el.name.as_str(), el.kind.as_str(), el.text.as_str(), el.x, el.y), ("Titre", "text", "Bonjour le monde", 40., 60.));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.layout.as_ref().unwrap().object.clone()), el.id, "l’élément créé est choisi");
        // Glisser l’élément de 100 px vers la droite, aimanté sur rien.
        let (from, to) = shell.read_with(cx, |s, _| (s.layout_screen_point(60., 80.).unwrap(), s.layout_screen_point(160., 80.).unwrap()));
        shell.update(cx, |s, cx| s.layout_down(from, cx));
        shell.update(cx, |s, cx| s.layout_move(to, cx));
        shell.update_in(cx, |s, w, cx| s.layout_up(w, cx));
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.layout_book().unwrap().unwrap());
        assert_eq!((book.boards[1].elements[0].x, book.boards[1].elements[0].y), (140., 60.));
        // Image clé, puis une durée trop courte refusée.
        fill(&shell, "key", "", &[(0, "2"), (1, "300"), (3, "50")], &[(0, 3)], cx);
        settle(cx);
        let key = shell.read_with(cx, |s, _| s.layout_book().unwrap().unwrap().boards[1].elements[0].keys[0].clone());
        assert_eq!((key.time, key.x, key.opacity, key.ease), (2., 300., 0.5, [0.42, 0., 1., 1.]));
        let form = fill(&shell, "duration", "", &[(0, "1")], &[], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("La durée doit garder les marqueurs et les images clés."));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        // Sommaire en tête, une image liée, puis les contrôles.
        shell.update_in(cx, |s, w, cx| s.layout_contents(w, cx));
        settle(cx);
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 6, image::Rgb([200, 120, 90])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        shell.update_in(cx, |s, w, cx| s.link_layout_image("Logo.png", png.get_ref(), w, cx));
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.layout_book().unwrap().unwrap());
        assert_eq!(book.boards[0].content, "contents");
        assert_eq!(book.boards[0].name, "Sommaire");
        assert_eq!(book.assets[0].name, "Logo");
        assert!(book.boards[0].elements.iter().any(|e| e.kind == "image" && e.asset == book.assets[0].id));
        let checks = layout::checks(&book, &asterelle_studios::layout_pdf::flow(&book));
        assert_eq!(checks.len(), 3);
        assert!(asterelle_studios::layout_pdf::printable(&book).unwrap().starts_with(b"%PDF-1.7"));
        for tab in ["identity", "motion", "print"] {
            shell.update(cx, |s, cx| s.set_layout_tab(tab, cx));
            settle(cx);
        }
        let text = std::fs::read_to_string(coffre.join("Projets/Dessin/Affiche/Mise en page.md")).unwrap();
        assert!(text.starts_with("# Mise en page\n\n```asterelle-design\n{\"version\":1,"), "{text}");
        // Un document changé ailleurs bloque le formulaire ouvert.
        shell.update_in(cx, |s, w, cx| s.ask_layout("marker", "", w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        let other = layout::write(&text, &layout::Book::default());
        shell.update_in(cx, |s, w, cx| {
            let path = "Projets/Dessin/Affiche/Mise en page.md".to_owned();
            let expected = s.vault.notes().iter().position(|n| n.path == path).and_then(|i| s.revs.get(i).cloned());
            s.apply_op(actions::Op::Write { path, text: other, expected }, None, "", w, cx);
        });
        settle(cx);
        form.update(cx, |f, cx| {
            f.set_field(0, "Début", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(mise_en_page::CHANGED));
    }
    #[gpui::test]
    fn stocks_track_items_places_and_moves_without_going_negative(cx: &mut TestAppContext) {
        use asterelle_studios::{inventory, projects::Template};
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Stand".into(), template: Template::Business }, w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_stocks("Projets/Business/Stand/Stand.md", w, cx));
        settle(cx);
        let book = || inventory::Book::default();
        assert_eq!(shell.read_with(cx, |s, _| s.stock_book()), Some(Ok(book())));
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        let error = |form: &Entity<forms::Form>, cx: &mut gpui::VisualTestContext| form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
        let fill = |shell: &Entity<Shell>, op: &'static str, item: Option<&str>, values: &[&str], picks: &[usize], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_stock(op, item, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            form.update(cx, |f, cx| {
                for (i, v) in values.iter().enumerate() {
                    f.set_field(i, v, cx);
                }
                if let forms::Kind::Stock { choices, .. } = &mut f.kind {
                    for (c, p) in choices.iter_mut().zip(picks) {
                        c.1.selected = *p;
                    }
                }
                f.reset_picks();
                f.submit(cx);
            });
            form
        };
        // Un minimum non entier reste dans le formulaire.
        let form = fill(&shell, "item", None, &["Cire de soja", "CS-500", "kg", "2,5"], &[], cx);
        assert_eq!(error(&form, cx).as_deref(), Some(inventory::QUANTITY));
        form.update(cx, |f, cx| {
            f.set_field(3, "20", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Stock enregistré."));
        fill(&shell, "place", None, &["Stand du marché"], &[], cx);
        settle(cx);
        let b = shell.read_with(cx, |s, _| s.stock_book().unwrap().unwrap());
        let (cire, stand) = (b.items[0].id.clone(), b.places[1].id.clone());
        // Entrée de 40 kg en réserve, puis transfert de 25 vers le stand.
        fill(&shell, "move", Some(&cire), &["40", "2026-12-01", "Livraison"], &[0, 0, 0], cx);
        settle(cx);
        fill(&shell, "move", Some(&cire), &["25", "2026-12-02", "Préparation"], &[2, 0, 1], cx);
        settle(cx);
        // Une sortie plus grande que le stock du stand est refusée.
        let form = fill(&shell, "move", Some(&cire), &["30", "2026-12-03", "Fabrication"], &[1, 1, 0], cx);
        assert_eq!(error(&form, cx).as_deref(), Some("Cette sortie dépasse le stock disponible à l’emplacement de départ."));
        form.update(cx, |f, cx| {
            f.set_field(0, "7", cx);
            f.submit(cx);
        });
        settle(cx);
        let b = shell.read_with(cx, |s, _| s.stock_book().unwrap().unwrap());
        let levels = inventory::levels(&b).unwrap();
        assert_eq!(inventory::stock(&levels, &cire, Some(&stand)), (18, 33));
        assert_eq!(b.moves.iter().map(|m| m.label(&b)).collect::<Vec<_>>(), ["Entrée · Réserve", "Réserve → Stand du marché", "Sortie · Stand du marché"]);
        // Recherche et filtre par emplacement.
        shell.update(cx, |s, cx| s.set_stock_search("mèche", cx));
        assert!(shell.read_with(cx, |s, cx| s.stock_items(cx)).is_empty());
        shell.update(cx, |s, cx| {
            s.set_stock_search("cs-5", cx);
            s.set_stock_place(Some(stand.clone()), cx);
        });
        assert_eq!(shell.read_with(cx, |s, cx| s.stock_items(cx)), [cire]);
        settle(cx);
        // Une note illisible est signalée sans être écrasée.
        let path = coffre.join("Projets/Business/Stand/Stocks.md");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Stocks\n\n```asterelle-inventory\n{\"version\":1,"), "{text}");
        shell.update_in(cx, |s, w, cx| {
            let broken = text.replace("\"version\":1", "\"version\":9");
            let expected = s.vault.notes().iter().position(|n| n.path == "Projets/Business/Stand/Stocks.md").and_then(|i| s.revs.get(i).cloned());
            s.apply_op(actions::Op::Write { path: "Projets/Business/Stand/Stocks.md".into(), text: broken, expected }, None, "ok", w, cx);
        });
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.stock_book()), Some(Err(inventory::UNREADABLE.into())));
    }
    #[gpui::test]
    fn the_forecast_keeps_assumptions_scenarios_milestones_and_decisions(cx: &mut TestAppContext) {
        use asterelle_studios::{forecast, projects::Template};
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Stand".into(), template: Template::Business }, w, cx));
        settle(cx);
        let main = "Projets/Business/Stand/Stand.md";
        shell.update_in(cx, |s, w, cx| s.open_forecast(main, w, cx));
        settle(cx);
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        let fill = |shell: &Entity<Shell>, tab: &'static str, id: Option<&str>, values: &[&str], cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.ask_forecast(tab, id, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
            form.update(cx, |f, cx| {
                for (i, v) in values.iter().enumerate() {
                    f.set_field(i, v, cx);
                }
            });
            form
        };
        // Une hypothèse sans source est refusée dans le formulaire.
        let form = fill(&shell, "assumptions", None, &["Ventes", "2026-12-01", "", "1200", "900", "600"], cx);
        form.update(cx, |f, cx| f.submit(cx));
        assert_eq!(form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string())).as_deref(), Some("Renseigne la source ou le raisonnement."));
        form.update(cx, |f, cx| {
            f.set_field(2, "Étude du marché de Noël", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Prévisions enregistrées."));
        for (name, values) in [("Prix", ["12", "10", "9"]), ("Coût", ["3", "4", "5"]), ("Fixe", ["2000", "2500", "3000"]), ("Délai", ["30", "45", "70"])] {
            let form = fill(&shell, "assumptions", None, &[name, "2026-11-15", "Devis", values[0], values[1], values[2]], cx);
            form.update(cx, |f, cx| f.submit(cx));
            settle(cx);
        }
        let book = shell.read_with(cx, |s, _| s.forecast_book().unwrap().unwrap());
        assert_eq!(book.assumptions.len(), 5);
        // Relier les hypothèses : trois scénarios.
        shell.update_in(cx, |s, w, cx| s.ask_forecast("projection", None, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| f.submit(cx));
        assert_eq!(form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string())).as_deref(), Some("Choisis une hypothèse pour chaque paramètre."));
        form.update(cx, |f, cx| {
            if let forms::Kind::Forecast { choices, .. } = &mut f.kind {
                for (i, c) in choices.iter_mut().enumerate() {
                    c.selected = i + 1;
                }
            }
            f.reset_picks();
            f.submit(cx);
        });
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.forecast_book().unwrap().unwrap());
        let margins: Vec<f64> = forecast::scenarios(&book).iter().map(|o| o.margin).collect();
        assert_eq!(margins, [8800., 2900., -600.]);
        // Jalons : dépendance cochée, boucle refusée.
        fill(&shell, "tasks", None, &["Maquette", "2", "4", "9"], cx).update(cx, |f, cx| f.submit(cx));
        settle(cx);
        let form = fill(&shell, "tasks", None, &["Prototype", "3", "5", "10"], cx);
        form.update(cx, |f, cx| {
            if let forms::Kind::Forecast { toggles, .. } = &mut f.kind {
                toggles[0].2 = true;
            }
            f.submit(cx);
        });
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.forecast_book().unwrap().unwrap());
        let (end, rows) = forecast::schedule(&book.tasks, None).unwrap();
        assert_eq!((end, rows.iter().filter(|r| r.critical).count()), (10., 2));
        let first = book.tasks[0].id.clone();
        let form = fill(&shell, "tasks", Some(&first), &[], cx);
        form.update(cx, |f, cx| {
            if let forms::Kind::Forecast { toggles, .. } = &mut f.kind {
                toggles[0].2 = true;
            }
            f.submit(cx);
        });
        assert_eq!(
            form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string())).as_deref(),
            Some("Ces dépendances forment une boucle. Choisis des étapes antérieures.")
        );
        shell.update_in(cx, |s, w, cx| s.close_form_public(w, cx));
        // Décision : critères pondérés et note d’une option.
        fill(&shell, "criteria", None, &["Coût", "3"], cx).update(cx, |f, cx| f.submit(cx));
        settle(cx);
        fill(&shell, "options", None, &["Location", "8"], cx).update(cx, |f, cx| f.submit(cx));
        settle(cx);
        let book = shell.read_with(cx, |s, _| s.forecast_book().unwrap().unwrap());
        assert_eq!(forecast::ratings(&book)[0].1, Some(8.));
        // Le carnet est gardé dans Prévisions.md et n’apparaît pas parmi les notes du projet.
        let file = std::fs::read_to_string(std::fs::canonicalize(&coffre).unwrap().join("Projets/Business/Stand/Prévisions.md")).unwrap();
        assert!(file.starts_with("# Prévisions\n\n```asterelle-forecast\n{\"version\":1,"), "{file}");
        shell.update(cx, |s, cx| s.set_forecast_delay(Some(first.clone()), 3, cx));
        settle(cx);
    }
    #[gpui::test]
    fn the_versions_screen_keeps_compares_exports_and_restores_project_files(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        let folder = std::fs::canonicalize(&coffre).unwrap().join("Projets/Jeux/Phare");
        std::fs::create_dir_all(folder.join("scripts")).unwrap();
        std::fs::write(folder.join("scripts/saut.lua"), "local h = 7\n").unwrap();
        std::fs::write(folder.join("titre.png"), [1u8, 2, 3]).unwrap();
        shell.update_in(cx, |s, w, cx| s.open_versions("Projets/Jeux/Phare/Phare.md", w, cx));
        settle(cx);
        shell.read_with(cx, |s, _| {
            let st = s.projets.versions.as_ref().unwrap();
            assert!(st.versions.is_empty());
            assert_eq!(st.rows.as_ref().map(Vec::len), Some(0));
        });
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        // Un point de retour sans nom est refusé, puis une version publiée est gardée.
        shell.update_in(cx, |s, w, cx| s.ask_version(w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("formulaire ouvert"));
        form.update(cx, |f, cx| f.submit(cx));
        assert_eq!(form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string())).as_deref(), Some("Nomme la version de test ou la version publiée."));
        form.update(cx, |f, cx| {
            if let forms::Kind::Version { kind } = &mut f.kind {
                kind.selected = 1;
            }
            f.reset_picks();
            f.set_field(0, "Démo du jeudi", cx);
            f.submit(cx);
        });
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Point de retour enregistré."));
        let first = shell.read_with(cx, |s, _| {
            let st = s.projets.versions.as_ref().unwrap();
            assert_eq!(st.versions.len(), 1);
            assert_eq!((st.versions[0].name.as_str(), st.versions[0].kind.as_str()), ("Démo du jeudi", "published"));
            assert!(st.versions[0].files.contains_key("Projets/Jeux/Phare/scripts/saut.lua"));
            assert!(st.rows.as_ref().unwrap().iter().all(|r| r.state == "same"), "rien n’a changé depuis le point");
            st.versions[0].id.clone()
        });
        let store = std::fs::read_dir(dir.path().join("profils/Asterelle Rust Aperçu/Versions de projets")).unwrap().next().unwrap().unwrap().path();
        assert!(store.join("versions.json").is_file(), "versions gardées dans le profil, hors du coffre");
        assert!(!folder.join("versions.json").exists());
        // Le projet change : comparaison, textes côte à côte, vérification et archive.
        std::fs::write(folder.join("scripts/saut.lua"), "local h = 9\n").unwrap();
        std::fs::remove_file(folder.join("titre.png")).unwrap();
        shell.update_in(cx, |s, _, cx| s.load_versions(cx));
        settle(cx);
        let states = shell.read_with(cx, |s, _| {
            s.projets.versions.as_ref().unwrap().rows.as_ref().unwrap().iter().map(|r| (r.file.clone(), r.state)).collect::<Vec<_>>()
        });
        assert!(states.contains(&("Projets/Jeux/Phare/scripts/saut.lua".into(), "changed")));
        assert!(states.contains(&("Projets/Jeux/Phare/titre.png".into(), "missing")));
        shell.update_in(cx, |s, _, cx| s.show_version_diff("Projets/Jeux/Phare/scripts/saut.lua", cx));
        settle(cx);
        shell.read_with(cx, |s, _| match &s.projets.versions.as_ref().unwrap().report {
            Some(versions::Report::Diff { text: Some((a, b)), state, .. }) => assert_eq!((a.as_str(), b.as_str(), *state), ("local h = 7\n", "local h = 9\n", "changed")),
            _ => panic!("textes comparés attendus"),
        });
        shell.update_in(cx, |s, _, cx| s.verify_version(cx));
        settle(cx);
        shell.read_with(cx, |s, _| match &s.projets.versions.as_ref().unwrap().report {
            Some(versions::Report::Verified(n, problems)) => assert!(*n >= 3 && problems.is_empty()),
            _ => panic!("vérification attendue"),
        });
        let zip = dir.path().join("Projet Asterelle.zip");
        shell.update_in(cx, |s, _, cx| s.export_version_archive_to(zip.clone(), cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Archive du projet exportée."));
        assert_eq!(&std::fs::read(&zip).unwrap()[..2], b"PK");
        // Restauration des deux fichiers choisis, précédée d’un point « Avant de restaurer ».
        shell.update_in(cx, |s, w, cx| {
            s.toggle_restore_file("Projets/Jeux/Phare/scripts/saut.lua", cx);
            s.toggle_restore_file("Projets/Jeux/Phare/titre.png", cx);
            s.ask_restore(w, cx);
        });
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("confirmation ouverte"));
        assert!(matches!(form.read_with(cx, |f, _| f.kind.clone()), forms::Kind::VersionRestore { files } if files == ["scripts/saut.lua", "titre.png"]));
        form.update(cx, |f, cx| f.submit(cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("2 fichiers restaurés."));
        assert_eq!(std::fs::read_to_string(folder.join("scripts/saut.lua")).unwrap(), "local h = 7\n");
        assert_eq!(std::fs::read(folder.join("titre.png")).unwrap(), vec![1, 2, 3]);
        shell.read_with(cx, |s, _| {
            let st = s.projets.versions.as_ref().unwrap();
            assert_eq!(st.versions.len(), 2);
            assert_eq!(st.versions[0].name, "Avant de restaurer Démo du jeudi");
            assert_eq!(st.versions[1].id, first);
        });
    }

    #[gpui::test]
    fn the_release_book_prepares_the_kit_platforms_updates_and_steam(cx: &mut TestAppContext) {
        use asterelle_studios::game_assets as ga;
        use asterelle_studios::game_release as gr;
        use asterelle_studios::projects::Template;
        use carnets::Carnet;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-sortie")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        let folder = dir.path().join("Projets/Jeux/Phare");
        std::fs::write(folder.join("jeu.html"), "<p>jeu</p>").unwrap();
        std::fs::write(folder.join("titre.png"), b"x").unwrap();
        let assets = serde_json::json!({"version": 1, "scheme": "none", "items": [
            {"id": "img1", "title": "Écran titre", "type": "image", "stage": "approved", "path": "Projets/Jeux/Phare/titre.png", "author": "Mira", "rights": "CC BY 4.0"}
        ]});
        shell.update_in(cx, |s, w, cx| {
            let text = ga::write("# Ressources du jeu\n", &assets);
            s.apply_op(actions::Op::Write { path: "Projets/Jeux/Phare/Ressources du jeu.md".into(), text, expected: None }, None, "", w, cx)
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_carnet("Projets/Jeux/Phare/Phare.md", Carnet::Release, w, cx));
        settle(cx);
        let note = folder.join("Sortie du jeu.md");
        let book = || gr::read(&std::fs::read_to_string(&note).unwrap()).unwrap();
        let submit = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, values: &[(usize, &str)], pick: &[(usize, usize)]| -> Option<String> {
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
            form.update(cx, |f, cx| {
                if let forms::Kind::Carnet { choices, .. } = &mut f.kind {
                    for (i, n) in pick {
                        choices[*i].1.selected = *n;
                    }
                }
                f.reset_picks();
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };
        // Présentation : le titre du projet est proposé, la version jouable du dossier et
        // l’image renseignée dans Ressources du jeu sont dans les listes.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("kit", None, w, cx));
        let (title, builds, pictures) = shell.read_with(cx, |s, cx| match s.form.as_ref().map(|f| &f.read(cx).kind) {
            Some(forms::Kind::Carnet { values, choices, .. }) => (values[0].1.clone(), choices[0].1.options.len(), choices[1].1.options.clone()),
            _ => panic!("fiche de présentation"),
        });
        assert_eq!((title.as_str(), builds), ("Phare", 2));
        assert_eq!(pictures[1], ("img1".to_owned(), "Écran titre".to_owned()));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        shell.update_in(cx, |s, w, cx| s.edit_carnet("kit", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(3, "http://exemple.fr")], &[]).as_deref(), Some(gr::BAD_URL));
        shell.update_in(cx, |s, w, cx| s.edit_carnet("kit", None, w, cx));
        let fields = [(1, "Un phare à rallumer."), (2, "1.0"), (5, "Espace pour sauter"), (6, "Première sortie"), (7, "Phare de nuit")];
        assert_eq!(submit(&shell, cx, &fields, &[(0, 1), (1, 1)]), None);
        let b = book();
        assert_eq!((b["kit"]["title"].as_str(), b["kit"]["build"].as_str(), b["kit"]["thumbnail"].as_str()), (Some("Phare"), Some("Projets/Jeux/Phare/jeu.html"), Some("img1")));
        let ready: Vec<bool> = gr::checklist(&b["kit"], &["img1".to_owned()]).iter().map(|(r, _)| *r).collect();
        assert_eq!(ready, vec![true, true, true, false, true]);
        // Plateforme incomplète refusée, puis enregistrée.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("platforms", None, w, cx));
        assert_eq!(submit(&shell, cx, &[], &[]).as_deref(), Some("Indique la plateforme."));
        shell.update_in(cx, |s, w, cx| s.edit_carnet("platforms", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "PC"), (1, "Clavier"), (2, "1920 × 1080"), (3, "itch.io")], &[(0, 1)]), None);
        // Mise à jour : date impossible refusée ; l’annonce reprend le titre et les changements.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("updates", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "1.1"), (1, "2026-02-30"), (2, "Correctifs")], &[]).as_deref(), Some("Choisis une date de livraison valide."));
        shell.update_in(cx, |s, w, cx| s.edit_carnet("updates", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "1.1"), (1, "2026-03-02"), (2, "Correctifs")], &[]), None);
        shell.update_in(cx, |s, w, cx| s.edit_carnet("access", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "Lire les dialogues"), (1, "Activer les sous-titres")], &[(0, 1)]), None);
        let b = book();
        assert_eq!((b["platforms"][0]["state"].as_str(), b["access"][0]["area"].as_str()), (Some("yes"), Some("subtitles")));
        let id = b["updates"][0]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, _, cx| {
            s.set_carnet_tab(3, cx);
            s.set_release_report(&format!("announce:{id}"), cx);
        });
        settle(cx);
        let text = shell.read_with(cx, |s, cx| s.projets.carnet.as_ref().unwrap().sim[0].read(cx).text().to_owned());
        assert_eq!(text, "**Phare · 1.1**\n\nCorrectifs");
        // Steam, variante de miniature, contrôles affichés.
        shell.update_in(cx, |s, _, cx| {
            s.toggle_steam_step("app", cx);
            s.toggle_steam_step("store", cx);
            s.toggle_steam_step("app", cx);
        });
        assert_eq!(shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().steam.clone()), vec!["store".to_owned()]);
        shell.update_in(cx, |s, w, cx| s.choose_release_mode("side", w, cx));
        settle(cx);
        assert_eq!(book()["kit"]["mode"], "side");
        for (tab, report) in [(0, "audit"), (0, "files"), (1, ""), (2, ""), (4, "")] {
            shell.update_in(cx, |s, _, cx| {
                s.set_carnet_tab(tab, cx);
                if !report.is_empty() {
                    s.set_release_report(report, cx);
                }
            });
            settle(cx);
        }
        // Kit de sortie ZIP : refusé sans icône, puis avec une image illisible, puis exporté.
        let zip = dir.path().join("..").join(format!("kit-{}.zip", std::process::id()));
        let notice = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        shell.update_in(cx, |s, _, cx| s.set_carnet_tab(0, cx));
        shell.update_in(cx, |s, _, cx| s.export_release_kit_to(zip.clone(), cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some(asterelle_studios::release_kit::NO_PICTURE));
        shell.update_in(cx, |s, w, cx| s.edit_carnet("kit", None, w, cx));
        assert_eq!(submit(&shell, cx, &[], &[(2, 1)]), None);
        assert_eq!(book()["kit"]["icon"], "img1");
        shell.update_in(cx, |s, _, cx| s.export_release_kit_to(zip.clone(), cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("L’image choisie n’a pas pu être lue."));
        assert!(!zip.exists());
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(40, 30, image::Rgb([20, 60, 120])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        std::fs::write(folder.join("titre.png"), png.into_inner()).unwrap();
        shell.update_in(cx, |s, _, cx| s.export_release_kit_to(zip.clone(), cx));
        settle(cx);
        assert_eq!(notice(&shell, cx).as_deref(), Some("Kit de sortie exporté."));
        let data = std::fs::read(&zip).unwrap();
        std::fs::remove_file(&zip).unwrap();
        let has = |name: &str| data.windows(name.len()).any(|w| w == name.as_bytes());
        for name in ["Présentation.md", "Miniature.png", "Icône.png", "Crédits.md", "Note de version.md", "Version jouable/jeu.html"] {
            assert!(has(name), "{name} dans le kit");
        }
        assert!(has("Mira") && has("<p>jeu</p>"), "crédits et version jouable copiés");
    }
    #[gpui::test]
    fn the_game_guide_composes_from_project_notes_and_saves(cx: &mut TestAppContext) {
        use asterelle_studios::game_guide as gg;
        use asterelle_studios::projects::Template;
        use carnets::Carnet;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-guide")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        let idea = "Projets/Jeux/Phare/Idées.md";
        shell.update_in(cx, |s, w, cx| {
            s.apply_op(actions::Op::Write { path: idea.into(), text: "---\ntags: jeu\n---\n# Idées\n\nUn phare guide les bateaux.\n".into(), expected: None }, None, "", w, cx)
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.open_carnet("Projets/Jeux/Phare/Phare.md", Carnet::Guide, w, cx));
        settle(cx);
        assert_eq!(shell.read_with(cx, |s, cx| s.guide_draft(cx)), gg::starter("Phare"));
        // Les notes d’outils et le guide lui-même ne sont jamais proposés.
        let notes: Vec<String> = shell.read_with(cx, |s, _| {
            let p = asterelle_studios::projects::Project::from_path("Projets/Jeux/Phare/Phare.md").unwrap();
            s.guide_notes(&p).into_iter().map(|n| n.0).collect()
        });
        let at = notes.iter().position(|p| p == idea).expect("note proposée");
        assert!(notes.iter().all(|p| !p.ends_with("Guide du jeu.md")));
        shell.update_in(cx, |s, w, cx| s.edit_carnet("compose", None, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
        form.update(cx, |f, cx| {
            if let forms::Kind::Carnet { choices, .. } = &mut f.kind {
                choices[at].1.selected = 1;
            }
            f.reset_picks();
            f.set_field(0, "Un jeu calme.", cx);
            f.set_field(3, "Flèches", cx);
            f.submit(cx);
        });
        settle(cx);
        let draft = shell.read_with(cx, |s, cx| s.guide_draft(cx));
        assert_eq!(draft, "# Guide de Phare\n\nUn jeu calme.\n\n## Commandes\n\nFlèches\n\n## Idées\n\nUn phare guide les bateaux.\n");
        shell.update_in(cx, |s, w, cx| s.save_guide(w, cx));
        settle(cx);
        let note = dir.path().join("Projets/Jeux/Phare/Guide du jeu.md");
        assert_eq!(std::fs::read_to_string(&note).unwrap(), draft);
        // La composition garde les rubriques et l’ordre choisi.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("compose", None, w, cx));
        let kept = shell.read_with(cx, |s, cx| match s.form.as_ref().map(|f| &f.read(cx).kind) {
            Some(forms::Kind::Carnet { values, choices, .. }) => (values[0].1.clone(), choices[at].1.selected),
            _ => (String::new(), 0),
        });
        assert_eq!(kept, ("Un jeu calme.".to_owned(), 1));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        // Brouillon vide refusé.
        shell.update_in(cx, |s, _, cx| {
            let e = s.projets.carnet.as_ref().unwrap().sim[0].clone();
            e.update(cx, |e, cx| e.set_text("  ", cx));
        });
        shell.update_in(cx, |s, w, cx| s.save_guide(w, cx));
        let notice = shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        assert_eq!(notice.as_deref(), Some(gg::EMPTY));
        assert_eq!(std::fs::read_to_string(&note).unwrap(), draft);
        // Note changée ailleurs : le brouillon reste affiché et n’écrase rien.
        shell.update_in(cx, |s, w, cx| {
            let path = "Projets/Jeux/Phare/Guide du jeu.md";
            let expected = s.note_at(path).map(|id| s.revs.get(id.0).cloned().unwrap_or_default());
            s.apply_op(actions::Op::Write { path: path.into(), text: "# Autre\n".into(), expected }, None, "", w, cx)
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| {
            let e = s.projets.carnet.as_ref().unwrap().sim[0].clone();
            e.update(cx, |e, cx| e.set_text("# Mon brouillon\n", cx));
            s.save_guide(w, cx);
        });
        settle(cx);
        let notice = shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string()));
        assert_eq!(notice.as_deref(), Some("Le guide a changé sur le disque. Ton brouillon est toujours affiché."));
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "# Autre\n");
        assert_eq!(shell.read_with(cx, |s, cx| s.guide_draft(cx)), "# Mon brouillon\n");
    }
    #[gpui::test]
    fn the_screens_book_previews_plays_and_translates_screens(cx: &mut TestAppContext) {
        use asterelle_studios::game_screens as gsc;
        use asterelle_studios::projects::Template;
        use carnets::Carnet;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-ecrans")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Phare".into(), template: Template::Game }, w, cx));
        settle(cx);
        let note = dir.path().join("Projets/Jeux/Phare/Interfaces du jeu.md");
        shell.update_in(cx, |s, w, cx| s.open_carnet("Projets/Jeux/Phare/Phare.md", Carnet::Screens, w, cx));
        settle(cx);
        let book = || gsc::read(&std::fs::read_to_string(&note).unwrap()).unwrap();
        let submit = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, values: &[(usize, &str)], pick: &[(usize, usize)]| -> Option<String> {
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
            form.update(cx, |f, cx| {
                if let forms::Kind::Carnet { choices, .. } = &mut f.kind {
                    for (i, n) in pick {
                        choices[*i].1.selected = *n;
                    }
                }
                f.reset_picks();
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };
        // Nouvel écran : nom déjà pris, puis « Inventaire », qui devient l’écran ouvert.
        shell.update_in(cx, |s, w, cx| s.edit_screens("screens", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "Écran titre")], &[]).as_deref(), Some("Ce nom est déjà utilisé."));
        shell.update_in(cx, |s, w, cx| s.edit_screens("screens", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "Inventaire")], &[]), None);
        let b = book();
        let inv = b["screens"][4]["id"].as_str().unwrap().to_owned();
        assert_eq!((b["screens"].as_array().unwrap().len(), b["screens"][4]["title"].as_str()), (5, Some("Inventaire")));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().screen.clone()), inv);
        // Contrôle sans texte refusé ; « Fermer » trop petit, en haut à droite, vise l’écran titre.
        shell.update_in(cx, |s, w, cx| s.edit_screens("controls", None, w, cx));
        assert_eq!(submit(&shell, cx, &[], &[]).as_deref(), Some("Donne un texte au contrôle."));
        shell.update_in(cx, |s, w, cx| s.edit_screens("controls", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "Fermer"), (3, "30"), (4, "30")], &[(1, 2), (2, 1)]), None);
        let b = book();
        let close = &b["screens"][4]["controls"][0];
        assert_eq!((close["anchor"].as_str(), close["target"].as_str(), close["width"].as_f64()), (Some("tr"), Some("title"), Some(30.)));
        let found = gsc::issues(&b["screens"][4], &gsc::DEVICES[1], "fr", gsc::estimate);
        assert!(found.iter().any(|(_, label, kind)| label == "Fermer" && *kind == "small"), "{found:?}");
        // Traductions : anglais livré, titre traduit.
        shell.update_in(cx, |s, w, cx| s.edit_screens("matrix", None, w, cx));
        assert_eq!(submit(&shell, cx, &[(0, "My game")], &[(0, 1)]), None);
        let b = book();
        assert_eq!(b["translations"], serde_json::json!(["en"]));
        assert_eq!(b["screens"][0]["controls"][0]["translation"]["en"], "My game");
        assert_eq!(gsc::shown(&b["screens"][0]["controls"][0], "en"), "My game");
        // Essai : « Fermer » ramène à l’écran titre, « Options » ouvre les options.
        shell.update_in(cx, |s, _, cx| s.toggle_screen_play(false, cx));
        let close_id = close["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.press_preview(&close_id, w, cx));
        shell.update_in(cx, |s, w, cx| s.press_preview("settings", w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().screen.clone()), "options");
        // Hors essai, un clic ouvre la fiche du contrôle.
        shell.update_in(cx, |s, _, cx| s.toggle_screen_play(false, cx));
        shell.update_in(cx, |s, w, cx| s.press_preview("back", w, cx));
        let title = shell.read_with(cx, |s, cx| match s.form.as_ref().map(|f| &f.read(cx).kind) {
            Some(forms::Kind::Carnet { title, .. }) => Some(title.clone()),
            _ => None,
        });
        assert_eq!(title.as_deref(), Some("Modifier le contrôle"));
        settle(cx);
    }
    #[gpui::test]
    fn the_story_book_links_scenes_plays_choices_and_checks_the_timeline(cx: &mut TestAppContext) {
        use asterelle_studios::game_story as gs;
        use asterelle_studios::projects::Template;
        use carnets::Carnet;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-recit")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Brume".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux/Brume/Brume.md";
        let note = dir.path().join("Projets/Jeux/Brume/Récit du jeu.md");
        shell.update_in(cx, |s, w, cx| s.open_carnet(fiche, Carnet::Story, w, cx));
        settle(cx);
        let book = || gs::read(&std::fs::read_to_string(&note).unwrap()).unwrap();
        // Indice sans scène : refusé avant d’ouvrir la fiche.
        shell.update_in(cx, |s, w, cx| s.edit_story("clues", None, None, w, cx));
        let refused = shell.read_with(cx, |s, _| (s.form.is_none(), s.notice.as_ref().map(|n| n.text.to_string())));
        assert_eq!(refused, (true, Some("Ajoute au moins une scène dans Dialogues.".to_owned())));
        type Values<'a> = &'a [(usize, &'a str)];
        let fill = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, kind: &'static str, scene: Option<String>, values: Values, pick: &[(usize, usize)]| -> Option<String> {
            shell.update_in(cx, |s, w, cx| s.edit_story(kind, scene.as_deref(), None, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
            form.update(cx, |f, cx| {
                if let forms::Kind::Carnet { choices, .. } = &mut f.kind {
                    for (i, n) in pick {
                        choices[*i].1.selected = *n;
                    }
                }
                f.reset_picks();
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };
        assert_eq!(fill(&shell, cx, "characters", None, &[(0, "Mira"), (1, "Gardienne du phare"), (3, "Voix basse, lente")], &[]), None);
        // Scène : titre, chapitre, réplique, contexte, pause ; personnage (1 = Mira), fin.
        assert_eq!(fill(&shell, cx, "scenes", None, &[(0, "Le quai"), (2, "")], &[]).as_deref(), Some("Renseigne la réplique."));
        assert_eq!(fill(&shell, cx, "scenes", None, &[(0, "Le quai"), (2, "Le phare s’éteint. Tu prends la lanterne ?")], &[(0, 1)]), None);
        assert_eq!(fill(&shell, cx, "scenes", None, &[(0, "Le phare"), (1, "2"), (2, "La lumière revient sur la baie.")], &[(1, 1)]), None);
        let b = book();
        let (quai, phare) = (b["scenes"][0]["id"].as_str().unwrap().to_owned(), b["scenes"][1]["id"].as_str().unwrap().to_owned());
        assert_eq!(b["start"], quai.as_str(), "la première scène ouvre le récit");
        assert_eq!(b["scenes"][0]["speaker"], b["characters"][0]["id"]);
        assert_eq!((b["scenes"][1]["ending"].clone(), b["scenes"][1]["chapter"].clone()), (serde_json::json!(true), serde_json::json!(2)));
        assert_eq!(gs::branches(&b).blocked.len(), 1, "le quai ne mène encore nulle part");
        // Choix : texte, objet requis, objet obtenu, objectif ; scène suivante (1 = Le phare).
        assert_eq!(
            fill(&shell, cx, "choices", Some(quai.clone()), &[(0, "Monter au phare"), (2, "Lanterne"), (3, "Rallumer le phare")], &[(0, 1)]),
            None
        );
        let b = book();
        let choice = &b["scenes"][0]["choices"][0];
        assert_eq!((choice["target"].as_str(), choice.get("_scene")), (Some(phare.as_str()), None));
        let check = gs::branches(&b);
        assert!(check.unreachable.is_empty() && check.blocked.is_empty() && check.broken.is_empty());
        // Essai : le choix mène au phare, donne la lanterne et l’objectif.
        let cid = choice["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| {
            s.set_carnet_tab(1, cx);
            s.story_pick(&cid, cx);
            let _ = w;
        });
        settle(cx);
        let play = shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().play.clone());
        assert_eq!(play.scene, phare);
        assert_eq!((play.items[0].1.as_str(), play.objectives.clone(), play.route.clone()), ("Lanterne", vec!["Rallumer le phare".to_owned()], vec!["Monter au phare".to_owned()]));
        shell.update_in(cx, |s, _, cx| s.story_reset(cx));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.carnet.as_ref().unwrap().play.clone()), gs::Play::default());
        // Chronologie : un préalable placé plus tard est signalé.
        assert_eq!(fill(&shell, cx, "events", None, &[(0, "Panne"), (1, "2"), (2, "21")], &[]), None);
        assert_eq!(fill(&shell, cx, "events", None, &[(0, "Départ du bateau"), (1, "1"), (2, "8")], &[(1, 1)]), None);
        let b = book();
        let warnings: Vec<String> = gs::timeline_warnings(&b).into_iter().map(|(_, m)| m).collect();
        assert_eq!(warnings, vec!["Le préalable « Panne » arrive après l’événement.".to_owned()]);
        // Début du récit et export des répliques.
        shell.update_in(cx, |s, w, cx| s.set_story_start(&phare, w, cx));
        settle(cx);
        let b = book();
        assert_eq!(b["start"], phare.as_str());
        assert!(gs::csv(&b).contains("\"Mira\";\"Le phare s’éteint. Tu prends la lanterne ?\""));
        for tab in 0..gs::TABS.len() {
            shell.update_in(cx, |s, _, cx| s.set_carnet_tab(tab, cx));
            settle(cx);
        }
    }

    #[gpui::test]
    fn the_game_design_book_ranks_concepts_and_keeps_sheets_per_concept(cx: &mut TestAppContext) {
        use asterelle_studios::game_design as gd;
        use asterelle_studios::projects::Template;
        use carnets::Carnet;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-conception")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Île calme".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux/Île calme/Île calme.md";
        let note = dir.path().join("Projets/Jeux/Île calme/Conception du jeu.md");
        shell.update_in(cx, |s, w, cx| s.open_carnet(fiche, Carnet::Design, w, cx));
        settle(cx);
        assert!(!note.exists(), "aucune note tant que rien n’est enregistré");
        let book = || gd::read(&std::fs::read_to_string(&note).unwrap()).unwrap();
        let fill = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, values: &[(usize, &str)]| -> Option<String> {
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
            form.update(cx, |f, cx| {
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };

        // Une boucle sans concept est refusée.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("loop", None, w, cx));
        assert!(shell.read_with(cx, |s, _| s.form.is_none()), "pas de fiche sans concept");
        // Concept incomplet, puis deux concepts.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("concepts", None, w, cx));
        assert_eq!(fill(&shell, cx, &[(0, "Île calme")]).as_deref(), Some("Renseigne « Promesse du jeu »."));
        assert!(!note.exists());
        shell.update_in(cx, |s, w, cx| s.edit_carnet("concepts", None, w, cx));
        let long = [(0, "Île calme"), (1, "Explorer sans pression"), (2, "Tous"), (3, "Marche"), (4, "Petite équipe"), (5, "45"), (6, "Lua, Animation"), (7, "PC")];
        assert_eq!(fill(&shell, cx, &long), None);
        assert!(std::fs::read_to_string(&note).unwrap().starts_with("# Conception du jeu\n"));
        let first = book()["active"].as_str().unwrap().to_owned();
        assert!(!first.is_empty(), "le premier concept devient actif");
        shell.update_in(cx, |s, w, cx| s.edit_carnet("concepts", None, w, cx));
        assert_eq!(fill(&shell, cx, &[(0, "Écho"), (1, "Jouer au son"), (2, "Ados"), (3, "Écoute"), (4, "Audio"), (5, "12")]), None);
        // Ressources : le concept court passe devant.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("constraints", None, w, cx));
        assert_eq!(fill(&shell, cx, &[(0, "30"), (1, "lua"), (2, "pc")]), None);
        let ranked = gd::ranking(&book());
        assert_eq!(ranked.iter().map(|r| r.concept["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Écho", "Île calme"]);
        assert_eq!(gd::rank_line(&ranked[1]), "45 j · 15 jours au-delà du temps disponible · Compétences à trouver · Animation");

        // Boucle du concept actif, réordonnée ; un lien non HTTPS est refusé.
        for step in ["Explorer", "Ramasser"] {
            shell.update_in(cx, |s, w, cx| s.edit_carnet("loop", None, w, cx));
            assert_eq!(fill(&shell, cx, &[(0, step), (1, "Des souvenirs")]), None);
        }
        let last = gd::scoped(&book(), "loop")[1]["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.shift_design("loop", &last, true, w, cx));
        settle(cx);
        assert_eq!(gd::scoped(&book(), "loop").iter().map(|r| r["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Ramasser", "Explorer"]);
        shell.update_in(cx, |s, w, cx| s.edit_carnet("references", None, w, cx));
        assert_eq!(fill(&shell, cx, &[(0, "Proteus"), (1, "Ed Key"), (2, "http://exemple.fr"), (3, "Le calme")]).as_deref(), Some("Choisis un lien HTTPS valide."));
        // Hypothèse conclue sans résultat observé : refusée.
        shell.update_in(cx, |s, w, cx| s.edit_carnet("hypotheses", None, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, _| {
            if let forms::Kind::Carnet { choices, .. } = &mut f.kind {
                choices[0].1.selected = 2;
            }
            f.reset_picks();
        });
        assert_eq!(fill(&shell, cx, &[(0, "Le calme retient"), (1, "Parties longues"), (2, "Observer")]).as_deref(), Some("Ajoute le résultat observé avant de conclure."));

        // Le second concept a ses propres fiches.
        let second = gd::ranking(&book()).iter().find(|r| r.concept["id"] != first.as_str()).unwrap().concept["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.choose_concept(&second, w, cx));
        settle(cx);
        assert!(gd::scoped(&book(), "loop").is_empty());
        for tab in 0..gd::TABS.len() {
            shell.update_in(cx, |s, _, cx| s.set_carnet_tab(tab, cx));
            settle(cx);
        }
        assert_eq!(book()["loop"].as_array().unwrap().len(), 2, "rien n’est perdu en changeant de concept");
    }

    #[gpui::test]
    fn the_game_tests_book_keeps_reports_groups_scenarios_and_measures_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::game_tests::{self as gt, Sheet};
        use asterelle_studios::projects::Template;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-essais")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) =
            cx.add_window_view(|_, cx| Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx));
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Obby des lucioles".into(), template: Template::Roblox }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
        let note = dir.path().join("Projets/Jeux Roblox/Obby des lucioles/Essais du jeu.md");
        shell.update_in(cx, |s, w, cx| s.open_essais(fiche, w, cx));
        settle(cx);
        assert!(!note.exists(), "aucune note tant que rien n’est enregistré");
        let book = || gt::read(&std::fs::read_to_string(&note).unwrap(), &gt::now_iso()).unwrap();
        // Remplit le formulaire ouvert (index, texte), l’envoie et rend son erreur.
        let fill = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, values: &[(usize, &str)]| -> Option<String> {
            let form = shell.read_with(cx, |s, _| s.form.clone().expect("fiche ouverte"));
            form.update(cx, |f, cx| {
                for (i, v) in values {
                    f.set_field(*i, v, cx);
                }
                f.submit(cx);
            });
            settle(cx);
            let error = form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string()));
            if error.is_some() {
                shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
            }
            error
        };

        // Retour : un avis demande le moment et l’alias, comme la 0.8.2.
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Report), None, w, cx));
        let err = fill(&shell, cx, &[(1, "Tutoriel"), (5, "Le saut paraît trop court")]);
        assert_eq!(err.as_deref(), Some("Pour un avis, indique le moment ou la mécanique et un alias de testeur."));
        assert!(!note.exists());
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Report), None, w, cx));
        let err = fill(&shell, cx, &[(1, "Tutoriel"), (2, "Premier saut"), (3, "Lina"), (5, "Le saut paraît trop court"), (8, "saut, caméra, saut")]);
        assert_eq!(err, None);
        let b = book();
        assert_eq!(b["reports"].as_array().unwrap().len(), 1);
        assert_eq!(b["reports"][0]["type"], "feedback");
        assert_eq!(b["reports"][0]["tags"], serde_json::json!(["saut", "caméra"]));
        assert!(std::fs::read_to_string(&note).unwrap().starts_with("# Essais du jeu\n"));

        // Glossaire : un synonyme déjà pris est refusé.
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Term), None, w, cx));
        assert_eq!(fill(&shell, cx, &[(0, "Saut"), (1, "bond"), (2, "Passage d’une plateforme à l’autre")]), None);
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Term), None, w, cx));
        assert_eq!(
            fill(&shell, cx, &[(0, "Élan"), (1, "Bond"), (2, "Course avant le saut")]).as_deref(),
            Some("Un terme ou synonyme est déjà dans le glossaire.")
        );
        let themes = gt::feedback_themes(&book(), &book()["reports"].as_array().unwrap().iter().collect::<Vec<_>>());
        let titles: Vec<(&str, usize)> = themes.iter().map(|t| (t.title.as_str(), t.players)).collect();
        assert_eq!(titles, [("caméra", 1), ("Saut", 1)], "le mot du glossaire remplace la variante");

        // Groupe : code libre proposé ; une fois créé, sa version et son code ne changent plus.
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Group), None, w, cx));
        assert_eq!(fill(&shell, cx, &[(0, "Classe de 4e B"), (1, "Prototype 2")]), None);
        let group = book()["groups"][0].clone();
        let code = group["code"].as_str().unwrap().to_owned();
        assert!(code.len() == 8 && code.chars().all(|c| "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(c)), "{code}");
        let gid = group["id"].as_str().unwrap().to_owned();
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Group), Some(&gid), w, cx));
        assert_eq!(fill(&shell, cx, &[(1, "abcdef")]), None);
        let group = book()["groups"][0].clone();
        assert_eq!((group["code"].as_str(), group["version"].as_str(), group["used"].as_str()), (Some(code.as_str()), Some("Prototype 2"), Some("ABCDEF")));

        // Scénario Roblox : vérifications Studio et commandes rejouées en lignes lisibles.
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Scenario), None, w, cx));
        let err = fill(&shell, cx, &[(0, "Arrivée"), (1, "Obby"), (3, "Rejoindre l’arrivée"), (4, "Le score augmente"), (8, "Voler | Joueur 1 | 3")]);
        assert_eq!(err.as_deref(), Some("Écris chaque commande ainsi · Rejoindre | Joueur 1 | 3 | Décor/Arrivée."));
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Scenario), None, w, cx));
        let err = fill(
            &shell,
            cx,
            &[
                (0, "Arrivée"),
                (1, "Obby"),
                (3, "Partir du départ\nRejoindre l’arrivée"),
                (4, "Le score augmente"),
                (6, "Parcours_Asterelle/Arrivee | Présent\nDécor/Ancien | Absent"),
                (8, "Rejoindre | Joueur 1 | 2,5 | Parcours_Asterelle/Arrivee\nSauter | Tous | 1"),
            ],
        );
        assert_eq!(err, None);
        let sc = book()["scenarios"][0].clone();
        assert_eq!(sc["steps"], serde_json::json!(["Partir du départ", "Rejoindre l’arrivée"]));
        assert_eq!(
            sc["studio"],
            serde_json::json!([{"path": ["Parcours_Asterelle", "Arrivee"], "absent": false}, {"path": ["Décor", "Ancien"], "absent": true}])
        );
        assert_eq!(sc["replay"]["commands"][0], serde_json::json!({"action": "walk", "player": 1, "seconds": 2.5, "path": ["Parcours_Asterelle", "Arrivee"]}));
        assert_eq!(sc["replay"]["commands"][1], serde_json::json!({"action": "jump", "player": 0, "seconds": 1}));
        // Le studio lit le même carnet.
        shell.update_in(cx, |s, w, cx| s.open_studio(fiche, w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.studio_scenarios().unwrap().len()), 1);
        shell.update(cx, |s, cx| {
            if let Some(b) = s.projets.bridge.clone() {
                b.shutdown();
            }
            s.close_studio(cx);
        });
        shell.update_in(cx, |s, w, cx| s.open_essais(fiche, w, cx));

        // Suivi des joueurs : continuer ne peut pas dépasser les arrivées.
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Activity), None, w, cx));
        let err = fill(&shell, cx, &[(0, "Tutoriel"), (1, "Prototype 2"), (3, "120"), (4, "130")]);
        assert_eq!(err.as_deref(), Some("Indique le nombre de joueurs entrés dans l’étape et combien ont continué."));
        shell.update_in(cx, |s, w, cx| s.edit_game_test(Some(Sheet::Activity), None, w, cx));
        assert_eq!(fill(&shell, cx, &[(0, "Tutoriel"), (1, "Prototype 2"), (3, "120"), (4, "84"), (5, "Roblox Analytics")]), None);
        assert_eq!(essais::percent(36. / 120.), "30\u{202f}%");
        assert_eq!(essais::percent(1. / 3.), "33,3\u{202f}%");

        // Filtres des retours, onglets et entretien.
        shell.update(cx, |s, cx| s.set_essais_filter(Some("PREMIER"), None, None, cx));
        assert_eq!(gt::filter_reports(&book(), "PREMIER", "", "").len(), 1);
        assert_eq!(gt::filter_reports(&book(), "boss", "", "").len(), 0);
        assert_eq!(gt::filter_reports(&book(), "", "bug", "").len(), 0);
        for tab in 0..essais::TABS.len() {
            shell.update(cx, |s, cx| s.set_essais_tab(tab, cx));
            settle(cx);
        }
        shell.update_in(cx, |s, w, cx| s.edit_game_test(None, None, w, cx));
        assert_eq!(fill(&shell, cx, &[]), None);
        assert_eq!(book()["interview"].as_str(), Some(gt::INTERVIEW.trim()));
        let export = shell.read_with(cx, |s, _| s.interview_export()).unwrap();
        assert!(export.starts_with("# Questions pour les testeurs · Obby des lucioles\n\n- À quel moment"));

        // Une note abîmée n’est jamais réécrite.
        let broken = "# Essais du jeu\n\n```asterelle-game-tests\n{abîmé\n```\n";
        let path = "Projets/Jeux Roblox/Obby des lucioles/Essais du jeu.md";
        let id = shell.read_with(cx, |s, _| s.note_at(path).unwrap());
        let rev = shell.read_with(cx, |s, _| s.revs.get(id.0).cloned());
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: path.into(), text: broken.into(), expected: rev }, None, "", w, cx));
        settle(cx);
        let mut fields = gt::Fields::new();
        fields.insert("title".into(), "Caméra".into());
        fields.insert("definition".into(), "Vue du joueur".into());
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::GameTest { sheet: Some(Sheet::Term), fields }, w, cx));
        settle(cx);
        assert_eq!(std::fs::read_to_string(&note).unwrap(), broken);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(gt::UNREADABLE));
    }
    #[gpui::test]
    fn the_business_book_tests_an_idea_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::business::{self, Operation};
        use asterelle_studios::projects::Template;
        use forms::Submit;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-cahier")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: "Atelier vélo".into(), template: Template::Business }, w, cx));
        settle(cx);
        let fiche = "Projets/Business/Atelier vélo/Atelier vélo.md".to_owned();
        shell.update_in(cx, |s, w, cx| s.open_business(&fiche, w, cx));
        shell.update(cx, |s, _| s.set_business_today("2026-03-10"));
        settle(cx);
        let file = dir.path().join("Projets/Business/Atelier vélo/Cahier de tests.md");
        assert!(!file.exists(), "aucun cahier tant que rien n’est noté");

        let build = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, op: Option<Operation>, id: Option<&str>, fields: &[&str]| {
            shell.update_in(cx, |s, w, cx| s.edit_business(op, id, w, cx));
            shell.update(cx, |s, cx| {
                let form = s.form.clone().unwrap();
                form.update(cx, |f, cx| {
                    for (i, v) in fields.iter().enumerate() {
                        f.set_field(i, v, cx);
                    }
                });
                form.read(cx).build(cx)
            })
        };
        let run = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, op: Operation, id: Option<&str>, fields: &[&str]| {
            let submit = build(shell, cx, Some(op), id, fields).unwrap();
            shell.update_in(cx, |s, w, cx| {
                s.close_form(w, cx);
                s.run_submit(submit, w, cx);
            });
            settle(cx);
        };
        let read = || business::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();

        // Les champs sont vérifiés comme dans la 0.8.2 avant toute écriture.
        assert_eq!(build(&shell, cx, Some(Operation::Hypothesis), None, &["", ""]), Err(business::CHECK_FIELDS.to_owned()));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        run(&shell, cx, Operation::Hypothesis, None, &["Les étudiants paieraient une réparation", "Trouver cinq clients payants"]);
        let h = read()["hypotheses"][0]["id"].as_str().unwrap().to_owned();
        assert_eq!(shell.read_with(cx, |s, _| s.projets.business.as_ref().unwrap().selected.clone()), Some(h.clone()), "l’hypothèse créée est affichée");
        run(&shell, cx, Operation::Proof, None, &["Douze personnes intéressées", "Sondage du campus", "2026-03-01", ""]);
        assert_eq!(build(&shell, cx, Some(Operation::Trial), None, &["Stand du jeudi", "Réparations payées", "vélos", "8", "2"]), Err(business::BAD_THRESHOLDS.to_owned()));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        run(&shell, cx, Operation::Trial, None, &["Stand du jeudi", "Réparations payées", "vélos", "2", "8"]);
        let trial = read()["trials"][0]["id"].as_str().unwrap().to_owned();
        assert_eq!(build(&shell, cx, Some(Operation::Measure), Some(&trial), &["beaucoup"]), Err(business::BAD_MEASURE.to_owned()));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        run(&shell, cx, Operation::Measure, Some(&trial), &["5,5", "2026-03-05", "pluie"]);
        // Les seuils sont fixés dès la première mesure.
        assert_eq!(build(&shell, cx, Some(Operation::Trial), Some(&trial), &["Stand", "Réparations", "", "1", "9"]), Err(business::MEASURED.to_owned()));
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        run(&shell, cx, Operation::Decision, None, &["Garder le jeudi", "Les mesures montent", "Tester le mardi", "2026-03-06"]);

        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Cahier de tests\n\n```asterelle-business\n{\"version\":1,\"hypotheses\":[{\"id\":"), "{text}");
        let book = read();
        assert_eq!(book["hypotheses"][0]["state"], "todo");
        assert_eq!((book["proofs"][0]["hypothesis"].as_str(), book["proofs"][0]["kind"].as_str()), (Some(h.as_str()), Some("said")));
        assert_eq!(book["trials"][0]["observations"][0]["value"], 5.5);
        assert_eq!(business::signal(&book["trials"][0], book["trials"][0]["observations"].as_array().unwrap().last()), "adjust");
        assert_eq!(book["decisions"][0]["hypothesis"].as_str(), Some(h.as_str()), "la décision se rattache à l’hypothèse affichée");

        // Les clés inconnues restent après une nouvelle écriture.
        let id = shell.read_with(cx, |s, _| s.note_at("Projets/Business/Atelier vélo/Cahier de tests.md").unwrap());
        let rev = shell.read_with(cx, |s, _| s.revs.get(id.0).cloned());
        let extra = text.replacen("{\"version\":1,", "{\"version\":1,\"perso\":\"gardé\",", 1);
        shell.update_in(cx, |s, w, cx| {
            s.apply_op(actions::Op::Write { path: "Projets/Business/Atelier vélo/Cahier de tests.md".into(), text: extra, expected: rev }, None, "", w, cx)
        });
        settle(cx);
        run(&shell, cx, Operation::Hypothesis, Some(&h), &["Les étudiants paieraient une réparation", "Trouver cinq clients payants"]);
        let book = read();
        assert_eq!(book["perso"], "gardé");
        assert_eq!(book["hypotheses"].as_array().unwrap().len(), 1, "modifier garde l’identifiant");

        // Bilan d’exploration en Markdown.
        let report = shell.read_with(cx, |s, _| s.business_report("Un seul campus", "")).unwrap();
        assert!(report.starts_with("# Bilan d’exploration — Atelier vélo\n\n2026-03-10\n\n## Les étudiants paieraient une réparation\n"), "{report}");
        assert!(report.contains("- Signal actuel : Ajuster\n- 2026-03-05 · 5,5 vélos — pluie"), "{report}");
        assert!(report.contains("## Limites observées\n\nUn seul campus"), "{report}");

        // Un cahier abîmé n’est jamais réécrit.
        let broken = "# Cahier de tests\n\n```asterelle-business\n{abîmé\n```\n";
        let rev = shell.read_with(cx, |s, _| s.revs.get(id.0).cloned());
        shell.update_in(cx, |s, w, cx| {
            s.apply_op(actions::Op::Write { path: "Projets/Business/Atelier vélo/Cahier de tests.md".into(), text: broken.into(), expected: rev }, None, "", w, cx)
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.save_business(Operation::Decision, vec![("title".into(), "Neuf".into())], w, cx));
        settle(cx);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        assert_eq!(
            shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(),
            Some("Le cahier ne peut pas être lu. Consulte sa note pour récupérer le contenu.")
        );
        shell.update(cx, |s, cx| s.close_business(cx));
        shell.read_with(cx, |s, _| assert!(s.projets.business.is_none() && s.projets.open.as_deref() == Some(fiche.as_str())));
    }
    #[gpui::test]
    fn the_portfolio_follows_projects_load_links_and_roles_on_disk(cx: &mut TestAppContext) {
        use asterelle_studios::portfolio::{self, Book};
        use asterelle_studios::projects::Template;
        use forms::{PortfolioOp, Submit};
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Accueil.md"), "# Accueil\n").unwrap();
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &dir.path().join("..").join("recup-portefeuille")).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| {
            Shell::new(Options { store: Some((store, loaded.revs)), reduced_motion: true, ..Options::memory(loaded.vault) }, cx)
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        for (title, template) in [("Année", Template::Planning), ("Lucioles", Template::Game), ("Bac", Template::Study)] {
            shell.update_in(cx, |s, w, cx| s.run_submit(Submit::NewProject { title: title.into(), template }, w, cx));
            settle(cx);
        }
        let (annee, lucioles, bac) = ("Projets/Organisation/Année/Année.md", "Projets/Jeux/Lucioles/Lucioles.md", "Projets/Révisions/Bac/Bac.md");
        shell.update_in(cx, |s, w, cx| s.open_portfolio(annee, w, cx));
        settle(cx);
        let file = dir.path().join("Projets/Organisation/Année/Portefeuille.md");
        assert!(!file.exists(), "aucun portefeuille tant que rien n’est noté");
        // Choix triés par titre : Année, Bac, Lucioles.
        assert_eq!(shell.read_with(cx, |s, _| s.project_choices().into_iter().map(|c| c.1).collect::<Vec<_>>()), ["Année", "Bac", "Lucioles"]);

        let pick = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, op: PortfolioOp, id: Option<&str>, picks: &[&str], fields: &[&str]| {
            shell.update_in(cx, |s, w, cx| s.edit_portfolio(op, id, w, cx));
            shell.update(cx, |s, cx| {
                let form = s.form.clone().unwrap();
                // Le formulaire reçoit les clés comme si l’on avait cliqué l’option voulue.
                form.update(cx, |f, cx| {
                    if let forms::Kind::Portfolio { choices, .. } = &mut f.kind {
                        for (c, key) in choices.iter_mut().zip(picks) {
                            c.selected = c.options.iter().position(|o| o.0 == *key).unwrap();
                        }
                    }
                    f.reset_picks();
                    for (i, v) in fields.iter().enumerate() {
                        f.set_field(i, v, cx);
                    }
                });
                form.read(cx).build(cx)
            })
        };
        let run = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext, op: PortfolioOp, id: Option<&str>, picks: &[&str], fields: &[&str]| {
            let submit = pick(shell, cx, op, id, picks, fields).unwrap();
            shell.update_in(cx, |s, w, cx| {
                s.close_form(w, cx);
                s.run_submit(submit, w, cx);
            });
            settle(cx);
        };
        let close = |shell: &gpui::Entity<Shell>, cx: &mut gpui::VisualTestContext| shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        let read = || Book::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();

        // Les refus de la 0.8.2 restent dans le formulaire.
        assert_eq!(pick(&shell, cx, PortfolioOp::Item, None, &[lucioles, "active"], &["Démo", "2026-03-30", "2026-03-02", "4"]), Err(portfolio::BAD_ITEM.to_owned()));
        close(&shell, cx);
        run(&shell, cx, PortfolioOp::Item, None, &[lucioles, "active"], &["Finir l’année", "2026-03-02", "2026-03-22", "6"]);
        run(&shell, cx, PortfolioOp::Item, None, &[bac, "planned"], &["Finir l’année", "2026-03-10", "2026-04-30", "5,5"]);
        assert_eq!(pick(&shell, cx, PortfolioOp::Item, None, &[bac, "planned"], &["Autre", "2026-03-10", "2026-04-30", "2"]), Err(portfolio::TAKEN.to_owned()));
        close(&shell, cx);
        run(&shell, cx, PortfolioOp::Capacity, None, &[], &["10"]);
        run(&shell, cx, PortfolioOp::Edge, None, &[lucioles, bac], &["Réviser après la démo"]);
        assert_eq!(pick(&shell, cx, PortfolioOp::Edge, None, &[bac, lucioles], &[""]), Err(portfolio::LOOP.to_owned()));
        close(&shell, cx);
        assert_eq!(pick(&shell, cx, PortfolioOp::Template, None, &[], &["Club", "Cadrage | Lina\nSon"]), Err(portfolio::BAD_ROLES.to_owned()));
        close(&shell, cx);
        run(&shell, cx, PortfolioOp::Template, None, &[], &["Club vidéo", "Cadrage | Lina | Caméra A\nSon | Hugo"]);

        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Portefeuille de projets\n\n```asterelle-portfolio\n{\"version\":1,\"items\":[{\"path\":\"Projets/Jeux/Lucioles/Lucioles.md\""), "{text}");
        let book = read();
        assert_eq!(book.items.iter().map(|i| (i.path.as_str(), i.effort, i.state.as_str())).collect::<Vec<_>>(), [(lucioles, 6., "active"), (bac, 5.5, "planned")]);
        assert_eq!((book.capacity, book.edges.len(), book.roles[0].roles.len()), (10., 1, 2));
        let weeks = portfolio::weeks(&book, "2026-03-11", 2);
        assert_eq!((weeks[0].sum, weeks[0].extra, weeks[1].sum), (11.5, 1.5, 11.5));

        // Modifier garde la place ; retirer enlève ; la fiche de rôles est créée une seule fois.
        run(&shell, cx, PortfolioOp::Item, Some(lucioles), &[lucioles, "done"], &["Finir l’année", "2026-03-02", "2026-03-22", "6"]);
        assert_eq!(read().items.iter().find(|i| i.path == lucioles).unwrap().state, "done");
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::Portfolio { op: PortfolioOp::Item, id: Some(bac.into()), values: vec![], picks: vec![], remove: true }, w, cx));
        settle(cx);
        assert_eq!(read().items.len(), 1);
        shell.update_in(cx, |s, w, cx| s.remove_portfolio_edge(0, w, cx));
        settle(cx);
        assert!(read().edges.is_empty());
        let model = read().roles[0].id.clone();
        run(&shell, cx, PortfolioOp::Apply, Some(&model), &[lucioles], &[]);
        let sheet = dir.path().join("Projets/Jeux/Lucioles/Rôles du projet - Club vidéo.md");
        assert_eq!(std::fs::read_to_string(&sheet).unwrap(), "# Rôles du projet\n\nModèle · Club vidéo\n\n- **Cadrage** · Lina · Caméra A\n- **Son** · Hugo\n");
        run(&shell, cx, PortfolioOp::Apply, Some(&model), &[lucioles], &[]);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(portfolio::SHEET_TAKEN));

        // Un portefeuille illisible n’est jamais réécrit.
        let broken = "# Portefeuille de projets\n\n```asterelle-portfolio\n{abîmé\n```\n";
        let id = shell.read_with(cx, |s, _| s.note_at("Projets/Organisation/Année/Portefeuille.md").unwrap());
        let rev = shell.read_with(cx, |s, _| s.revs.get(id.0).cloned());
        shell.update_in(cx, |s, w, cx| s.apply_op(actions::Op::Write { path: "Projets/Organisation/Année/Portefeuille.md".into(), text: broken.into(), expected: rev }, None, "", w, cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.run_submit(Submit::Portfolio { op: PortfolioOp::Capacity, id: None, values: vec!["20".into()], picks: vec![], remove: false }, w, cx));
        settle(cx);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        assert_eq!(shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| n.text.to_string())).as_deref(), Some(portfolio::UNREADABLE));
        shell.update(cx, |s, cx| s.close_portfolio(cx));
        shell.read_with(cx, |s, _| assert!(s.projets.portfolio.is_none() && s.projets.open.as_deref() == Some(annee)));
    }

    /// Coffre sur disque, préférences et brouillons en mémoire.
    #[gpui::test]
    fn the_short_project_page_hides_notes_and_finished_tasks(cx: &mut TestAppContext) {
        use asterelle_studios::projects::Template;
        let (_dir, shell, mut cx) = open_disk(cx, &[("Accueil.md", "# Accueil\n")], asterelle_core::kv::Kv::memory());
        let cx = &mut cx;
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        shell.update_in(cx, |s, w, cx| s.run_submit(forms::Submit::NewProject { title: "Lucioles".into(), template: Template::Game }, w, cx));
        settle(cx);
        let fiche = "Projets/Jeux/Lucioles/Lucioles.md";
        shell.update_in(cx, |s, w, cx| {
            s.rewrite_note(fiche, |t| Ok(format!("{t}\n- [x] Choisir le titre\n")), "", w, cx);
            s.apply_op(actions::Op::Write { path: "Projets/Jeux/Lucioles/Idées.md".into(), text: "# Idées\n".into(), expected: None }, None, "", w, cx);
            s.open_project(fiche, w, cx);
        });
        settle(cx);
        assert!(cx.debug_bounds("note-projet-0").is_some() && cx.debug_bounds("voir-terminees").is_some(), "page détaillée");
        shell.update(cx, |s, cx| s.set_preference("detail", serde_json::json!("brief"), cx));
        settle(cx);
        assert!(cx.debug_bounds("note-projet-0").is_none() && cx.debug_bounds("voir-terminees").is_none(), "page courte");
    }

    fn open_disk(cx: &mut TestAppContext, files: &[(&str, &str)], kv: asterelle_core::kv::Kv) -> (tempfile::TempDir, Entity<Shell>, gpui::VisualTestContext) {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let recovery = dir.path().join(".recup");
        let (store, loaded) = asterelle_core::store::Store::open(dir.path(), &recovery).unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::nuit());
            init(cx);
        });
        let (shell, vcx) = cx.add_window_view(|_, cx| {
            Shell::new(
                Options { store: Some((store, loaded.revs)), kv, clock: Some(Clock::fixed(2026, 12, 15, 21, 4)), reduced_motion: true, ..Options::memory(loaded.vault) },
                cx,
            )
        });
        let vcx = vcx.clone();
        (dir, shell, vcx)
    }

    fn pause(cx: &mut gpui::VisualTestContext) {
        cx.executor().advance_clock(brouillons::PAUSE + std::time::Duration::from_millis(50));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn typing_is_saved_alone_and_changing_note_loses_nothing(cx: &mut TestAppContext) {
        let (dir, shell, mut cx) = open_disk(cx, &[("Lumière.md", "# Lumière"), ("Optique.md", "# Optique")], asterelle_core::kv::Kv::memory());
        let cx = &mut cx;
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        let (a, b) = shell.read_with(cx, |s, _| (s.vault_note_titled("Lumière").unwrap(), s.vault_note_titled("Optique").unwrap()));
        shell.update_in(cx, |s, w, cx| {
            s.open_note(a, w, cx);
            s.start_editing(w, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("end");
        cx.simulate_input(" un");
        assert_eq!(read("Lumière.md"), "# Lumière", "rien avant la pause");
        pause(cx);
        assert_eq!(read("Lumière.md"), "# Lumière un");
        // Changer de note tout de suite après la frappe.
        cx.simulate_input(" deux");
        shell.update_in(cx, |s, w, cx| s.open_note(b, w, cx));
        cx.run_until_parked();
        assert_eq!(read("Lumière.md"), "# Lumière un deux");
        assert!(shell.read_with(cx, |s, _| s.drafts.get("Lumière.md").is_none() && s.editor.is_none()));
        // La confirmation peut se couper.
        shell.update_in(cx, |s, w, cx| {
            s.notice = None;
            s.set_preference("feedback", serde_json::json!(false), cx);
            s.open_note(b, w, cx);
            s.start_editing(w, cx);
        });
        cx.run_until_parked();
        cx.simulate_input("x");
        pause(cx);
        assert_eq!(read("Optique.md"), "# Optiquex");
        assert!(shell.read_with(cx, |s, _| s.notice.is_none()));
    }

    #[gpui::test]
    fn a_kept_draft_waits_and_survives_a_restart(cx: &mut TestAppContext) {
        let mut kv = asterelle_core::kv::Kv::memory();
        kv.write("personalisation-v1", serde_json::json!({ "keepDraft": true })).unwrap();
        let (dir, shell, mut vcx) = open_disk(cx, &[("Optique.md", "# Optique")], kv);
        let vcx = &mut vcx;
        let read = || std::fs::read_to_string(dir.path().join("Optique.md")).unwrap();
        shell.update_in(vcx, |s, w, cx| {
            s.open_note(NoteId(0), w, cx);
            s.start_editing(w, cx);
        });
        vcx.run_until_parked();
        vcx.simulate_keystrokes("end");
        vcx.simulate_input(" à relire");
        pause(vcx);
        shell.update(vcx, |s, cx| s.leave_editor(cx));
        vcx.run_until_parked();
        assert_eq!(read(), "# Optique", "le fichier attend");
        // Même format que la 0.8.2.
        let (key, stored) = shell.read_with(vcx, |s, _| (format!("drafts:{}", s.vault_key), s.kv.lock().unwrap().raw(&format!("drafts:{}", s.vault_key)).cloned().unwrap()));
        assert_eq!((stored["Optique.md"]["text"].clone(), stored["Optique.md"]["manual"].clone()), (serde_json::json!("# Optique à relire"), serde_json::json!(true)));
        assert!(stored["Optique.md"]["rev"].is_string());
        // Relance : le brouillon est montré, puis enregistré sur demande.
        shell.update(vcx, |s, cx| s.load_drafts(cx));
        assert_eq!(shell.read_with(vcx, |s, _| s.written_text(NoteId(0))), "# Optique à relire");
        shell.update(vcx, |s, cx| {
            assert!(s.draft_blocks(cx), "renommer attend le brouillon");
            s.save_draft("Optique.md", true, cx);
        });
        vcx.run_until_parked();
        assert_eq!(read(), "# Optique à relire");
        assert_eq!(shell.read_with(vcx, |s, _| s.kv.lock().unwrap().raw(&key).cloned().unwrap()), serde_json::json!({}));
    }

    #[gpui::test]
    fn a_file_changed_elsewhere_keeps_both_versions(cx: &mut TestAppContext) {
        let (dir, shell, mut cx) = open_disk(cx, &[("Optique.md", "# Optique")], asterelle_core::kv::Kv::memory());
        let cx = &mut cx;
        shell.update_in(cx, |s, w, cx| {
            s.open_note(NoteId(0), w, cx);
            s.start_editing(w, cx);
        });
        cx.run_until_parked();
        std::fs::write(dir.path().join("Optique.md"), "# Optique changée ailleurs").unwrap();
        cx.simulate_input("moi ");
        pause(cx);
        assert_eq!(std::fs::read_to_string(dir.path().join("Optique.md")).unwrap(), "# Optique changée ailleurs");
        let draft = shell.read_with(cx, |s, _| s.drafts.get("Optique.md").cloned().unwrap());
        assert!(draft.conflict && draft.text == "# Optiquemoi ");
        assert_eq!(std::fs::read_to_string(draft.backup.unwrap()).unwrap(), "# Optiquemoi ");
        // Continuer à taper ne relance pas d’écriture.
        cx.simulate_input("encore ");
        pause(cx);
        assert_eq!(std::fs::read_to_string(dir.path().join("Optique.md")).unwrap(), "# Optique changée ailleurs");
    }

    #[gpui::test]
    fn closing_right_after_typing_writes_the_note(cx: &mut TestAppContext) {
        let (dir, shell, mut cx) = open_disk(cx, &[("Optique.md", "# Optique")], asterelle_core::kv::Kv::memory());
        let cx = &mut cx;
        shell.update_in(cx, |s, w, cx| {
            s.open_note(NoteId(0), w, cx);
            s.start_editing(w, cx);
        });
        cx.run_until_parked();
        cx.simulate_input("fin ");
        shell.update(cx, |s, cx| s.flush_drafts(cx));
        assert_eq!(std::fs::read_to_string(dir.path().join("Optique.md")).unwrap(), "# Optiquefin ");
    }

    #[gpui::test]
    fn dock_shortcuts_and_reading_follow_the_preferences(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        let tabs = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.dock_spaces());
        assert_eq!(tabs(cx), ["notes", "atlas", "agenda", "journal", "coworking", "assistant"]);
        shell.update_in(cx, |s, w, cx| {
            s.set_preference("order", serde_json::json!(["journal", "notes"]), cx);
            s.set_preference("pins", serde_json::json!(["notes", "journal", "atlas"]), cx);
            s.prefs.values["shortcuts"]["notes"]["capture"] = serde_json::json!("Alt+Shift+J");
            s.prefs.values["tints"]["notes"] = serde_json::json!("#acccf2");
            s.go(View::Notes, w, cx);
        });
        cx.run_until_parked();
        assert_eq!(tabs(cx), ["journal", "notes", "atlas"]);
        let accent = |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| cx.theme().accent);
        assert_eq!(accent(cx), gpui::rgb(0xacccf2).into(), "teinte de l’espace Notes");
        cx.simulate_keystrokes("alt-shift-j");
        assert!(shell.read_with(cx, |s, _| s.form.is_some()), "raccourci de l’espace");
        shell.update_in(cx, |s, w, cx| {
            s.close_form(w, cx);
            s.go(View::Bureau, w, cx);
        });
        cx.run_until_parked();
        assert_eq!(accent(cx), Theme::nuit().accent);
        cx.simulate_keystrokes("alt-shift-j");
        assert!(shell.read_with(cx, |s, _| s.form.is_none()), "seulement dans son espace");
        // Lecture seule à l’écran, puis Échap.
        shell.update_in(cx, |s, w, cx| {
            s.go(View::Notes, w, cx);
            s.set_reading_alone(true, cx);
        });
        cx.run_until_parked();
        assert!(shell.read_with(cx, |s, _| s.reading_alone()));
        cx.simulate_keystrokes("escape");
        assert!(!shell.read_with(cx, |s, _| s.reading_alone()));
        // Outils de lecture : chaque combinaison se dessine.
        for (key, value) in [("sections", serde_json::json!(true)), ("guide", serde_json::json!(true)), ("pages", serde_json::json!("section"))] {
            shell.update(cx, |s, cx| {
                s.set_preference(key, value, cx);
                s.plan_reading(true, cx);
                s.show_section(1, 0., cx);
            });
            cx.run_until_parked();
        }
        assert_eq!(shell.read_with(cx, |s, _| s.lecture.page), 1);
    }

    #[gpui::test]
    fn a_note_is_read_aloud_and_the_voice_stops_with_the_page(cx: &mut TestAppContext) {
        use voix::Source;
        let (shell, cx) = shell(cx);
        let voice = cx.update(|_, cx| voix::shared(cx));
        let fake = std::rc::Rc::new(voix::tests::Fake::default());
        shell.update_in(cx, |s, w, cx| {
            voice.update(cx, |v, _| v.use_speaker(fake.clone()));
            s.go(View::Notes, w, cx);
            s.listen(true, cx);
        });
        cx.run_until_parked();
        shell.update(cx, |s, cx| s.read_aloud(cx));
        cx.run_until_parked();
        assert_eq!(fake.said.borrow()[0], "1 Expérimenter avec une source ponctuelle et deux surfaces réfléchissantes.", "une phrase à la fois");
        fake.finish(Ok(()));
        cx.run_until_parked();
        assert_eq!(voice.read_with(cx, |v, _| v.line(Source::Note)), Some(1));
        assert!(shell.read_with(cx, |s, _| s.lecture.spoken.is_some()), "le paragraphe lu est marqué");
        assert!(fake.said.borrow().iter().all(|l| !l.contains("[[") && !l.contains('#')), "{:?}", fake.said.borrow());
        // Changer d’écran, de note ou écrire fait taire la voix.
        shell.update_in(cx, |s, w, cx| s.go(View::Agenda, w, cx));
        cx.run_until_parked();
        assert!(!voice.read_with(cx, |v, _| v.reads(Source::Note)));
        assert_eq!(fake.said.borrow().last().unwrap(), "arrêt");
        shell.update_in(cx, |s, w, cx| {
            s.go(View::Notes, w, cx);
            s.read_aloud(cx);
        });
        cx.run_until_parked();
        assert!(voice.read_with(cx, |v, _| v.reads(Source::Note)));
        shell.update_in(cx, |s, w, cx| {
            let other = s.vault.notes().iter().position(|n| n.title != "Optique").map(NoteId).unwrap();
            s.open_note(other, w, cx);
        });
        cx.run_until_parked();
        assert!(!voice.read_with(cx, |v, _| v.reads(Source::Note)));
        shell.update(cx, |s, cx| {
            s.read_aloud(cx);
            s.listen(false, cx);
        });
        assert!(!voice.read_with(cx, |v, _| v.reads(Source::Note)));
    }

    #[gpui::test]
    fn a_problem_sounds_once_outside_quiet_hours(cx: &mut TestAppContext) {
        let (shell, cx) = shell(cx);
        shell.update(cx, |s, cx| {
            let problem = |t: &'static str| Some(Notice { text: t.into(), problem: true });
            s.notice = problem("a");
            assert_eq!(s.alert_tone(), None, "coupé par défaut");
            s.set_preference("sound", serde_json::json!(true), cx);
            s.set_preference("soundTone", serde_json::json!("clear"), cx);
            s.notice = problem("b");
            assert_eq!((s.alert_tone(), s.alert_tone()), (Some(660), None));
            s.clock = Clock::fixed(2026, 12, 15, 23, 30);
            s.prefs.values["quietFrom"] = serde_json::json!("22:00");
            s.prefs.values["quietTo"] = serde_json::json!("07:00");
            s.notice = problem("c");
            assert_eq!(s.alert_tone(), None);
        });
    }

    #[gpui::test]
    fn the_agenda_shows_a_day_a_week_or_a_month(cx: &mut TestAppContext) {
        use agenda::Mode;
        let (shell, cx) = shell(cx);
        shell.update_in(cx, |s, w, cx| {
            s.agenda.jump(chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
            s.go(View::Agenda, w, cx);
        });
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |s, _| s.agenda_mode()), Mode::Month);
        for mode in [Mode::Week, Mode::Day] {
            shell.update(cx, |s, cx| s.set_agenda_mode(mode, cx));
            cx.run_until_parked();
        }
        shell.update(cx, |s, _| {
            s.agenda.shift_day(1);
            assert_eq!((s.agenda.day.as_str(), s.agenda.month.to_string().as_str()), ("2027-01-01", "2027-01-01"), "le mois suit le jour");
            // Aller à un rendez-vous garde la vue choisie.
            s.agenda.jump(chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap());
            assert_eq!(s.agenda_mode(), Mode::Day);
            s.agenda.mode = None;
        });
        shell.update(cx, |s, cx| s.set_preference("day", serde_json::json!(true), cx));
        assert_eq!(shell.read_with(cx, |s, _| s.agenda_mode()), Mode::Day, "« Ouvrir l’agenda sur la journée »");
    }

    #[gpui::test]
    fn a_course_is_reviewed_from_the_note_then_from_the_agenda(cx: &mut TestAppContext) {
        let course = "# Optique\n\n## Cartes mémoire\n\n### Indice\n\nn = c / v\n\n### Snell\n\nn1 sin i1 = n2 sin i2\n";
        let (_dir, shell, mut cx) = open_disk(cx, &[("Optique · Révisions.md", course)], asterelle_core::kv::Kv::memory());
        let cx = &mut cx;
        let path = "Optique · Révisions.md";
        shell.update_in(cx, |s, w, cx| s.open_course(path, None, w, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("2");
        assert_eq!(shell.read_with(cx, |s, _| s.course.as_ref().unwrap().index), 0, "la réponse d’abord");
        cx.simulate_keystrokes("space 2 space 1");
        shell.read_with(cx, |s, _| {
            let c = s.course.as_ref().unwrap();
            assert_eq!((c.index, c.known, c.missed.len(), c.title.as_str()), (2, 1, 1, "Optique"));
            let kept = s.kv.lock().unwrap().raw("course-review-progress").cloned().unwrap();
            assert_eq!(kept[path], serde_json::json!({ "[0,\"Indice\"]": { "due": "2026-12-18", "interval": 3 }, "[1,\"Snell\"]": { "due": "2026-12-16", "interval": 1 } }));
        });
        cx.simulate_keystrokes("escape");
        assert!(shell.read_with(cx, |s, _| s.course.is_none()));
        // Le 16, une carte ; ouverte en avance, la séance ne change pas les rappels.
        shell.update_in(cx, |s, w, cx| {
            s.agenda.jump(chrono::NaiveDate::from_ymd_opt(2026, 12, 16).unwrap());
            s.go(View::Agenda, w, cx);
            s.open_course(path, Some("2026-12-16"), w, cx);
        });
        cx.run_until_parked();
        let before = shell.read_with(cx, |s, _| s.course_progress());
        cx.simulate_keystrokes("space 2");
        shell.read_with(cx, |s, _| {
            let c = s.course.as_ref().unwrap();
            assert!(c.practice && c.queue.len() == 1 && c.index == 1);
            assert_eq!(s.course_progress(), before);
        });
    }

    #[gpui::test]
    fn vault_tasks_are_filtered_edited_and_given_a_slot(cx: &mut TestAppContext) {
        let files = [("Physique.md", "# Physique\n\n- [ ] Exercices 3 et 4 @2026-12-18\n- [ ] Relire la leçon demain\n"), ("Maison.md", "- [ ] Acheter du pain\n- [x] Ranger\n")];
        let (dir, shell, mut cx) = open_disk(cx, &files, asterelle_core::kv::Kv::memory());
        let cx = &mut cx;
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        let shown = |shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| {
            shell.update(cx, |s, _| {
                let all = s.vault_tasks();
                s.task_list().unwrap().filters.groups(&all).into_iter().flat_map(|(_, g)| g).map(|c| c.task.label).collect::<Vec<_>>()
            })
        };
        shell.update_in(cx, |s, w, cx| {
            s.go(View::Agenda, w, cx);
            s.open_task_list(cx);
        });
        settle(cx);
        assert_eq!(shown(&shell, cx).len(), 4);
        // Une estimation et une énergie, écrites dans la note.
        shell.update_in(cx, |s, w, cx| s.open_task_sheet("Physique.md", 3, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| {
            f.set_field(2, "0", cx);
            f.submit(cx);
        });
        assert_eq!(form.read_with(cx, |f, _| f.error.as_ref().map(|e| e.to_string())).as_deref(), Some("Indique une durée entre 1 et 1 440 minutes."));
        form.update(cx, |f, cx| {
            f.set_field(2, "15", cx);
            f.submit(cx);
        });
        settle(cx);
        assert!(read("Physique.md").contains("- [ ] Relire la leçon demain <!-- asterelle-task "));
        // Filtres mémorisés, remis à zéro puis repris.
        shell.update(cx, |s, cx| {
            s.edit_task_list(|l| l.filters.status = "quick".into(), cx);
            s.save_task_filters(cx);
        });
        assert_eq!(shown(&shell, cx), ["Relire la leçon demain"]);
        shell.update(cx, |s, cx| s.open_task_list(cx));
        assert_eq!(shown(&shell, cx).len(), 4);
        shell.update(cx, |s, cx| s.load_task_filters(cx));
        assert_eq!(shown(&shell, cx), ["Relire la leçon demain"]);
        // Un créneau : heures libres, refus s’il est pris, rendez-vous lié à la tâche.
        shell.update(cx, |s, _| {
            let busy = serde_json::json!([{ "id": "e1", "title": "Cours", "day": "2026-12-16", "time": "09:00", "duration": 60 }]);
            s.kv_write_events(serde_json::from_value(busy).unwrap()).unwrap();
        });
        let book = |time: &str, cx: &mut gpui::VisualTestContext| {
            shell.update_in(cx, |s, w, cx| s.open_task_slot("Physique.md", 3, w, cx));
            let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
            form.update(cx, |f, cx| {
                f.set_field(0, "2026-12-16", cx);
                f.set_field(1, time, cx);
                f.set_field(6, "11:00", cx);
                cx.emit(forms::FormEvent::FindSlots);
            });
            settle(cx);
            let found = form.read_with(cx, |f, _| match &f.kind {
                forms::Kind::Planner { found, .. } => found.clone(),
                _ => None,
            });
            form.update(cx, |f, cx| f.submit(cx));
            settle(cx);
            found
        };
        assert_eq!(book("09:30", cx).unwrap(), ["10:00", "10:15", "10:30", "10:45"], "15 minutes entre 9 h et 11 h, après le cours");
        assert_eq!(shell.read_with(cx, |s, _| (s.events().len(), s.notice.as_ref().unwrap().problem)), (1, true));
        book("10:15", cx);
        let event = shell.read_with(cx, |s, _| s.events().pop().unwrap());
        assert_eq!((event.title.as_str(), event.time.as_str(), event.duration), ("Relire la leçon demain", "10:15", 15));
        assert_eq!(event.extra["task"]["path"], "Physique.md");
        assert_eq!(shell.read_with(cx, |s, _| s.agenda.day.clone()), "2026-12-16");
        // Une note changée pendant la saisie n’est pas écrasée.
        shell.update_in(cx, |s, w, cx| s.open_task_sheet("Maison.md", 0, w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        shell.update_in(cx, |s, w, cx| s.toggle_vault_task("Maison.md", 0, w, cx));
        settle(cx);
        form.update(cx, |f, cx| f.submit(cx));
        settle(cx);
        assert_eq!(read("Maison.md"), "- [x] Acheter du pain\n- [x] Ranger\n");
        assert!(shell.read_with(cx, |s, _| s.notice.as_ref().unwrap().problem));
        // Une tâche ajoutée depuis la note, avec le passage choisi.
        shell.update_in(cx, |s, w, cx| {
            s.open_path("Physique.md", w, cx);
            s.open_new_task(" n = c / v ", w, cx);
        });
        let form = shell.read_with(cx, |s, _| s.form.clone().unwrap());
        form.update(cx, |f, cx| {
            f.set_field(0, "Apprendre la formule", cx);
            f.submit(cx);
        });
        settle(cx);
        let text = read("Physique.md");
        assert!(text.starts_with("# Physique\n\n- [ ] Apprendre la formule <!-- asterelle-task "), "{text}");
        assert_eq!(asterelle_studios::taskboard::cards("Physique.md", &text)[0].meta.excerpt.as_deref(), Some("n = c / v"));
    }

    /// « Tables de données » et « Garder un article » : tout passe par les vrais formulaires et
    /// finit dans des notes lisibles du coffre.
    #[gpui::test]
    fn data_tables_and_kept_articles_are_written_from_their_forms(cx: &mut TestAppContext) {
        use asterelle_studios::tables;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let told = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| (n.text.to_string(), n.problem)).unwrap_or_default());
        // Remplit le formulaire ouvert et l’envoie ; rend le message d’erreur s’il reste ouvert.
        let send = |cx: &mut gpui::VisualTestContext, fields: &[(usize, &str)], picks: &[(usize, usize)]| {
            let form = shell.read_with(cx, |s, _| s.form.clone()).expect("formulaire ouvert");
            form.update(cx, |f, cx| {
                fields.iter().for_each(|(i, text)| f.set_field(*i, text, cx));
                picks.iter().for_each(|(i, at)| f.set_pick(*i, *at));
                f.submit(cx);
            });
            settle(cx);
            shell.read_with(cx, |s, cx| s.form.as_ref().and_then(|f| f.read(cx).error.as_ref().map(|e| e.to_string())))
        };
        let note = || std::fs::read_to_string(coffre.join(tables::PATH)).unwrap();
        let all = || tables::read(&note()).unwrap().tables;
        shell.update_in(cx, |s, w, cx| s.open_tables(w, cx));
        settle(cx);
        for name in ["Auteurs", "Livres"] {
            shell.update_in(cx, |s, w, cx| s.ask_table(w, cx));
            assert_eq!(send(cx, &[(0, name)], &[]), None);
        }
        // La table créée est montrée ; un auteur, puis les champs des livres.
        let auteurs = all()[0].id.clone();
        shell.update_in(cx, |s, w, cx| {
            s.show_table(&auteurs, cx);
            s.ask_table_row(None, w, cx);
        });
        assert_eq!(send(cx, &[(0, "Colette")], &[]), None);
        let livres = all()[1].id.clone();
        shell.update(cx, |s, cx| s.show_table(&livres, cx));
        let kinds = [(Vec::from([(0, "Auteur")]), 5), (vec![(0, "Note"), (1, "0"), (2, "20")], 1), (vec![(0, "État"), (3, "Lu\nÀ lire")], 3), (vec![(0, "Fini le")], 2), (vec![(0, "Prêté")], 4)];
        for (fields, kind) in kinds {
            shell.update_in(cx, |s, w, cx| s.ask_table_field(w, cx));
            assert_eq!(send(cx, &fields, &[(0, kind), (1, usize::from(kind == 5))]), None);
        }
        let t = all();
        let kinds: Vec<_> = t[1].fields.iter().map(|f| (f.name.as_str(), f.kind.key(), f.required)).collect();
        assert_eq!(kinds, [("Auteur", "relation", true), ("Note", "number", false), ("État", "choice", false), ("Fini le", "date", false), ("Prêté", "check", false)]);
        // Une ligne refusée laisse le formulaire ouvert, avec la raison ; corrigée, elle passe.
        shell.update_in(cx, |s, w, cx| s.ask_table_row(None, w, cx));
        assert_eq!(send(cx, &[(0, "Sido"), (1, "18,5"), (2, "28/02/2026")], &[(1, 1), (2, 1)]).as_deref(), Some("Remplis « Auteur »."));
        assert_eq!(send(cx, &[], &[(0, 1)]), None);
        let t = all();
        let row = t[1].rows[0].clone();
        let shown: Vec<_> = t[1].fields.iter().map(|f| tables::shown(f, row.values.get(&f.id), &t)).collect();
        assert_eq!(shown, ["Colette", "18,5", "Lu", "28/02/2026", "Oui"]);
        // Rouvrir puis enregistrer sans rien toucher ne change rien.
        let before = note();
        shell.update_in(cx, |s, w, cx| s.ask_table_row(Some(&row.id), w, cx));
        assert_eq!((send(cx, &[], &[]), note()), (None, before));
        // Le lien mène à la ligne liée, qui ne peut pas partir tant qu’un livre la désigne.
        let colette = t[0].rows[0].id.clone();
        shell.update_in(cx, |s, w, cx| s.follow_table_link(&auteurs, &colette, w, cx));
        let refused = shell.read_with(cx, |s, cx| s.form.as_ref().unwrap().read(cx).build_venture(true, cx));
        assert_eq!(refused.unwrap_err(), tables::LINKED);
        shell.update_in(cx, |s, w, cx| s.close_form(w, cx));
        // Le formulaire HTML exporté et ses réponses.
        shell.update(cx, |s, cx| s.export_table_form_to(&livres, dir.path().join("formulaire.html"), cx));
        assert_eq!(told(cx), (donnees::EXPORTED.into(), false));
        assert!(std::fs::read_to_string(dir.path().join("formulaire.html")).unwrap().contains("Fini le"));
        std::fs::write(dir.path().join("reponses.json"), "pas du JSON").unwrap();
        shell.update_in(cx, |s, w, cx| s.import_table_answers_from(&livres, &dir.path().join("reponses.json"), w, cx));
        settle(cx);
        assert!(told(cx).1);
        let answers = serde_json::json!({ "table": livres, "records": [{ "name": "Chéri", "values": { t[1].fields[0].id.clone(): colette } }] });
        std::fs::write(dir.path().join("reponses.json"), answers.to_string()).unwrap();
        shell.update_in(cx, |s, w, cx| s.import_table_answers_from(&livres, &dir.path().join("reponses.json"), w, cx));
        settle(cx);
        assert_eq!((told(cx), all()[1].rows.len()), (("Réponses ajoutées".into(), false), 2));
        // Le dock quitte l’écran et le retrouve ; y retourner depuis l’Atelier mène à l’accueil.
        shell.update_in(cx, |s, w, cx| {
            s.go(View::Notes, w, cx);
            s.go_back_to(View::Projets, w, cx);
            assert!(s.projets.tables.is_some());
            s.go_back_to(View::Projets, w, cx);
            assert!(s.projets.tables.is_none());
        });
        // Un article : la page choisie devient du texte, la note s’ouvre dans « Références ».
        let page = dir.path().join("Le prisme.html");
        std::fs::write(&page, "<html><head><script>vole()</script></head><body><h1>Le prisme</h1><p>La lumière blanche se sépare.</p></body></html>").unwrap();
        shell.update_in(cx, |s, w, cx| s.ask_article(w, cx));
        let form = shell.read_with(cx, |s, _| s.form.clone()).unwrap();
        form.update(cx, |f, cx| f.load_article(&page, cx));
        assert_eq!(send(cx, &[(1, "javascript:vole()")], &[]).as_deref(), Some(asterelle_studios::article::BAD_LINK));
        assert_eq!(send(cx, &[(1, "https://exemple.fr/prisme")], &[]), None);
        let kept = std::fs::read_to_string(coffre.join("Références/Le prisme.md")).unwrap();
        assert!(kept.contains("La lumière blanche se sépare.") && kept.contains("https://exemple.fr/prisme") && !kept.contains("vole"), "{kept}");
        assert!(shell.read_with(cx, |s, _| s.view == View::Notes && s.vault.note(s.note).path == "Références/Le prisme.md"));
    }

    /// « Outils des notes » : lien vers un bloc, retour sur ce bloc, versions, sections, doublons
    /// et cartes de l’Atlas, sur un coffre du disque.
    #[gpui::test]
    fn note_tools_link_blocks_restore_versions_and_keep_atlas_maps(cx: &mut TestAppContext) {
        use outils_notes::{SavedMap, Tool};
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(coffre.join("Cours")).unwrap();
        let lumiere = "# Lumière\n\nLa lumière file droit.\n\n## Miroirs\n\nAngle égal\n";
        std::fs::write(coffre.join("Cours/Lumière.md"), lumiere).unwrap();
        std::fs::write(coffre.join("Cours/Lumiere copie.md"), lumiere).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n\n[[Lumière]] #physique\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let read = |name: &str| std::fs::read_to_string(coffre.join(name)).unwrap();
        let told = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.notice.as_ref().map(|n| (n.text.to_string(), n.problem)).unwrap_or_default());
        // Sans note ouverte : l’écran s’ouvre sur les cartes.
        shell.update_in(cx, |s, w, cx| s.open_note_tools(None, w, cx));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.tools.as_ref().map(|t| (t.tool, t.note.clone()))), Some((Tool::Maps, None)));
        shell.update_in(cx, |s, w, cx| s.close_note_tools(w, cx));
        // Avec une note : un bloc reçoit son repère, son lien part dans le presse-papiers.
        shell.update_in(cx, |s, w, cx| {
            s.open_path("Cours/Lumière.md", w, cx);
            s.open_note_tools(None, w, cx);
        });
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.link_note_block(2, w, cx));
        settle(cx);
        let marked = read("Cours/Lumière.md");
        let id = marked.split("file droit. ^").nth(1).unwrap().split('\n').next().unwrap().to_owned();
        assert!(id.starts_with("bloc-") && id.len() == 13, "{id}");
        assert_eq!(cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text())), Some(format!("[[Cours/Lumière#^{id}]]")));
        // Le même bloc garde son repère : le fichier ne bouge plus.
        shell.update_in(cx, |s, w, cx| s.link_note_block(2, w, cx));
        settle(cx);
        assert_eq!((read("Cours/Lumière.md"), told(cx)), (marked.clone(), ("Lien du bloc copié".into(), false)));
        // Le texte remplacé est dans l’historique ; le reprendre y range le texte actuel.
        shell.update(cx, |s, cx| s.pick_note_tool(Tool::Versions, cx));
        settle(cx);
        settle(cx);
        let versions = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.projets.tools.as_ref().unwrap().versions.clone().unwrap_or_default());
        let old = versions(cx);
        assert_eq!(old.iter().map(|v| v.text.as_str()).collect::<Vec<_>>(), [lumiere]);
        shell.update(cx, |s, cx| s.read_note_version(Some(&old[0].rev), cx));
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.restore_note_version(w, cx));
        settle(cx);
        settle(cx);
        assert_eq!(read("Cours/Lumière.md"), lumiere);
        assert!(versions(cx).iter().any(|v| v.text == marked), "le texte remplacé reste lisible");
        // Une section passe d’une note à l’autre.
        shell.update_in(cx, |s, w, cx| {
            s.pick_note_tool(Tool::Sections, cx);
            let part = asterelle_core::blocks::block_sections(lumiere).into_iter().find(|b| b.title == "Miroirs").unwrap();
            s.keep_note_section(&part, w, cx);
        });
        settle(cx);
        let kept = asterelle_studios::note_tools::sections(&read(asterelle_studios::note_tools::SECTIONS)).unwrap();
        assert_eq!(kept[0].title, "Miroirs");
        shell.update_in(cx, |s, w, cx| {
            s.close_note_tools(w, cx);
            s.open_path("Accueil.md", w, cx);
            s.open_note_tools(Some(Tool::Sections), w, cx);
            s.append_note_section(&kept[0].id, w, cx);
        });
        settle(cx);
        assert!(read("Accueil.md").ends_with("## Miroirs\n\nAngle égal\n"), "{}", read("Accueil.md"));
        // Une carte ne garde que ses notes ; sans note, elle est refusée.
        let kept_notes = |cx: &mut gpui::VisualTestContext| shell.update(cx, |s, _| s.atlas_map_mask().map(|m| m.iter().filter(|k| **k).count()));
        shell.update_in(cx, |s, w, cx| {
            s.type_atlas_map(&SavedMap { name: "Vide".into(), text: "introuvable".into(), ..Default::default() }, cx);
            s.create_atlas_map(w, cx);
        });
        assert_eq!(told(cx), (outils_notes::MAP_NEEDS.into(), true));
        shell.update_in(cx, |s, w, cx| {
            s.type_atlas_map(&SavedMap { name: "Optique".into(), folder: "Cours".into(), ..Default::default() }, cx);
            s.create_atlas_map(w, cx);
        });
        settle(cx);
        assert_eq!(kept_notes(cx), Some(2));
        shell.update_in(cx, |s, w, cx| {
            assert!(s.view == View::Atlas && s.projets.tools.is_none());
            assert_eq!(s.atlas_maps().len(), 1);
            let id = s.atlas_maps()[0].id.clone();
            s.remove_atlas_map(&id, cx);
            assert!(s.atlas.map.is_none() && s.atlas_maps().is_empty());
            s.open_note_tools(Some(Tool::Duplicates), w, cx);
        });
        settle(cx);
        // Un lien suivi depuis une note mène au bloc ; un lien perdu le dit.
        shell.update_in(cx, |s, w, cx| {
            s.open_path("Accueil.md", w, cx);
            s.follow_link("note:Cours/Lumière#Miroirs", w, cx);
            assert_eq!(s.vault.note(s.note).path, "Cours/Lumière.md");
            s.follow_link("note:Nulle part", w, cx);
        });
        settle(cx);
        assert!(told(cx).1);
    }

    #[gpui::test]
    fn reference_documents_are_kept_read_marked_and_turned_into_notes(cx: &mut TestAppContext) {
        use asterelle_studios::library;
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        std::fs::create_dir_all(&coffre).unwrap();
        std::fs::write(coffre.join("Accueil.md"), "# Accueil\n").unwrap();
        let (shell, cx) = profile_shell(cx, dir.path());
        shell.update_in(cx, |s, w, cx| s.use_vault(coffre.clone(), false, w, cx));
        cx.run_until_parked();
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        let status = |cx: &mut gpui::VisualTestContext| shell.read_with(cx, |s, _| s.projets.library.as_ref().and_then(|st| st.status.clone()).map(|(t, p)| (t.to_string(), p)));
        shell.update_in(cx, |s, w, cx| s.go(View::Notes, w, cx));
        shell.update_in(cx, |s, w, cx| s.open_library(w, cx));
        settle(cx);
        let pdf = library::sample_pdf(&[&[(24, "Optique"), (12, "La lumière se propage en ligne droite.")], &[(12, "L’indice du verre vaut 1,5.")], &[]]);
        shell.update(cx, |s, cx| s.import_library_document("Physique 1re.pdf".into(), pdf, cx));
        settle(cx);
        assert_eq!(status(cx), Some((bibliotheque::SAVED_PDF.into(), false)));
        shell.read_with(cx, |s, _| {
            assert!(s.library_ready());
            let d = s.library_document().unwrap();
            assert_eq!((d.title.as_str(), d.count, d.text(2)), ("Physique 1re", 3, "L’indice du verre vaut 1,5."));
        });
        // Un fichier refusé laisse la bibliothèque comme elle était.
        shell.update(cx, |s, cx| s.import_library_document("liste.txt".into(), b"du texte, rien qu'un peu de texte".to_vec(), cx));
        settle(cx);
        assert_eq!(status(cx), Some((library::BAD_KIND.into(), true)));
        assert_eq!(shell.read_with(cx, |s, _| s.projets.library.as_ref().unwrap().rows.len()), 1);
        // Un clic sur la page choisit la place de l’annotation.
        let paper = cx.debug_bounds("page-document").expect("page affichée");
        cx.simulate_click(paper.origin + gpui::point(paper.size.width * 0.25, paper.size.height * 0.1), gpui::Modifiers::none());
        settle(cx);
        cx.simulate_input("À apprendre");
        settle(cx);
        shell.update_in(cx, |s, w, cx| s.annotate_library_page(w, cx));
        let marks = shell.read_with(cx, |s, _| s.library_document().unwrap().marks.clone());
        assert_eq!(marks, [library::Mark { x: 25, y: 10, text: "À apprendre".into(), page: 1 }]);
        // Le numéro tapé tourne la page ; un numéro hors du document ne fait rien.
        let number = shell.read_with(cx, |s, _| s.projets.library.as_ref().unwrap().reader.as_ref().unwrap().number.clone());
        for (typed, page) in [("2", 2), ("9", 2)] {
            number.update(cx, |e, cx| e.set_text(typed, cx));
            settle(cx);
            assert_eq!(shell.read_with(cx, |s, _| s.projets.library.as_ref().unwrap().reader.as_ref().unwrap().page), page);
        }
        shell.update(cx, |s, cx| s.tag_library_document("Première, optique", cx));
        shell.update_in(cx, |s, w, cx| s.close_library(w, cx));
        settle(cx);
        assert!(shell.read_with(cx, |s, _| s.view == View::Notes && s.projets.library.is_none()), "retour à l’écran de départ");
        // Rouverte, la bibliothèque a tout gardé, et la recherche ouvre la bonne page.
        shell.update_in(cx, |s, w, cx| s.open_library(w, cx));
        shell.update(cx, |s, cx| s.search_library("INDICE verre", cx));
        settle(cx);
        let row = cx.debug_bounds("document-0").expect("document trouvé");
        cx.simulate_click(row.center(), gpui::Modifiers::none());
        settle(cx);
        shell.read_with(cx, |s, _| {
            let d = s.library_document().unwrap();
            assert_eq!((d.tags.as_str(), d.marks.len()), ("Première, optique", 1));
            assert_eq!(s.projets.library.as_ref().unwrap().reader.as_ref().unwrap().page, 2);
        });
        // La page devient une note, sans écraser la première.
        for name in ["Physique 1re - page 2.md", "Physique 1re - page 2 2.md"] {
            shell.update_in(cx, |s, w, cx| s.open_library(w, cx));
            let id = shell.read_with(cx, |s, _| s.projets.library.as_ref().unwrap().rows[0].id.clone());
            shell.update(cx, |s, cx| s.read_library_document(&id, 2, cx));
            settle(cx);
            shell.update_in(cx, |s, w, cx| s.note_from_library_page(w, cx));
            settle(cx);
            let text = std::fs::read_to_string(coffre.join("Références").join(name)).unwrap_or_else(|_| panic!("{name} : {:?}", std::fs::read_dir(coffre.join("Références")).map(|d| d.flatten().map(|e| e.file_name()).collect::<Vec<_>>())));
            assert_eq!(text, "# Physique 1re · page 2\n\nL’indice du verre vaut 1,5.\n");
        }
        assert!(shell.read_with(cx, |s, _| s.view == View::Notes));
        // Le coffre ne contient que des notes : le PDF vit dans le profil.
        assert_eq!(std::fs::read_dir(&coffre).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x != "md")).count(), 0);
    }
}
