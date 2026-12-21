//! Sauvegardes chiffrées, compatibles octet pour octet avec `encrypted-backups.mjs`.
//!
//! Format `ASTRBACK1` : magie, sel (16), nonce (12), étiquette GCM (16), puis le
//! JSON compressé en gzip et chiffré en AES-256-GCM (données associées : la
//! magie). Clé dérivée par scrypt (N = 16384, r = 8, p = 1), comme Node.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::disk::{DiskNote, Snapshot, atomic_write, validate_path};

const MAGIC: &[u8] = b"ASTRBACK1";
const MAX_BYTES: usize = 150_000_000;
/// Nombre de copies gardées par configuration.
pub const RETENTION: usize = 30;

#[derive(Clone)]
pub struct BackupKey {
    pub salt: [u8; 16],
    pub key: [u8; 32],
}

fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).expect("générateur aléatoire du système");
    out
}

/// Dérive la clé d’une phrase secrète de 10 à 256 caractères.
pub fn backup_key(passphrase: &str, salt: Option<[u8; 16]>) -> Result<BackupKey> {
    let len = passphrase.encode_utf16().count();
    if !(10..=256).contains(&len) {
        bail!("Choisis une phrase secrète de 10 caractères ou plus.");
    }
    let salt = salt.unwrap_or_else(random);
    let mut key = [0u8; 32];
    scrypt::scrypt(passphrase.as_bytes(), &salt, &scrypt::Params::new(14, 8, 1, 32).unwrap(), &mut key)
        .map_err(|_| anyhow!("Dérivation de clé impossible."))?;
    Ok(BackupKey { salt, key })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Content {
    pub version: u32,
    pub on: String,
    pub name: String,
    pub notes: Vec<Entry>,
}

/// Sépare les notes sauvegardables de celles dont le chemin est refusé.
pub fn backup_notes(notes: &[DiskNote]) -> (Vec<&DiskNote>, Vec<String>) {
    let (ok, skipped): (Vec<_>, Vec<_>) = notes.iter().partition(|n| validate_path(&n.path, true).is_ok());
    (ok, skipped.into_iter().map(|n| n.path.clone()).collect())
}

/// Message compréhensible pour une erreur d’écriture de sauvegarde.
pub fn backup_problem(error: &anyhow::Error) -> String {
    use io::ErrorKind::*;
    let Some(io) = error.downcast_ref::<io::Error>() else { return error.to_string() };
    match io.kind() {
        StorageFull => "Le disque de sauvegarde est plein. Libère de la place ou choisis un autre dossier.".into(),
        PermissionDenied => "Asterelle n’a pas le droit d’écrire dans le dossier de sauvegarde.".into(),
        ReadOnlyFilesystem => "Le dossier de sauvegarde est en lecture seule.".into(),
        NotFound | NotADirectory => "Le dossier de sauvegarde est introuvable (disque débranché ou dossier déplacé ?).".into(),
        ResourceBusy => "Un fichier de sauvegarde est verrouillé par une autre application. Nouvel essai au prochain passage.".into(),
        _ => io.to_string(),
    }
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Chiffre les notes d’un coffre.
pub fn seal(name: &str, notes: &[Entry], key: &BackupKey) -> Result<Vec<u8>> {
    for n in notes {
        validate_path(&n.path, true)?;
    }
    let content = Content { version: 1, on: now_iso(), name: name.to_owned(), notes: notes.to_vec() };
    let json = serde_json::to_vec(&content)?;
    if json.len() > MAX_BYTES {
        bail!("Le coffre contient trop de données pour cette sauvegarde.");
    }
    let mut zip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(5));
    zip.write_all(&json)?;
    let zipped = zip.finish()?;
    let nonce: [u8; 12] = random();
    let cipher = Aes256Gcm::new_from_slice(&key.key)?;
    let sealed = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: &zipped, aad: MAGIC })
        .map_err(|_| anyhow!("Chiffrement impossible."))?;
    let (payload, tag) = sealed.split_at(sealed.len() - 16);
    Ok([MAGIC, &key.salt, &nonce, tag, payload].concat())
}

/// Déchiffre et vérifie une sauvegarde.
pub fn read(bytes: &[u8], passphrase: &str) -> Result<Content> {
    if bytes.len() < MAGIC.len() + 45 || bytes.len() > MAX_BYTES || !bytes.starts_with(MAGIC) {
        bail!("Choisis une sauvegarde Asterelle chiffrée valide.");
    }
    let mut at = MAGIC.len();
    let mut take = |n: usize| {
        let part = &bytes[at..at + n];
        at += n;
        part
    };
    let salt: [u8; 16] = take(16).try_into()?;
    let nonce = take(12).to_vec();
    let tag = take(16).to_vec();
    let key = backup_key(passphrase, Some(salt))?;
    let wrong = || anyhow!("La phrase secrète est incorrecte ou la sauvegarde a été modifiée.");
    let cipher = Aes256Gcm::new_from_slice(&key.key)?;
    let msg = [&bytes[at..], &tag].concat();
    let zipped = cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &msg, aad: MAGIC }).map_err(|_| wrong())?;
    let mut json = Vec::new();
    flate2::read::GzDecoder::new(zipped.as_slice()).take(MAX_BYTES as u64 + 1).read_to_end(&mut json).map_err(|_| wrong())?;
    if json.len() > MAX_BYTES {
        return Err(wrong());
    }
    let content: Content = serde_json::from_slice(&json).map_err(|_| wrong())?;
    if content.version != 1 || content.notes.len() > 30_000 {
        bail!("Le contenu de la sauvegarde ne peut pas être restauré.");
    }
    let mut seen = std::collections::HashSet::new();
    for n in &content.notes {
        validate_path(&n.path, true)?;
        if !seen.insert(n.path.nfc().collect::<String>().to_lowercase()) || n.text.len() > crate::disk::MAX_NOTE {
            bail!("Une note de la sauvegarde est invalide.");
        }
    }
    Ok(content)
}

/// Restaure une sauvegarde dans un nouveau dossier `Asterelle-Restauration-…`,
/// jamais dans un coffre existant.
pub fn restore_folder(parent: &Path, bytes: &[u8], passphrase: &str) -> Result<(PathBuf, usize, String)> {
    let content = read(bytes, passphrase)?;
    let folder = tempfile::Builder::new().prefix("Asterelle-Restauration-").tempdir_in(parent)?.keep();
    let written = (|| -> Result<()> {
        for n in &content.notes {
            let target = n.path.split('/').fold(folder.clone(), |p, part| p.join(part));
            fs::create_dir_all(target.parent().unwrap())?;
            fs::OpenOptions::new().write(true).create_new(true).open(&target)?.write_all(n.text.as_bytes())?;
        }
        Ok(())
    })();
    if let Err(e) = written {
        let _ = fs::remove_dir_all(&folder);
        return Err(e);
    }
    Ok((folder, content.notes.len(), content.on))
}

/// Chemin réel, même si la fin n’existe pas encore : un lien ou un nom court de Windows
/// (`RUNNER~1`) désigne le même dossier.
fn real(path: &Path) -> PathBuf {
    let known = path.ancestors().find_map(|p| Some((p, dunce::canonicalize(p).ok()?)));
    known.map_or_else(|| path.to_owned(), |(p, real)| path.strip_prefix(p).map_or(real.clone(), |rest| real.join(rest)))
}

/// Refuse un dossier de sauvegarde situé dans le coffre.
pub fn destination(root: &Path, folder: &Path) -> Result<PathBuf> {
    let target = std::path::absolute(folder)?;
    if target.starts_with(root) || real(&target).starts_with(real(root)) {
        bail!("Choisis un dossier de sauvegarde hors du coffre.");
    }
    Ok(target)
}

/// Copies faites avec ce sel, de la plus récente à la plus ancienne.
pub fn own_backups(folder: &Path, salt: &[u8; 16]) -> Result<Vec<PathBuf>> {
    let mut own = Vec::new();
    for entry in fs::read_dir(folder)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("Sauvegarde-") && name.ends_with(".asterelle-backup")) || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let mut header = [0u8; 25];
        let ok = fs::File::open(entry.path()).and_then(|mut f| f.read_exact(&mut header)).is_ok();
        if ok && header.starts_with(MAGIC) && header[MAGIC.len()..] == salt[..] {
            own.push(entry.path());
        }
    }
    own.sort();
    own.reverse();
    Ok(own)
}

/// Réglage `backup` du profil, mêmes clés que la 0.8.3.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub root: PathBuf,
    pub folder: PathBuf,
    pub hours: f64,
    pub salt: String,
    /// Clé protégée par le système (DPAPI sous Windows), en base64.
    pub key: String,
    pub enabled: bool,
    pub last: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_file: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Failure {
    pub at: f64,
    pub message: String,
}

#[derive(Debug, PartialEq)]
pub struct Written {
    pub file: PathBuf,
    pub notes: usize,
    pub skipped: usize,
    pub removed: usize,
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

/// Une copie est-elle due ?
pub fn due(config: &Config, root: &Path, force: bool) -> Result<bool> {
    if !config.enabled || config.root != root {
        if force {
            bail!("Active d’abord la sauvegarde automatique pour ce coffre.");
        }
        return Ok(false);
    }
    Ok(force || now_ms() - config.last >= config.hours * 3_600_000.0)
}

/// Écrit une copie chiffrée, la relit, puis envoie à la corbeille les copies
/// au-delà de [`RETENTION`]. Met `config` à jour, échec compris.
pub fn write(config: &mut Config, snapshot: &Snapshot, key: &[u8], discard: impl Fn(&Path) -> Result<()>) -> Result<Written> {
    let result = (|| {
        use base64::Engine;
        let salt: [u8; 16] = base64::engine::general_purpose::STANDARD
            .decode(&config.salt)
            .ok()
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| anyhow!("La clé chiffrée de sauvegarde est invalide."))?;
        let key: [u8; 32] = key.try_into().map_err(|_| anyhow!("La clé chiffrée de sauvegarde est invalide."))?;
        let folder = destination(&snapshot.root, &config.folder)?;
        let (notes, skipped) = backup_notes(&snapshot.notes);
        let entries: Vec<Entry> = notes.iter().map(|n| Entry { path: n.path.clone(), text: n.text.clone() }).collect();
        let bytes = seal(&snapshot.name, &entries, &BackupKey { salt, key })?;
        let name: String = snapshot.name.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '-' }).take(45).collect();
        let name = if name.is_empty() { "Coffre".to_owned() } else { name };
        let stamp = now_iso().replace([':', '.'], "-");
        let target = folder.join(format!("Sauvegarde-{name}-{stamp}.asterelle-backup"));
        atomic_write(&target, &bytes, || Ok(()))?;
        if fs::read(&target)? != bytes {
            bail!("Impossible de relire la copie chiffrée.");
        }
        config.last = now_ms();
        config.last_file = Some(target.clone());
        config.skipped = skipped.iter().take(20).cloned().collect();
        config.failure = None;
        let mut removed = 0;
        if let Ok(own) = own_backups(&folder, &salt) {
            for file in own.iter().skip(RETENTION).filter(|f| **f != target) {
                if discard(file).is_ok() {
                    removed += 1;
                }
            }
        }
        Ok(Written { file: target, notes: notes.len(), skipped: skipped.len(), removed })
    })();
    if let Err(e) = &result {
        config.failure = Some(Failure { at: now_ms(), message: backup_problem(e).chars().take(300).collect() });
    }
    result
}

/// Active les sauvegardes d’un coffre, comme `backups:configure` de la 0.8.3.
/// `protect` reçoit la clé en base64 et rend le secret protégé par le système.
pub fn configure(root: &Path, folder: &Path, passphrase: &str, hours: u32, protect: impl FnOnce(&[u8]) -> Result<String>) -> Result<Config> {
    use base64::Engine;
    if ![1, 6, 24].contains(&hours) {
        bail!("Choisis une fréquence de sauvegarde.");
    }
    let folder = destination(root, folder)?;
    let BackupKey { salt, key } = backup_key(passphrase, None)?;
    let b64 = base64::engine::general_purpose::STANDARD;
    Ok(Config {
        root: root.to_path_buf(),
        folder,
        hours: hours as f64,
        salt: b64.encode(salt),
        key: protect(b64.encode(key).as_bytes())?,
        enabled: true,
        last: 0.0,
        ..Default::default()
    })
}

/// Lance une copie si elle est due (ou tout de suite avec `force`).
/// `unprotect` rend la clé en base64 protégée par `configure`.
pub fn run(
    config: &mut Config,
    snapshot: &Snapshot,
    force: bool,
    unprotect: impl FnOnce(&str) -> Result<Vec<u8>>,
    discard: impl Fn(&Path) -> Result<()>,
) -> Result<Option<Written>> {
    use base64::Engine;
    if !due(config, &snapshot.root, force)? {
        return Ok(None);
    }
    let key = unprotect(&config.key)
        .ok()
        .and_then(|k| base64::engine::general_purpose::STANDARD.decode(k).ok())
        .ok_or_else(|| anyhow!("La clé de sauvegarde est illisible sur cette session."));
    match key {
        Ok(key) => write(config, snapshot, &key, discard).map(Some),
        Err(e) => {
            config.failure = Some(Failure { at: now_ms(), message: e.to_string() });
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::DiskVault;

    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/sauvegarde-0.8.3.asterelle-backup");

    #[test]
    fn reads_a_backup_written_by_the_electron_app() {
        let content = read(FIXTURE, "phrase secrète de test").unwrap();
        assert_eq!(content.name, "Coffre test");
        assert_eq!(content.notes[0], Entry { path: "Études/Été.md".into(), text: "# Été\r\nAccents : é à ç 日本\n".into() });
        assert!(read(FIXTURE, "mauvaise phrase secrète").unwrap_err().to_string().contains("incorrecte"));
        let mut altered = FIXTURE.to_vec();
        *altered.last_mut().unwrap() ^= 1;
        assert!(read(&altered, "phrase secrète de test").is_err());
    }

    #[test]
    fn seal_then_read_round_trips_and_short_passphrases_are_refused() {
        assert!(backup_key("court", None).is_err());
        let key = backup_key("une phrase assez longue", None).unwrap();
        let notes = vec![Entry { path: "a.md".into(), text: "é".into() }];
        let bytes = seal("Mon coffre", &notes, &key).unwrap();
        assert!(bytes.starts_with(MAGIC));
        assert_eq!(&bytes[9..25], &key.salt);
        assert_eq!(read(&bytes, "une phrase assez longue").unwrap().notes, notes);
        assert!(seal("x", &[Entry { path: "CON.md".into(), text: String::new() }], &key).is_err());
    }

    /// Écrit une copie Rust pour vérifier que la 0.8.3 la relit
    /// (`ASTERELLE_EXPORT_BACKUP=fichier`, puis `readBackup` côté Node).
    #[test]
    fn exports_a_backup_for_the_electron_check() {
        if let Ok(target) = std::env::var("ASTERELLE_EXPORT_BACKUP") {
            let key = backup_key("phrase secrète de test", None).unwrap();
            let notes = vec![Entry { path: "Études/Rust.md".into(), text: "écrit par Rust\r\n".into() }];
            fs::write(target, seal("Coffre Rust", &notes, &key).unwrap()).unwrap();
        }
    }

    #[test]
    fn restore_writes_a_new_folder_and_never_touches_the_vault() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, count, _) = restore_folder(dir.path(), FIXTURE, "phrase secrète de test").unwrap();
        assert_eq!(count, 2);
        assert!(folder.file_name().unwrap().to_string_lossy().starts_with("Asterelle-Restauration-"));
        assert_eq!(fs::read_to_string(folder.join("Études").join("Été.md")).unwrap(), "# Été\r\nAccents : é à ç 日本\n");
    }

    #[test]
    fn scheduled_backup_skips_bad_paths_keeps_thirty_copies_and_records_failures() {
        use base64::Engine;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("coffre");
        let out = dir.path().join("copies");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(root.join("a.md"), "A").unwrap();
        let vault = DiskVault::open(&root, &dir.path().join("recup")).unwrap();
        let mut snap = vault.snapshot(None).unwrap().unwrap();
        snap.notes.push(DiskNote { path: "nul.md".into(), text: String::new(), rev: String::new(), created: 0.0, modified: 0.0 });
        let key = backup_key("une phrase assez longue", None).unwrap();
        let mut config = Config {
            root: vault.root().to_owned(),
            folder: out.clone(),
            hours: 6.0,
            salt: base64::engine::general_purpose::STANDARD.encode(key.salt),
            enabled: true,
            ..Default::default()
        };
        assert!(due(&config, vault.root(), false).unwrap());
        for i in 0..RETENTION + 2 {
            fs::write(out.join(format!("Sauvegarde-ancienne-{i:03}.asterelle-backup")), [MAGIC, &key.salt[..], &[0; 40]].concat()).unwrap();
        }
        let discarded = std::cell::RefCell::new(Vec::new());
        let written = write(&mut config, &snap, &key.key, |f| {
            discarded.borrow_mut().push(f.to_owned());
            Ok(())
        })
        .unwrap();
        assert_eq!((written.notes, written.skipped), (1, 1));
        assert_eq!(config.skipped, ["nul.md"]);
        assert_eq!(written.removed, 3, "32 anciennes + 1 nouvelle, 30 gardées");
        assert!(!due(&config, vault.root(), false).unwrap());
        assert_eq!(read(&fs::read(&written.file).unwrap(), "une phrase assez longue").unwrap().notes.len(), 1);
        config.folder = root.join("dedans");
        assert!(write(&mut config, &snap, &key.key, |_| Ok(())).is_err());
        assert!(config.failure.as_ref().unwrap().message.contains("hors du coffre"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_into_the_vault_is_refused_too() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Coffre");
        fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(&root, dir.path().join("raccourci")).unwrap();
        assert!(destination(&root, &dir.path().join("raccourci/copies")).is_err());
        assert_eq!(destination(&root, &dir.path().join("Copies")).unwrap(), dir.path().join("Copies"));
    }

    #[test]
    fn configure_then_run_writes_a_copy_node_can_read() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Coffre");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("Été.md"), "# Été\n").unwrap();
        let vault = DiskVault::open(&root, &dir.path().join("recup")).unwrap();
        let snapshot = vault.snapshot(None).unwrap().unwrap();
        fs::create_dir_all(dir.path().join("copies")).unwrap();
        let fake = |plain: &[u8]| Ok(format!("protégé:{}", String::from_utf8(plain.to_vec()).unwrap()));
        assert!(configure(&snapshot.root, &snapshot.root.join("copies"), "phrase secrète", 6, fake).unwrap_err().to_string().contains("hors du coffre"));
        assert!(configure(&snapshot.root, &dir.path().join("copies"), "phrase secrète", 5, fake).is_err());
        let mut config = configure(&snapshot.root, &dir.path().join("copies"), "phrase secrète", 6, fake).unwrap();
        assert!(config.key.starts_with("protégé:"), "seule la clé protégée est gardée");
        let unprotect = |v: &str| Ok(v.trim_start_matches("protégé:").as_bytes().to_vec());
        let written = run(&mut config, &snapshot, false, unprotect, |_| Ok(())).unwrap().expect("première copie due");
        assert_eq!(written.notes, 1);
        assert!(run(&mut config, &snapshot, false, unprotect, |_| Ok(())).unwrap().is_none(), "pas de nouvelle copie avant 6 h");
        let content = read(&fs::read(&written.file).unwrap(), "phrase secrète").unwrap();
        assert_eq!(content.notes[0].text, "# Été\n");
        let broken = run(&mut config, &snapshot, true, |_| anyhow::bail!("DPAPI"), |_| Ok(()));
        assert!(broken.is_err() && config.failure.is_some(), "l’échec est noté dans la configuration");
    }
}
