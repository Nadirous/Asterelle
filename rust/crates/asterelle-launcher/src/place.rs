//! Versions de l’aperçu sur le disque : `Versions/<numéro>` côte à côte, `lanceur.json` pour la
//! version active. Une version n’est active qu’une fois complète ; la précédente reste prête.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use asterelle_core::disk::atomic_write;
use serde::{Deserialize, Serialize};

use crate::version::Version;

/// Dossier d’installation, à côté de celui de la version stable.
pub const FOLDER: &str = "Asterelle Rust Aperçu";
pub const EXE: &str = "Asterelle.exe";
const DONE: &str = "installation-complete.dat";
const STATE: &str = "lanceur.json";
/// Contenu déplié maximal d’une archive.
const UNPACKED: u64 = 400_000_000;
pub const BAD_ARCHIVE: &str = "L’archive de cette version est abîmée ou incomplète.";
pub const LOCKED: &str = "Une autre installation est en cours. Attends qu’elle se termine.";
pub const NOTHING_BEFORE: &str = "Aucune version précédente n’est gardée.";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct State {
    #[serde(default)]
    pub version: Option<String>,
    /// Version à laquelle revenir.
    #[serde(default)]
    pub precedente: Option<String>,
    /// Version abandonnée par un retour arrière : elle n’est pas reproposée.
    #[serde(default)]
    pub ecartee: Option<String>,
    /// Dernière version qui a démarré sans s’arrêter aussitôt.
    #[serde(default)]
    pub validee: Option<String>,
    #[serde(default = "yes")]
    pub automatique: bool,
}

fn yes() -> bool {
    true
}

impl Default for State {
    fn default() -> Self {
        Self { version: None, precedente: None, ecartee: None, validee: None, automatique: true }
    }
}

/// Dossier d’installation de l’aperçu.
#[derive(Clone, Debug)]
pub struct Place {
    pub root: PathBuf,
}

/// Verrou d’installation. Rendu explicitement : un programme lancé entre-temps peut avoir hérité du fichier.
pub struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Démarrage d’une version ; `abandonnee` si la nouvelle s’est arrêtée et que l’ancienne a repris.
#[derive(Debug, PartialEq)]
pub struct Started {
    pub version: Version,
    pub abandonnee: Option<Version>,
}

impl Place {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `%LOCALAPPDATA%\Programs\Asterelle Rust Aperçu` (`~/.local/share` ailleurs).
    pub fn system() -> Option<Self> {
        #[cfg(windows)]
        let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs");
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
        Some(Self::new(base.join(FOLDER)))
    }

    pub fn state(&self) -> State {
        fs::read(self.root.join(STATE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn set_state(&self, state: &State) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|e| crate::disk_error(&e))?;
        let body = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
        atomic_write(&self.root.join(STATE), &body, || Ok(())).map_err(|e| e.to_string())
    }

    pub fn versions(&self) -> PathBuf {
        self.root.join("Versions")
    }

    pub fn folder(&self, v: &Version) -> PathBuf {
        self.versions().join(v.to_string())
    }

    /// Dossier complet : marque de fin écrite et exécutable présent.
    pub fn complete(&self, v: &Version) -> bool {
        let dir = self.folder(v);
        fs::read_to_string(dir.join(DONE)).is_ok_and(|t| t == v.to_string()) && dir.join(EXE).is_file()
    }

    /// Versions complètes, de la plus ancienne à la plus récente.
    pub fn installed(&self) -> Vec<Version> {
        let names = fs::read_dir(self.versions()).into_iter().flatten().flatten().filter_map(|e| Version::parse(e.file_name().to_str()?));
        let mut out: Vec<Version> = names.filter(|v| self.complete(v)).collect();
        out.sort();
        out
    }

    /// Version à ouvrir : l’active, sinon la précédente, sinon la plus récente qui soit complète.
    pub fn current(&self) -> Option<Version> {
        let s = self.state();
        let known = |v: &Option<String>| v.as_deref().and_then(Version::parse).filter(|v| self.complete(v));
        known(&s.version).or_else(|| known(&s.precedente)).or_else(|| self.installed().pop())
    }

    /// Version vers laquelle un retour arrière est possible.
    pub fn previous(&self) -> Option<Version> {
        let current = self.current()?;
        self.state().precedente.as_deref().and_then(Version::parse).filter(|v| *v != current && self.complete(v))
    }

    /// Une seule installation à la fois.
    pub fn lock(&self) -> Result<Lock, String> {
        fs::create_dir_all(&self.root).map_err(|e| crate::disk_error(&e))?;
        let file = File::create(self.root.join("lanceur.verrou")).map_err(|e| crate::disk_error(&e))?;
        file.try_lock().map_err(|_| LOCKED)?;
        Ok(Lock(file))
    }

    /// Déplie l’archive dans un dossier d’attente, contrôle, puis la renomme en place.
    pub fn unpack(&self, v: &Version, archive: &Path) -> Result<(), String> {
        if self.complete(v) {
            return Ok(());
        }
        let stage = self.versions().join(format!(".en-cours-{}", uuid::Uuid::new_v4().simple()));
        let result = self.unpack_in(v, archive, &stage);
        if result.is_err() {
            let _ = fs::remove_dir_all(&stage);
        }
        result
    }

    fn unpack_in(&self, v: &Version, archive: &Path, stage: &Path) -> Result<(), String> {
        let disk = |e: io::Error| crate::disk_error(&e);
        fs::create_dir_all(stage).map_err(disk)?;
        let mut zip = zip::ZipArchive::new(File::open(archive).map_err(disk)?).map_err(|_| BAD_ARCHIVE)?;
        let mut left = UNPACKED;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|_| BAD_ARCHIVE)?;
            // Aucun chemin ne sort du dossier, aucun lien n’est suivi.
            let name = entry.enclosed_name().filter(|_| !entry.is_symlink()).ok_or(BAD_ARCHIVE)?;
            let target = stage.join(name);
            if entry.is_dir() {
                fs::create_dir_all(&target).map_err(disk)?;
                continue;
            }
            left = left.checked_sub(entry.size()).ok_or(BAD_ARCHIVE)?;
            fs::create_dir_all(target.parent().unwrap_or(stage)).map_err(disk)?;
            let mut out = fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(disk)?;
            let size = entry.size();
            let written = io::copy(&mut io::Read::take(&mut entry, size + 1), &mut out).map_err(|e| match e.kind() {
                io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput | io::ErrorKind::UnexpectedEof => BAD_ARCHIVE.to_owned(),
                _ => crate::disk_error(&e),
            })?;
            if written != size {
                return Err(BAD_ARCHIVE.into());
            }
            out.sync_all().map_err(disk)?;
        }
        if !stage.join(EXE).is_file() {
            return Err(BAD_ARCHIVE.into());
        }
        fs::write(stage.join(DONE), v.to_string()).map_err(disk)?;
        let target = self.folder(v);
        if target.exists() {
            // Reste d’une installation interrompue, sans marque de fin.
            fs::remove_dir_all(&target).map_err(disk)?;
        }
        fs::rename(stage, &target).map_err(disk)
    }

    /// Rend une version complète active ; l’ancienne reste disponible.
    pub fn activate(&self, v: &Version) -> Result<(), String> {
        if !self.complete(v) {
            return Err(BAD_ARCHIVE.into());
        }
        let before = self.current();
        let mut s = self.state();
        if let Some(b) = before.filter(|b| b != v) {
            s.precedente = Some(b.to_string());
        }
        s.version = Some(v.to_string());
        if s.ecartee.as_deref() == Some(v.to_string().as_str()) {
            s.ecartee = None;
        }
        self.set_state(&s)
    }

    /// Revient à la version précédente et écarte celle qui était active.
    pub fn rollback(&self) -> Result<Version, String> {
        let back = self.previous().ok_or(NOTHING_BEFORE)?;
        let mut s = self.state();
        s.ecartee = self.current().map(|v| v.to_string());
        s.version = Some(back.to_string());
        s.precedente = None;
        self.set_state(&s)?;
        Ok(back)
    }

    /// Garde la version active et la précédente. Un dossier encore ouvert reste pour la fois suivante.
    pub fn prune(&self) {
        let keep: Vec<String> = [self.current(), self.previous()].into_iter().flatten().map(|v| v.to_string()).collect();
        for e in fs::read_dir(self.versions()).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let ours = name.starts_with(".en-cours-") || Version::parse(&name).is_some();
            if ours && !keep.contains(&name) {
                // Sans exécutable, le dossier n’est plus proposé même si l’effacement s’arrête en route.
                if fs::remove_file(e.path().join(EXE)).is_ok() || !e.path().join(EXE).exists() {
                    let _ = fs::remove_dir_all(e.path());
                }
            }
        }
        let _ = fs::remove_dir_all(self.downloads());
    }

    pub fn downloads(&self) -> PathBuf {
        self.root.join("Téléchargements")
    }

    fn spawn(&self, v: &Version) -> io::Result<Child> {
        let dir = self.folder(v);
        let mut command = Command::new(dir.join(EXE));
        command.current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0000_0008 | 0x0000_0200);
        }
        command.spawn()
    }

    /// Ouvre la version active. À son premier démarrage, une version qui s’arrête en erreur pendant
    /// `trial` est écartée et la précédente reprend sa place.
    pub fn start(&self, trial: Duration) -> Result<Started, String> {
        let version = self.current().ok_or("L’aperçu n’est pas installé.")?;
        let known = self.state().validee.as_deref() == Some(version.to_string().as_str());
        let healthy = match self.spawn(&version) {
            Ok(_) if known => true,
            Ok(mut child) => survives(&mut child, trial),
            Err(_) => false,
        };
        if healthy {
            if !known {
                let mut s = self.state();
                s.validee = Some(version.to_string());
                self.set_state(&s)?;
            }
            return Ok(Started { version, abandonnee: None });
        }
        let Ok(back) = self.rollback() else {
            return Err(format!("La version {version} s’arrête au démarrage. Réinstalle-la ou ouvre la version stable."));
        };
        self.spawn(&back).map_err(|e| crate::disk_error(&e))?;
        Ok(Started { version: back, abandonnee: Some(version) })
    }

    /// Retire les versions et l’état. Le profil et les notes ne sont pas dans ce dossier.
    pub fn uninstall(&self) -> Result<(), String> {
        for dir in [self.versions(), self.downloads()] {
            match fs::remove_dir_all(&dir) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    return Err(match e.kind() {
                        io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy => "Ferme Asterelle, puis relance la désinstallation.".into(),
                        _ => crate::disk_error(&e),
                    });
                }
                _ => {}
            }
        }
        let _ = fs::remove_file(self.root.join(STATE));
        Ok(())
    }
}

/// Le programme tourne encore, ou s’est fermé normalement, à la fin de l’essai.
fn survives(child: &mut Child, trial: Duration) -> bool {
    let end = Instant::now() + trial;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            _ => return true,
        }
    }
}
