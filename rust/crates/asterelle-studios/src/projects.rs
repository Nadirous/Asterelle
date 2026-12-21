//! Projets et modèles : portage de la partie « projets » du bundle 0.8.2.
//!
//! Un projet est un dossier `Projets/<modèle>/<titre>/` dont la fiche est
//! `Projets/<modèle>/<titre>/<titre>.md`. Le dossier du modèle (« Jeux », « Révisions »…)
//! donne son type. Rien n’est stocké ailleurs que dans les notes : un projet archivé
//! porte la marque `<!-- Asterelle projet archivé -->` dans sa fiche.

use std::sync::LazyLock;

use regex::Regex;

/// Modèles de projet (`Nm` dans la 0.8.2), dans l’ordre des boutons de création.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Template {
    Game,
    Roblox,
    Study,
    Art,
    Business,
    Planning,
    Video,
    Blank,
}

pub const TEMPLATES: [Template; 8] =
    [Template::Game, Template::Roblox, Template::Study, Template::Art, Template::Video, Template::Business, Template::Planning, Template::Blank];

impl Template {
    pub fn id(self) -> &'static str {
        match self {
            Template::Game => "game",
            Template::Roblox => "roblox",
            Template::Study => "study",
            Template::Art => "art",
            Template::Business => "business",
            Template::Planning => "planning",
            Template::Video => "video",
            Template::Blank => "blank",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        TEMPLATES.into_iter().find(|t| t.id() == id)
    }

    /// Nom affiché (« Jeu », « Révisions »…).
    pub fn name(self) -> &'static str {
        match self {
            Template::Game => "Jeu",
            Template::Roblox => "Jeu Roblox",
            Template::Study => "Révisions",
            Template::Art => "Dessin",
            Template::Business => "Business",
            Template::Planning => "Organisation",
            Template::Video => "Montage vidéo",
            Template::Blank => "Libre",
        }
    }

    /// Dossier sous `Projets/`.
    pub fn folder(self) -> &'static str {
        match self {
            Template::Game => "Jeux",
            Template::Roblox => "Jeux Roblox",
            Template::Study => "Révisions",
            Template::Art => "Dessin",
            Template::Business => "Business",
            Template::Planning => "Organisation",
            Template::Video => "Montage vidéo",
            Template::Blank => "Libre",
        }
    }

    /// Bouton de création (`Zh`).
    pub fn action(self) -> &'static str {
        match self {
            Template::Game => "Créer un jeu",
            Template::Roblox => "Créer sur Roblox",
            Template::Study => "Préparer mes révisions",
            Template::Art => "Commencer un dessin",
            Template::Video => "Préparer un montage",
            Template::Business => "Tester une idée",
            Template::Planning => "Organiser un projet",
            Template::Blank => "Créer un projet libre",
        }
    }

    /// Phrase sous le nom, dans le choix du modèle (`cj`).
    pub fn describe(self) -> &'static str {
        match self {
            Template::Game => "Fabriquer et tester un niveau",
            Template::Roblox => "Préparer un jeu pour Roblox Studio",
            Template::Study => "Créer des cartes pour apprendre",
            Template::Art => "Dessiner sur une toile",
            Template::Business => "Tester une idée et estimer le budget",
            Template::Planning => "Répartir le travail et les dates",
            Template::Video => "Découper une vidéo et ajouter du texte",
            Template::Blank => "Partir d’une page vide",
        }
    }

    /// Famille de filtre (`Xh`) : jeux, études, création, organisation.
    pub fn family(self) -> Family {
        match self {
            Template::Game | Template::Roblox => Family::Play,
            Template::Study => Family::Study,
            Template::Art | Template::Video => Family::Make,
            Template::Business | Template::Planning | Template::Blank => Family::Plan,
        }
    }

    /// Atelier propre au modèle (`Lm`), ouvert depuis « Reprendre le projet ».
    pub fn workshop(self) -> Option<&'static str> {
        match self {
            Template::Game => Some("Atelier 2D"),
            Template::Roblox => Some("Atelier Roblox Studio"),
            Template::Study => Some("Cartes de révision"),
            Template::Art => Some("Atelier de dessin"),
            Template::Business => Some("Tester mon idée"),
            Template::Planning => Some("Portefeuille de projets"),
            Template::Video => Some("Ouvrir le montage"),
            Template::Blank => None,
        }
    }

    /// Corps de la fiche, mot pour mot.
    pub fn body(self) -> &'static str {
        match self {
            Template::Game => "## Idée du jeu\n\n## Ce que fait le joueur\n\n## Première version jouable\n\n- [ ] Décrire une mécanique\n- [ ] Préparer un prototype\n- [ ] Faire un premier test\n\n## Visuels et sons",
            Template::Roblox => "## Idée du jeu\n\n## Ce que fait le joueur\n\n## Place de test\n\n- [ ] Choisir une place dans Roblox Studio\n- [ ] Préparer un premier module\n- [ ] Tester le parcours du joueur\n\n## Résultats à revoir",
            Template::Study => "## Objectif de révision\n\n## Notions à comprendre\n\n## Questions pour me tester\n\n## Exercices\n\n- [ ] Relire le cours\n- [ ] Répondre aux questions sans aide\n- [ ] Reprendre les erreurs",
            Template::Art => "## Sujet et intention\n\n## Références\n\n## Cadrage et couleurs\n\n- [ ] Faire quelques croquis\n- [ ] Choisir une composition\n- [ ] Préparer le dessin final",
            Template::Business => "## Le besoin\n\n## À qui s’adresse le projet\n\n## Ce que je propose\n\n## Budget et hypothèses\n\n- [ ] Vérifier le besoin\n- [ ] Estimer les coûts\n- [ ] Choisir la prochaine action",
            Template::Planning => "## Résultat attendu\n\n## Dates à retenir\n\n## À faire\n\n- [ ] Fixer les priorités\n- [ ] Estimer le temps nécessaire\n- [ ] Décider du prochain point",
            Template::Video => "## Idée de la vidéo\n\n## Plans à tourner\n\n## Points à revoir\n\n- [ ] Préparer les plans\n- [ ] Poser des repères de montage\n- [ ] Exporter les chapitres",
            Template::Blank => "## Objectif\n\n## À faire",
        }
    }

    fn from_folder(folder: &str) -> Option<Self> {
        TEMPLATES.into_iter().find(|t| t.folder() == folder)
    }
}

/// Filtres de « Mon atelier » (`Xh`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    All,
    Play,
    Study,
    Make,
    Plan,
    Archive,
}

pub const FAMILIES: [Family; 6] = [Family::All, Family::Play, Family::Study, Family::Make, Family::Plan, Family::Archive];

impl Family {
    pub fn label(self) -> &'static str {
        match self {
            Family::All => "Tous",
            Family::Play => "Jeux",
            Family::Study => "Études",
            Family::Make => "Création",
            Family::Plan => "Organisation",
            Family::Archive => "Archives",
        }
    }

    /// Un projet archivé ne paraît que sous « Archives » ; les autres filtres le cachent.
    pub fn shows(self, project: &Project, archived: bool) -> bool {
        match self {
            Family::Archive => archived,
            Family::All => !archived,
            f => !archived && project.template.family() == f,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// Chemin de la fiche.
    pub path: String,
    pub title: String,
    pub template: Template,
    /// `Projets/<modèle>/<titre>`.
    pub folder: String,
}

impl Project {
    /// `L()` : la fiche d’un projet, et seulement elle.
    pub fn from_path(path: &str) -> Option<Self> {
        let parts: Vec<&str> = path.split('/').collect();
        let [root, folder, title, file] = parts[..] else { return None };
        let template = Template::from_folder(folder)?;
        if root != "Projets" || title.is_empty() || file != format!("{title}.md") {
            return None;
        }
        Some(Self { path: path.into(), title: title.into(), template, folder: format!("Projets/{folder}/{title}") })
    }

    /// `Fm()` : projet d’une note rangée dans son dossier (sous-dossiers compris).
    pub fn containing(path: &str) -> Option<Self> {
        if !path.starts_with("Projets/") {
            return None;
        }
        let mut parts = path.split('/');
        let (root, folder, title) = (parts.next()?, parts.next()?, parts.next()?);
        parts.next()?;
        Self::from_path(&format!("{root}/{folder}/{title}/{title}.md"))
    }

    pub fn contains(&self, path: &str) -> bool {
        path.strip_prefix(&self.folder).is_some_and(|rest| rest.starts_with('/'))
    }
}

pub const BAD_TITLE: &str = "Choisis un nom de projet sans barre oblique.";
pub const EXISTS: &str = "Il y a déjà un projet de ce nom dans ce modèle.";
pub const ARCHIVED_DONE: &str = "Projet rangé dans Mes projets → Archives.";
pub const ACTIVE_AGAIN: &str = "Le projet est de nouveau actif.";
pub const STEPS_ADDED: &str = "Étapes ajoutées au projet.";
pub const BAD_TEMPLATE: &str = "Choisis un modèle de projet.";
const FORBIDDEN: &[char] = &['\\', '/', '<', '>', ':', '"', '|', '?', '*'];

/// Création d’un projet : chemin de la fiche et texte, comme l’action `project` de la 0.8.2.
pub fn create(title: &str, template: Template, exists: impl Fn(&str) -> bool) -> Result<(String, String), String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 100 || title == "." || title == ".." || title.contains(FORBIDDEN) || title.chars().any(char::is_control) {
        return Err(BAD_TITLE.into());
    }
    let path = format!("Projets/{}/{title}/{title}.md", template.folder());
    if exists(&path) {
        return Err(EXISTS.into());
    }
    Ok((path, format!("# {title}\n\n{}\n", template.body())))
}

pub const ARCHIVE_MARK: &str = "<!-- Asterelle projet archivé -->";
static ARCHIVED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^<!-- Asterelle projet archivé -->[ \t]*(?:\r?\n|$)").unwrap());

pub fn is_archived(text: &str) -> bool {
    ARCHIVED.is_match(text)
}

/// `jm()` : ajoute ou retire la marque d’archive, sans toucher au reste.
pub fn set_archived(text: &str, archived: bool) -> String {
    if archived == is_archived(text) {
        return text.into();
    }
    if !archived {
        return ARCHIVED.replace(text, "").into_owned();
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    format!("{text}{}{ARCHIVE_MARK}{eol}", if text.ends_with(eol) { "" } else { eol })
}

pub(crate) static TASK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*(?:[-*+]|\d+\.) +)\[([ xX])\] +(.*)$").unwrap());
pub(crate) static META: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+<!-- asterelle-task ([^\r\n]*?) -->[ \t]*$").unwrap());
static DUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:📅 |@)(\d{4}-\d{2}-\d{2})(?:\D|$)").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]{2,}").unwrap());

/// Tâche d’une note (`pi()`), avec la ligne où elle se trouve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub path: String,
    pub line: usize,
    /// Texte de la case, sans les métadonnées d’Asterelle.
    pub title: String,
    /// Texte sans l’échéance.
    pub label: String,
    pub done: bool,
    pub due: Option<String>,
}

fn valid_day(day: &str) -> bool {
    let b = day.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (day[..4].parse::<u32>(), day[5..7].parse::<u32>(), day[8..].parse::<u32>()) else { return false };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12).contains(&m) && d >= 1 && d <= days[m as usize - 1]
}

/// `mi()` : cases à cocher d’une note, hors blocs de code.
pub fn tasks(path: &str, text: &str) -> Vec<Task> {
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    for (line, raw) in text.split('\n').enumerate() {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let trimmed = raw.trim_start();
        if fence.is_none() && !trimmed.starts_with(['`', '~']) && !trimmed.contains("] ") {
            continue;
        }
        let marker: String = trimmed.chars().take_while(|c| *c == '`' || *c == '~').collect();
        let is_fence = marker.len() >= 3 && marker.chars().all(|c| c == marker.chars().next().unwrap_or('`'));
        if let Some(open) = &fence {
            if is_fence && marker.starts_with(&open[..1]) && marker.len() >= open.len() && trimmed[marker.len()..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if is_fence {
            fence = Some(marker);
            continue;
        }
        let Some(c) = TASK.captures(raw) else { continue };
        let title = if c[3].contains("<!--") { META.replace(&c[3], "").trim_end().to_owned() } else { c[3].trim_end().to_owned() };
        let due = if title.contains(['@', '📅']) { DUE.captures(&title).map(|d| d[1].to_owned()) } else { None };
        let label = match due {
            Some(_) => SPACES.replace_all(&DUE.replace(&title, |d: &regex::Captures| d[0][d[0].find(&d[1]).unwrap_or(0) + 10..].to_owned()), " ").trim().to_owned(),
            None if title.contains("  ") || title.contains('\t') => SPACES.replace_all(&title, " ").trim().to_owned(),
            None => title.trim().to_owned(),
        };
        out.push(Task { path: path.into(), line, title, label, done: &c[2] != " ", due });
    }
    out
}

impl Task {
    /// Échéance réelle (une date impossible ne compte pas).
    pub fn real_due(&self) -> Option<&str> {
        self.due.as_deref().filter(|d| valid_day(d))
    }
}

/// Coche ou décoche la case de la ligne donnée ; `None` si la ligne n’est plus une case.
pub fn toggle(text: &str, line: usize) -> Option<String> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let current = *lines.get(line)?;
    let c = TASK.captures(current.strip_suffix('\r').unwrap_or(current))?;
    let mark = c.get(2)?;
    let next = if mark.as_str() == " " { "x" } else { " " };
    let replaced = format!("{}{next}{}", &current[..mark.start()], &current[mark.end()..]);
    lines[line] = &replaced;
    Some(lines.join("\n"))
}

static HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:---[ \t]*\r?\n(?:[^\r\n]*\r?\n)*?---[ \t]*\r?\n)?(?:#[ \t]+[^\r\n]+(?:\r?\n|$))?(?:[ \t]*\r?\n)*").unwrap());
static LEADING_TASK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[-*+] +\[[ xX]\] ").unwrap());

pub const BAD_TASK: &str = "Écris un intitulé de 180 caractères maximum sur une ligne.";
pub const BAD_DUE: &str = "Choisis une échéance valide.";

/// `Im()` : ajoute une tâche en tête de fiche, après le titre.
pub fn add_task(text: &str, title: &str, due: Option<&str>) -> Result<String, String> {
    add_task_with(text, title, due, "")
}

/// Comme `add_task`, avec le commentaire `asterelle-task` de fin de ligne.
pub(crate) fn add_task_with(text: &str, title: &str, due: Option<&str>, meta: &str) -> Result<String, String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 180 || title.contains(['\r', '\n']) {
        return Err(BAD_TASK.into());
    }
    if due.is_some_and(|d| !valid_day(d)) {
        return Err(BAD_DUE.into());
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let head = HEAD.find(text).map_or("", |m| m.as_str());
    let rest = &text[head.len()..];
    let sep = if head.is_empty() || head.ends_with(&format!("{eol}{eol}")) {
        ""
    } else if head.ends_with(eol) {
        eol
    } else {
        "\n\n"
    };
    let sep = if sep == "\n\n" { format!("{eol}{eol}") } else { sep.to_owned() };
    let due = due.map(|d| format!(" @{d}")).unwrap_or_default();
    let gap = if LEADING_TASK.is_match(rest) { "" } else { eol };
    Ok(format!("{head}{sep}- [ ] {title}{due}{meta}{eol}{gap}{rest}"))
}

pub const BAD_DIRECTIONS: &str = "Prépare jusqu’à 18 étapes de 230 caractères chacune.";
static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:[-*•]|\d+[.)])\s+").unwrap());
static POLITE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(?:veuillez|il faut|merci de)\s+").unwrap());
static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// « Découper une consigne » : une étape par ligne ou par phrase, 18 au plus.
pub fn split_directions(text: &str) -> Result<Vec<String>, String> {
    let mut steps = Vec::new();
    for line in text.trim().lines() {
        let line = BULLET.replace(line, "");
        // Coupe après . ! ? ; suivis d’espaces puis d’une majuscule.
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let mut start = 0;
        let mut i = 0;
        while i < chars.len() {
            let (pos, c) = chars[i];
            if matches!(c, '.' | '!' | '?' | ';') {
                let mut j = i + 1;
                while j < chars.len() && chars[j].1.is_whitespace() {
                    j += 1;
                }
                if j > i + 1 && j < chars.len() && chars[j].1.is_uppercase() {
                    steps.push(line[start..pos + c.len_utf8()].to_owned());
                    start = chars[j].0;
                    i = j;
                    continue;
                }
            }
            i += 1;
        }
        steps.push(line[start..].to_owned());
    }
    let steps: Vec<String> = steps.into_iter().map(|s| WS.replace_all(&POLITE.replace(&s, ""), " ").trim().to_owned()).filter(|s| !s.is_empty()).collect();
    if steps.is_empty() || steps.len() > 18 || steps.iter().any(|s| s.chars().count() > 230) {
        return Err(BAD_DIRECTIONS.into());
    }
    Ok(steps)
}

/// Ajoute les étapes dans l’ordre, la première en tête (comme `reverse().reduce(Im)`).
pub fn add_steps(text: &str, steps: &[String]) -> Result<String, String> {
    steps.iter().rev().try_fold(text.to_owned(), |t, s| add_task(&t, s, None))
}

/// Vue d’ensemble d’un projet (page projet de la 0.8.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overview {
    /// Tâches ouvertes, par échéance (sans échéance à la fin).
    pub open: Vec<Task>,
    pub done: Vec<Task>,
    /// Autres notes du dossier, de la plus récente à la plus ancienne.
    pub notes: Vec<String>,
    pub archived: bool,
}

impl Overview {
    /// `notes` : (chemin, texte, date de modification) de tout le coffre.
    pub fn of<'a>(project: &Project, notes: impl IntoIterator<Item = (&'a str, &'a str, i64)>) -> Self {
        let mut inside: Vec<(&str, &str, i64)> = notes.into_iter().filter(|(p, _, _)| project.contains(p)).collect();
        let mut all: Vec<Task> = inside.iter().flat_map(|(p, t, _)| tasks(p, t)).collect();
        let archived = inside.iter().any(|(p, t, _)| *p == project.path && is_archived(t));
        let done: Vec<Task> = all.iter().filter(|t| t.done).cloned().collect();
        all.retain(|t| !t.done);
        all.sort_by(|a, b| a.due.as_deref().unwrap_or("9999-99-99").cmp(b.due.as_deref().unwrap_or("9999-99-99")));
        inside.retain(|(p, _, _)| *p != project.path);
        inside.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(b.0)));
        Self { open: all, done, notes: inside.into_iter().map(|(p, _, _)| p.to_owned()).collect(), archived }
    }

    pub fn total(&self) -> usize {
        self.open.len() + self.done.len()
    }

    /// « 2 sur 5 terminées ».
    pub fn progress(&self) -> String {
        let d = self.done.len();
        format!("{d} sur {} terminée{}", self.total(), if d == 1 { "" } else { "s" })
    }
}

/// Projet du coffre avec sa vue d’ensemble et sa dernière modification.
#[derive(Clone, Debug)]
pub struct Card {
    pub project: Project,
    pub overview: Overview,
    pub modified: i64,
}

/// Tous les projets d’un coffre (chemin, texte, modification), du plus récent au plus ancien.
/// Un dossier de projet sans sa fiche n’est pas un projet.
pub fn collect<'a>(notes: &[(&'a str, &'a str, i64)]) -> Vec<Card> {
    let mut groups: std::collections::HashMap<String, (Project, Vec<usize>)> = std::collections::HashMap::new();
    for (i, (path, _, _)) in notes.iter().enumerate() {
        if let Some(p) = Project::containing(path) {
            groups.entry(p.path.clone()).or_insert_with(|| (p, Vec::new())).1.push(i);
        }
    }
    let mut cards: Vec<Card> = groups
        .into_values()
        .filter(|(p, ids)| ids.iter().any(|&i| notes[i].0 == p.path))
        .map(|(project, ids)| {
            let overview = Overview::of(&project, ids.iter().map(|&i| notes[i]));
            let modified = ids.iter().map(|&i| notes[i].2).max().unwrap_or(0);
            Card { project, overview, modified }
        })
        .collect();
    cards.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.project.title.cmp(&b.project.title)));
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_main_note_of_a_known_template_folder_is_a_project() {
        let p = Project::from_path("Projets/Jeux/Lucioles/Lucioles.md").unwrap();
        assert_eq!((p.template, p.title.as_str(), p.folder.as_str()), (Template::Game, "Lucioles", "Projets/Jeux/Lucioles"));
        assert_eq!(Project::from_path("Projets/Montage vidéo/Clip/Clip.md").unwrap().template, Template::Video);
        for not in ["Projets/Jeux/Lucioles/Autre.md", "Projets/Inconnu/A/A.md", "Notes/Jeux/A/A.md", "Projets/Jeux/A/B/A.md", "Projets/Jeux/A.md"] {
            assert_eq!(Project::from_path(not), None, "{not}");
        }
        let inner = Project::containing("Projets/Jeux/Lucioles/Niveaux/Forêt.md").unwrap();
        assert_eq!(inner.path, "Projets/Jeux/Lucioles/Lucioles.md");
        assert!(inner.contains("Projets/Jeux/Lucioles/Idées.md") && !inner.contains("Projets/Jeux/Lucioles 2/Idées.md"));
        assert_eq!(Project::containing("Projets/Jeux/Lucioles"), None);
    }

    #[test]
    fn creation_writes_the_0_8_2_template_word_for_word() {
        let (path, text) = create("  Lucioles ", Template::Game, |_| false).unwrap();
        assert_eq!(path, "Projets/Jeux/Lucioles/Lucioles.md");
        assert_eq!(
            text,
            "# Lucioles\n\n## Idée du jeu\n\n## Ce que fait le joueur\n\n## Première version jouable\n\n- [ ] Décrire une mécanique\n- [ ] Préparer un prototype\n- [ ] Faire un premier test\n\n## Visuels et sons\n"
        );
        assert_eq!(create("Plan", Template::Blank, |_| false).unwrap().1, "# Plan\n\n## Objectif\n\n## À faire\n");
        for bad in ["", " ", ".", "..", "a/b", "a\\b"] {
            assert_eq!(create(bad, Template::Blank, |_| false).unwrap_err(), BAD_TITLE, "{bad:?}");
        }
        assert_eq!(create("Plan", Template::Blank, |p| p == "Projets/Libre/Plan/Plan.md").unwrap_err(), EXISTS);
        assert_eq!(TEMPLATES.iter().map(|t| t.action()).collect::<Vec<_>>()[0], "Créer un jeu");
        assert_eq!(Template::parse("video"), Some(Template::Video));
    }

    #[test]
    fn archiving_only_adds_or_removes_the_mark() {
        let text = "# A\n\ntexte";
        let archived = set_archived(text, true);
        assert_eq!(archived, "# A\n\ntexte\n<!-- Asterelle projet archivé -->\n");
        assert!(is_archived(&archived) && !is_archived(text));
        assert_eq!(set_archived(&archived, true), archived);
        assert_eq!(set_archived(&archived, false), "# A\n\ntexte\n");
        assert_eq!(set_archived("# A\r\n", true), "# A\r\n<!-- Asterelle projet archivé -->\r\n");
        let p = Project::from_path("Projets/Libre/A/A.md").unwrap();
        assert!(Family::Archive.shows(&p, true) && !Family::All.shows(&p, true) && Family::Plan.shows(&p, false) && !Family::Play.shows(&p, false));
    }

    #[test]
    fn tasks_are_read_like_mi_with_dues_metadata_and_fences() {
        let text = "# P\n- [ ] Écrire le niveau @2026-12-20\n  * [x] Tester 📅 2026-12-01 <!-- asterelle-task %7B%22id%22%3A%22a%22%7D -->\n```\n- [ ] dans le code\n```\n1. [ ] Numérotée\n- [ ]pas une case\n- [ ] Date fausse @2026-02-30\n";
        let t = tasks("P.md", text);
        assert_eq!(t.len(), 4);
        assert_eq!((t[0].line, t[0].label.as_str(), t[0].due.as_deref(), t[0].done), (1, "Écrire le niveau", Some("2026-12-20"), false));
        assert_eq!((t[1].title.as_str(), t[1].label.as_str(), t[1].done), ("Tester 📅 2026-12-01", "Tester", true));
        assert_eq!(t[2].label, "Numérotée");
        assert_eq!((t[3].due.as_deref(), t[3].real_due()), (Some("2026-02-30"), None));
    }

    #[test]
    fn toggling_and_adding_tasks_keep_the_rest_of_the_note() {
        let text = "# P\r\n\r\n- [ ] Un\r\nTexte\r\n";
        let toggled = toggle(text, 2).unwrap();
        assert_eq!(toggled, "# P\r\n\r\n- [x] Un\r\nTexte\r\n");
        assert_eq!(toggle(&toggled, 2).unwrap(), text);
        assert_eq!(toggle(text, 3), None);
        assert_eq!(add_task("# P\n\n- [ ] Un\n", "Zéro", Some("2026-12-24")).unwrap(), "# P\n\n- [ ] Zéro @2026-12-24\n- [ ] Un\n");
        assert_eq!(add_task("# P\n\n## Objectif\n", "Zéro", None).unwrap(), "# P\n\n- [ ] Zéro\n\n## Objectif\n");
        assert_eq!(add_task("---\nx: 1\n---\n# P\nTexte", "A", None).unwrap(), "---\nx: 1\n---\n# P\n\n- [ ] A\n\nTexte");
        assert_eq!(add_task("Texte", "A", None).unwrap(), "- [ ] A\n\nTexte");
        assert_eq!(add_task("# P", "A", None).unwrap(), "# P\n\n- [ ] A\n\n");
        assert_eq!(add_task("# P\n", " ", None).unwrap_err(), BAD_TASK);
        assert_eq!(add_task("# P\n", "A", Some("2026-13-01")).unwrap_err(), BAD_DUE);
    }

    #[test]
    fn directions_are_cut_into_steps_like_the_0_8_2() {
        let steps = split_directions("Il faut relire le cours. Ensuite fais les exercices ! puis corrige\n- Merci de noter les erreurs\n2) Recommencer demain").unwrap();
        assert_eq!(steps, ["relire le cours.", "Ensuite fais les exercices ! puis corrige", "noter les erreurs", "Recommencer demain"]);
        assert_eq!(split_directions(" \n ").unwrap_err(), BAD_DIRECTIONS);
        assert_eq!(split_directions(&"a\n".repeat(19)).unwrap_err(), BAD_DIRECTIONS);
        assert_eq!(add_steps("# P\n", &["Un".into(), "Deux".into()]).unwrap(), "# P\n\n- [ ] Un\n- [ ] Deux\n\n");
    }

    #[test]
    fn the_overview_sorts_open_tasks_by_due_and_lists_other_notes() {
        let p = Project::from_path("Projets/Révisions/Optique/Optique.md").unwrap();
        let notes = [
            ("Projets/Révisions/Optique/Optique.md", "# Optique\n- [ ] Sans date\n- [x] Fait\n<!-- Asterelle projet archivé -->\n", 3),
            ("Projets/Révisions/Optique/Lentilles.md", "- [ ] Tard @2026-12-30\n- [ ] Tôt @2026-12-10\n", 5),
            ("Projets/Révisions/Optique/Miroirs.md", "", 9),
            ("Projets/Révisions/Ondes/Ondes.md", "- [ ] Ailleurs\n", 1),
            ("Projets/Jeux/Sans fiche/Idées.md", "- [ ] Orpheline\n", 20),
        ];
        let o = Overview::of(&p, notes.iter().map(|(a, b, c)| (*a, *b, *c)));
        assert_eq!(o.open.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Tôt", "Tard", "Sans date"]);
        assert_eq!(o.done.len(), 1);
        assert_eq!(o.notes, ["Projets/Révisions/Optique/Miroirs.md", "Projets/Révisions/Optique/Lentilles.md"]);
        assert!(o.archived);
        assert_eq!(o.progress(), "1 sur 4 terminée");
        let cards = collect(&notes);
        assert_eq!(cards.iter().map(|c| c.project.title.as_str()).collect::<Vec<_>>(), ["Optique", "Ondes"], "un dossier sans fiche n’est pas un projet");
        assert_eq!((cards[0].modified, cards[0].overview.total()), (9, 4));
    }
}
