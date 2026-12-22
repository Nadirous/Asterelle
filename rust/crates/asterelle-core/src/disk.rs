//! Coffre sur disque, repris de `desktop/vault.mjs` (0.8.3).
//!
//! Mêmes garanties : chemins validés (noms Windows réservés refusés), écriture
//! atomique, révision SHA-256 vérifiée avant d’écrire, conflit détecté avec
//! copie de récupération, BOM et fins de ligne CRLF préservés, liens
//! symboliques refusés. Les fichiers sont lus et écrits tels quels : aucun
//! format n’est converti.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result, anyhow, bail};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::{Note, Vault};

/// Taille maximale d’une note, comme la 0.8.3.
pub const MAX_NOTE: usize = 4_000_000;
const MARKER_DEMO: &str = ".asterelle-demo";

/// Empreinte SHA-256 en hexadécimal des octets d’un fichier.
pub fn revision(raw: &[u8]) -> String {
    let digest = Sha256::digest(raw);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).to_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || ((stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.chars().count() == 4
            && matches!(stem.chars().nth(3), Some('1'..='9' | '¹' | '²' | '³')))
}

/// Refuse traversée, dossiers cachés, caractères interdits sous Windows,
/// noms réservés et, pour une note, toute autre extension que `.md`.
pub fn validate_path(name: &str, note: bool) -> Result<&str> {
    let bad_part = |part: &str| {
        part.is_empty()
            || part.starts_with('.')
            || part.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*') || c.is_control())
            || part.ends_with('.')
            || part.ends_with(' ')
            || reserved(part)
    };
    let md = name.len() >= 3 && name[name.len() - 3..].eq_ignore_ascii_case(".md");
    if name.len() > 1024 || name.split('/').any(bad_part) || (note && !md) {
        bail!("Chemin Markdown non valide.");
    }
    Ok(name)
}

fn temp_name() -> String {
    format!(".asterelle-{}.tmp", uuid::Uuid::new_v4())
}

/// Écrit dans un fichier temporaire du même dossier, le synchronise, appelle
/// `check` puis le renomme à la place de `file`. Un contrôle refusé laisse
/// `file` intact et aucun fichier temporaire.
pub fn atomic_write(file: &Path, data: &[u8], check: impl FnOnce() -> Result<()>) -> Result<()> {
    let dir = file.parent().ok_or_else(|| anyhow!("Chemin sans dossier parent."))?;
    let temp = dir.join(temp_name());
    let result = (|| {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut handle = options.open(&temp)?;
        handle.write_all(data)?;
        handle.sync_all()?;
        drop(handle);
        check()?;
        fs::rename(&temp, file)?;
        Ok(())
    })();
    let _ = fs::remove_file(&temp);
    result
}

/// Texte présenté à l’éditeur : UTF-8 strict, sans BOM, fins de ligne `\n`.
pub fn preview_text(raw: &[u8]) -> Result<String> {
    let text = std::str::from_utf8(raw).map_err(|_| anyhow!("encodage non UTF-8"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

fn split_lines(text: &str) -> (Vec<&str>, Vec<&str>) {
    let mut lines = Vec::new();
    let mut ends = Vec::new();
    let bytes = text.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        let end = match bytes[i] {
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => 2,
            b'\r' | b'\n' => 1,
            _ => {
                i += 1;
                continue;
            }
        };
        lines.push(&text[start..i]);
        ends.push(&text[i..i + end]);
        i += end;
        start = i;
    }
    lines.push(&text[start..]);
    (lines, ends)
}

/// Octets à écrire pour `text` en gardant le BOM et les fins de ligne du fichier
/// existant, ligne par ligne quand c’est possible.
pub fn editor_bytes(old: Option<&[u8]>, text: &str) -> Vec<u8> {
    let Some(old) = old else { return text.as_bytes().to_vec() };
    let Ok(old_text) = std::str::from_utf8(old) else { return text.as_bytes().to_vec() };
    let (bom, body) = match old_text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", old_text),
    };
    let (lines, ends) = split_lines(body);
    let mut endings: HashMap<&str, Option<&str>> = HashMap::new();
    for (line, end) in lines.iter().zip(&ends) {
        endings
            .entry(line)
            .and_modify(|seen| {
                if *seen != Some(*end) {
                    *seen = None;
                }
            })
            .or_insert(Some(end));
    }
    let fallback = ends.first().copied().unwrap_or("\n");
    let next: Vec<&str> = text.split('\n').collect();
    let mut out = String::with_capacity(text.len() + next.len() + 3);
    out.push_str(bom);
    for (i, line) in next.iter().enumerate() {
        out.push_str(line);
        if i + 1 == next.len() {
            break;
        }
        let same = (lines.get(i) == Some(line)).then(|| ends.get(i).copied()).flatten();
        out.push_str(same.or_else(|| endings.get(line).copied().flatten()).unwrap_or(fallback));
    }
    out.into_bytes()
}

/// Une note lue sur disque.
#[derive(Clone, Debug, PartialEq)]
pub struct DiskNote {
    pub path: String,
    pub text: String,
    pub rev: String,
    /// Millisecondes depuis l’époque Unix.
    pub created: f64,
    pub modified: f64,
}

/// Réglages `.obsidian/daily-notes.json` du coffre.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Daily {
    pub folder: String,
    pub format: String,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub name: String,
    pub root: PathBuf,
    pub notes: Vec<DiskNote>,
    pub warnings: Vec<String>,
    pub daily: Option<Daily>,
    pub revision: String,
}

impl Snapshot {
    /// Index en mémoire (liens, tâches, récents) de cet instantané.
    pub fn vault(&self) -> Vault {
        Vault::new(
            self.notes
                .iter()
                .map(|n| Note::new(n.path.clone(), n.text.clone(), (n.modified / 86_400_000.0).floor() as i64))
                .collect(),
        )
    }
}

#[derive(Debug, PartialEq)]
pub enum Saved {
    Written { rev: String },
    /// Le fichier a changé ailleurs ; la version de l’utilisateur est dans `backup`.
    Conflict { backup: PathBuf },
}

#[derive(Debug)]
struct Conflict;

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Le fichier a changé sur le disque.")
    }
}

impl std::error::Error for Conflict {}

fn ms(time: io::Result<std::time::SystemTime>) -> Option<f64> {
    time.ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs_f64() * 1000.0)
}

fn signature(meta: &fs::Metadata) -> String {
    #[cfg(unix)]
    let ino = std::os::unix::fs::MetadataExt::ino(meta);
    #[cfg(not(unix))]
    let ino = 0u64;
    format!("{:?}:{}:{}", ms(meta.modified()), meta.len(), ino)
}

/// Clé de tri proche de `localeCompare('fr')` : accents et casse ignorés d’abord.
pub fn collation_key(value: &str) -> (String, String) {
    let base: String = value.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase();
    (base, value.to_owned())
}

fn fold(value: &str) -> String {
    value.nfc().collect::<String>().to_lowercase()
}

pub struct DiskVault {
    root: PathBuf,
    recovery: PathBuf,
    demo: bool,
    cache: Mutex<HashMap<String, (String, DiskNote)>>,
    serial: Mutex<()>,
}

impl DiskVault {
    pub fn open(folder: &Path, recovery: &Path) -> Result<Self> {
        let root = dunce::canonicalize(folder).context("Choisis un dossier qui contient tes fichiers Markdown.")?;
        if !fs::symlink_metadata(&root)?.is_dir() {
            bail!("Choisis un dossier qui contient tes fichiers Markdown.");
        }
        Ok(Self { root, recovery: recovery.to_owned(), demo: false, cache: Mutex::default(), serial: Mutex::default() })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn is_demo(&self) -> bool {
        self.demo
    }

    /// Chemin absolu d’un chemin relatif validé, sans lien symbolique ni sortie du coffre.
    /// Avec `create`, crée les dossiers intermédiaires manquants.
    pub fn secure_path(&self, relative: &str, create: bool, markdown: bool) -> Result<PathBuf> {
        let parts: Vec<&str> = validate_path(relative, markdown)?.split('/').collect();
        let base = fs::symlink_metadata(&self.root)?;
        if !base.is_dir() || base.file_type().is_symlink() || dunce::canonicalize(&self.root)? != self.root {
            bail!("Le dossier du coffre a changé.");
        }
        let mut current = self.root.clone();
        for (i, part) in parts.iter().enumerate() {
            current.push(part);
            let last = i + 1 == parts.len();
            match fs::symlink_metadata(&current) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() || (if last { !meta.is_file() } else { !meta.is_dir() }) {
                        bail!("Type de fichier ou lien symbolique refusé.");
                    }
                    let real = dunce::canonicalize(&current)?;
                    let inside = real.strip_prefix(&self.root).is_ok_and(|r| !r.components().any(|c| c == Component::ParentDir));
                    if !inside {
                        bail!("Chemin hors du coffre.");
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if !last && create {
                        match fs::create_dir(&current) {
                            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e.into()),
                            _ => {}
                        }
                    }
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(current)
    }

    pub fn daily_settings(&self) -> Option<Daily> {
        let dir = self.root.join(".obsidian");
        let file = dir.join("daily-notes.json");
        if !fs::symlink_metadata(&dir).ok()?.is_dir() || !fs::symlink_metadata(&file).ok()?.is_file() {
            return None;
        }
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
        let text = |k: &str| value.get(k).and_then(|v| v.as_str()).unwrap_or("").to_owned();
        Some(Daily { folder: text("folder"), format: text("format") })
    }

    /// Lit tout le coffre. Les fichiers inchangés depuis le dernier passage ne sont
    /// pas relus. Renvoie `None` si rien n’a changé depuis `known`.
    pub fn snapshot(&self, known: Option<&str>) -> Result<Option<Snapshot>> {
        let mut notes = Vec::new();
        let mut warnings = Vec::new();
        let mut latest = HashMap::new();
        let previous = std::mem::take(&mut *self.cache.lock().unwrap());
        let demo = self.demo.then(crate::demo::created);
        self.walk(&self.root, "", &previous, demo.as_ref(), &mut latest, &mut notes, &mut warnings);
        *self.cache.lock().unwrap() = latest;
        notes.sort_by_cached_key(|n: &DiskNote| collation_key(&n.path));
        let daily = self.daily_settings();
        let mut hash = Sha256::new();
        hash.update(self.root.to_string_lossy().as_bytes());
        hash.update(format!("{daily:?}{warnings:?}").as_bytes());
        for n in &notes {
            hash.update(format!("{}\0{}\0{}\0{}\n", n.path, n.rev, n.modified, n.created).as_bytes());
        }
        let revision = format!("{:x}", hash.finalize());
        if known == Some(revision.as_str()) {
            return Ok(None);
        }
        let name = self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(Some(Snapshot { name, root: self.root.clone(), notes, warnings, daily, revision }))
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        &self,
        dir: &Path,
        folder: &str,
        previous: &HashMap<String, (String, DiskNote)>,
        demo: Option<&HashMap<String, f64>>,
        latest: &mut HashMap<String, (String, DiskNote)>,
        notes: &mut Vec<DiskNote>,
        warnings: &mut Vec<String>,
    ) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                warnings.push(format!("{} — {}", folder.trim_end_matches('/'), e.kind()));
                return;
            }
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            let rel = format!("{folder}{name}");
            let abs = entry.path();
            if kind.is_dir() {
                self.walk(&abs, &format!("{rel}/"), previous, demo, latest, notes, warnings);
                continue;
            }
            let md = rel.len() >= 3 && rel[rel.len() - 3..].eq_ignore_ascii_case(".md");
            if !kind.is_file() || !md {
                continue;
            }
            let read = || -> Result<(String, DiskNote)> {
                let meta = fs::symlink_metadata(&abs)?;
                if !meta.is_file() || meta.len() > MAX_NOTE as u64 {
                    bail!("fichier ignoré (4 Mo maximum)");
                }
                let sig = signature(&meta);
                if let Some((old, note)) = previous.get(&rel)
                    && *old == sig
                {
                    return Ok((sig, note.clone()));
                }
                let raw = fs::read(&abs)?;
                let modified = ms(meta.modified()).unwrap_or(0.0);
                let created = demo
                    .and_then(|d| d.get(&rel).copied())
                    .or_else(|| ms(meta.created()).filter(|c| *c > 0.0))
                    .unwrap_or(modified);
                let note = DiskNote { path: rel.clone(), text: preview_text(&raw)?, rev: revision(&raw), created, modified };
                Ok((sig, note))
            };
            match read() {
                Ok((sig, note)) => {
                    notes.push(note.clone());
                    latest.insert(rel, (sig, note));
                }
                Err(e) => {
                    let missing = e.downcast_ref::<io::Error>().is_some_and(|e| e.kind() == io::ErrorKind::NotFound);
                    if !missing {
                        warnings.push(format!("{rel} — {e}"));
                    }
                }
            }
        }
    }

    fn read_existing(file: &Path) -> Result<Option<Vec<u8>>> {
        match fs::read(file) {
            Ok(raw) => Ok(Some(raw)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Enregistre `text` si le fichier a toujours la révision `expected`
    /// (`None` pour une création). Sinon, rien n’est écrasé et la version de
    /// l’utilisateur est gardée dans le dossier de récupération.
    pub fn save(&self, relative: &str, text: &str, expected: Option<&str>) -> Result<Saved> {
        let _guard = self.serial.lock().unwrap();
        if text.len() > MAX_NOTE {
            bail!("Une note doit peser moins de 4 Mo.");
        }
        let file = self.secure_path(relative, true, true)?;
        let old = Self::read_existing(&file)?;
        let raw = editor_bytes(old.as_deref(), text);
        let attempt = || -> Result<String> {
            if old.as_deref().map(revision).as_deref() != expected {
                return Err(Conflict.into());
            }
            if old.as_deref() == Some(raw.as_slice()) {
                return Ok(revision(&raw));
            }
            match expected {
                None => {
                    let dir = file.parent().unwrap();
                    let temp = dir.join(temp_name());
                    let created = (|| -> Result<()> {
                        atomic_write(&temp, &raw, || Ok(()))?;
                        self.secure_path(relative, false, true)?;
                        fs::hard_link(&temp, &file).map_err(|e| {
                            if e.kind() == io::ErrorKind::AlreadyExists { anyhow::Error::new(Conflict) } else { e.into() }
                        })
                    })();
                    let _ = fs::remove_file(&temp);
                    created?;
                }
                Some(expected) => atomic_write(&file, &raw, || {
                    self.secure_path(relative, false, true)?;
                    match Self::read_existing(&file)? {
                        Some(current) if revision(&current) == expected => Ok(()),
                        _ => Err(Conflict.into()),
                    }
                })?,
            }
            Ok(revision(&raw))
        };
        match attempt() {
            Ok(rev) => {
                self.cache.lock().unwrap().remove(relative);
                Ok(Saved::Written { rev })
            }
            Err(e) if e.is::<Conflict>() => Ok(Saved::Conflict { backup: self.recover(&raw)? }),
            Err(e) => Err(e),
        }
    }

    /// Copie de récupération, jamais écrasée.
    pub fn recover(&self, raw: &[u8]) -> Result<PathBuf> {
        fs::create_dir_all(&self.recovery)?;
        let backup = self.recovery.join(format!("{}.md", uuid::Uuid::new_v4()));
        atomic_write(&backup, raw, || Ok(()))?;
        Ok(backup)
    }

    fn checked(&self, relative: &str, expected: &str) -> Result<(PathBuf, Vec<u8>)> {
        let file = self.secure_path(relative, false, true)?;
        let raw = fs::read(&file)?;
        if revision(&raw) != expected {
            bail!("Le fichier a changé sur le disque. Réessaie après sa mise à jour.");
        }
        Ok((file, raw))
    }

    /// Déplace ou renomme une note. Une copie de récupération est gardée.
    pub fn relocate(&self, relative: &str, next: &str, expected: &str) -> Result<PathBuf> {
        let _guard = self.serial.lock().unwrap();
        if fold(relative) == fold(next) {
            bail!("Choisis un nouveau chemin. Pour modifier uniquement la casse, passe par un nom intermédiaire.");
        }
        let (file, raw) = self.checked(relative, expected)?;
        let target = self.secure_path(next, true, true)?;
        let temp = target.parent().unwrap().join(temp_name());
        let backup = self.recover(&raw)?;
        let moved = (|| -> Result<()> {
            atomic_write(&temp, &raw, || Ok(()))?;
            fs::hard_link(&temp, &target).map_err(|e| {
                if e.kind() == io::ErrorKind::AlreadyExists { anyhow!("Une note occupe déjà ce chemin.") } else { e.into() }
            })?;
            self.checked(relative, expected)?;
            fs::remove_file(&file)?;
            Ok(())
        })();
        let _ = fs::remove_file(&temp);
        moved.map_err(|e| anyhow!("{e} Copie conservée : {}", backup.display()))?;
        self.cache.lock().unwrap().remove(relative);
        Ok(backup)
    }

    /// Envoie une note dans la corbeille du système après en avoir gardé une copie.
    pub fn trash(&self, relative: &str, expected: &str, send: impl FnOnce(&Path) -> Result<()>) -> Result<PathBuf> {
        let _guard = self.serial.lock().unwrap();
        let (file, raw) = self.checked(relative, expected)?;
        let backup = self.recover(&raw)?;
        self.checked(relative, expected)?;
        send(&file)?;
        self.cache.lock().unwrap().remove(relative);
        Ok(backup)
    }

    /// Envoie le dossier d’un projet dans la corbeille, après vérification de sa fiche.
    pub fn trash_project(&self, main: &str, expected: &str, send: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        let _guard = self.serial.lock().unwrap();
        let (file, _) = self.checked(main, expected)?;
        send(file.parent().unwrap())?;
        let prefix = &main[..main.rfind('/').map_or(0, |i| i + 1)];
        self.cache.lock().unwrap().retain(|k, _| !k.starts_with(prefix));
        Ok(())
    }

    /// Envoie dans la corbeille un fichier qui n’est pas une note (image, son, export).
    pub fn trash_file(&self, relative: &str, send: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        let _guard = self.serial.lock().unwrap();
        let file = self.secure_path(relative, false, false)?;
        send(&file)?;
        self.cache.lock().unwrap().remove(relative);
        Ok(())
    }

    /// Ajoute les notes d’un projet importé dans un dossier neuf ; un échec retire tout ce qui vient d’être créé.
    pub fn import_project(&self, main: &str, notes: &[(String, String)]) -> Result<()> {
        let _guard = self.serial.lock().unwrap();
        let folder = validate_path(main, true)?.rsplit_once('/').context("Choisis un ZIP de projet valide.")?.0;
        let (base, name) = folder.rsplit_once('/').context("Choisis un ZIP de projet valide.")?;
        let mut seen = std::collections::HashSet::new();
        for (path, _) in notes {
            let inside = validate_path(path, true)?.strip_prefix(folder).is_some_and(|r| r.starts_with('/'));
            if !inside || !seen.insert(fold(path)) {
                bail!("Ce ZIP contient des fichiers incompatibles.");
            }
        }
        if !notes.iter().any(|(p, _)| p == main) {
            bail!("La fiche principale manque dans le ZIP.");
        }
        let parent = self.secure_path(&format!("{base}/Transfert.md"), true, true)?.parent().unwrap().to_owned();
        for entry in fs::read_dir(&parent)? {
            if fold(&entry?.file_name().to_string_lossy()) == fold(name) {
                bail!("Un projet porte déjà ce nom dans le coffre.");
            }
        }
        let destination = parent.join(name);
        fs::create_dir(&destination)?;
        let write = || -> Result<()> {
            for (path, text) in notes {
                let file = self.secure_path(path, true, true)?;
                OpenOptions::new().write(true).create_new(true).open(&file)?.write_all(text.as_bytes())?;
            }
            Ok(())
        };
        // Le dossier vient d’être créé ici : le retirer en entier ne touche aucun fichier d’avant.
        write().inspect_err(|_| drop(fs::remove_dir_all(&destination)))
    }

    /// Crée le coffre embarqué une seule fois ; les notes déjà modifiées ne sont jamais réécrites.
    pub fn bundled(folder: &Path, recovery: &Path, notes: &[(String, String, f64, f64)], marker: &str) -> Result<Self> {
        fs::create_dir_all(folder)?;
        let vault = Self::open(folder, recovery)?;
        let mark = vault.root.join(marker);
        if mark.exists() {
            return Ok(vault);
        }
        for (path, text, created, modified) in notes {
            let file = vault.secure_path(path, true, true)?;
            match OpenOptions::new().write(true).create_new(true).open(&file) {
                Ok(mut handle) => {
                    handle.write_all(text.as_bytes())?;
                    let when = UNIX_EPOCH + std::time::Duration::from_millis(*modified as u64);
                    let _ = created;
                    let _ = handle.set_modified(when);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        atomic_write(&mark, b"1", || Ok(()))?;
        Ok(vault)
    }

    /// Coffre de démonstration sur disque, créé au premier lancement.
    pub fn demo(folder: &Path, recovery: &Path) -> Result<Self> {
        let mut vault = Self::bundled(folder, recovery, &crate::demo::files(), MARKER_DEMO)?;
        vault.demo = true;
        Ok(vault)
    }
}

/// Envoie un fichier ou un dossier dans la corbeille du système.
pub fn system_trash(path: &Path) -> Result<()> {
    trash::delete(path).map_err(|e| anyhow!("Impossible d’envoyer à la corbeille : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> tempfile::TempDir {
        tempfile::Builder::new().prefix("asterelle-test-").tempdir().unwrap()
    }

    #[test]
    fn validate_path_refuses_traversal_reserved_names_and_forbidden_characters() {
        for bad in [
            "../x.md", "a/../b.md", ".obsidian/x.md", "CON.md", "dossier/nul.md", "a\\b.md", "a:b.md", "note /x.md", "fin./x.md", "x.txt", "",
            "a//b.md", "note?.md", "com¹.md",
        ] {
            assert!(validate_path(bad, true).is_err(), "{bad}");
        }
        for good in ["Note.md", "Études/Révisions été 2026.md", "Projets/Jeux/Mon jeu/Mon jeu.md", "日本語/ノート.md", "console.md", "COM0.md"] {
            assert_eq!(validate_path(good, true).unwrap(), good);
        }
        assert_eq!(validate_path("Images/plan.png", false).unwrap(), "Images/plan.png");
    }

    #[test]
    fn atomic_write_replaces_without_leaving_temp_files() {
        let dir = temp();
        let file = dir.path().join("a.md");
        atomic_write(&file, b"un", || Ok(())).unwrap();
        atomic_write(&file, b"deux", || Ok(())).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "deux");
        let err = atomic_write(&file, b"trois", || bail!("vérification refusée")).unwrap_err();
        assert!(err.to_string().contains("vérification refusée"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "deux", "un contrôle refusé ne modifie pas le fichier");
        let temps = fs::read_dir(dir.path()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".tmp")).count();
        assert_eq!(temps, 0);
    }

    #[test]
    fn save_creates_updates_detects_conflicts_and_keeps_a_recovery_copy() {
        let dir = temp();
        let root = dir.path().join("coffre");
        fs::create_dir(&root).unwrap();
        let vault = DiskVault::open(&root, &dir.path().join("recup")).unwrap();
        let Saved::Written { rev: created } = vault.save("Dossier/Été.md", "# Été\n", None).unwrap() else { panic!() };
        assert_eq!(created, revision("# Été\n".as_bytes()));
        let Saved::Written { rev: updated } = vault.save("Dossier/Été.md", "# Été\nsuite\n", Some(&created)).unwrap() else { panic!() };
        let file = root.join("Dossier").join("Été.md");
        assert_eq!(fs::read_to_string(&file).unwrap(), "# Été\nsuite\n");
        fs::write(&file, "modifié ailleurs").unwrap();
        let Saved::Conflict { backup } = vault.save("Dossier/Été.md", "ma version", Some(&updated)).unwrap() else { panic!() };
        assert_eq!(fs::read_to_string(&file).unwrap(), "modifié ailleurs");
        assert_eq!(fs::read_to_string(backup).unwrap(), "ma version");
        fs::write(root.join("Nouvelle.md"), "déjà là").unwrap();
        assert!(matches!(vault.save("Nouvelle.md", "moi", None).unwrap(), Saved::Conflict { .. }));
        assert_eq!(fs::read_to_string(root.join("Nouvelle.md")).unwrap(), "déjà là");
    }

    #[test]
    fn save_keeps_bom_and_crlf_of_windows_notes() {
        let dir = temp();
        fs::write(dir.path().join("crlf.md"), "\u{feff}# Titre\r\nligne\r\n").unwrap();
        let vault = DiskVault::open(dir.path(), &dir.path().join("..").join("recup-crlf")).unwrap();
        let snap = vault.snapshot(None).unwrap().unwrap();
        let note = snap.notes.iter().find(|n| n.path == "crlf.md").unwrap();
        assert_eq!(note.text, "# Titre\nligne\n", "le texte présenté à l’éditeur est normalisé");
        vault.save("crlf.md", "# Titre\nligne\najout\n", Some(&note.rev)).unwrap();
        assert_eq!(fs::read_to_string(dir.path().join("crlf.md")).unwrap(), "\u{feff}# Titre\r\nligne\r\najout\r\n");
    }

    #[test]
    fn editor_bytes_keeps_mixed_line_endings_per_line() {
        let old = b"a\r\nb\nc";
        assert_eq!(editor_bytes(Some(old), "a\nb\nc\nd"), b"a\r\nb\nc\r\nd");
        assert_eq!(editor_bytes(None, "x\ny"), b"x\ny");
    }

    #[cfg(unix)]
    #[test]
    fn secure_path_refuses_symlinks_and_paths_outside_the_vault() {
        let dir = temp();
        let root = dir.path().join("coffre");
        fs::create_dir(&root).unwrap();
        fs::create_dir(dir.path().join("secret")).unwrap();
        fs::write(dir.path().join("secret").join("cle.md"), "confidentiel").unwrap();
        std::os::unix::fs::symlink(dir.path().join("secret"), root.join("lien")).unwrap();
        let vault = DiskVault::open(&root, &dir.path().join("recup")).unwrap();
        assert!(vault.secure_path("lien/cle.md", false, true).unwrap_err().to_string().contains("lien symbolique refusé"));
        assert!(vault.save("lien/cle.md", "x", None).is_err());
        assert!(vault.snapshot(None).unwrap().unwrap().notes.is_empty(), "le contenu derrière un lien n’est pas indexé");
        assert_eq!(fs::read_to_string(dir.path().join("secret").join("cle.md")).unwrap(), "confidentiel");
    }

    #[test]
    fn snapshot_skips_hidden_folders_reports_heavy_notes_and_returns_none_when_unchanged() {
        let dir = temp();
        fs::create_dir(dir.path().join(".obsidian")).unwrap();
        fs::write(dir.path().join(".obsidian").join("daily-notes.json"), r#"{"folder":"Journal","format":"YYYY-MM-DD"}"#).unwrap();
        fs::write(dir.path().join("a.md"), "# A\n[[b]]").unwrap();
        fs::write(dir.path().join("grosse.md"), vec![b'a'; 4_000_001]).unwrap();
        let vault = DiskVault::open(dir.path(), &dir.path().join("..").join("r")).unwrap();
        let first = vault.snapshot(None).unwrap().unwrap();
        assert_eq!(first.notes.iter().map(|n| n.path.as_str()).collect::<Vec<_>>(), ["a.md"]);
        assert_eq!(first.warnings.len(), 1);
        assert_eq!(first.daily, Some(Daily { folder: "Journal".into(), format: "YYYY-MM-DD".into() }));
        assert!(vault.snapshot(Some(&first.revision)).unwrap().is_none());
        fs::write(dir.path().join("b.md"), "nouvelle").unwrap();
        assert!(vault.snapshot(Some(&first.revision)).unwrap().is_some(), "un ajout change la révision");
    }

    #[test]
    fn relocate_and_trash_check_the_revision_and_keep_a_copy() {
        let dir = temp();
        let root = dir.path().join("coffre");
        fs::create_dir(&root).unwrap();
        let vault = DiskVault::open(&root, &dir.path().join("recup")).unwrap();
        let Saved::Written { rev } = vault.save("a.md", "contenu", None).unwrap() else { panic!() };
        assert!(vault.relocate("a.md", "A.md", &rev).unwrap_err().to_string().contains("casse"));
        let backup = vault.relocate("a.md", "Archive/b.md", &rev).unwrap();
        assert_eq!(fs::read_to_string(root.join("Archive").join("b.md")).unwrap(), "contenu");
        assert_eq!(fs::read_to_string(backup).unwrap(), "contenu");
        assert!(!root.join("a.md").exists());
        let wrong = "f".repeat(64);
        assert!(vault.trash("Archive/b.md", &wrong, |_| Ok(())).unwrap_err().to_string().contains("a changé sur le disque"));
        let mut sent = Vec::new();
        let backup = vault.trash("Archive/b.md", &rev, |f| {
            sent.push(f.to_owned());
            Ok(())
        });
        assert_eq!(sent.len(), 1);
        assert_eq!(fs::read_to_string(backup.unwrap()).unwrap(), "contenu");
    }

    #[test]
    fn demo_vault_is_created_once_and_user_edits_survive() {
        let dir = temp();
        let folder = dir.path().join("Démonstration");
        let demo = DiskVault::demo(&folder, &dir.path().join("recup")).unwrap();
        let first = demo.snapshot(None).unwrap().unwrap();
        assert!(first.notes.len() >= 40, "notes de démonstration présentes");
        let target = first.notes[0].clone();
        demo.save(&target.path, "modifié par l’utilisateur", Some(&target.rev)).unwrap();
        let again = DiskVault::demo(&folder, &dir.path().join("recup")).unwrap();
        let second = again.snapshot(None).unwrap().unwrap();
        assert_eq!(second.notes.iter().find(|n| n.path == target.path).unwrap().text, "modifié par l’utilisateur");
        assert_eq!(second.vault().len(), first.notes.len());
    }
}
