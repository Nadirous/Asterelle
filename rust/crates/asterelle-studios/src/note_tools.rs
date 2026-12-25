//! « Outils des notes » (`note-organizer.mjs` et `note-versions.mjs` de la 0.8.2) : bibliothèque
//! de sections, doublons possibles, recherche dans les notes liées et anciennes versions.
//! Les versions vivent dans le profil, un dossier par coffre ; le reste est dans les notes.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use asterelle_core::disk::atomic_write;
use asterelle_core::tags::fold;
use asterelle_core::{Note, NoteId, Vault};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Note qui garde les sections réutilisables.
pub const SECTIONS: &str = "Bibliothèque de sections.md";
pub const MAX_SECTIONS: usize = 100;
pub const MAX_SECTION: usize = 30_000;
/// Versions gardées par note, et taille au-delà de laquelle une version n’est pas gardée.
pub const MAX_VERSIONS: usize = 12;
pub const MAX_VERSION: usize = 4_000_000;

pub const UNREADABLE: &str = "La bibliothèque des sections ne peut pas être lue.";
pub const TOO_LONG: &str = "Choisis une section de moins de 30 000 caractères.";
pub const FULL: &str = "La bibliothèque contient déjà 100 sections.";
pub const KNOWN: &str = "Cette section est déjà dans la bibliothèque.";
pub const SECTION_GONE: &str = "Cette section ne se trouve plus dans la bibliothèque.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub id: String,
    pub title: String,
    pub body: String,
}

static FENCE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?m)^```asterelle-sections\r?\n((?s:.*?))^```[ \t]*\r?$").ok());

/// Sections gardées dans la note de la bibliothèque.
pub fn sections(text: &str) -> Result<Vec<Section>, String> {
    let Some(found) = FENCE.as_ref().and_then(|f| f.captures(text)) else { return Ok(vec![]) };
    let rows: Vec<serde_json::Value> = serde_json::from_str(&found[1]).map_err(|_| UNREADABLE)?;
    Ok(rows.into_iter().filter_map(|r| serde_json::from_value(r).ok()).take(MAX_SECTIONS).collect())
}

/// Texte de la bibliothèque après l’ajout d’une section ; `current` est vide si la note n’existe pas.
pub fn keep_section(current: &str, title: &str, body: &str) -> Result<String, String> {
    let mut rows = sections(current)?;
    if body.chars().count() > MAX_SECTION {
        return Err(TOO_LONG.into());
    }
    if rows.len() >= MAX_SECTIONS {
        return Err(FULL.into());
    }
    if rows.iter().any(|r| r.title == title && r.body == body) {
        return Err(KNOWN.into());
    }
    rows.push(Section { id: uuid::Uuid::new_v4().to_string(), title: title.to_owned(), body: body.to_owned() });
    let json = serde_json::to_string(&rows).map_err(|_| UNREADABLE)?;
    let block = format!("```asterelle-sections\n{json}\n```");
    if let Some(at) = FENCE.as_ref().and_then(|f| f.find(current)) {
        // Le retour chariot final appartient à la ligne, pas au bloc.
        let end = if at.as_str().ends_with('\r') { at.end() - 1 } else { at.end() };
        return Ok(format!("{}{block}{}", &current[..at.start()], &current[end..]));
    }
    let source = if current.trim().is_empty() { "# Bibliothèque de sections" } else { current.trim_end() };
    Ok(format!("{source}\n\n{block}\n"))
}

/// Ajoute une section gardée à la fin d’une note.
pub fn append_section(text: &str, section: &Section) -> String {
    format!("{}\n\n## {}\n\n{}\n", text.trim_end(), section.title, section.body)
}

/// Texte d’un bloc sans ses marques Markdown, pour les listes.
pub fn unmark(line: &str) -> String {
    let lead = line.trim_start();
    let bare = lead.trim_start_matches(['#', '>', '*', '-']);
    let bare = if bare.len() < lead.len() { bare.trim_start() } else { lead };
    let bare = ["[ ] ", "[x] ", "[X] "].iter().find_map(|m| bare.strip_prefix(m)).unwrap_or(bare);
    bare.replace("**", "").chars().filter(|c| !matches!(c, '`' | '*' | '[' | ']')).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Likeness {
    Title,
    Text,
}

impl Likeness {
    pub fn label(self) -> &'static str {
        match self {
            Self::Title => "Titre proche",
            Self::Text => "Texte identique",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub kind: Likeness,
    pub notes: Vec<NoteId>,
}

/// Titre sans « copie », « (copie 2) » ni « - copy » final.
fn bare_title(title: &str) -> String {
    static COPY: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?:\s+|\s*[(-]\s*)(?:copie|copy)(?:\s*\d+)?\)?$").ok());
    let title = fold(title);
    match COPY.as_ref() {
        Some(c) => c.replace(&title, "").trim().to_owned(),
        None => title,
    }
}

/// Texte comparé : sans en-tête, titre, accents, casse ni espaces répétés.
fn bare_body(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().peekable();
    if lines.peek().is_some_and(|l| l.trim_end() == "---") {
        let after: Vec<&str> = text.lines().skip(1).collect();
        if let Some(end) = after.iter().position(|l| l.trim_end() == "---") {
            lines = text.lines().peekable();
            for _ in 0..end + 2 {
                lines.next();
            }
        }
    }
    while lines.peek().is_some_and(|l| l.trim().is_empty()) {
        lines.next();
    }
    if lines.peek().is_some_and(|l| l.starts_with('#')) {
        lines.next();
    }
    fold(&lines.collect::<Vec<_>>().join(" ")).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Groupes de notes au titre proche ou au texte identique, dans l’ordre du coffre.
pub fn duplicates(vault: &Vault) -> Vec<Group> {
    let mut places: std::collections::HashMap<(bool, String), usize> = Default::default();
    let mut groups: Vec<Group> = Vec::new();
    for (i, note) in vault.notes().iter().enumerate() {
        let (title, body) = (bare_title(&note.title), bare_body(&note.text));
        for (kind, key) in [(Likeness::Title, title), (Likeness::Text, body)] {
            if key.is_empty() || kind == Likeness::Text && key.chars().count() <= 35 {
                continue;
            }
            let at = *places.entry((kind == Likeness::Text, key)).or_insert_with(|| {
                groups.push(Group { kind, notes: vec![] });
                groups.len() - 1
            });
            groups[at].notes.push(NoteId(i));
        }
    }
    let mut seen = std::collections::HashSet::new();
    groups.retain(|g| g.notes.len() > 1 && seen.insert(g.notes.clone()));
    groups
}

/// Première ligne de chaque note liée qui contient tous les mots cherchés.
pub fn search_linked(vault: &Vault, origin: NoteId, query: &str) -> Vec<(NoteId, String)> {
    let query = fold(query);
    let terms: Vec<&str> = query.split_whitespace().collect();
    let mut seen = std::collections::HashSet::from([origin]);
    vault
        .links(origin)
        .iter()
        .chain(vault.backlinks(origin))
        .filter(|id| seen.insert(**id))
        .filter_map(|id| {
            let mut lines = vault.note(*id).text.lines();
            let line = if terms.is_empty() {
                // Sans recherche, la première ligne de texte, pas le titre répété.
                vault.note(*id).body().lines().find(|l| !l.trim().is_empty()).unwrap_or("")
            } else {
                lines.find(|l| {
                    let l = fold(l);
                    terms.iter().all(|t| l.contains(t))
                })?
            };
            Some((*id, unmark(line).chars().take(200).collect()))
        })
        .collect()
}

/// Ancien texte d’une note ; les dates sont en millisecondes depuis l’époque Unix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub rev: String,
    pub text: String,
    /// Dernière modification du texte gardé.
    pub changed: i64,
    /// Moment où il a été remplacé.
    pub recorded: i64,
}

#[derive(Serialize, Deserialize)]
struct Shelf {
    path: String,
    versions: Vec<Version>,
}

/// Anciennes versions des notes d’un coffre.
#[derive(Clone, Debug)]
pub struct History {
    dir: PathBuf,
}

fn digest(value: &str) -> String {
    Sha256::digest(value.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect()
}

impl History {
    pub fn new(profile: &Path, vault: &str) -> Self {
        Self { dir: profile.join("Historique des notes").join(digest(vault)) }
    }

    fn file(&self, path: &str) -> PathBuf {
        self.dir.join(format!("{}.json", digest(path)))
    }

    /// Versions d’une note, la plus récente d’abord.
    pub fn list(&self, path: &str) -> Vec<Version> {
        std::fs::read(self.file(path)).ok().and_then(|raw| serde_json::from_slice::<Shelf>(&raw).ok()).filter(|s| s.path == path).map(|s| s.versions).unwrap_or_default()
    }

    /// Garde un texte remplacé.
    pub fn remember(&self, path: &str, version: Version) -> std::io::Result<()> {
        if version.text.trim().is_empty() || version.text.len() > MAX_VERSION {
            return Ok(());
        }
        let mut versions = self.list(path);
        versions.retain(|v| v.rev != version.rev);
        versions.push(version);
        versions.sort_by_key(|v| std::cmp::Reverse((v.recorded, v.changed)));
        while versions.len() > MAX_VERSIONS {
            thin(&mut versions);
        }
        std::fs::create_dir_all(&self.dir)?;
        let raw = serde_json::to_vec(&Shelf { path: path.to_owned(), versions }).map_err(std::io::Error::other)?;
        atomic_write(&self.file(path), &raw, || Ok(())).map_err(std::io::Error::other)
    }
}

/// Retire la version la moins utile : celle que ses voisines encadrent de plus près. Une longue
/// séance d’écriture ne chasse ainsi ni les textes des jours passés ni les deux derniers.
fn thin(versions: &mut Vec<Version>) {
    let drop = (2..versions.len() - 1).min_by_key(|i| versions[i - 1].recorded - versions[i + 1].recorded).unwrap_or(versions.len() - 1);
    versions.remove(drop);
}

/// Textes remplacés entre deux états d’un même coffre : la note existe toujours, son texte a changé.
pub fn replaced<'a>(old: &'a Vault, new: &Vault) -> Vec<(usize, &'a Note)> {
    let now: std::collections::HashMap<&str, &str> = new.notes().iter().map(|n| (n.path.as_str(), n.text.as_str())).collect();
    old.notes().iter().enumerate().filter(|(_, n)| now.get(n.path.as_str()).is_some_and(|t| *t != n.text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(notes: &[(&str, &str)]) -> Vault {
        Vault::new(notes.iter().map(|(p, t)| Note::new(*p, *t, 0)).collect())
    }

    #[test]
    fn sections_are_kept_once_and_added_to_a_note() {
        let text = keep_section("", "Méthode", "1. Lire\n2. Écrire").unwrap();
        assert!(text.starts_with("# Bibliothèque de sections\n\n```asterelle-sections\n[{"));
        assert_eq!(keep_section(&text, "Méthode", "1. Lire\n2. Écrire"), Err(KNOWN.into()));
        let more = keep_section(&(text + "\nTexte à moi.\n"), "Fin", "$1 reste tel quel").unwrap();
        assert!(more.ends_with("\n```\n\nTexte à moi.\n"), "le texte autour ne bouge pas");
        let rows = sections(&more).unwrap();
        assert_eq!(rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["Méthode", "Fin"]);
        assert_eq!(append_section("# Note\n\nDébut\n\n", &rows[1]), "# Note\n\nDébut\n\n## Fin\n\n$1 reste tel quel\n");
        assert_eq!(keep_section(&more, "Longue", &"é".repeat(MAX_SECTION + 1)), Err(TOO_LONG.into()));
        // Une bibliothèque abîmée n’est jamais réécrite.
        let broken = "```asterelle-sections\n[{\n```\n";
        assert_eq!(sections(broken), Err(UNREADABLE.into()));
        assert_eq!(keep_section(broken, "a", "b"), Err(UNREADABLE.into()));
        // Lignes Windows : le bloc est remplacé, pas doublé.
        let crlf = more.replace('\n', "\r\n");
        let next = keep_section(&crlf, "Trois", "x").unwrap();
        assert_eq!(next.matches("asterelle-sections").count(), 1);
        assert_eq!(sections(&next).unwrap().len(), 3);
    }

    #[test]
    fn duplicates_group_close_titles_and_equal_texts() {
        let same = "La lumière file droit dans un milieu homogène.";
        let v = vault(&[
            ("Cours/Optique.md", "# Optique\n\nun"),
            ("Cours/Optique (copie 2).md", "# Autre\n\ndeux"),
            ("a.md", &format!("---\ntags: x\n---\n# A\n\n{same}")),
            ("b.md", &format!("# B\n\n{}", same.to_uppercase())),
            ("Photocopie.md", "z"),
            ("Photo.md", "y"),
        ]);
        let g = duplicates(&v);
        assert_eq!(g, [Group { kind: Likeness::Title, notes: vec![NoteId(0), NoteId(1)] }, Group { kind: Likeness::Text, notes: vec![NoteId(2), NoteId(3)] }]);
        // Deux notes aux mêmes titre et texte ne sont montrées qu’une fois.
        let twice = vault(&[("x/Note.md", same), ("y/Note.md", same)]);
        assert_eq!(duplicates(&twice).len(), 1);
    }

    #[test]
    fn linked_search_reads_links_and_backlinks_only() {
        let v = vault(&[("A.md", "[[B]]"), ("B.md", "# B\n\n- La **réfraction** dévie\n"), ("C.md", "Vers [[A]], réfraction"), ("D.md", "réfraction")]);
        let hits = search_linked(&v, NoteId(0), "refraction DÉVIE");
        assert_eq!(hits, [(NoteId(1), "La réfraction dévie".to_owned())]);
        assert_eq!(search_linked(&v, NoteId(0), "").len(), 2);
        assert_eq!(unmark("## **Titre** de `code`"), "Titre de code");
        assert_eq!([unmark("- [ ] Préparer"), unmark("- [x] Fait"), unmark("- [[Optique]]")], ["Préparer", "Fait", "Optique"]);
    }

    #[test]
    fn versions_stay_bounded_and_spread_over_time() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::new(dir.path(), "/coffre");
        let v = |n: i64, recorded: i64| Version { rev: format!("r{n}"), text: format!("texte {n}"), changed: recorded - 1, recorded };
        h.remember("A.md", v(0, 0)).unwrap();
        h.remember("A.md", v(1, 86_400_000)).unwrap();
        // Une séance d’écriture : trente enregistrements à deux secondes d’écart.
        for n in 2..32 {
            h.remember("A.md", v(n, 172_800_000 + n * 2_000)).unwrap();
        }
        let rows = h.list("A.md");
        assert_eq!(rows.len(), MAX_VERSIONS);
        assert_eq!((rows[0].rev.as_str(), rows[1].rev.as_str()), ("r31", "r30"));
        assert_eq!(rows.iter().rev().take(2).map(|r| r.rev.as_str()).collect::<Vec<_>>(), ["r0", "r1"]);
        // Le même texte n’est gardé qu’une fois ; un texte vide ou trop grand ne l’est pas.
        h.remember("A.md", v(31, 400_000_000)).unwrap();
        h.remember("A.md", Version { text: " ".into(), ..v(50, 500_000_000) }).unwrap();
        h.remember("A.md", Version { text: "x".repeat(MAX_VERSION + 1), ..v(51, 500_000_000) }).unwrap();
        assert_eq!(h.list("A.md").len(), MAX_VERSIONS);
        assert!(h.list("B.md").is_empty());
        assert!(History::new(dir.path(), "/autre").list("A.md").is_empty());
    }

    #[test]
    fn only_changed_notes_still_present_are_replaced() {
        let old = vault(&[("A.md", "un"), ("B.md", "deux"), ("C.md", "trois")]);
        let new = vault(&[("A.md", "un"), ("B.md", "DEUX"), ("D.md", "x")]);
        assert_eq!(replaced(&old, &new).iter().map(|(i, n)| (*i, n.path.as_str())).collect::<Vec<_>>(), [(1, "B.md")]);
    }
}
