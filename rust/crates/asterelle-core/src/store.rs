//! Service de coffre utilisé par l’application : ouverture au démarrage,
//! surveillance des changements faits par d’autres logiciels, enregistrement
//! avec contrôle de révision. Tout passe par l’exécuteur d’arrière-plan :
//! l’interface ne lit jamais le disque elle-même.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;

use crate::Vault;
use crate::disk::{DiskVault, Saved, Snapshot, system_trash};
use crate::profile::{self, RunMarker, Settings};

/// Un état chargé du coffre : l’index et la révision de chaque note.
pub struct Loaded {
    pub vault: Vault,
    /// Révision SHA-256 de chaque note, dans l’ordre de `vault.notes()`.
    pub revs: Vec<String>,
    pub warnings: Vec<String>,
    pub name: String,
    pub demo: bool,
    /// Réglages Obsidian de la note du jour, s’il y en a.
    pub daily: Option<crate::disk::Daily>,
}

impl Loaded {
    fn from(snapshot: &Snapshot, demo: bool) -> Self {
        Self {
            vault: snapshot.vault(),
            revs: snapshot.notes.iter().map(|n| n.rev.clone()).collect(),
            warnings: snapshot.warnings.clone(),
            name: snapshot.name.clone(),
            demo,
            daily: snapshot.daily.clone(),
        }
    }
}

pub struct Store {
    disk: DiskVault,
    known: Mutex<String>,
    dirty: Arc<AtomicBool>,
    /// Dossier qui remplace la corbeille du système (tests, coffre portable).
    trash_folder: Mutex<Option<PathBuf>>,
    _watcher: Option<notify::RecommendedWatcher>,
}

impl Store {
    fn new(disk: DiskVault) -> Result<(Arc<Self>, Loaded)> {
        let snapshot = disk.snapshot(None)?.expect("premier instantané");
        let loaded = Loaded::from(&snapshot, disk.is_demo());
        let dirty = Arc::new(AtomicBool::new(false));
        let watcher = {
            use notify::Watcher;
            let flag = dirty.clone();
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if event.is_ok_and(|e| !e.kind.is_access()) {
                    flag.store(true, Ordering::Relaxed);
                }
            })
            .ok()
            .and_then(|mut w| w.watch(disk.root(), notify::RecursiveMode::Recursive).ok().map(|_| w))
        };
        let store = Self { disk, known: Mutex::new(snapshot.revision), dirty, trash_folder: Mutex::new(None), _watcher: watcher };
        Ok((Arc::new(store), loaded))
    }

    pub fn open(root: &Path, recovery: &Path) -> Result<(Arc<Self>, Loaded)> {
        Self::new(DiskVault::open(root, recovery)?)
    }

    pub fn open_demo(folder: &Path, recovery: &Path) -> Result<(Arc<Self>, Loaded)> {
        Self::new(DiskVault::demo(folder, recovery)?)
    }

    pub fn root(&self) -> &Path {
        self.disk.root()
    }

    pub fn is_demo(&self) -> bool {
        self.disk.is_demo()
    }

    /// Le système a signalé un changement depuis le dernier passage.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }

    /// Relit le coffre ; `None` si rien n’a changé.
    pub fn refresh(&self) -> Result<Option<Loaded>> {
        let mut known = self.known.lock().unwrap();
        let Some(snapshot) = self.disk.snapshot(Some(&known))? else { return Ok(None) };
        *known = snapshot.revision.clone();
        Ok(Some(Loaded::from(&snapshot, self.disk.is_demo())))
    }

    pub fn save(&self, path: &str, text: &str, expected: Option<&str>) -> Result<Saved> {
        self.disk.save(path, text, expected)
    }

    /// Relit une note sur le disque et vérifie qu’elle a toujours la révision attendue.
    pub fn checked(&self, path: &str, rev: &str) -> Result<()> {
        let file = self.disk.secure_path(path, false, true)?;
        let raw = fs::read(&file)?;
        anyhow::ensure!(raw.len() <= crate::disk::MAX_NOTE && crate::disk::revision(&raw) == rev, "Révision différente");
        Ok(())
    }

    pub fn relocate(&self, path: &str, next: &str, expected: &str) -> Result<PathBuf> {
        self.disk.relocate(path, next, expected)
    }

    /// Corbeille du système, ou dossier choisi par `set_trash_folder`.
    fn send_to_trash(&self, file: &Path) -> Result<()> {
        let Some(dir) = self.trash_folder() else { return system_trash(file) };
        fs::create_dir_all(&dir)?;
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        fs::rename(file, dir.join(format!("{}-{name}", uuid::Uuid::new_v4())))?;
        Ok(())
    }

    pub fn trash(&self, path: &str, expected: &str) -> Result<PathBuf> {
        self.disk.trash(path, expected, |file| self.send_to_trash(file))
    }

    pub fn trash_file(&self, path: &str) -> Result<()> {
        self.disk.trash_file(path, |file| self.send_to_trash(file))
    }

    /// Met à la corbeille le dossier entier du projet dont `main` est la fiche.
    pub fn trash_project(&self, main: &str, expected: &str) -> Result<()> {
        self.disk.trash_project(main, expected, |folder| self.send_to_trash(folder))
    }

    pub fn import_project(&self, main: &str, notes: &[(String, String)]) -> Result<()> {
        self.disk.import_project(main, notes)
    }

    pub fn trash_folder(&self) -> Option<PathBuf> {
        self.trash_folder.lock().unwrap().clone()
    }

    /// Envoie les notes supprimées dans `dir` plutôt que dans la corbeille du système.
    pub fn set_trash_folder(&self, dir: PathBuf) {
        *self.trash_folder.lock().unwrap() = Some(dir);
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        Ok(self.disk.snapshot(None)?.expect("instantané complet"))
    }
}

/// Chemin libre pour une nouvelle note : `Dossier/Titre.md`, puis `Titre 2.md`…
pub fn free_path(vault: &Vault, folder: &str, title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { ' ' } else { c })
        .collect();
    let clean = clean.trim().trim_matches('.').trim();
    let clean = if clean.is_empty() { "Sans titre" } else { clean };
    let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
    let taken = |p: &str| vault.notes().iter().any(|n| n.path.to_lowercase() == p.to_lowercase());
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{prefix}{clean}.md") } else { format!("{prefix}{clean} {n}.md") };
        if !taken(&name) && crate::disk::validate_path(&name, true).is_ok() {
            return name;
        }
        n += 1;
        if n > 999 {
            return format!("{prefix}Note {}.md", uuid::Uuid::new_v4());
        }
    }
}

/// Ce que l’application ouvre au démarrage.
pub struct Startup {
    pub profile: PathBuf,
    pub settings: Settings,
    pub store: Arc<Store>,
    pub loaded: Loaded,
    /// Coffre enregistré mais introuvable (disque débranché…) : la démo est ouverte.
    pub unavailable: Option<PathBuf>,
    /// Réglages repris de la 0.8.3 au premier lancement.
    pub imported: Vec<&'static str>,
    pub crashed: bool,
    pub marker: RunMarker,
    /// Agenda, brouillons, préférences : mêmes clés que le `localStorage` de la 0.8.3.
    pub kv: crate::kv::Kv,
}

/// Prépare le profil de cette version, reprend celui de l’aperçu ou de la 0.8.3 au
/// premier lancement, puis ouvre le dernier coffre ou la démonstration.
pub fn startup(base: &Path) -> Result<Startup> {
    startup_in(base, profile::folder_for(env!("CARGO_PKG_VERSION")))
}

fn startup_in(base: &Path, folder: &str) -> Result<Startup> {
    if folder == profile::FINAL {
        crate::migration::prepare(base)?;
    }
    let profile = base.join(folder);
    std::fs::create_dir_all(&profile)?;
    let marker = RunMarker::start(&profile)?;
    let mut settings = Settings::load(&profile);
    let stable_dir = base.join(profile::STABLE);
    let mut imported = Vec::new();
    let mut kv = crate::kv::Kv::open(&profile);
    if !settings.values.contains_key("imported")
        && stable_dir.join("Local Storage").join("leveldb").is_dir()
        && let Ok(values) = crate::kv::read_local_storage(&stable_dir.join("Local Storage").join("leveldb"))
        && kv.import(&values).unwrap_or(0) > 0
    {
        imported.push("agenda et préférences");
    }
    if !settings.values.contains_key("imported") && stable_dir.join("settings.json").exists() {
        let stable = Settings::load(&stable_dir);
        let chromium = profile::secret::chromium_key(&stable_dir).ok();
        imported.extend(profile::import_stable(&stable, &mut settings, |v| {
            chromium.as_deref().and_then(|k| profile::secret::reprotect_from_stable(k, v))
        }));
        settings.values.insert("imported".into(), serde_json::Value::Bool(true));
        let _ = settings.persist();
    }
    let recovery = profile.join("Recupérations");
    let mut unavailable = None;
    let opened = match settings.root() {
        Some(root) => match Store::open(&root, &recovery) {
            Ok(v) => Some(v),
            Err(_) => {
                unavailable = Some(root);
                None
            }
        },
        None => None,
    };
    let (store, loaded) = match opened {
        Some(v) => v,
        None => Store::open_demo(&profile.join("Démonstration"), &recovery)?,
    };
    if !settings.values.contains_key("imported") {
        settings.values.insert("imported".into(), serde_json::Value::Bool(true));
        let _ = settings.persist();
    }
    Ok(Startup { profile, settings, store, loaded, unavailable, imported, crashed: marker.prior, marker, kv })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn startup_imports_the_stable_root_once_and_falls_back_to_the_demo() {
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("Mes notes");
        fs::create_dir_all(&coffre).unwrap();
        fs::write(coffre.join("Été.md"), "\u{feff}# Été\r\n[[Hiver]]\r\n").unwrap();
        fs::write(coffre.join("Hiver.md"), "# Hiver").unwrap();
        fs::create_dir_all(dir.path().join("Asterelle")).unwrap();
        let stable = serde_json::json!({ "root": coffre }).to_string();
        fs::write(dir.path().join("Asterelle").join("settings.json"), &stable).unwrap();
        let leveldb = dir.path().join("Asterelle").join("Local Storage").join("leveldb");
        fs::create_dir_all(&leveldb).unwrap();
        for f in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/localstorage-electron")).unwrap() {
            let f = f.unwrap();
            fs::copy(f.path(), leveldb.join(f.file_name())).unwrap();
        }

        let first = startup(dir.path()).unwrap();
        assert_eq!(first.imported, ["agenda et préférences", "coffre"]);
        assert_eq!(first.kv.read::<String>("theme").as_deref(), Some("Aurora"));
        assert!(!first.loaded.demo);
        assert_eq!(first.loaded.vault.len(), 2);
        assert_eq!(first.loaded.vault.notes()[0].text, "# Été\n[[Hiver]]\n");
        assert_eq!(first.loaded.vault.links(crate::NoteId(0)).len(), 1);
        assert!(!first.crashed);
        assert_eq!(fs::read_to_string(dir.path().join("Asterelle").join("settings.json")).unwrap(), stable, "profil stable intact");
        first.marker.done();

        fs::rename(&coffre, dir.path().join("ailleurs")).unwrap();
        let second = startup(dir.path()).unwrap();
        assert!(second.imported.is_empty());
        assert!(second.loaded.demo, "coffre introuvable : démonstration");
        assert!(second.unavailable.is_some());
        assert!(second.loaded.vault.len() >= 40);
        drop(second.marker);
        assert!(startup(dir.path()).unwrap().crashed, "la session précédente ne s’est pas fermée");
    }

    #[test]
    fn the_final_version_takes_over_the_preview_profile() {
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("Mes notes");
        fs::create_dir_all(&coffre).unwrap();
        fs::write(coffre.join("Une.md"), "# Une").unwrap();
        let mut preview = startup_in(dir.path(), profile::PREVIEW).unwrap();
        preview.settings.set_root(Some(&coffre));
        preview.settings.persist().unwrap();
        preview.kv.write("theme", "Forest").unwrap();
        let first = startup_in(dir.path(), profile::FINAL).unwrap();
        assert_eq!((first.loaded.demo, first.loaded.vault.len(), first.crashed), (false, 1, false));
        assert_eq!(first.kv.read::<String>("theme").as_deref(), Some("Forest"));
        assert!(first.profile.ends_with(profile::FINAL));
        assert_eq!(startup_in(dir.path(), profile::PREVIEW).unwrap().loaded.vault.len(), 1, "l’aperçu s’ouvre toujours");
        assert_eq!((profile::folder_for("0.9.0-rust.4"), profile::folder_for("0.9.0")), (profile::PREVIEW, profile::FINAL));
    }

    #[test]
    fn refresh_sees_external_edits_and_saves_keep_revisions() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.md"), "un").unwrap();
        let (store, loaded) = Store::open(dir.path(), &dir.path().join("..").join("recup-store")).unwrap();
        assert!(store.refresh().unwrap().is_none());
        let Saved::Written { rev } = store.save("a.md", "deux", Some(&loaded.revs[0])).unwrap() else { panic!() };
        let after = store.refresh().unwrap().expect("l’enregistrement change le coffre");
        assert_eq!(after.revs[0], rev);
        fs::write(dir.path().join("b.md"), "ailleurs").unwrap();
        let mut seen = false;
        for _ in 0..40 {
            if store.take_dirty() {
                seen = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(seen, "la surveillance signale le changement");
        assert_eq!(store.refresh().unwrap().unwrap().vault.len(), 2);
    }

    #[test]
    fn checked_rereads_the_file_and_refuses_another_revision_or_a_path_outside() {
        let dir = tempfile::tempdir().unwrap();
        let coffre = dir.path().join("coffre");
        fs::create_dir_all(&coffre).unwrap();
        fs::write(coffre.join("a.md"), "un").unwrap();
        fs::write(dir.path().join("dehors.md"), "secret").unwrap();
        let (store, loaded) = Store::open(&coffre, &dir.path().join("recup")).unwrap();
        assert!(store.checked("a.md", &loaded.revs[0]).is_ok());
        fs::write(coffre.join("a.md"), "deux").unwrap();
        assert!(store.checked("a.md", &loaded.revs[0]).is_err(), "modifié sur le disque");
        let outside = crate::disk::revision(b"secret");
        assert!(store.checked("../dehors.md", &outside).is_err());
        assert!(store.checked("absent.md", &outside).is_err());
    }

    #[test]
    fn free_paths_avoid_existing_notes_and_forbidden_characters() {
        let vault = Vault::new(vec![crate::Note::new("Idées/Plan.md", "", 0)]);
        assert_eq!(free_path(&vault, "Idées", "Plan"), "Idées/Plan 2.md");
        assert_eq!(free_path(&vault, "", "a/b: c?"), "a b  c.md");
        assert_eq!(free_path(&vault, "", "  "), "Sans titre.md");
        assert_eq!(free_path(&vault, "", "CON"), "CON 2.md");
    }
}
