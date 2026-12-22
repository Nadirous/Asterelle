//! Échange d’un projet en ZIP : mêmes noms, manifeste et limites que la 0.8.2, donc une archive
//! faite par l’une des deux versions s’ouvre dans l’autre.

use std::collections::HashSet;

use asterelle_core::{disk::validate_path, zip};
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::projects::Project;

const MANIFEST: &str = "Projet Asterelle.json";
const MAX_BYTES: usize = 3_000_000;
const MAX_NOTES: usize = 220;
pub const MAX_ARCHIVE: u64 = 3_130_000;
pub const TOO_BIG: &str = "Choisis un ZIP de projet de moins de 3,13 Mo.";
pub const EXPORTED: &str = "Notes du projet exportées. Les médias restent dans leur dossier.";

/// Projet lu dans une archive, notes avec leur chemin dans le coffre.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    pub project: Project,
    pub notes: Vec<(String, String)>,
}

fn check(main: &str, notes: Vec<(String, String)>) -> Result<Bundle, String> {
    let project = Project::from_path(main).filter(|_| (1..=MAX_NOTES).contains(&notes.len()));
    let project = project.ok_or("Choisis un ZIP de projet exporté depuis Asterelle.")?;
    let (mut seen, mut total) = (HashSet::new(), 0);
    for (path, text) in &notes {
        let short = path.encode_utf16().count() <= 800 && path.split('/').all(|p| p.encode_utf16().count() <= 160);
        if !short || !project.contains(path) || validate_path(path, true).is_err() {
            return Err("Un fichier Markdown du projet a un chemin incorrect.".into());
        }
        if !seen.insert(path.nfc().collect::<String>().to_lowercase()) {
            return Err("Deux fichiers du projet portent le même nom.".into());
        }
        total += text.len();
        if total > MAX_BYTES {
            return Err("Les notes du projet dépassent la limite de 3 Mo.".into());
        }
    }
    if !notes.iter().any(|(p, _)| p == main) {
        return Err("La fiche principale manque dans le ZIP.".into());
    }
    Ok(Bundle { project, notes })
}

/// Archive des notes d’un projet.
pub fn pack(main: &str, notes: Vec<(String, String)>) -> Result<Vec<u8>, String> {
    let Bundle { project, notes } = check(main, notes)?;
    let manifest = json!({"version": 1, "project": main, "files": notes.len()}).to_string();
    let mut files: Vec<(String, Vec<u8>)> =
        notes.into_iter().map(|(p, text)| (format!("Projet/{}", &p[project.folder.len() + 1..]), text.into_bytes())).collect();
    files.push((MANIFEST.into(), manifest.into_bytes()));
    zip::stored(&files).map_err(|e| e.to_string())
}

pub fn unpack(bytes: &[u8]) -> Result<Bundle, String> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_ARCHIVE {
        return Err(TOO_BIG.into());
    }
    let unreadable = "Impossible de lire ce ZIP. Choisis l’archive créée avec « Exporter les notes du projet en ZIP ».";
    let mut files = zip::read_stored(bytes, MAX_NOTES + 1, MAX_BYTES + 4096).map_err(|_| unreadable)?;
    let at = files.iter().position(|f| f.0 == MANIFEST).ok_or(unreadable)?;
    let manifest: Value = serde_json::from_slice(&files.remove(at).1).map_err(|_| unreadable)?;
    let main = manifest["project"].as_str().unwrap_or_default().to_owned();
    let project = Project::from_path(&main);
    let project = project.filter(|_| manifest["version"] == 1 && manifest["files"].as_u64() == Some(files.len() as u64));
    let project = project.ok_or("Le manifeste de ce ZIP est incomplet.")?;
    let mut notes = Vec::with_capacity(files.len());
    for (name, data) in files {
        let rest = name.strip_prefix("Projet/").ok_or("Un fichier ne se trouve pas dans le dossier du projet.")?;
        notes.push((format!("{}/{rest}", project.folder), String::from_utf8(data).map_err(|_| unreadable)?));
    }
    check(&main, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: &str = "Projets/Jeux/Lune/Lune.md";

    fn notes() -> Vec<(String, String)> {
        let folder = MAIN.rsplit_once('/').unwrap().0;
        vec![(MAIN.into(), "# Lune\n".into()), (format!("{folder}/Niveaux/Été.md"), "Sable".into())]
    }

    fn archive(manifest: &str, files: &[(&str, &str)]) -> Vec<u8> {
        let mut all: Vec<(String, Vec<u8>)> = files.iter().map(|(n, t)| ((*n).to_owned(), t.as_bytes().to_vec())).collect();
        all.push((MANIFEST.into(), manifest.as_bytes().to_vec()));
        zip::stored(&all).unwrap()
    }

    #[test]
    fn a_project_travels_whole() {
        assert!(Project::from_path(MAIN).is_some());
        let back = unpack(&pack(MAIN, notes()).unwrap()).unwrap();
        assert_eq!(back.notes, notes());
        assert_eq!(back.project.title, "Lune");
    }

    #[test]
    fn unsafe_or_partial_archives_are_refused() {
        let manifest = |n: usize| json!({"version": 1, "project": MAIN, "files": n}).to_string();
        let err = |bytes: &[u8]| unpack(bytes).unwrap_err();
        assert!(err(&archive(&manifest(2), &[("Projet/Lune.md", "")])).contains("manifeste"));
        assert!(err(&archive(&manifest(1), &[("Lune.md", "")])).contains("dossier du projet"));
        assert!(err(&archive(&manifest(2), &[("Projet/Lune.md", ""), ("Projet/../../x.md", "")])).contains("chemin incorrect"));
        assert!(err(&archive(&manifest(2), &[("Projet/Lune.md", ""), ("Projet/a.exe", "")])).contains("chemin incorrect"));
        assert!(err(&archive(&manifest(2), &[("Projet/Lune.md", ""), ("Projet/LUNE.md", "")])).contains("même nom"));
        assert!(err(&archive(&manifest(1), &[("Projet/Autre.md", "")])).contains("fiche principale"));
        assert!(err(b"PK").contains("Impossible de lire"));
        assert_eq!(err(&vec![0; MAX_ARCHIVE as usize + 1]), TOO_BIG);
        assert!(pack(MAIN, vec![(MAIN.into(), "x".repeat(MAX_BYTES + 1))]).unwrap_err().contains("3 Mo"));
    }
}
