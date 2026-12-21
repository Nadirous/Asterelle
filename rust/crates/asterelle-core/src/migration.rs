//! Passage du profil de l’aperçu à celui de la version finale, au premier lancement de celle-ci.
//!
//! Le profil final est une copie, construite dans un dossier d’attente puis renommée en place :
//! une coupure ne laisse jamais de profil à moitié copié. Le profil de l’aperçu et celui de la
//! 0.8.3 ne sont ni modifiés ni déplacés, donc revenir à une ancienne version marche toujours.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::disk::atomic_write;
use crate::profile::{FINAL, PREVIEW};

const RECORD: &str = "migration.json";
/// Marque d’une session en cours : elle ne suit pas la copie.
const SESSION: &str = "session-active.json";
const STAGE: &str = ".Asterelle Rust en cours-";

#[derive(Debug, PartialEq)]
pub enum Migration {
    /// Le profil final existe déjà.
    Ready,
    /// Aucun aperçu à reprendre : la 0.8.3 est reprise ensuite, comme à un premier lancement.
    Fresh,
    /// Profil de l’aperçu copié ; nombre de fichiers.
    Copied(usize),
}

/// Prépare le profil final s’il n’existe pas encore.
pub fn prepare(base: &Path) -> Result<Migration> {
    let (from, to) = (base.join(PREVIEW), base.join(FINAL));
    // Restes d’une copie interrompue : ils viennent toujours de nous.
    for e in fs::read_dir(base).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(STAGE) {
            let _ = fs::remove_dir_all(e.path());
        }
    }
    if to.exists() {
        return Ok(Migration::Ready);
    }
    if !from.join("settings.json").is_file() {
        return Ok(Migration::Fresh);
    }
    let stage = base.join(format!("{STAGE}{}", uuid::Uuid::new_v4().simple()));
    let copied = copy(&from, &stage).and_then(|n| {
        let record = serde_json::json!({ "depuis": PREVIEW, "date": chrono::Utc::now().to_rfc3339(), "fichiers": n });
        atomic_write(&stage.join(RECORD), record.to_string().as_bytes(), || Ok(()))?;
        fs::rename(&stage, &to)?;
        Ok(n)
    });
    if copied.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    Ok(Migration::Copied(copied.context("Profil de l’aperçu non copié ; il est intact.")?))
}

/// Copie un dossier fichier par fichier et compare les tailles. Aucun lien n’est suivi.
fn copy(from: &Path, to: &Path) -> Result<usize> {
    fs::create_dir_all(to)?;
    let mut n = 0;
    for e in fs::read_dir(from)? {
        let e = e?;
        let (kind, target) = (e.file_type()?, to.join(e.file_name()));
        if kind.is_dir() {
            n += copy(&e.path(), &target)?;
        } else if kind.is_file() && e.file_name() != SESSION {
            let size = e.metadata()?.len();
            if fs::copy(e.path(), &target)? != size {
                bail!("Le fichier {} a changé pendant la copie.", e.path().display());
            }
            n += 1;
        }
    }
    Ok(n)
}

/// Met le profil final de côté, sans rien effacer. Le lancement suivant repart de l’aperçu.
/// `None` s’il n’y a pas de profil final.
pub fn undo(base: &Path) -> io::Result<Option<PathBuf>> {
    let from = base.join(FINAL);
    if !from.exists() {
        return Ok(None);
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d %Hh%M");
    let aside = (1..100)
        .map(|n| base.join(if n == 1 { format!("{FINAL} mis de côté {stamp}") } else { format!("{FINAL} mis de côté {stamp} ({n})") }))
        .find(|p| !p.exists())
        .ok_or(io::ErrorKind::AlreadyExists)?;
    fs::rename(from, &aside)?;
    Ok(Some(aside))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() { out.extend(tree(&p)) } else { out.push((p.clone(), fs::read(&p).unwrap())) }
        }
        out.sort();
        out
    }

    fn preview(base: &Path) -> PathBuf {
        let p = base.join(PREVIEW);
        fs::create_dir_all(p.join("Versions de projets/a")).unwrap();
        fs::write(p.join("settings.json"), r#"{"imported":true,"tokens":{"openai":"QUJD"}}"#).unwrap();
        fs::write(p.join("etat.json"), r#"{"theme":"Forest"}"#).unwrap();
        fs::write(p.join("Versions de projets/a/1.json"), "{}").unwrap();
        fs::write(p.join(SESSION), "{}").unwrap();
        p
    }

    #[test]
    fn the_preview_profile_is_copied_once_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let from = preview(dir.path());
        let before = tree(&from);
        fs::create_dir(dir.path().join(format!("{STAGE}vieux"))).unwrap();
        assert_eq!(prepare(dir.path()).unwrap(), Migration::Copied(3));
        let to = dir.path().join(FINAL);
        assert_eq!(fs::read(to.join("Versions de projets/a/1.json")).unwrap(), b"{}");
        assert!(!to.join(SESSION).exists(), "la session de l’aperçu n’est pas prise pour un arrêt brutal");
        fs::write(to.join("etat.json"), "changé").unwrap();
        assert_eq!(prepare(dir.path()).unwrap(), Migration::Ready);
        assert_eq!(fs::read_to_string(to.join("etat.json")).unwrap(), "changé");
        assert_eq!(tree(&from), before);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "le dossier d’attente est parti");
    }

    #[test]
    fn undoing_keeps_the_final_profile_aside_and_starts_again_from_the_preview() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(undo(dir.path()).unwrap(), None);
        assert_eq!(prepare(dir.path()).unwrap(), Migration::Fresh);
        let from = preview(dir.path());
        for _ in 0..2 {
            assert_eq!(prepare(dir.path()).unwrap(), Migration::Copied(3));
            let to = dir.path().join(FINAL);
            fs::write(to.join("etat.json"), "travail").unwrap();
            let aside = undo(dir.path()).unwrap().unwrap();
            assert!(!to.exists());
            assert_eq!(fs::read_to_string(aside.join("etat.json")).unwrap(), "travail");
        }
        assert!(from.join("settings.json").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_copy_leaves_no_half_profile_and_links_are_not_followed() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let from = preview(dir.path());
        let before = tree(&from);
        // Le renommage final échoue : un lien cassé occupe la place.
        symlink("/nulle/part", dir.path().join(FINAL)).unwrap();
        assert!(prepare(dir.path()).unwrap_err().to_string().contains("il est intact"));
        assert_eq!(tree(&from), before);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "ni profil à moitié ni dossier d’attente");
        fs::remove_file(dir.path().join(FINAL)).unwrap();
        symlink("/etc", from.join("lien")).unwrap();
        assert_eq!(prepare(dir.path()).unwrap(), Migration::Copied(3));
        assert!(!dir.path().join(FINAL).join("lien").exists());
    }
}
