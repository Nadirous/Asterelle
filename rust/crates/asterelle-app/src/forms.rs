//! Feuilles de formulaire : nouvelle note, renommer, corbeille, rendez-vous,
//! capture rapide. Chacune a un pied toujours visible et valide au clavier
//! (Entrée dans un champ, Échap pour fermer).

use asterelle_core::NoteId;
use asterelle_core::agenda::{self, Event, Repeat};
use asterelle_studios::game_tests::{self, Sheet};
use asterelle_studios::projects::{self, TEMPLATES, Template};
use asterelle_studios::{business, carnet, drawing, levels, montage, portfolio, study};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, sheet_layout};
use asterelle_ui::editor::{Newline, TextEditor};
use asterelle_ui::theme::{ActiveTheme, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Submit {
    /// Réponse de Claude à garder dans `folder`.
    ClaudeResult { folder: String, title: String, reply: String },
    /// Consigne découpée, à relire avant d’ajouter les tâches.
    StepsReview { path: String, source: String, steps: Vec<String> },
    ProjectFiles(crate::fichiers_projet::Act),
    /// Fiche d’un carnet de projet (collection, champs saisis).
    Carnet {
        collection: &'static str,
        fields: carnet::Fields,
    },
    /// Fiche du carnet « Essais du jeu » (`sheet` vide : questions d’entretien).
    GameTest {
        sheet: Option<Sheet>,
        fields: game_tests::Fields,
    },
    RobloxPlace {
        label: String,
        place: String,
    },
    /// Listes de routines du tableau des tâches (lignes séparées par « ; »).
    Routines {
        lists: [String; 2],
    },
    /// Carnet de prévision mis à jour et validé.
    Forecast {
        book: Box<asterelle_studios::forecast::Book>,
    },
    /// Budget du projet mis à jour (`base` : carnet à l’ouverture du formulaire ; `on` : date du mouvement).
    Budget {
        base: Box<asterelle_studios::budget::Book>,
        book: Box<asterelle_studios::budget::Book>,
        on: Option<String>,
    },
    /// Inventaire du projet mis à jour (`base` : inventaire à l’ouverture du formulaire).
    Stock {
        base: Box<asterelle_studios::inventory::Book>,
        book: Box<asterelle_studios::inventory::Book>,
    },
    /// Cahier de devoirs mis à jour (`base` : cahier à l’ouverture du formulaire).
    Homework {
        base: Box<serde_json::Value>,
        book: Box<serde_json::Value>,
        op: &'static str,
        id: String,
    },
    /// Note réécrite avec sa tâche ajoutée ou modifiée.
    Task {
        source: Box<crate::taches::Source>,
        text: String,
        created: bool,
    },
    /// Créneau à réserver pour une tâche.
    TaskSlot {
        source: Box<crate::taches::Source>,
        day: String,
        time: String,
        slot: asterelle_studios::planner::Slot,
    },
    /// Fiche de l’Atelier 2D : niveau lu à l’ouverture et résultat.
    Level {
        base: Box<asterelle_studios::levels::Level>,
        done: crate::atelier2d_fiches::Done,
    },
    /// Paquet de cartes modifié par un formulaire de révision.
    Study {
        base: Box<study::Deck>,
        outcome: crate::revisions_fiches::Outcome,
    },
    /// Toile de dessin modifiée ou exportée (`base` : toile à l’ouverture du formulaire).
    Drawing {
        base: Box<drawing::Drawing>,
        outcome: crate::dessin_fiches::Outcome,
    },
    /// Scène 3D modifiée (`base` : scène à l’ouverture du formulaire).
    Scene {
        base: Box<serde_json::Value>,
        book: Box<serde_json::Value>,
        select: Option<String>,
    },
    /// Mise en page modifiée (`base` : document à l’ouverture du formulaire).
    Layout {
        base: Box<asterelle_studios::layout::Book>,
        outcome: Box<asterelle_studios::layout::Outcome>,
    },
    /// « Banque et administration » enregistrée (`base` : budget à l’ouverture du formulaire).
    Finance {
        base: Box<asterelle_studios::budget::Book>,
        data: Box<serde_json::Value>,
        active: Option<String>,
    },
    /// Relevé contrôlé, à valider.
    /// Carnet d’équipe, écrit s’il n’a pas changé ; `check` : bloc commenté à retrouver.
    Team {
        base: Box<Value>,
        book: Box<Value>,
        active: Option<String>,
        check: Option<(String, String)>,
    },
    /// Changement des « Tables de données ».
    Tables(Box<asterelle_studios::tables::Edit>),
    /// « Garder un article » : titre et note prête.
    Article { title: String, text: String },
    /// « Créer le fichier d’invitation » (fin au format `datetime-local`).
    Share {
        title: String,
        role: String,
        expires: String,
        host: String,
    },
    /// Partie `venture` du cahier de tests, écrite si le cahier n’a pas changé.
    Venture {
        base: Box<Value>,
        data: Box<Value>,
        active: Option<String>,
        done: &'static str,
    },
    FinancePreview {
        base: Box<asterelle_studios::budget::Book>,
        entries: Vec<serde_json::Value>,
        duplicates: usize,
    },
    /// « Comparer deux couples de polices ».
    LayoutPair {
        title: String,
        body: String,
    },
    /// Achat simulé dans les enveloppes du mois.
    BudgetSimulation {
        movements: Vec<asterelle_studios::budget::Movement>,
    },
    Version {
        name: String,
        kind: String,
    },
    VersionRestore,
    NewNote {
        folder: String,
        title: String,
    },
    Rename {
        note: NoteId,
        to: String,
    },
    Trash {
        note: NoteId,
    },
    Event(Box<Event>),
    DeleteEvent(String),
    /// Suppression confirmée (« Confirmer la suppression des rendez-vous »).
    DeleteEventNow(String),
    /// Texte d’une feuille de personnalisation (`target` : profile, name:…, shortcut:…:…, quietFrom, quietTo).
    PrefText {
        target: String,
        text: String,
    },
    Capture {
        text: String,
    },
    Backup {
        passphrase: String,
        hours: u32,
    },
    Restore {
        passphrase: String,
    },
    NewProject {
        title: String,
        template: Template,
    },
    AddTask {
        path: String,
        title: String,
        due: Option<String>,
    },
    Steps {
        path: String,
        steps: Vec<String>,
        /// Révision de la fiche relue ; absente dans un coffre en mémoire.
        rev: Option<String>,
    },
    NewLevel {
        title: String,
        width: usize,
        height: usize,
        starter: bool,
    },
    StudyCard {
        id: Option<String>,
        card: Box<study::CardForm>,
    },
    NewDrawing {
        title: String,
        width: i64,
        height: i64,
        dpi: i64,
    },
    /// Élément du carnet de montage, validé comme la 0.8.2 (`remove` : « Retirer »).
    /// Fiche du carnet de tournage ; sans fiche, elle est retirée.
    Shoot {
        part: asterelle_studios::montage_shoot::Part,
        id: Option<String>,
        sheet: Option<Box<Value>>,
    },
    Montage {
        track: Track,
        id: Option<String>,
        item: Value,
        remove: bool,
    },
    /// Export des chapitres (`chapters`) ou des sous-titres, pour une vidéo de `duration` ms.
    MontageExport {
        chapters: bool,
        duration: i64,
    },
    /// Formulaire du cahier de tests, déjà vérifié sur le cahier ouvert.
    Business {
        op: business::Operation,
        fields: Vec<(String, String)>,
    },
    /// « Exporter le bilan ».
    BusinessReport {
        limits: String,
        questions: String,
    },
    /// Formulaire du portefeuille, déjà vérifié sur le portefeuille ouvert : textes saisis et clés choisies.
    Portfolio {
        op: PortfolioOp,
        id: Option<String>,
        values: Vec<String>,
        picks: Vec<String>,
        remove: bool,
    },
}

/// Formulaires du portefeuille de projets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortfolioOp {
    /// Projet suivi (`id` : chemin du projet modifié).
    Item,
    Capacity,
    Edge,
    /// Modèle de rôles (`id` : identifiant du modèle modifié).
    Template,
    /// Fiche de rôles créée dans un projet (`id` : modèle utilisé).
    Apply,
}

/// Liste de choix d’un formulaire : titre, options (clé, libellé), option choisie.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub title: String,
    pub options: Vec<(String, String)>,
    pub selected: usize,
}

/// Piste du carnet de montage modifiée par un formulaire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Markers,
    Shots,
    Cuts,
    Titles,
    Subtitles,
}

pub enum FormEvent {
    Close,
    Submit(Submit),
    /// Heures libres demandées par la feuille « Réserver du temps ».
    FindSlots,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// « Garder la réponse de Claude » : boîte de réception ou dossier d’un projet.
    ClaudeResult { title: String, reply: String, place: Choice },
    ProjectFiles(Box<crate::fichiers_projet::Sheet>),
    /// Fiche d’un carnet de projet : champs `(clé, valeur)`, listes de choix `(clé, choix)`.
    Carnet {
        carnet: crate::carnets::Carnet,
        collection: &'static str,
        id: Option<String>,
        title: String,
        values: Vec<(SharedString, String)>,
        choices: Vec<(&'static str, Choice)>,
        /// Valeurs fixes envoyées avec la fiche (scène d’un choix du récit).
        hidden: Vec<(&'static str, String)>,
        /// Libellés des champs absents de la description du carnet (traductions).
        labels: Vec<(SharedString, String)>,
        book: Box<Value>,
    },
    /// Fiche du carnet « Essais du jeu » : champs `(clé, valeur)`, listes de choix `(clé, choix)`.
    GameTest {
        sheet: Option<Sheet>,
        id: Option<String>,
        values: Vec<(&'static str, String)>,
        choices: Vec<(&'static str, Choice)>,
        book: Box<Value>,
    },
    /// « Ajouter une place de test » d’un projet Roblox.
    RobloxPlace,
    /// « Personnaliser les listes » du tableau des tâches.
    Routines {
        values: [String; 2],
    },
    /// Élément des prévisions du projet (`tab` : assumptions, projection, risks, tasks, criteria, options).
    Forecast {
        tab: &'static str,
        id: Option<String>,
        /// Libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, bool)>,
        choices: Vec<Choice>,
        /// Cases à cocher : identifiant (vide pour « Jalon terminé »), libellé, état.
        toggles: Vec<(String, String, bool)>,
        book: Box<asterelle_studios::forecast::Book>,
    },
    /// Commande du budget du projet (`op` : opening, envelope, entry, recurring, settle, simulate).
    Budget {
        op: &'static str,
        title: String,
        id: String,
        due: String,
        month: String,
        /// Clé, libellé, valeur, indication.
        inputs: Vec<crate::budget::Input>,
        hidden: Vec<(String, String)>,
        choices: Vec<(String, Choice)>,
        notes: Vec<String>,
        confirm: &'static str,
        book: Box<asterelle_studios::budget::Book>,
        today: String,
    },
    /// Article, emplacement ou mouvement de l’inventaire (`op` : item, place, move).
    /// Commande de la scène 3D (`editor` de la 0.8.2).
    Scene {
        op: &'static str,
        id: String,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        notes: Vec<String>,
        confirm: &'static str,
        /// « Retirer la note ».
        removable: bool,
        book: Box<serde_json::Value>,
    },
    /// Fiche de l’Atelier 2D (`atelier2d_fiches`).
    Level {
        op: &'static str,
        id: String,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        toggles: Vec<(String, String, bool)>,
        notes: Vec<String>,
        confirm: &'static str,
        /// Libellé du bouton de retrait.
        removable: Option<&'static str>,
        at: crate::atelier2d_fiches::Spots,
        file: crate::atelier2d_fiches::Picked,
        base: Box<asterelle_studios::levels::Level>,
    },
    /// Calque, groupe, export, référence, cadrage ou livrable d’une toile.
    Drawing {
        op: &'static str,
        /// Calque modifié.
        id: String,
        title: String,
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        notes: Vec<String>,
        confirm: &'static str,
        /// Image déjà préparée d’une référence.
        file: Option<String>,
        base: Box<drawing::Drawing>,
    },
    /// Import, intervalles, examen, carte audio ou préparation d’une épreuve.
    Study {
        op: &'static str,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        toggles: Vec<(String, String, bool)>,
        notes: Vec<String>,
        confirm: &'static str,
        set: Box<crate::revisions_fiches::Setting>,
        base: Box<study::Deck>,
    },
    /// Commande du cahier de devoirs (`openForm` de la 0.8.2).
    Homework {
        op: &'static str,
        work: String,
        kind: String,
        id: String,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        /// Consignes repérées : index, texte, cochée.
        toggles: Vec<(String, String, bool)>,
        notes: Vec<String>,
        /// Fiche existante que l’on peut retirer.
        removable: bool,
        confirm: &'static str,
        book: Box<serde_json::Value>,
        today: String,
    },
    /// Tâche d’une note (`op` : create, edit) ou créneau à lui réserver (slot).
    Planner {
        op: &'static str,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        toggles: Vec<(String, String, bool)>,
        notes: Vec<String>,
        confirm: &'static str,
        source: Box<crate::taches::Source>,
        /// Heures libres trouvées pour ce jour.
        found: Option<Vec<String>>,
    },
    /// Formulaire de l’atelier de mise en page (`op` : board, object, identity, pairs, story, distribute, key, marker, duration).
    Layout {
        op: &'static str,
        target: String,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        confirm: &'static str,
        removable: bool,
        base: Box<asterelle_studios::layout::Book>,
        board: String,
        object: String,
        checked: Vec<String>,
    },
    /// Fiche de « Banque et administration » (`op` : edit, confirm, match, split).
    Finance {
        op: &'static str,
        tab: &'static str,
        id: String,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        /// Cases : clé, libellé, état.
        toggles: Vec<(String, String, bool)>,
        notes: Vec<String>,
        confirm: &'static str,
        removable: bool,
        base: Box<asterelle_studios::budget::Book>,
        /// Transactions contrôlées, en attente de « Valider l’import ».
        staged: Vec<serde_json::Value>,
    },
    /// Fiche ou message du « Travail d’équipe » (`op` : edit, thread, reply, vote).
    Team {
        op: &'static str,
        tab: &'static str,
        id: String,
        title: String,
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        notes: Vec<String>,
        confirm: String,
        /// Carnet lu à l’ouverture.
        base: Box<Value>,
    },
    /// Fiche de « Développer mon activité » (`op` : edit, stages, line, landing).
    Venture {
        op: &'static str,
        tool: &'static str,
        id: String,
        title: String,
        /// Clé, libellé, valeur, plusieurs lignes.
        values: Vec<(String, String, String, bool)>,
        choices: Vec<(String, Choice)>,
        notes: Vec<String>,
        confirm: String,
        removable: bool,
        /// Cahier lu à l’ouverture.
        base: Box<Value>,
        today: String,
    },
    Stock {
        op: &'static str,
        item: Option<String>,
        title: String,
        /// Clé, libellé, valeur.
        inputs: Vec<(String, String, String)>,
        choices: Vec<(String, Choice)>,
        book: Box<asterelle_studios::inventory::Book>,
    },
    /// « Enregistrer un point de retour » : nom et type de version.
    Version {
        kind: Choice,
    },
    /// Confirmation de la restauration des fichiers choisis (chemins dans le projet).
    VersionRestore {
        files: Vec<String>,
    },
    NewNote,
    Rename {
        note: NoteId,
        path: String,
    },
    Trash {
        note: NoteId,
        title: String,
    },
    /// « Supprimer le rendez-vous » quand la confirmation est demandée.
    EventDelete {
        id: String,
        title: String,
    },
    /// Une valeur texte de « Personnaliser Asterelle ».
    PrefText {
        target: String,
        label: &'static str,
        value: String,
        values: Box<serde_json::Value>,
        system: String,
        names: Vec<String>,
    },
    Event {
        existing: Option<Box<Event>>,
        day: String,
    },
    Capture {
        rules: Vec<asterelle_studios::inbox::Rule>,
    },
    /// Activer les sauvegardes chiffrées : phrase secrète, fréquence.
    Backup,
    Restore,
    /// Nouveau projet, avec un modèle déjà choisi ou non.
    NewProject {
        template: Option<Template>,
    },
    /// Tâche ajoutée en tête de la fiche d’un projet.
    AddTask {
        path: String,
    },
    /// « Relire les étapes » : une ligne modifiable par étape ; `rev` : fiche lue à l’ouverture.
    StepsReview {
        path: String,
        rev: Option<String>,
        source: String,
        steps: Vec<String>,
    },
    /// « Découper une consigne » en étapes.
    Steps {
        path: String,
    },
    /// Nouveau niveau de l’Atelier 2D : nom, taille, modèle de départ.
    NewLevel,
    /// Carte de révision, neuve (`id` vide) ou à modifier.
    StudyCard {
        id: Option<String>,
        card: Box<study::CardForm>,
    },
    /// Nouvelle toile de l’atelier de dessin : nom, taille, résolution.
    NewDrawing,
    /// Repère, plan, extrait ou sous-titre : `values` remplit les champs, `variant_b` la version.
    Montage {
        track: Track,
        id: Option<String>,
        values: Vec<String>,
        variant_b: bool,
    },
    /// Durée de la vidéo pour exporter chapitres ou sous-titres.
    MontageExport {
        chapters: bool,
        duration: String,
    },
    /// Formulaire du portefeuille de projets.
    Portfolio {
        op: PortfolioOp,
        id: Option<String>,
        values: Vec<String>,
        choices: Vec<Choice>,
        book: Box<portfolio::Book>,
    },
    /// Hypothèse, élément observé, essai, mesure ou décision du cahier de tests (`op` vide : bilan).
    Business {
        op: Option<business::Operation>,
        id: Option<String>,
        hypothesis: String,
        values: Vec<String>,
        choice: usize,
        note: String,
        book: Box<Value>,
    },
}

pub struct Form {
    pub kind: Kind,
    pub(crate) fields: Vec<(SharedString, Entity<TextEditor>)>,
    /// Répétition choisie pour un rendez-vous : aucune, chaque jour, semaine, mois.
    repeat: usize,
    /// Option choisie dans chaque liste de choix (`Kind::Portfolio`).
    picks: Vec<usize>,
    pub error: Option<SharedString>,
    focus: FocusHandle,
    focused_once: bool,
}

impl EventEmitter<FormEvent> for Form {}

impl Focusable for Form {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Fréquences proposées par la 0.8.3, en heures.
const HOURS: [(u32, &str); 3] = [(1, "Toutes les heures"), (6, "Toutes les 6 heures"), (24, "Chaque jour")];

const REPEATS: [(&str, &str); 4] = [("", "Une fois"), ("daily", "Chaque jour"), ("weekly", "Chaque semaine"), ("monthly", "Chaque mois")];

impl Form {
    pub fn new(kind: Kind, cx: &mut Context<Self>) -> Self {
        let mut make = |label: &str, text: &str, placeholder: &str| -> (SharedString, Entity<TextEditor>) {
            let placeholder = placeholder.to_owned();
            (label.to_owned().into(), cx.new(|cx| TextEditor::new(text, cx).single_line(placeholder)))
        };
        let mut repeat = 0;
        if let Kind::NewProject { template } = &kind {
            repeat = template.and_then(|t| TEMPLATES.iter().position(|x| *x == t)).unwrap_or(usize::MAX);
        }
        let fields = match &kind {
            Kind::GameTest { sheet, values, .. } => game_editors(*sheet, values, cx),
            Kind::Carnet { carnet, collection, values, labels, .. } => carnet_editors(carnet.fields(collection), values, labels, cx),
            Kind::NewProject { .. } => vec![make("Nom du projet", "", "Mon projet")],
            Kind::AddTask { .. } => vec![make("Tâche", "", "Prochaine action"), make("Échéance", "", "AAAA-MM-JJ, facultatif")],
            Kind::StepsReview { steps, .. } => steps.iter().enumerate().map(|(i, s)| make(&format!("Étape {}", i + 1), s, "Laisse vide pour retirer l’étape")).collect(),
            Kind::Steps { .. } => vec![make("Consigne", "", "Colle la consigne : une étape par phrase")],
            Kind::NewLevel => vec![make("Nom du niveau", "", "Mon niveau"), make("Largeur", "18", "6 à 40"), make("Hauteur", "12", "6 à 40")],
            Kind::Montage { track, values, variant_b, .. } => {
                repeat = usize::from(*variant_b);
                let v = |i: usize| values.get(i).cloned().unwrap_or_default();
                match track {
                    Track::Markers => vec![make("Titre", &v(0), "Refrain, interview…"), make("Position (secondes)", &v(1), "0 à 86 400")],
                    Track::Shots => vec![
                        make("Titre", &v(0), "Plan large du toit"),
                        make("Durée cible (secondes)", &v(1), "5"),
                        make("Lieu de tournage", &v(2), "Facultatif"),
                        make("Mots-clés ou annotation", &v(3), "Facultatif"),
                    ],
                    Track::Cuts => vec![make("Titre", &v(0), "Ouverture"), make("Début (s)", &v(1), "0"), make("Fin (s)", &v(2), "5")],
                    Track::Titles | Track::Subtitles => {
                        vec![make("Texte à lire", &v(0), "Ce qui est dit à l’écran"), make("Début (s)", &v(1), "0"), make("Fin (s)", &v(2), "3")]
                    }
                }
            }
            Kind::Portfolio { op, values, .. } => {
                let v = |i: usize| values.get(i).cloned().unwrap_or_default();
                match op {
                    PortfolioOp::Item => vec![
                        make("Objectif commun", &v(0), "Finir le prototype avant juin"),
                        make("Début prévu", &v(1), "AAAA-MM-JJ"),
                        make("Fin prévue", &v(2), "AAAA-MM-JJ"),
                        make("Heures par semaine", &v(3), "5"),
                    ],
                    PortfolioOp::Capacity => vec![make("Heures disponibles par semaine", &v(0), "35")],
                    PortfolioOp::Edge => vec![make("Raison du lien", "", "Pourquoi l’un attend l’autre, facultatif")],
                    PortfolioOp::Template => {
                        let name = make("Nom du modèle", &v(0), "Club vidéo");
                        let lines = cx.new(|cx| TextEditor::new(v(1), cx).placeholder("Cadrage | Lina | Caméra A"));
                        vec![name, ("Rôle | Personne | Mission".into(), lines)]
                    }
                    PortfolioOp::Apply => Vec::new(),
                }
            }
            Kind::Business { op, values, choice, note, .. } => {
                use business::Operation as O;
                repeat = *choice;
                let v = |i: usize| values.get(i).cloned().unwrap_or_default();
                match op {
                    Some(O::Hypothesis) => vec![
                        make("Hypothèse", &v(0), "Les étudiants paieraient une réparation"),
                        make("Ce qui reste à prouver", &v(1), "Ce qui te permettrait de le vérifier"),
                    ],
                    Some(O::Proof) => vec![
                        make("Ce que tu as observé", &v(0), "12 personnes intéressées"),
                        make("Source ou contexte", &v(1), "Sondage, rendez-vous, essai…"),
                        make("Date", &v(2), "AAAA-MM-JJ"),
                        make("Note liée", &v(3), "Chemin d’une note du coffre, facultatif"),
                    ],
                    Some(O::Trial) => vec![
                        make("Nom de l’essai", &v(0), "Stand du jeudi"),
                        make("Mesure à relever", &v(1), "Réparations payées"),
                        make("Unité (facultative)", &v(2), "vélos, €, %…"),
                        make("Seuil d’arrêt", &v(3), "2"),
                        make("Seuil de poursuite", &v(4), "8"),
                    ],
                    Some(O::Measure) => vec![
                        make(if note.is_empty() { "Résultat" } else { note.as_str() }, "", "Valeur relevée"),
                        make("Date", &v(1), "AAAA-MM-JJ"),
                        make("Contexte (facultatif)", "", "Météo, lieu, imprévu…"),
                    ],
                    Some(O::Decision) => vec![
                        make("Ce que tu changes", "", "Garder le jeudi"),
                        make("Pourquoi", "", "Ce que les mesures montrent"),
                        make("Prochaine action (facultative)", "", "Tester le mardi"),
                        make("Date", &v(3), "AAAA-MM-JJ"),
                    ],
                    None => vec![
                        make("Limites observées (facultatif)", "", "Ce que ces essais ne montrent pas"),
                        make("Questions à creuser (facultatif)", "", "Ce qu’il reste à vérifier"),
                    ],
                }
            }
            Kind::MontageExport { duration, .. } => vec![make("Durée de la vidéo (secondes)", duration, "Durée totale de la vidéo source")],
            Kind::NewDrawing => vec![
                make("Nom de la toile", "", "Ma toile"),
                make("Largeur (px)", "900", "16 à 2048"),
                make("Hauteur (px)", "600", "16 à 2048"),
                make("Résolution (ppp)", "96", "1 à 1 200"),
            ],
            Kind::StudyCard { card, .. } => {
                repeat = usize::from(card.cloze);
                let chapter = make("Chapitre", &card.chapter, "Général");
                let mut long = |label: &'static str, text: &str, hint: &'static str| (SharedString::from(label), cx.new(|cx| TextEditor::new(text, cx).placeholder(hint)));
                vec![
                    chapter,
                    long("Question ou texte à trous", &card.prompt, "Ce que tu veux retrouver"),
                    long("Réponse", &card.answer, "Réponse de référence"),
                    long("Indices facultatifs, un par ligne", &card.hints, "Premier indice"),
                    long("Phrase d’exemple", &card.context, "Facultative"),
                    long("Fausses réponses pour le QCM, une par ligne", &card.choices, "Lyon | Ce n’est pas la capitale"),
                ]
            }
            Kind::ClaudeResult { title, reply, .. } => vec![
                make("Titre de la note", title, "Titre de la note"),
                ("Réponse à garder".into(), cx.new(|cx| TextEditor::new(reply.clone(), cx).placeholder("Texte de la réponse"))),
            ],
            Kind::NewNote => vec![make("Titre", "", "Titre de la note"), make("Dossier", "", "Racine du coffre")],
            Kind::Rename { path, .. } => vec![make("Chemin", path.trim_end_matches(".md"), "Dossier/Titre")],
            Kind::Trash { .. } | Kind::EventDelete { .. } | Kind::ProjectFiles(_) => Vec::new(),
            Kind::PrefText { label, value, target, .. } => {
                let hint = if target.starts_with("quiet") { "HH:MM" } else if target.starts_with("shortcut") { "Alt+Shift+J" } else { "" };
                vec![make(label, value, hint)]
            }
            Kind::Event { existing, day } => {
                let e = existing.as_deref().cloned().unwrap_or_default();
                repeat = REPEATS.iter().position(|(k, _)| Some(*k) == e.repeat.as_ref().map(|r| r.frequency.as_str())).unwrap_or(0);
                let duration = if e.duration > 0 { e.duration.to_string() } else { String::new() };
                vec![
                    make("Titre", &e.title, "Cours, rendez-vous, rendu…"),
                    make("Jour", if e.day.is_empty() { day } else { &e.day }, "AAAA-MM-JJ"),
                    make("Heure", &e.time, "9h30, vide pour toute la journée"),
                    make("Durée en minutes", &duration, "60"),
                    make("Catégorie", &e.category, "Études, travail…"),
                ]
            }
            Kind::Backup => {
                repeat = 2;
                vec![
                    ("Phrase secrète".into(), cx.new(|cx| TextEditor::new("", cx).single_line("10 caractères au moins").secret())),
                    ("Confirmer la phrase".into(), cx.new(|cx| TextEditor::new("", cx).single_line("La même phrase").secret())),
                ]
            }
            Kind::Restore => {
                vec![("Phrase secrète de la sauvegarde".into(), cx.new(|cx| TextEditor::new("", cx).single_line("Phrase choisie à l’activation").secret()))]
            }
            Kind::Version { .. } => vec![("Nom de la version".into(), cx.new(|cx| TextEditor::new("", cx).single_line("Ex. Démo du jeudi")))],
            Kind::VersionRestore { .. } => Vec::new(),
            Kind::Forecast { values, .. } => values
                .iter()
                .map(|(label, value, long)| {
                    let editor = cx.new(|cx| {
                        if *long {
                            TextEditor::new(value.clone(), cx).placeholder(String::new())
                        } else {
                            TextEditor::new(value.clone(), cx).single_line(String::new())
                        }
                    });
                    (SharedString::from(label.clone()), editor)
                })
                .collect(),
            Kind::Budget { inputs, .. } => inputs.iter().map(|(_, label, value, hint)| make(label, value, hint)).collect(),
            Kind::Stock { inputs, .. } => inputs.iter().map(|(_, label, value)| make(label, value, "")).collect(),
            Kind::Homework { values, .. } | Kind::Planner { values, .. } | Kind::Scene { values, .. } | Kind::Level { values, .. } | Kind::Study { values, .. } | Kind::Drawing { values, .. } | Kind::Layout { values, .. } | Kind::Finance { values, .. } | Kind::Venture { values, .. } | Kind::Team { values, .. } => values
                .iter()
                .map(|(_, label, value, long)| {
                    let editor = cx.new(|cx| {
                        if *long {
                            TextEditor::new(value.clone(), cx).placeholder(String::new())
                        } else {
                            TextEditor::new(value.clone(), cx).single_line(String::new())
                        }
                    });
                    (label.clone().into(), editor)
                })
                .collect(),
            Kind::Routines { values } => {
                vec![make("Commencer la journée", &values[0], "Une étape ; une autre"), make("Clôturer la journée", &values[1], "Une étape ; une autre")]
            }
            Kind::RobloxPlace => vec![
                ("Nom affiché".into(), cx.new(|cx| TextEditor::new("", cx).single_line("Ex. Monde 2"))),
                ("Lien ou identifiant Roblox".into(), cx.new(|cx| TextEditor::new("", cx).single_line("Lien vers la place de test"))),
            ],
            Kind::Capture { .. } => vec![("Idée".into(), cx.new(|cx| TextEditor::new("", cx).single_line("Relire le chapitre 3")))],
        };
        let picks = match &kind {
            Kind::Portfolio { choices, .. } => choices.iter().map(|c| c.selected).collect(),
            Kind::GameTest { choices, .. } | Kind::Carnet { choices, .. } => choices.iter().map(|(_, c)| c.selected).collect(),
            Kind::Version { kind } | Kind::ClaudeResult { place: kind, .. } => vec![kind.selected],
            Kind::Forecast { choices, .. } => choices.iter().map(|c| c.selected).collect(),
            Kind::Budget { choices, .. }
            | Kind::Stock { choices, .. }
            | Kind::Homework { choices, .. }
            | Kind::Planner { choices, .. }
            | Kind::Scene { choices, .. }
            | Kind::Level { choices, .. }
            | Kind::Drawing { choices, .. }
            | Kind::Layout { choices, .. }
            | Kind::Finance { choices, .. }
            | Kind::Venture { choices, .. }
            | Kind::Team { choices, .. } => {
                choices.iter().map(|(_, c)| c.selected).collect()
            }
            _ => Vec::new(),
        };
        Self { kind, fields, repeat, picks, error: None, focus: cx.focus_handle(), focused_once: false }
    }

    fn text(&self, i: usize, cx: &App) -> String {
        self.fields.get(i).map(|(_, e)| e.read(cx).text().trim().to_owned()).unwrap_or_default()
    }

    /// Texte exact d’un champ (une phrase secrète garde ses espaces).
    fn raw(&self, i: usize, cx: &App) -> String {
        self.fields.get(i).map(|(_, e)| e.read(cx).text().to_owned()).unwrap_or_default()
    }

    /// Cherche les heures libres du jour saisi parmi les rendez-vous donnés par le Shell.
    pub fn find_slots(&mut self, events: impl Fn(&str) -> Vec<Event>, cx: &mut Context<Self>) {
        let [day, _, duration, before, after, from, to] = std::array::from_fn(|i| self.text(i, cx));
        let slots = if agenda::parse_day(&day).is_none() {
            Err("Choisis une date valide".to_owned())
        } else {
            asterelle_studios::planner::Slot::read(&duration, &before, &after)
                .and_then(|slot| asterelle_studios::planner::free_slots(&events(&day), &day, &from, &to, slot))
        };
        if let Kind::Planner { found, .. } = &mut self.kind {
            match slots {
                Ok(list) => (*found, self.error) = (Some(list), None),
                Err(e) => (*found, self.error) = (None, Some(e.into())),
            }
        }
        cx.notify();
    }

    /// Valide le formulaire et renvoie ce qu’il faut faire, ou un message d’erreur.
    pub fn build(&self, cx: &App) -> Result<Submit, String> {
        match &self.kind {
            Kind::ClaudeResult { place, .. } => {
                let (title, reply) = (self.text(0, cx).trim().to_owned(), self.text(1, cx).trim().to_owned());
                if title.is_empty() || title.chars().count() > 90 || title.contains(['/', '\\']) {
                    return Err("Saisis un titre de 90 caractères au plus, sans barre oblique.".into());
                }
                if reply.is_empty() {
                    return Err("Ajoute le texte à garder.".into());
                }
                let at = self.picks.first().copied().unwrap_or(place.selected);
                Ok(Submit::ClaudeResult { folder: place.options.get(at).map(|o| o.0.clone()).unwrap_or_default(), title, reply })
            }
            Kind::NewNote => {
                let title = self.text(0, cx);
                if title.is_empty() {
                    return Err("Donne un titre à la note".into());
                }
                Ok(Submit::NewNote { folder: self.text(1, cx).trim_matches('/').to_owned(), title })
            }
            Kind::Rename { note, path } => {
                let mut to = self.text(0, cx).trim_matches('/').to_owned();
                if !to.to_lowercase().ends_with(".md") {
                    to.push_str(".md");
                }
                if to == *path {
                    return Err("Choisis un nouveau nom".into());
                }
                asterelle_core::disk::validate_path(&to, true).map_err(|_| "Ce nom contient un caractère refusé par Windows".to_owned())?;
                Ok(Submit::Rename { note: *note, to })
            }
            Kind::Trash { note, .. } => Ok(Submit::Trash { note: *note }),
            Kind::ProjectFiles(sheet) => Ok(Submit::ProjectFiles(sheet.act())),
            Kind::EventDelete { id, .. } => Ok(Submit::DeleteEventNow(id.clone())),
            Kind::PrefText { target, values, system, names, .. } => {
                let text = self.text(0, cx);
                if target == "profile" {
                    let name = asterelle_core::preferences::short_name(Some(&serde_json::json!(text)));
                    if name.is_empty() {
                        return Err(asterelle_core::preferences::NO_PROFILE_NAME.into());
                    }
                    if names.iter().filter(|n| **n != name).count() >= 20 {
                        return Err(asterelle_core::preferences::TOO_MANY_PROFILES.into());
                    }
                    return Ok(Submit::PrefText { target: target.clone(), text: name });
                }
                if let Some(rest) = target.strip_prefix("shortcut:") {
                    let (space, id) = rest.split_once(':').unwrap_or((rest, ""));
                    let combo = asterelle_core::preferences::check_shortcut(values, space, id, &text, system)?;
                    return Ok(Submit::PrefText { target: target.clone(), text: combo.unwrap_or_default() });
                }
                if target.starts_with("quiet") && !text.is_empty() {
                    let ok = text.len() == 5
                        && text.as_bytes()[2] == b':'
                        && text[..2].parse::<u8>().is_ok_and(|h| h < 24)
                        && text[3..].parse::<u8>().is_ok_and(|m| m < 60);
                    if !ok {
                        return Err("Indique une heure au format HH:MM, par exemple 22:00.".into());
                    }
                }
                let text = if target.starts_with("name:") { asterelle_core::preferences::short_name(Some(&serde_json::json!(text))) } else { text };
                Ok(Submit::PrefText { target: target.clone(), text })
            }
            Kind::Event { existing, .. } => {
                let duration = match self.text(3, cx) {
                    d if d.is_empty() => 0,
                    d => d.parse::<u32>().map_err(|_| "La durée est un nombre de minutes".to_owned())?,
                };
                let base = existing.as_deref().cloned().unwrap_or_else(|| Event { id: uuid_like(), ..Default::default() });
                let frequency = REPEATS[self.repeat].0;
                let repeat =
                    (!frequency.is_empty()).then(|| Repeat { frequency: frequency.into(), interval: 1.into(), ..base.repeat.clone().unwrap_or_default() });
                let time = match self.text(2, cx) {
                    t if t.is_empty() => t,
                    t => clock(&t).ok_or_else(|| "L’heure s’écrit 9h, 9h30 ou 09:30".to_owned())?,
                };
                let event = Event { title: self.text(0, cx), day: self.text(1, cx), time, duration, category: self.text(4, cx), repeat, ..base };
                agenda::calendar_entry(event).map(|e| Submit::Event(Box::new(e))).map_err(|e| e.to_string())
            }
            Kind::Backup => {
                let (a, b) = (self.raw(0, cx), self.raw(1, cx));
                if a.chars().count() < 10 || a.chars().count() > 256 {
                    return Err("La phrase secrète doit faire entre 10 et 256 caractères".into());
                }
                if a != b {
                    return Err("Les deux phrases ne sont pas identiques".into());
                }
                Ok(Submit::Backup { passphrase: a, hours: HOURS[self.repeat.min(2)].0 })
            }
            Kind::Restore => {
                let passphrase = self.raw(0, cx);
                if passphrase.is_empty() {
                    return Err("Écris la phrase secrète de cette sauvegarde".into());
                }
                Ok(Submit::Restore { passphrase })
            }
            Kind::Version { kind } => {
                let name = self.text(0, cx);
                if name.trim().is_empty() {
                    return Err("Nomme la version de test ou la version publiée.".into());
                }
                if name.trim().encode_utf16().count() > 100 {
                    return Err("Le nom de la version dépasse 100 caractères.".into());
                }
                let pick = self.picks.first().copied().unwrap_or(kind.selected);
                Ok(Submit::Version { name, kind: kind.options.get(pick).map(|o| o.0.clone()).unwrap_or_default() })
            }
            Kind::VersionRestore { .. } => Ok(Submit::VersionRestore),
            Kind::Routines { .. } => Ok(Submit::Routines { lists: [self.text(0, cx), self.text(1, cx)] }),
            Kind::Forecast { tab, id, choices, toggles, book, .. } => {
                use asterelle_studios::forecast as fc;
                let mut b = (**book).clone();
                let texts: Vec<String> = (0..self.fields.len()).map(|i| self.text(i, cx)).collect();
                let v = |i: usize| Value::String(texts.get(i).cloned().unwrap_or_default());
                if *tab == "projection" {
                    let picks: Vec<String> = choices.iter().zip(&self.picks).map(|(c, &i)| c.options.get(i).map(|o| o.0.clone()).unwrap_or_default()).collect();
                    if picks.iter().any(|p| b.assumption(p).is_none()) {
                        return Err("Choisis une hypothèse pour chaque paramètre.".into());
                    }
                    b.projection = fc::PARAMETERS.iter().zip(picks).map(|((k, _), p)| ((*k).to_owned(), p)).collect();
                } else {
                    let len = match *tab {
                        "assumptions" => b.assumptions.len(),
                        "risks" => b.risks.len(),
                        "tasks" => b.tasks.len(),
                        "criteria" => b.criteria.len(),
                        _ => b.options.len(),
                    };
                    if id.is_none() && len >= 100 {
                        return Err(fc::FULL.into());
                    }
                    let new_id = id.clone().unwrap_or_else(uuid_like);
                    fn put<T>(list: &mut Vec<T>, id: &Option<String>, item: T, key: impl Fn(&T) -> &str) {
                        match id.as_deref().and_then(|i| list.iter().position(|x| key(x) == i)) {
                            Some(p) => list[p] = item,
                            None => list.push(item),
                        }
                    }
                    match *tab {
                        "assumptions" => {
                            let confidence =
                                choices.first().and_then(|c| c.options.get(*self.picks.first().unwrap_or(&0))).map(|o| o.0.clone()).unwrap_or_default();
                            let item = fc::assumption(
                                &json!({"id": new_id, "name": v(0), "date": v(1), "source": v(2), "confidence": confidence, "values": {"optimistic": v(3), "base": v(4), "cautious": v(5)}}),
                            )?;
                            put(&mut b.assumptions, id, item, |x| &x.id);
                        }
                        "risks" => {
                            let item =
                                fc::risk(&json!({"id": new_id, "name": v(0), "probability": v(1), "impact": v(2), "consequence": v(3), "response": v(4)}))?;
                            put(&mut b.risks, id, item, |x| &x.id);
                        }
                        "tasks" => {
                            let deps: Vec<&str> = toggles.iter().filter(|(k, _, on)| *on && !k.is_empty()).map(|(k, _, _)| k.as_str()).collect();
                            let done = toggles.iter().any(|(k, _, on)| *on && k.is_empty());
                            let item =
                                fc::milestone(&json!({"id": new_id, "name": v(0), "best": v(1), "usual": v(2), "worst": v(3), "deps": deps, "done": done}))?;
                            put(&mut b.tasks, id, item, |x| &x.id);
                        }
                        "criteria" => {
                            let item = fc::criterion(&json!({"id": new_id, "name": v(0), "weight": v(1)}))?;
                            put(&mut b.criteria, id, item, |x| &x.id);
                        }
                        _ => {
                            let scores: serde_json::Map<String, Value> = b.criteria.iter().enumerate().map(|(i, c)| (c.id.clone(), v(i + 1))).collect();
                            let item = fc::choice(&json!({"id": new_id, "name": v(0), "scores": scores}), &b.criteria)?;
                            put(&mut b.options, id, item, |x| &x.id);
                        }
                    }
                }
                fc::validate(&b.to_json())?;
                Ok(Submit::Forecast { book: Box::new(b) })
            }
            Kind::Budget { op, id, due, month, inputs, hidden, choices, book, today, .. } => {
                use asterelle_studios::budget as bd;
                let mut f: bd::Fields = hidden.iter().cloned().collect();
                f.insert("id".into(), id.clone());
                f.insert("due".into(), due.clone());
                f.insert("month".into(), month.clone());
                for (i, (k, ..)) in inputs.iter().enumerate() {
                    f.insert(k.clone(), self.raw(i, cx));
                }
                for ((k, c), &p) in choices.iter().zip(&self.picks) {
                    f.insert(k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default());
                }
                if *op == "simulate" {
                    return Ok(Submit::BudgetSimulation { movements: bd::simulate(book, month, &f)? });
                }
                let next = bd::apply(book, op, &f, today, &mut uuid_like)?;
                let on = matches!(*op, "entry" | "settle").then(|| f.get("on").map(|s| s.trim().to_owned())).flatten();
                Ok(Submit::Budget { base: book.clone(), book: Box::new(next), on })
            }
            Kind::Stock { op, item, inputs, choices, book, .. } => {
                use asterelle_studios::inventory as inv;
                let mut f = serde_json::Map::new();
                for (i, (k, ..)) in inputs.iter().enumerate() {
                    f.insert(k.clone(), Value::String(self.raw(i, cx)));
                }
                for ((k, c), &p) in choices.iter().zip(&self.picks) {
                    f.insert(k.clone(), Value::String(c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
                }
                let mut b = (**book).clone();
                match *op {
                    "item" => {
                        f.insert("id".into(), Value::String(item.clone().unwrap_or_else(uuid_like)));
                        let e = inv::item(&Value::Object(f))?;
                        match item.as_deref().and_then(|i| b.items.iter().position(|x| x.id == i)) {
                            Some(p) => b.items[p] = e,
                            None if b.items.len() >= 300 => return Err(inv::FULL.into()),
                            None => b.items.push(e),
                        }
                    }
                    "place" => {
                        f.insert("id".into(), Value::String(uuid_like()));
                        b.places.push(inv::place(&Value::Object(f))?);
                    }
                    _ => {
                        let direction = f.get("direction").and_then(Value::as_str).unwrap_or("").to_owned();
                        if direction == "incoming" {
                            f.insert("from".into(), json!(""));
                        }
                        if direction == "outgoing" {
                            f.insert("to".into(), json!(""));
                        }
                        f.insert("id".into(), Value::String(uuid_like()));
                        f.insert("item".into(), json!(item.clone().unwrap_or_default()));
                        b.moves.push(inv::movement(&Value::Object(f))?);
                        inv::levels(&b)?;
                    }
                }
                inv::validate(&b.to_json())?;
                Ok(Submit::Stock { base: book.clone(), book: Box::new(b) })
            }
            Kind::Homework { .. } => self.build_homework(false, cx),
            Kind::Planner { op, values, choices, toggles, source, .. } => {
                let get = |k: &str| match values.iter().position(|v| v.0 == k) {
                    Some(i) => self.text(i, cx),
                    None => choices.iter().zip(&self.picks).find(|((c, _), _)| c == k).and_then(|((_, c), p)| c.options.get(*p)).map(|o| o.0.clone()).unwrap_or_default(),
                };
                if *op == "slot" {
                    let (day, time) = (get("day"), get("time"));
                    if agenda::parse_day(&day).is_none() {
                        return Err("Choisis une date valide".into());
                    }
                    if agenda::time_minutes(&time).is_none() {
                        return Err("Écris l’heure de début, par exemple 09:00".into());
                    }
                    let slot = asterelle_studios::planner::Slot::read(&get("duration"), &get("before"), &get("after"))?;
                    return Ok(Submit::TaskSlot { source: source.clone(), day, time, slot });
                }
                let fields = crate::taches::fields(get, toggles.iter().any(|t| t.0 == "clarify" && t.2));
                let created = *op == "create";
                let text = if created {
                    asterelle_studios::planner::create(&source.text, &fields, &source.excerpt, &uuid_like())?
                } else {
                    asterelle_studios::planner::update(&source.text, source.line, &fields, &uuid_like())?
                };
                Ok(Submit::Task { source: source.clone(), text, created })
            }
            Kind::Scene { .. } => self.build_scene(false, cx),
            Kind::Level { .. } => self.build_level(false, cx),
            Kind::Study { .. } => self.build_study(false, cx),
            Kind::Drawing { .. } => self.build_drawing(cx),
            Kind::Layout { .. } => self.build_layout(false, cx),
            Kind::Finance { .. } => self.build_finance(false, cx),
            Kind::Venture { .. } => self.build_venture(false, cx),
            Kind::Team { .. } => self.build_team(cx),
            Kind::RobloxPlace => {
                let label = self.text(0, cx);
                if label.is_empty() || label.encode_utf16().count() > 72 {
                    return Err(asterelle_studios::roblox::BAD_LABEL.into());
                }
                match asterelle_studios::roblox::place_id(&self.text(1, cx)) {
                    Some(place) if place != "0" => Ok(Submit::RobloxPlace { label, place }),
                    _ => Err("Indique le lien ou l’identifiant d’une place Roblox existante.".into()),
                }
            }
            Kind::Capture { .. } => {
                let text = self.text(0, cx);
                if text.is_empty() {
                    return Err("Écris ton idée avant de l’envoyer".into());
                }
                Ok(Submit::Capture { text })
            }
            Kind::NewProject { .. } => {
                let template = *TEMPLATES.get(self.repeat).ok_or(projects::BAD_TEMPLATE)?;
                let title = self.text(0, cx);
                projects::create(&title, template, |_| false)?;
                Ok(Submit::NewProject { title, template })
            }
            Kind::AddTask { path } => {
                let (title, due) = (self.text(0, cx), self.text(1, cx));
                let due = (!due.is_empty()).then_some(due);
                projects::add_task("", &title, due.as_deref())?;
                Ok(Submit::AddTask { path: path.clone(), title, due })
            }
            Kind::Steps { path } => {
                let source = self.text(0, cx);
                Ok(Submit::StepsReview { path: path.clone(), steps: projects::split_directions(&source)?, source })
            }
            Kind::StepsReview { path, rev, steps, .. } => {
                let steps: Vec<String> = (0..steps.len()).map(|i| self.text(i, cx).trim().to_owned()).filter(|s| !s.is_empty()).collect();
                if steps.is_empty() {
                    return Err("Garde au moins une étape.".into());
                }
                if steps.iter().any(|s| s.chars().count() > 230) {
                    return Err(projects::BAD_DIRECTIONS.into());
                }
                Ok(Submit::Steps { path: path.clone(), steps, rev: rev.clone() })
            }
            Kind::StudyCard { id, .. } => {
                let card = study::CardForm {
                    cloze: self.repeat == 1,
                    chapter: self.text(0, cx),
                    prompt: self.text(1, cx),
                    answer: self.text(2, cx),
                    hints: self.text(3, cx),
                    context: self.text(4, cx),
                    choices: self.text(5, cx),
                };
                card.validate()?;
                Ok(Submit::StudyCard { id: id.clone(), card: Box::new(card) })
            }
            Kind::NewLevel => {
                let title = self.text(0, cx);
                let size = |i: usize| self.text(i, cx).parse::<usize>().ok().filter(|n| (6..=40).contains(n)).ok_or(levels::BAD_SIZE);
                let (width, height) = (size(1)?, size(2)?);
                if title.trim().is_empty() || title.contains(['/', '\\']) {
                    return Err(levels::BAD_NAME.into());
                }
                Ok(Submit::NewLevel { title, width, height, starter: self.repeat == 0 })
            }
            Kind::Montage { track, id, .. } => {
                let fresh = || id.clone().unwrap_or_else(asterelle_studios::levels::fresh_id);
                let secs = |i: usize| montage::seconds(&self.text(i, cx)).map_err(str::to_owned);
                let item = match track {
                    Track::Markers => {
                        let item = json!({ "id": fresh(), "title": self.text(0, cx), "at": secs(1)? });
                        montage::marker(&item)?;
                        item
                    }
                    Track::Shots => {
                        let item =
                            json!({ "id": fresh(), "title": self.text(0, cx), "length": secs(1)?, "place": self.text(2, cx), "keywords": self.text(3, cx) });
                        montage::shot(&item)?;
                        item
                    }
                    Track::Cuts | Track::Titles | Track::Subtitles => {
                        let mut item = json!({ "id": fresh(), "title": self.text(0, cx), "start": secs(1)?, "end": secs(2)? });
                        let kind = if *track == Track::Cuts {
                            item["variant"] = if self.repeat == 1 { "B" } else { "A" }.into();
                            montage::Kind::Cuts
                        } else {
                            montage::Kind::Subtitles
                        };
                        montage::span(&item, kind)?;
                        item
                    }
                };
                Ok(Submit::Montage { track: *track, id: id.clone(), item, remove: false })
            }
            Kind::Portfolio { op, id, choices, book, .. } => {
                let picks: Vec<String> = choices.iter().zip(&self.picks).map(|(c, &i)| c.options.get(i).map(|o| o.0.clone()).unwrap_or_default()).collect();
                let values: Vec<String> =
                    (0..self.fields.len()).map(|i| if *op == PortfolioOp::Template && i == 1 { self.raw(i, cx) } else { self.text(i, cx) }).collect();
                let pick = |i: usize| picks.get(i).cloned().unwrap_or_default();
                let value = |i: usize| values.get(i).cloned().unwrap_or_default();
                let mut check = (**book).clone();
                match op {
                    PortfolioOp::Item => {
                        let item = portfolio::item(&pick(0), &value(0), &value(1), &value(2), &value(3).replace(',', "."), &pick(1))?;
                        check.save_item(id.as_deref(), item)?;
                    }
                    PortfolioOp::Capacity => {
                        let typed = value(0).replace(',', ".");
                        if typed.is_empty() || !typed.parse::<f64>().is_ok_and(|n| (0. ..=280.).contains(&n)) {
                            return Err("Indique un nombre d’heures entre 0 et 280.".into());
                        }
                    }
                    PortfolioOp::Edge => check.add_edge(&pick(0), &pick(1), &value(0))?,
                    PortfolioOp::Template => {
                        portfolio::template(&value(0), &value(1), "verification")?;
                    }
                    PortfolioOp::Apply => {
                        if pick(0).is_empty() {
                            return Err("Choisis le projet destinataire.".into());
                        }
                    }
                }
                Ok(Submit::Portfolio { op: *op, id: id.clone(), values, picks, remove: false })
            }
            Kind::Carnet { carnet, collection, id, values, choices, hidden, book, .. } => {
                let mut fields = carnet::Fields::new();
                for (key, v) in hidden {
                    fields.insert((*key).to_owned(), Value::String(v.clone()));
                }
                fields.insert("id".into(), Value::String(id.clone().unwrap_or_default()));
                for (i, (key, _)) in values.iter().enumerate() {
                    fields.insert(key.to_string(), Value::String(self.text(i, cx)));
                }
                for ((key, c), &i) in choices.iter().zip(&self.picks) {
                    fields.insert((*key).to_owned(), Value::String(c.options.get(i).map(|o| o.0.clone()).unwrap_or_default()));
                }
                carnet.check(book, collection, &fields)?;
                Ok(Submit::Carnet { collection, fields })
            }
            Kind::GameTest { sheet, id, values, choices, book } => {
                let mut fields = game_tests::Fields::new();
                for (i, (key, _)) in values.iter().enumerate() {
                    fields.insert((*key).to_owned(), Value::String(self.text(i, cx)));
                }
                for ((key, c), &i) in choices.iter().zip(&self.picks) {
                    fields.insert((*key).to_owned(), Value::String(c.options.get(i).map(|o| o.0.clone()).unwrap_or_default()));
                }
                fields.insert("id".into(), Value::String(id.clone().unwrap_or_default()));
                let Some(sheet) = sheet else {
                    let text = fields.get("interview").and_then(Value::as_str).unwrap_or("").to_owned();
                    game_tests::save_interview(book, &text)?;
                    return Ok(Submit::GameTest { sheet: None, fields });
                };
                if *sheet == Sheet::Scenario {
                    let text = |f: &game_tests::Fields, k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
                    let studio = game_tests::studio_lines(&text(&fields, "studio"))?;
                    let commands = game_tests::replay_commands(&text(&fields, "commands"))?;
                    let (players, platform) = (text(&fields, "players"), text(&fields, "platform"));
                    fields.insert("studio".into(), Value::String(studio));
                    if !commands.is_empty() {
                        let players = if players.is_empty() { json!(1) } else { Value::String(players) };
                        fields.insert("replay".into(), json!({"platform": platform, "players": players, "commands": commands}));
                    }
                }
                game_tests::save(book, *sheet, &fields, &game_tests::now_iso(), || "verification".into())?;
                Ok(Submit::GameTest { sheet: Some(*sheet), fields })
            }
            Kind::Business { op: None, .. } => Ok(Submit::BusinessReport { limits: self.text(0, cx), questions: self.text(1, cx) }),
            Kind::Business { op: Some(op), id, hypothesis, book, .. } => {
                use business::Operation as O;
                let mut fields: Vec<(String, String)> = Vec::new();
                let mut put = |k: &str, v: String| fields.push((k.to_owned(), v));
                put("id", id.clone().unwrap_or_default());
                let linked = *op != O::Decision || self.repeat == 1;
                put("hypothesis", if linked { hypothesis.clone() } else { String::new() });
                let pick = |list: &[(&'static str, &'static str)]| list.get(self.repeat).map_or("", |c| c.0).to_owned();
                match op {
                    O::Hypothesis => {
                        put("title", self.text(0, cx));
                        put("missing", self.text(1, cx));
                        put("state", pick(&business::STATES));
                    }
                    O::Proof => {
                        put("kind", pick(&business::KINDS));
                        put("detail", self.text(0, cx));
                        put("source", self.text(1, cx));
                        put("on", self.text(2, cx));
                        put("note", self.text(3, cx));
                    }
                    O::Trial => {
                        put("title", self.text(0, cx));
                        put("metric", self.text(1, cx));
                        put("unit", self.text(2, cx));
                        put("direction", pick(&business::DIRECTIONS));
                        put("stop", self.text(3, cx));
                        put("go", self.text(4, cx));
                    }
                    O::Measure => {
                        put("value", self.text(0, cx));
                        put("on", self.text(1, cx));
                        put("comment", self.text(2, cx));
                    }
                    O::Decision => {
                        put("title", self.text(0, cx));
                        put("reason", self.text(1, cx));
                        put("next", self.text(2, cx));
                        put("on", self.text(3, cx));
                    }
                }
                let map: std::collections::HashMap<&str, String> = fields.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                business::apply(book, *op, &map, || "verification".into())?;
                Ok(Submit::Business { op: *op, fields })
            }
            Kind::MontageExport { chapters, .. } => {
                let duration = montage::seconds(&self.text(0, cx))?;
                if duration == 0 {
                    return Err(montage::BAD_SECONDS.into());
                }
                Ok(Submit::MontageExport { chapters: *chapters, duration })
            }
            Kind::NewDrawing => {
                let title = self.text(0, cx);
                let int = |i: usize| self.text(i, cx).trim().parse::<i64>().ok();
                let size = |i: usize| int(i).filter(|n| (16..=2048).contains(n)).ok_or(drawing::BAD_SIZE);
                let (width, height) = (size(1)?, size(2)?);
                let dpi = int(3).filter(|n| (1..=1200).contains(n)).ok_or(drawing::BAD_DPI)?;
                if title.trim().is_empty() || title.contains(['/', '\\']) {
                    return Err(drawing::BAD_NAME.into());
                }
                Ok(Submit::NewDrawing { title, width, height, dpi })
            }
        }
    }

    /// Reprend les choix de `Kind::Portfolio` (après un changement fait depuis le code).
    pub fn reset_picks(&mut self) {
        match &self.kind {
            Kind::Portfolio { choices, .. } => self.picks = choices.iter().map(|c| c.selected).collect(),
            Kind::GameTest { choices, .. } | Kind::Carnet { choices, .. } => self.picks = choices.iter().map(|(_, c)| c.selected).collect(),
            Kind::Version { kind } | Kind::ClaudeResult { place: kind, .. } => self.picks = vec![kind.selected],
            Kind::Forecast { choices, .. } => self.picks = choices.iter().map(|c| c.selected).collect(),
            Kind::Budget { choices, .. }
            | Kind::Stock { choices, .. }
            | Kind::Homework { choices, .. }
            | Kind::Planner { choices, .. }
            | Kind::Scene { choices, .. }
            | Kind::Level { choices, .. }
            | Kind::Drawing { choices, .. }
            | Kind::Layout { choices, .. }
            | Kind::Finance { choices, .. }
            | Kind::Venture { choices, .. }
            | Kind::Team { choices, .. } => {
                self.picks = choices.iter().map(|(_, c)| c.selected).collect()
            }
            _ => {}
        }
    }

    /// Formulaire de mise en page : champs saisis, choix, puis `layout::apply` (« Retirer » : `remove`).
    /// Fichier de critères versé dans la zone de texte, comme le champ fichier de la 0.8.2.
    pub fn load_rubric(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let size = std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len());
        let read = match size {
            None => Err("Ce fichier ne peut pas être lu."),
            Some(n) if n > 64_000 => Err("La grille dépasse 64 Ko."),
            Some(_) => std::fs::read(path).map_err(|_| "Ce fichier ne peut pas être lu.").and_then(|b| String::from_utf8(b).map_err(|_| "Choisis une grille enregistrée en UTF-8.")),
        };
        match read {
            Ok(text) => {
                self.error = None;
                self.set_field(0, text.trim_start_matches('\u{feff}'), cx);
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.set_field(1, &name, cx);
            }
            Err(e) => self.error = Some(e.into()),
        }
        cx.notify();
    }

    /// Page ou texte choisi pour « Garder un article » : le texte lisible remplit le formulaire.
    pub fn load_article(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        use asterelle_studios::article;
        let html = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
        let size = std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len());
        let read = match size {
            None => Err("Ce fichier ne peut pas être lu."),
            Some(n) if n > article::MAX_FILE as u64 => Err(article::TOO_BIG),
            Some(_) => std::fs::read(path).map_err(|_| "Ce fichier ne peut pas être lu."),
        };
        let text = read.and_then(|bytes| {
            let text = String::from_utf8_lossy(&bytes);
            let text = text.trim_start_matches('\u{feff}');
            let text = if html { article::html_text(text) } else { text.trim().to_owned() };
            if text.is_empty() { Err(article::EMPTY) } else { Ok(text) }
        });
        match text {
            Ok(text) => {
                self.error = None;
                if self.text(0, cx).is_empty() {
                    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.set_field(0, &name, cx);
                }
                self.set_field(2, &text, cx);
            }
            Err(e) => self.error = Some(e.into()),
        }
        cx.notify();
    }

    fn choose_article(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choisir un article".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.load_article(&path, cx));
            }
        })
        .detach();
    }

    fn choose_rubric(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choisir une grille".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.load_rubric(&path, cx));
            }
        })
        .detach();
    }

    /// Retire la fiche d’entraînement ou de suivi ouverte.
    pub fn remove_homework(&mut self, cx: &mut Context<Self>) {
        match self.build_homework(true, cx) {
            Ok(s) => cx.emit(FormEvent::Submit(s)),
            Err(e) => {
                self.error = Some(e.into());
                cx.notify();
            }
        }
    }

    fn build_homework(&self, remove: bool, cx: &App) -> Result<Submit, String> {
        let Kind::Homework { op, work, kind, id, values, choices, toggles, book, today, .. } = &self.kind else { return Err(String::new()) };
        let mut f: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        for ((k, c), &p) in choices.iter().zip(&self.picks) {
            f.push((k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
        }
        if *op == "school" {
            let get = |k: &str| f.iter().find(|v| v.0 == k).map(|v| v.1.clone()).unwrap_or_default();
            let next = asterelle_studios::school::apply(book, kind, id, get, remove, &uuid_like())?;
            return Ok(Submit::Homework { base: book.clone(), book: Box::new(next), op, id: String::new() });
        }
        f.extend(toggles.iter().filter(|t| t.2).map(|t| ("candidate".to_owned(), t.0.clone())));
        if remove {
            f.push(("remove".into(), "1".into()));
        }
        let fields = crate::devoirs::fields(work, kind, id, f);
        let (next, id) = asterelle_studios::homework::apply(book, op, &fields, today, &mut uuid_like)?;
        Ok(Submit::Homework { base: book.clone(), book: Box::new(next), op, id })
    }

    pub(crate) fn build_layout(&self, remove: bool, cx: &App) -> Result<Submit, String> {
        let Kind::Layout { op, target, values, choices, base, board, object, checked, .. } = &self.kind else { return Err(String::new()) };
        let mut fields: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        for ((k, c), &p) in choices.iter().zip(&self.picks) {
            fields.push((k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
        }
        let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
        if *op == "pairs" {
            return Ok(Submit::LayoutPair { title: get("title"), body: get("body") });
        }
        let command = asterelle_studios::layout::Command { op, target, board, object, checked, fields: &fields, remove };
        let outcome = asterelle_studios::layout::apply(base, &command, &mut uuid_like)?;
        Ok(Submit::Layout { base: base.clone(), outcome: Box::new(outcome) })
    }

    /// Formulaire de « Développer mon activité » (« Retirer cette fiche » : `remove`).
    pub(crate) fn build_scene(&self, remove: bool, cx: &App) -> Result<Submit, String> {
        let Kind::Scene { op, id, values, choices, book, .. } = &self.kind else { return Err(String::new()) };
        let mut f: Vec<(String, String, String)> = values.iter().enumerate().map(|(i, (k, l, ..))| (k.clone(), l.clone(), self.raw(i, cx))).collect();
        for ((k, c), &p) in choices.iter().zip(&self.picks) {
            f.push((k.clone(), c.title.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
        }
        let (next, select) = crate::scene3d::build(book, op, id, &f, remove)?;
        Ok(Submit::Scene { base: book.clone(), book: Box::new(next), select })
    }

    /// Fiche de l’atelier de dessin.
    fn build_drawing(&self, cx: &App) -> Result<Submit, String> {
        let Kind::Drawing { op, id, values, choices, file, base, .. } = &self.kind else { return Err(String::new()) };
        let mut f: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        f.extend(choices.iter().zip(&self.picks).map(|((k, c), &p)| (k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default())));
        let outcome = crate::dessin_fiches::build(op, base, id, file.as_deref(), &f)?;
        Ok(Submit::Drawing { base: base.clone(), outcome })
    }

    /// Fiche des révisions (`remove` : bouton de retrait).
    pub(crate) fn build_study(&self, remove: bool, cx: &App) -> Result<Submit, String> {
        let Kind::Study { op, values, toggles, set, base, .. } = &self.kind else { return Err(String::new()) };
        let f: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        let outcome = crate::revisions_fiches::build(op, base, set, &f, toggles.first().is_some_and(|t| t.2), remove)?;
        Ok(Submit::Study { base: base.clone(), outcome })
    }

    /// Lit le tableau de cartes choisi ; il sera importé à l’envoi.
    pub fn load_card_table(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let size = std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len());
        let read = match size {
            None => Err("Ce fichier ne peut pas être lu."),
            Some(n) if n > 4_000_000 => Err("Le fichier dépasse la limite de 4 Mo du coffre."),
            Some(_) => std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|_| "Ce fichier ne peut pas être lu."),
        };
        match (read, &mut self.kind) {
            (Ok(text), Kind::Study { set, notes, .. }) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                notes.truncate(1);
                notes.push(format!("Fichier choisi : {name}"));
                set.file = Some((name, text));
                self.error = None;
            }
            (Err(e), _) => self.error = Some(e.into()),
            _ => {}
        }
        cx.notify();
    }

    fn choose_card_table(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choisir un tableau".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.load_card_table(&path, cx));
            }
        })
        .detach();
    }

    pub(crate) fn build_level(&self, remove: bool, cx: &App) -> Result<Submit, String> {
        let Kind::Level { op, id, values, choices, toggles, at, file, base, .. } = &self.kind else { return Err(String::new()) };
        let mut f: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        for ((k, c), &p) in choices.iter().zip(&self.picks) {
            f.push((k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
        }
        let on: Vec<String> = toggles.iter().filter(|t| t.2).map(|t| t.0.clone()).collect();
        let done = crate::atelier2d_fiches::build(base, op, id, *at, file, &f, &on, remove)?;
        Ok(Submit::Level { base: base.clone(), done })
    }

    pub(crate) fn build_venture(&self, remove: bool, cx: &App) -> Result<Submit, String> {
        let Kind::Venture { op, tool, id, values, choices, base, today, .. } = &self.kind else { return Err(String::new()) };
        let mut fields: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        for ((k, c), &p) in choices.iter().zip(&self.picks) {
            fields.push((k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
        }
        if op.starts_with("table-") || *op == "article" {
            return crate::donnees::build(op, id, base, &fields, remove, today);
        }
        if op.starts_with("tournage-") {
            return crate::tournage::build(op, id, base, &fields, remove);
        }
        if *op == "montage-titre" {
            return crate::montage::build_title(id, base, &fields, remove);
        }
        crate::activite::build(op, tool, id, base, &fields, remove, today, &mut asterelle_studios::levels::fresh_id)
    }

    /// Formulaire du « Travail d’équipe ».
    pub(crate) fn build_team(&self, cx: &App) -> Result<Submit, String> {
        let Kind::Team { op, tab, id, values, choices, base, .. } = &self.kind else { return Err(String::new()) };
        let mut fields: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        for ((k, c), &p) in choices.iter().zip(&self.picks) {
            fields.push((k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
        }
        if *op == "share" {
            return crate::partage::build(&fields);
        }
        crate::equipe::build(op, tab, id, base, &fields, &mut asterelle_studios::levels::fresh_id)
    }

    /// Formulaire de « Banque et administration » (« Retirer cette fiche » : `remove`).
    pub(crate) fn build_finance(&self, remove: bool, cx: &App) -> Result<Submit, String> {
        let Kind::Finance { op, tab, id, values, choices, toggles, base, staged, .. } = &self.kind else { return Err(String::new()) };
        let mut fields: Vec<(String, String)> = values.iter().enumerate().map(|(i, (k, ..))| (k.clone(), self.raw(i, cx))).collect();
        for ((k, c), &p) in choices.iter().zip(&self.picks) {
            fields.push((k.clone(), c.options.get(p).map(|o| o.0.clone()).unwrap_or_default()));
        }
        let checked: Vec<String> = toggles.iter().filter(|t| t.2).map(|t| t.0.clone()).collect();
        crate::banque::build(op, tab, id, base, &fields, &checked, staged, remove, &mut uuid_like)
    }

    /// Choisit l’option `at` de la liste `i`.
    pub fn set_pick(&mut self, i: usize, at: usize) {
        self.picks[i] = at;
    }

    pub fn set_field(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        if let Some((_, e)) = self.fields.get(i) {
            e.update(cx, |e, cx| e.set_text(text, cx));
        }
    }

    pub fn submit(&mut self, cx: &mut Context<Self>) {
        match self.build(cx) {
            Ok(s) => cx.emit(FormEvent::Submit(s)),
            Err(e) => {
                self.error = Some(e.into());
                cx.notify();
            }
        }
    }

    fn title(&self) -> SharedString {
        match &self.kind {
            Kind::GameTest { sheet: Some(sheet), .. } => sheet.title().into(),
            Kind::GameTest { sheet: None, .. } => "Questions d’entretien".into(),
            Kind::Carnet { title, .. } => title.clone().into(),
            Kind::NewNote => "Nouvelle note".into(),
            Kind::ClaudeResult { .. } => "Garder la réponse de Claude".into(),
            Kind::Rename { .. } => "Renommer ou déplacer".into(),
            Kind::Trash { title, .. } => format!("Mettre « {title} » à la corbeille").into(),
            Kind::EventDelete { .. } => "Supprimer le rendez-vous".into(),
            Kind::ProjectFiles(sheet) => sheet.title(),
            Kind::PrefText { label, .. } => (*label).into(),
            Kind::Event { existing: Some(_), .. } => "Modifier le rendez-vous".into(),
            Kind::Event { .. } => "Nouveau rendez-vous".into(),
            Kind::Capture { .. } => "Capture rapide".into(),
            Kind::Version { .. } => "Enregistrer un point de retour".into(),
            Kind::VersionRestore { .. } => "Restaurer les fichiers sélectionnés".into(),
            Kind::Routines { .. } => "Routines du jour".into(),
            Kind::Budget { title, .. } | Kind::Stock { title, .. } | Kind::Homework { title, .. } | Kind::Planner { title, .. } | Kind::Scene { title, .. } | Kind::Level { title, .. } | Kind::Study { title, .. } | Kind::Drawing { title, .. } | Kind::Layout { title, .. } | Kind::Finance { title, .. } | Kind::Venture { title, .. } | Kind::Team { title, .. } => {
                title.clone().into()
            }
            Kind::Forecast { tab: "projection", .. } => "Relier les hypothèses".into(),
            Kind::Forecast { tab, id, .. } => format!(
                "{} · {}",
                if id.is_some() { "Modifier" } else { "Ajouter" },
                match *tab {
                    "assumptions" => "Hypothèse",
                    "tasks" => "Jalon",
                    "risks" => "Risque",
                    "criteria" => "Critère",
                    _ => "Option",
                }
            )
            .into(),
            Kind::RobloxPlace => "Ajouter une place de test".into(),
            Kind::Backup => "Activer les sauvegardes chiffrées".into(),
            Kind::Restore => "Restaurer une sauvegarde".into(),
            Kind::NewProject { .. } => "Nouveau projet".into(),
            Kind::AddTask { .. } => "Ajouter une tâche".into(),
            Kind::Steps { .. } => "Découper une consigne".into(),
            Kind::StepsReview { .. } => "Relire les étapes".into(),
            Kind::NewLevel => "Nouveau niveau".into(),
            Kind::StudyCard { id, .. } => if id.is_some() { "Modifier la carte" } else { "Nouvelle carte" }.into(),
            Kind::NewDrawing => "Nouvelle toile".into(),
            Kind::Montage { track, id, .. } => match (track, id.is_some()) {
                (Track::Markers, false) => "Nouveau repère",
                (Track::Markers, true) => "Modifier le repère",
                (Track::Shots, false) => "Nouveau plan",
                (Track::Shots, true) => "Modifier le plan",
                (Track::Cuts, _) => "Extrait",
                (Track::Titles, _) => "Titre à incruster",
                (Track::Subtitles, _) => "Sous-titre",
            }
            .into(),
            Kind::Portfolio { op, id, .. } => match (op, id.is_some()) {
                (PortfolioOp::Item, true) => "Modifier un projet suivi",
                (PortfolioOp::Item, false) => "Ajouter un projet",
                (PortfolioOp::Capacity, _) => "Capacité de la semaine",
                (PortfolioOp::Edge, _) => "Dépendance entre projets",
                (PortfolioOp::Template, true) => "Modifier le modèle",
                (PortfolioOp::Template, false) => "Créer un modèle de rôles",
                (PortfolioOp::Apply, _) => "Utiliser le modèle de rôles",
            }
            .into(),
            Kind::Business { op, id, .. } => {
                use business::Operation as O;
                match (op, id.is_some()) {
                    (Some(O::Hypothesis), true) => "Modifier l’hypothèse",
                    (Some(O::Hypothesis), false) => "Ajouter une hypothèse",
                    (Some(O::Proof), true) => "Modifier l’élément",
                    (Some(O::Proof), false) => "Ajouter un élément observé",
                    (Some(O::Trial), true) => "Modifier l’essai",
                    (Some(O::Trial), false) => "Préparer un essai",
                    (Some(O::Measure), _) => "Noter une mesure",
                    (Some(O::Decision), _) => "Noter une décision",
                    (None, _) => "Préparer le bilan",
                }
                .into()
            }
            Kind::MontageExport { chapters: true, .. } => "Exporter les chapitres".into(),
            Kind::MontageExport { .. } => "Exporter les sous-titres VTT".into(),
        }
    }

    fn confirm_label(&self) -> SharedString {
        if let Kind::Venture { confirm, .. } | Kind::Team { confirm, .. } = &self.kind {
            return confirm.clone().into();
        }
        let label: &'static str = match &self.kind {
            Kind::GameTest { .. } | Kind::Carnet { .. } => "Enregistrer",
            Kind::NewNote => "Créer",
            Kind::ClaudeResult { .. } => "Enregistrer la note",
            Kind::Rename { .. } => "Renommer",
            Kind::Trash { .. } => "Mettre à la corbeille",
            Kind::ProjectFiles(sheet) => sheet.confirm(),
            Kind::EventDelete { .. } => "Supprimer le rendez-vous",
            Kind::PrefText { .. } => "Enregistrer",
            Kind::Event { .. } => "Enregistrer",
            Kind::Capture { .. } => "Garder l’idée",
            Kind::Version { .. } => "Enregistrer la version",
            Kind::VersionRestore { .. } => "Confirmer la restauration",
            Kind::Routines { .. } => "Enregistrer les routines",
            Kind::Forecast { .. } => "Enregistrer",
            Kind::Budget { confirm, .. } => confirm,
            Kind::Stock { .. } => "Enregistrer",
            Kind::Homework { confirm, .. } | Kind::Planner { confirm, .. } | Kind::Scene { confirm, .. } | Kind::Level { confirm, .. } | Kind::Study { confirm, .. } | Kind::Drawing { confirm, .. } | Kind::Layout { confirm, .. } | Kind::Finance { confirm, .. } => confirm,
            Kind::RobloxPlace => "Ajouter la place",
            Kind::Backup => "Choisir le dossier",
            Kind::Restore => "Choisir la sauvegarde",
            Kind::NewProject { .. } => "Créer mon projet",
            Kind::AddTask { .. } => "Ajouter",
            Kind::Steps { .. } => "Relire les étapes",
            Kind::StepsReview { .. } => "Ajouter les étapes aux tâches",
            Kind::NewLevel => "Créer le niveau",
            Kind::StudyCard { .. } => "Enregistrer la carte",
            Kind::NewDrawing => "Créer la toile",
            Kind::Montage { .. } => "Enregistrer",
            Kind::MontageExport { .. } => "Choisir le fichier",
            Kind::Portfolio { op: PortfolioOp::Item, .. } => "Enregistrer le projet",
            Kind::Portfolio { op: PortfolioOp::Capacity, .. } => "Enregistrer la capacité",
            Kind::Portfolio { op: PortfolioOp::Edge, .. } => "Enregistrer la dépendance",
            Kind::Portfolio { op: PortfolioOp::Template, .. } => "Enregistrer le modèle",
            Kind::Portfolio { op: PortfolioOp::Apply, .. } => "Créer la fiche de rôles",
            Kind::Business { op: None, .. } => "Exporter le bilan",
            Kind::Business { .. } | Kind::Venture { .. } | Kind::Team { .. } => "Enregistrer",
        };
        label.into()
    }
}

/// Champs d’une fiche de carnet : libellé du modèle, aide selon la forme du champ.
fn carnet_editors(
    spec: &[carnet::Field],
    values: &[(SharedString, String)],
    labels: &[(SharedString, String)],
    cx: &mut Context<Form>,
) -> Vec<(SharedString, Entity<TextEditor>)> {
    values
        .iter()
        .map(|(key, value)| {
            let field = spec.iter().find(|f| f.key == key.as_ref());
            let label = field.map_or_else(|| labels.iter().find(|(k, _)| k == key).map_or(key.to_string(), |(_, l)| l.clone()), |f| f.label.to_owned());
            let kind = field.map_or(carnet::FieldKind::Text(150), |f| f.kind);
            let hint: String = match kind {
                carnet::FieldKind::Number => "0 à 9999".into(),
                carnet::FieldKind::Count(lo, hi) | carnet::FieldKind::Decimal(lo, hi) => format!("{lo} à {hi}"),
                carnet::FieldKind::Date => "AAAA-MM-JJ".into(),
                carnet::FieldKind::Url => "https://".into(),
                carnet::FieldKind::List => "Sépare par des virgules".into(),
                _ if field.is_some_and(|f| !f.required) => "Facultatif".into(),
                _ => String::new(),
            };
            let editor = cx.new(|cx| match kind {
                carnet::FieldKind::Long(_) => TextEditor::new(value.clone(), cx).placeholder(hint),
                _ => TextEditor::new(value.clone(), cx).single_line(hint),
            });
            (SharedString::from(label), editor)
        })
        .collect()
}

/// Champs d’une fiche du carnet « Essais du jeu », d’une ou plusieurs lignes.
fn game_editors(sheet: Option<Sheet>, values: &[(&'static str, String)], cx: &mut Context<Form>) -> Vec<(SharedString, Entity<TextEditor>)> {
    values
        .iter()
        .map(|(key, value)| {
            let (label, hint, multi) = game_field(sheet, key);
            let editor =
                cx.new(|cx| if multi { TextEditor::new(value.clone(), cx).placeholder(hint) } else { TextEditor::new(value.clone(), cx).single_line(hint) });
            (SharedString::from(label), editor)
        })
        .collect()
}

/// Libellé, aide et forme (plusieurs lignes) d’un champ du carnet « Essais du jeu ».
fn game_field(sheet: Option<Sheet>, key: &str) -> (&'static str, &'static str, bool) {
    match (sheet, key) {
        (None, _) => ("Questions à poser après la partie", "- Où as-tu hésité ?", true),
        (Some(Sheet::Report), "version") => ("Version observée", "Facultatif si un groupe est lié", false),
        (Some(Sheet::Report | Sheet::Plan), "scene") => ("Niveau ou scène", "Tutoriel", false),
        (Some(Sheet::Report), "moment") => ("Moment ou mécanique", "Premier saut", false),
        (Some(Sheet::Report), "player") => ("Alias du testeur", "Lina", false),
        (Some(Sheet::Report), "minute") => ("Heure ou minute du test", "Ex. 12 min", false),
        (Some(Sheet::Report), "body") => ("Observation ou avis", "Ce que tu as vu ou entendu", true),
        (Some(Sheet::Report), "steps") => ("Étapes pour reproduire le bug", "Pour un bug, facultatif sinon", true),
        (Some(Sheet::Report), "expected") => ("Résultat attendu", "Pour un bug, facultatif sinon", true),
        (Some(Sheet::Report), "tags") => ("Thèmes séparés par des virgules", "saut, caméra", false),
        (Some(Sheet::Group), "name") => ("Nom du groupe", "Classe de 4e B", false),
        (Some(Sheet::Group), "version") => ("Version attribuée", "Prototype 2", false),
        (Some(Sheet::Group), "code") => ("Code à donner au groupe", "6 à 12 caractères", false),
        (Some(Sheet::Group), "used") => ("Code relevé pendant le test", "Facultatif", false),
        (Some(Sheet::Group), "notes") => ("Notes sur le groupe", "Facultatif", true),
        (Some(Sheet::Term), "title") => ("Terme commun", "Caméra", false),
        (Some(Sheet::Term), "aliases") => ("Variantes séparées par des virgules", "vue, angle", false),
        (Some(Sheet::Term), "definition") => ("Définition", "Ce que ce mot veut dire dans le projet", true),
        (Some(Sheet::Plan), "discover") => ("Découverte (min)", "0 à 360", false),
        (Some(Sheet::Plan), "practice") => ("Maîtrise (min)", "0 à 360", false),
        (Some(Sheet::Plan), "finish") => ("Résolution (min)", "0 à 360", false),
        (Some(Sheet::Plan), "notes") => ("Notes de préparation", "Facultatif", true),
        (Some(Sheet::Scenario), "name") => ("Nom du scénario", "Premier parcours", false),
        (Some(Sheet::Scenario), "place") => ("Place ou niveau", "Obby des lucioles", false),
        (Some(Sheet::Scenario), "version") => ("Version testée", "Facultatif", false),
        (Some(Sheet::Scenario), "steps") => ("Une étape par ligne", "Rejoindre la première balise", true),
        (Some(Sheet::Scenario), "expected") => ("Résultat attendu", "Ce qui doit se passer", true),
        (Some(Sheet::Scenario), "observed") => ("Résultat observé", "Facultatif", true),
        (Some(Sheet::Scenario), "studio") => ("Vérifications dans Roblox Studio, une par ligne", "Décor/Porte | Présent", true),
        (Some(Sheet::Scenario), "players") => ("Nombre de joueurs", "1 à 4", false),
        (Some(Sheet::Scenario), "commands") => ("Commandes du joueur, une par ligne", "Rejoindre | Joueur 1 | 3 | Décor/Arrivée", true),
        (Some(Sheet::Activity), "scene") => ("Étape observée", "Ex. Tutoriel", false),
        (Some(Sheet::Activity), "version") => ("Version du jeu", "Prototype 2", false),
        (Some(Sheet::Activity), "date") => ("Date de mesure", "AAAA-MM-JJ", false),
        (Some(Sheet::Activity), "started") => ("Joueurs arrivés", "120", false),
        (Some(Sheet::Activity), "continued") => ("Joueurs qui ont continué", "84", false),
        (Some(Sheet::Activity), "source") => ("Source des chiffres", "Ex. Roblox Analytics", false),
        _ => ("", "", false),
    }
}

/// Heure saisie librement (« 9 », « 9h », « 9h30 », « 9:30 ») au format `HH:MM` de la 0.8.3.
pub fn clock(input: &str) -> Option<String> {
    let s = input.trim().to_lowercase().replace(['h', '.'], ":");
    let (h, m) = match s.split_once(':') {
        Some((h, m)) => (h.trim(), if m.trim().is_empty() { "0" } else { m.trim() }),
        None if s.len() == 4 => (&s[..2], &s[2..]),
        None => (s.as_str(), "0"),
    };
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

/// Identifiants distincts pour une série créée d’un coup (import d’agenda).
pub(crate) fn uuid_like_counter() -> impl FnMut() -> String {
    let base = uuid_like();
    let mut n = 0u32;
    move || {
        n += 1;
        format!("{base}-{n}")
    }
}

pub(crate) fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("rv-{n:x}")
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        if !self.focused_once {
            self.focused_once = true;
            match self.fields.first() {
                Some((_, e)) => window.focus(&e.focus_handle(cx), cx),
                None => window.focus(&self.focus, cx),
            }
        }
        let mut body = div().flex().flex_col().gap(space::S4);
        match &self.kind {
            Kind::ProjectFiles(sheet) => body = sheet.body(body, cx),
            Kind::EventDelete { title, .. } => {
                body = body.child(div().text_size(px(14.)).text_color(t.text).child(title.clone()));
            }
            Kind::Capture { rules } => {
                let text = self.fields.first().map(|(_, e)| e.read(cx).text().to_owned()).unwrap_or_default();
                body = body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(crate::tri::destination(rules, &text)));
            }
            Kind::Trash { .. } => {
                body = body.child(
                    div()
                        .text_size(px(14.))
                        .text_color(t.text_secondary)
                        .child(tr("Une copie est gardée dans le dossier Recupérations. Tu pourras aussi la retrouver dans la corbeille Windows.", cx)),
                );
            }
            Kind::VersionRestore { files } => {
                body =
                    body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Asterelle crée un point de retour juste avant le remplacement", cx)));
                let shown = files.len().min(12);
                for f in &files[..shown] {
                    body = body.child(div().text_size(px(14.)).text_color(t.text).child(f.clone()));
                }
                if files.len() > shown {
                    body = body.child(div().text_size(px(13.)).text_color(t.text_muted).child(format!("et {} autres fichiers", files.len() - shown)));
                }
            }
            Kind::Backup => {
                body =
                    body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(
                        "Chaque copie est chiffrée avec cette phrase. Sans elle, personne ne peut la lire, toi compris : garde-la dans un endroit sûr.",
                    ));
            }
            Kind::Restore => {
                body = body.child(
                    div()
                        .text_size(px(14.))
                        .text_color(t.text_secondary)
                        .child(tr("La sauvegarde est déchiffrée dans un nouveau dossier Asterelle-Restauration. Ton coffre actuel n’est pas touché.", cx)),
                );
            }
            Kind::Rename { .. } => {
                body = body.child(
                    div()
                        .text_size(px(13.))
                        .text_color(t.text_muted)
                        .child(tr("Les liens [[…]] vers cette note gardent son titre : change le titre seulement si tu les mets à jour", cx)),
                );
            }
            Kind::NewProject { .. } => {
                let mut grid = div().flex().flex_wrap().gap(space::S2);
                for (i, template) in TEMPLATES.into_iter().enumerate() {
                    let chosen = i == self.repeat;
                    let hover = t.raised;
                    grid = grid.child(
                        div()
                            .id(("modele", i))
                            .role(gpui::Role::RadioButton)
                            .aria_label(template.name())
                            .tab_index(0)
                            .w(px(282.))
                            .h(px(56.))
                            .px(space::S3)
                            .flex()
                            .items_center()
                            .gap(space::S3)
                            .rounded(asterelle_ui::theme::radius::CONTROL)
                            .border_1()
                            .cursor_pointer()
                            .focus_visible(|s| s.border_color(t.accent))
                            .when(chosen, |d| d.bg(t.raised).border_color(t.accent))
                            .when(!chosen, |d| d.border_color(t.hairline).hover(move |s| s.bg(hover)))
                            .child(icon(crate::projets::template_icon(template), 18., if chosen { t.text } else { t.text_secondary }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.))
                                    .child(div().text_size(px(14.)).font_weight(gpui::FontWeight::MEDIUM).text_color(t.text).child(template.name()))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(t.text_muted)
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(template.describe()),
                                    ),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.repeat = i;
                                this.error = None;
                                cx.notify();
                            })),
                    );
                }
                body = body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Qu’est-ce que tu veux créer ?", cx))).child(grid);
            }
            Kind::StepsReview { source, .. } => {
                body = body.child(div().text_size(px(13.)).text_color(t.text_muted).child(source.trim().to_owned()));
            }
            Kind::Steps { .. } => {
                body = body.child(
                    div()
                        .text_size(px(14.))
                        .text_color(t.text_secondary)
                        .child(tr("Chaque phrase ou chaque ligne devient une tâche du projet, dans l’ordre. 18 étapes au plus.", cx)),
                );
            }
            _ => {}
        }
        if matches!(self.kind, Kind::StudyCard { .. }) {
            let mut row = div().flex().gap(space::S2);
            for (i, label) in ["Question-réponse", "Texte à trous"].into_iter().enumerate() {
                let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                row = row.child(button(("type-carte", i), label, kind, cx).aria_selected(i == self.repeat).on_click(cx.listener(move |this, _, _, cx| {
                    this.repeat = i;
                    this.error = None;
                    cx.notify();
                })));
            }
            body = body.child(row);
            if self.repeat == 1 {
                body = body.child(
                    div()
                        .text_size(px(13.))
                        .text_color(t.text_muted)
                        .child(tr("Entoure les mots à retrouver avec des doubles accolades, par exemple La capitale est {{Paris}}", cx)),
                );
            }
        }
        let lists: Vec<&Choice> = match &self.kind {
            Kind::Portfolio { choices, .. } => choices.iter().collect(),
            Kind::GameTest { choices, .. } | Kind::Carnet { choices, .. } => choices.iter().map(|(_, c)| c).collect(),
            Kind::Version { kind } | Kind::ClaudeResult { place: kind, .. } => vec![kind],
            Kind::Forecast { choices, .. } => choices.iter().collect(),
            Kind::Budget { choices, .. }
            | Kind::Stock { choices, .. }
            | Kind::Homework { choices, .. }
            | Kind::Planner { choices, .. }
            | Kind::Scene { choices, .. }
            | Kind::Level { choices, .. }
            | Kind::Drawing { choices, .. }
            | Kind::Layout { choices, .. }
            | Kind::Finance { choices, .. }
            | Kind::Venture { choices, .. }
            | Kind::Team { choices, .. } => {
                choices.iter().map(|(_, c)| c).collect()
            }
            _ => Vec::new(),
        };
        // Atelier 2D : seuls les champs utiles aux choix en cours.
        let hidden = match &self.kind {
            Kind::Level { op, choices, .. } => crate::atelier2d_fiches::hidden(op, choices, &self.picks),
            Kind::Venture { op, choices, .. } => crate::donnees::hidden(op, choices, &self.picks),
            _ => Vec::new(),
        };
        // Mouvement de stock : le départ n’existe pas pour une entrée, l’arrivée pas pour une sortie.
        let skipped: Option<usize> = match (&self.kind, self.picks.first()) {
            (Kind::Stock { op: "move", .. }, Some(0)) => Some(1),
            (Kind::Stock { op: "move", .. }, Some(1)) => Some(2),
            _ => None,
        };
        if let Kind::Budget { notes, .. } | Kind::Homework { notes, .. } | Kind::Planner { notes, .. } | Kind::Scene { notes, .. } | Kind::Level { notes, .. } | Kind::Study { notes, .. } | Kind::Drawing { notes, .. } | Kind::Finance { notes, .. } | Kind::Venture { notes, .. } | Kind::Team { notes, .. } = &self.kind {
            for n in notes {
                body = body.child(div().text_size(px(13.)).text_color(t.text_muted).child(n.clone()));
            }
        }
        {
            for (ci, c) in lists.into_iter().enumerate() {
                if skipped == Some(ci) || matches!(&self.kind, Kind::Level { choices, .. } | Kind::Venture { choices, .. } if hidden.contains(&choices[ci].0.as_str())) {
                    continue;
                }
                let mut row = div().flex().flex_wrap().gap(space::S2);
                for (i, (_, label)) in c.options.iter().enumerate() {
                    let chosen = self.picks.get(ci) == Some(&i);
                    let kind = if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost };
                    row = row.child(button(("choix", ci * 1000 + i), label.clone(), kind, cx).aria_selected(chosen).on_click(cx.listener(
                        move |this, _, _, cx| {
                            if let Some(p) = this.picks.get_mut(ci) {
                                *p = i;
                            }
                            cx.notify();
                        },
                    )));
                }
                body = body.child(
                    div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(c.title.clone())).child(row),
                );
            }
        }
        let mut at = 0;
        for n in scene_rows(&self.kind, self.fields.len()) {
            if matches!(&self.kind, Kind::Level { values, .. } | Kind::Venture { values, .. } if hidden.contains(&values[at].0.as_str())) {
                at += n;
                continue;
            }
            // Un texte à trous porte sa réponse : ni réponse à part, ni fausses réponses.
            if self.repeat == 1 && matches!(self.kind, Kind::StudyCard { .. }) && [2, 5].contains(&at) {
                at += n;
                continue;
            }
            let cells = self.fields[at..at + n].iter().map(|(label, editor)| field(label.clone(), editor.clone(), cx).flex_1().min_w(px(0.)));
            body = body.child(div().flex().gap(space::S3).children(cells.collect::<Vec<_>>()));
            at += n;
        }
        if let Kind::Forecast { tab: "tasks", toggles, .. } = &self.kind {
            let n = toggles.len();
            let mut deps = div().flex().flex_col().gap(space::S1);
            let mut done = None;
            if n == 1 {
                deps = deps.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucun autre jalon", cx)));
            }
            for (i, (_, label, on)) in toggles.iter().enumerate() {
                let row = div()
                    .id(("case-jalon", i))
                    .role(gpui::Role::CheckBox)
                    .aria_label(label.clone())
                    .aria_selected(*on)
                    .tab_index(0)
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Kind::Forecast { toggles, .. } = &mut this.kind
                            && let Some(t) = toggles.get_mut(i)
                        {
                            t.2 = !t.2;
                        }
                        cx.notify();
                    }))
                    .child(icon(if *on { Icon::SquareCheck } else { Icon::Square }, 16., if *on { t.accent } else { t.text_muted }))
                    .child(div().text_size(px(14.)).text_color(t.text).child(label.clone()));
                if i + 1 == n {
                    done = Some(row);
                } else {
                    deps = deps.child(row);
                }
            }
            body = body
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Étapes à terminer avant ce jalon", cx)))
                        .child(deps),
                )
                .children(done);
        }
        if let Kind::Homework { toggles, .. } | Kind::Planner { toggles, .. } | Kind::Level { toggles, .. } | Kind::Study { toggles, .. } | Kind::Finance { toggles, .. } = &self.kind {
            let mut checks = div().flex().flex_col().gap(space::S1);
            for (i, (_, label, on)) in toggles.iter().enumerate() {
                checks = checks.child(
                    div()
                        .id(("case-consigne", i))
                        .role(gpui::Role::CheckBox)
                        .aria_label(label.clone())
                        .aria_selected(*on)
                        .tab_index(0)
                        .min_h(px(32.))
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Kind::Homework { toggles, .. } | Kind::Planner { toggles, .. } | Kind::Level { toggles, .. } | Kind::Study { toggles, .. } | Kind::Finance { toggles, .. } = &mut this.kind
                                && let Some(t) = toggles.get_mut(i)
                            {
                                t.2 = !t.2;
                            }
                            cx.notify();
                        }))
                        .child(icon(if *on { Icon::SquareCheck } else { Icon::Square }, 16., if *on { t.accent } else { t.text_muted }))
                        .child(div().flex_1().text_size(px(14.)).text_color(t.text).child(label.clone())),
                );
            }
            body = body.child(checks);
        }
        if let Kind::Planner { op: "slot", found, .. } = &self.kind {
            let hours = found.iter().flatten().take(24).enumerate().map(|(i, h)| {
                let hour = h.clone();
                button(("creneau", i), h.clone(), ButtonKind::Ghost, cx).aria_label(format!("Choisir {h}")).on_click(cx.listener(move |this, _, _, cx| {
                    let hour = hour.clone();
                    this.fields[1].1.update(cx, |e, cx| e.set_text(hour, cx));
                    cx.notify();
                }))
            });
            let hours: Vec<_> = hours.collect();
            body = body
                .child(div().flex().child(button("chercher-creneaux", "Chercher les créneaux libres", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| {
                    cx.emit(FormEvent::FindSlots);
                    this.error = None;
                    cx.notify();
                }))))
                .when(found.as_ref().is_some_and(Vec::is_empty), |d| {
                    d.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucun créneau libre dans cette plage", cx)))
                })
                .when(!hours.is_empty(), |d| {
                    d.child(div().flex().flex_wrap().gap(space::S1).children(hours))
                        .child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Un rendez-vous sans durée occupe 30 minutes dans cette recherche", cx)))
                });
        }
        if matches!(self.kind, Kind::Event { .. }) {
            let mut row = div().flex().gap(space::S2);
            for (i, (_, label)) in REPEATS.iter().enumerate() {
                let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                row = row.child(button(("repetition", i), *label, kind, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.repeat = i;
                    cx.notify();
                })));
            }
            body = body.child(row);
        }
        if matches!(self.kind, Kind::NewLevel) {
            let mut row = div().flex().gap(space::S2);
            for (i, label) in ["Parcours des cristaux · prêt à jouer", "Terrain libre"].into_iter().enumerate() {
                let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                row = row.child(button(("depart-niveau", i), label, kind, cx).aria_selected(i == self.repeat).on_click(cx.listener(move |this, _, _, cx| {
                    this.repeat = i;
                    cx.notify();
                })));
            }
            body = body.child(row);
        }
        if matches!(self.kind, Kind::Backup) {
            let mut row = div().flex().gap(space::S2);
            for (i, (_, label)) in HOURS.iter().enumerate() {
                let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                row = row.child(button(("frequence", i), *label, kind, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.repeat = i;
                    cx.notify();
                })));
            }
            body = body.child(row);
        }
        if let Kind::Business { op: Some(op), .. } = &self.kind {
            use business::Operation as O;
            let choices: Option<(&str, &[(&'static str, &'static str)])> = match op {
                O::Hypothesis => Some(("État", &business::STATES)),
                O::Proof => Some(("Type d’élément", &business::KINDS)),
                O::Trial => Some(("Un meilleur résultat est", &business::DIRECTIONS)),
                _ => None,
            };
            if let Some((title, list)) = choices {
                let mut row = div().flex().flex_wrap().items_center().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(title));
                for (i, (_, label)) in list.iter().enumerate() {
                    let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                    row = row.child(button(("choix-cahier", i), *label, kind, cx).aria_selected(i == self.repeat).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.repeat = i;
                            cx.notify();
                        },
                    )));
                }
                body = body.child(row);
            }
            if let (O::Decision, Kind::Business { hypothesis, note, .. }) = (op, &self.kind)
                && !hypothesis.is_empty()
            {
                // `note` porte le titre de l’hypothèse sélectionnée.
                let mut row =
                    div().flex().flex_wrap().items_center().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Hypothèse liée", cx)));
                for (i, label) in ["Projet entier".to_owned(), note.clone()].into_iter().enumerate() {
                    let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                    row = row.child(button(("hypothese-liee", i), label, kind, cx).aria_selected(i == self.repeat).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.repeat = i;
                            cx.notify();
                        },
                    )));
                }
                body = body.child(row);
            }
            if *op == O::Trial {
                body = body.child(
                    div()
                        .text_size(px(13.))
                        .text_color(t.text_muted)
                        .child(tr("Entre les deux seuils, le cahier indique Ajuster. Les seuils sont fixés dès la première mesure.", cx)),
                );
            }
        }
        if matches!(self.kind, Kind::Montage { track: Track::Cuts, .. }) {
            let mut row = div().flex().items_center().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Version du montage", cx)));
            for (i, label) in ["Version A", "Version B"].into_iter().enumerate() {
                let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                row =
                    row.child(button(("version-extrait", i), label, kind, cx).aria_selected(i == self.repeat).on_click(cx.listener(move |this, _, _, cx| {
                        this.repeat = i;
                        cx.notify();
                    })));
            }
            body = body.child(row);
        }
        if let Kind::Venture { op: "article", .. } = &self.kind {
            body = body.child(
                div().flex().child(
                    button("fichier-article", "Choisir un fichier HTML, Markdown ou texte", ButtonKind::Secondary, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.choose_article(cx))),
                ),
            );
        }
        if let Kind::Homework { op: "rubric", .. } = &self.kind {
            body = body.child(
                div().flex().child(
                    button("fichier-grille", "Choisir un fichier TXT ou TSV", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.choose_rubric(cx))),
                ),
            );
        }
        if let Kind::Study { op: "import", .. } = &self.kind {
            body = body.child(
                div().flex().child(
                    button("fichier-cartes", "Choisir un fichier CSV, TSV ou TXT", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.choose_card_table(cx))),
                ),
            );
        }
        if let Some(error) = &self.error {
            body = body.child(div().text_size(px(13.)).text_color(t.negative).child(crate::chrome::short(error)));
        }
        let mut actions =
            vec![button("annuler", "Annuler", ButtonKind::Ghost, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(FormEvent::Close))).into_any_element()];
        if let Kind::Event { existing: Some(e), .. } = &self.kind {
            let id = e.id.clone();
            actions.insert(
                0,
                button("supprimer", "Supprimer", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(FormEvent::Submit(Submit::DeleteEvent(id.clone())))))
                    .into_any_element(),
            );
        }
        if let Kind::Portfolio { op: op @ (PortfolioOp::Item | PortfolioOp::Template), id: Some(id), .. } = &self.kind {
            let (op, id) = (*op, id.clone());
            actions.insert(
                0,
                button("retirer", "Retirer", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(FormEvent::Submit(Submit::Portfolio { op, id: Some(id.clone()), values: Vec::new(), picks: Vec::new(), remove: true }))
                    }))
                    .into_any_element(),
            );
        }
        if let Kind::Scene { removable: true, .. } = &self.kind {
            actions.insert(
                0,
                button("retirer-note", "Retirer la note", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, _, cx| match this.build_scene(true, cx) {
                        Ok(s) => cx.emit(FormEvent::Submit(s)),
                        Err(e) => {
                            this.error = Some(e.into());
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        if let Kind::Level { removable: Some(label), .. } = &self.kind {
            actions.insert(
                0,
                button("retirer-niveau", *label, ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, _, cx| match this.build_level(true, cx) {
                        Ok(s) => cx.emit(FormEvent::Submit(s)),
                        Err(e) => {
                            this.error = Some(e.into());
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        if let Kind::Study { set, .. } = &self.kind
            && set.index.is_some()
        {
            actions.insert(
                0,
                button("retirer-preparation", "Retirer", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, _, cx| match this.build_study(true, cx) {
                        Ok(s) => cx.emit(FormEvent::Submit(s)),
                        Err(e) => {
                            this.error = Some(e.into());
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        if let Kind::ProjectFiles(sheet) = &self.kind {
            let extra = sheet.extra(cx);
            if !extra.is_empty() {
                actions = extra;
            }
        }
        if let Kind::Homework { removable: true, .. } = &self.kind {
            actions.insert(
                0,
                button("retirer-fiche", "Retirer la fiche", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.remove_homework(cx)))
                    .into_any_element(),
            );
        }
        if let Kind::Venture { removable: true, op, .. } = &self.kind {
            actions.insert(
                0,
                button("retirer-activite", if *op == "table-row" { "Retirer la ligne" } else { "Retirer cette fiche" }, ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, _, cx| match this.build_venture(true, cx) {
                        Ok(s) => cx.emit(FormEvent::Submit(s)),
                        Err(e) => {
                            this.error = Some(e.into());
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        if let Kind::Finance { removable: true, .. } = &self.kind {
            actions.insert(
                0,
                button("retirer", "Retirer cette fiche", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, _, cx| match this.build_finance(true, cx) {
                        Ok(s) => cx.emit(FormEvent::Submit(s)),
                        Err(e) => {
                            this.error = Some(e.into());
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        if let Kind::Layout { removable: true, .. } = &self.kind {
            actions.insert(
                0,
                button("retirer", "Retirer", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(|this, _, _, cx| match this.build_layout(true, cx) {
                        Ok(s) => cx.emit(FormEvent::Submit(s)),
                        Err(e) => {
                            this.error = Some(e.into());
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        if let Kind::Montage { track, id: Some(id), .. } = &self.kind {
            let (track, id) = (*track, id.clone());
            actions.insert(
                0,
                button("retirer", "Retirer", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(FormEvent::Submit(Submit::Montage { track, id: Some(id.clone()), item: Value::Null, remove: true }))
                    }))
                    .into_any_element(),
            );
        }
        actions
            .push(button("valider", self.confirm_label(), ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.submit(cx))).into_any_element());
        div()
            .id("formulaire")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &Newline, _, cx| this.submit(cx)))
            .when(matches!(self.kind, Kind::Trash { .. } | Kind::ProjectFiles(_)), |d| {
                d.on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                    if e.keystroke.key == "enter" {
                        this.submit(cx);
                    }
                }))
            })
            .child(sheet_layout(self.title(), body, actions, cx))
    }
}

/// Taille de la feuille d’un formulaire.
/// Champs par ligne : la « Scène 3D » range côte à côte les nombres d’une même mesure.
fn scene_rows(kind: &Kind, count: usize) -> Vec<usize> {
    const GROUPS: [&[&str]; 7] = [&["x", "y", "z"], &["angle", "scale"], &["w", "h", "d"], &["color", "sides"], &["sky", "color"], &["power", "fill"], &["azimuth", "height"]];
    match kind {
        Kind::Planner { op: "slot", .. } => return vec![3, 2, 2],
        Kind::Study { op: "intervals", .. } => return vec![3],
        Kind::Planner { .. } => return vec![1, 2],
        // Réglages numériques deux par deux.
        Kind::Level { op: "camera" | "jump", .. } => return vec![2; count / 2],
        _ => {}
    }
    let Kind::Scene { values, .. } = kind else { return vec![1; count] };
    let mut out = Vec::new();
    let mut at = 0;
    while at < count {
        let group = GROUPS.iter().find(|g| values[at..].iter().map(|v| v.0.as_str()).take(g.len()).eq(g.iter().copied()));
        let n = group.map_or(1, |g| g.len());
        out.push(n);
        at += n;
    }
    out
}

pub fn size(kind: &Kind) -> (f32, f32) {
    match kind {
        Kind::Level { op, values, choices, toggles, notes, .. } => {
            let picks: Vec<usize> = choices.iter().map(|c| c.1.selected).collect();
            let hidden = crate::atelier2d_fiches::hidden(op, choices, &picks);
            let shown = |k: &str| !hidden.contains(&k);
            let long = values.iter().filter(|v| v.3).count() as f32;
            let rows = values.iter().filter(|v| shown(&v.0)).count() as f32 / if matches!(*op, "camera" | "jump") { 2. } else { 1. };
            let picks: f32 = choices.iter().filter(|c| shown(&c.0)).map(|c| 40. + 36. * (c.1.options.iter().map(|o| o.1.chars().count() + 5).sum::<usize>() as f32 / 68.).ceil()).sum();
            (640., (200. + 74. * rows + 90. * long + picks + 32. * toggles.len() as f32 + 24. * notes.len() as f32).min(860.))
        }
        Kind::Scene { values, choices, notes, .. } => {
            let long = values.iter().filter(|v| v.3).count() as f32;
            let rows = scene_rows(kind, values.len()).len() as f32;
            (640., (200. + 80. * rows + 90. * long + 70. * choices.len() as f32 + 22. * notes.len() as f32).min(860.))
        }
        Kind::Trash { .. } | Kind::EventDelete { .. } => (520., 280.),
        Kind::ProjectFiles(sheet) => sheet.size(),
        Kind::PrefText { .. } => (520., 300.),
        Kind::Capture { .. } => (560., 290.),
        Kind::RobloxPlace => (560., 340.),
        Kind::Routines { .. } => (600., 400.),
        Kind::Stock { inputs, choices, .. } => (600., (200. + 74. * inputs.len() as f32 + 70. * choices.len() as f32).min(820.)),
        Kind::Planner { op: "slot", .. } => (640., 640.),
        Kind::Homework { values, choices, toggles, notes, .. } | Kind::Planner { values, choices, toggles, notes, .. } => {
            let long = values.iter().filter(|v| v.3).count() as f32;
            (
                640.,
                (200. + 74. * values.len() as f32 + 90. * long + 70. * choices.len() as f32 + 32. * toggles.len() as f32 + 22. * notes.len() as f32).min(860.),
            )
        }
        Kind::Finance { values, choices, toggles, notes, .. } => {
            let long = values.iter().filter(|v| v.3).count() as f32;
            (
                640.,
                (200. + 74. * values.len() as f32 + 90. * long + 70. * choices.len() as f32 + 32. * toggles.len() as f32 + 22. * notes.len() as f32).min(860.),
            )
        }
        Kind::Venture { op: "table-field", .. } => (640., 640.),
        Kind::Venture { values, choices, notes, .. } | Kind::Team { values, choices, notes, .. } => {
            let long = values.iter().filter(|v| v.3).count() as f32;
            (640., (200. + 74. * values.len() as f32 + 90. * long + 70. * choices.len() as f32 + 22. * notes.len() as f32).min(860.))
        }
        Kind::Layout { values, choices, .. } => {
            let long = values.iter().filter(|v| v.3).count() as f32;
            (640., (200. + 74. * values.len() as f32 + 90. * long + 70. * choices.len() as f32).min(860.))
        }
        Kind::Budget { inputs, choices, notes, .. } => {
            (600., (200. + 74. * inputs.len() as f32 + 70. * choices.len() as f32 + 22. * notes.len() as f32).min(820.))
        }
        Kind::Forecast { values, choices, toggles, .. } => {
            (620., (220. + 74. * values.len() as f32 + 70. * choices.len() as f32 + 32. * toggles.len() as f32).min(820.))
        }
        Kind::Version { .. } => (560., 360.),
        Kind::VersionRestore { files } => (560., (260. + 30. * files.len().min(12) as f32).min(640.)),
        Kind::GameTest { sheet: Some(Sheet::Report | Sheet::Scenario), .. } => (660., 780.),
        Kind::GameTest { sheet: Some(Sheet::Group | Sheet::Activity | Sheet::Plan), .. } => (580., 600.),
        Kind::GameTest { .. } => (620., 520.),
        Kind::Carnet { values, .. } => (620., if values.len() > 4 { 760. } else { 560. }),
        Kind::Rename { .. } => (560., 320.),
        Kind::NewNote => (560., 340.),
        Kind::ClaudeResult { .. } => (640., 640.),
        Kind::Event { .. } => (600., 640.),
        Kind::Backup => (600., 460.),
        Kind::Restore => (560., 320.),
        Kind::NewProject { .. } => (620., 560.),
        Kind::AddTask { .. } => (560., 340.),
        Kind::Steps { .. } => (600., 320.),
        Kind::StepsReview { steps, .. } => (640., (260. + 86. * steps.len() as f32).min(720.)),
        Kind::NewLevel => (560., 480.),
        Kind::StudyCard { .. } => (620., 760.),
        Kind::Study { op: "intervals", .. } => (560., 340.),
        Kind::Study { values, toggles, notes, .. } => {
            let long = values.iter().filter(|v| v.3).count() as f32;
            (600., 200. + 74. * values.len() as f32 + 60. * long + 40. * toggles.len() as f32 + 32. * notes.len() as f32)
        }
        Kind::NewDrawing => (560., 460.),
        Kind::Drawing { values, choices, notes, .. } => (560., 190. + 74. * values.len() as f32 + 80. * choices.len() as f32 + 32. * notes.len() as f32),
        Kind::Montage { track: Track::Shots, .. } => (560., 520.),
        Kind::Montage { track: Track::Cuts, .. } => (560., 460.),
        Kind::Montage { .. } => (560., 380.),
        Kind::MontageExport { .. } => (560., 280.),
        Kind::Portfolio { op: PortfolioOp::Item, .. } => (640., 720.),
        Kind::Portfolio { op: PortfolioOp::Edge, .. } => (640., 560.),
        Kind::Portfolio { op: PortfolioOp::Template, .. } => (600., 520.),
        Kind::Portfolio { op: PortfolioOp::Capacity, .. } => (520., 280.),
        Kind::Portfolio { op: PortfolioOp::Apply, .. } => (600., 400.),
        Kind::Business { op: Some(business::Operation::Trial), .. } => (600., 700.),
        Kind::Business { op: Some(business::Operation::Proof), .. } => (600., 620.),
        Kind::Business { .. } => (600., 520.),
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn hours_are_read_the_way_people_type_them() {
        assert_eq!(clock("9").as_deref(), Some("09:00"));
        assert_eq!(clock("9h").as_deref(), Some("09:00"));
        assert_eq!(clock("9h30").as_deref(), Some("09:30"));
        assert_eq!(clock("14:05").as_deref(), Some("14:05"));
        assert_eq!(clock("0930").as_deref(), Some("09:30"));
        assert_eq!(clock("25h"), None);
        assert_eq!(clock("midi"), None);
    }
}
