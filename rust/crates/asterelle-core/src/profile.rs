//! Profil : réglages, secrets protégés par le système, reprise après arrêt brutal.
//!
//! La version Rust garde son propre profil (« Asterelle Rust Aperçu ») tant que
//! la parité n’est pas atteinte. Elle lit le profil de la 0.8.3 sans jamais
//! l’écrire, pour reprendre le dernier coffre, les sauvegardes et les clés.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow, bail};
use serde_json::{Map, Value};

use crate::disk::atomic_write;

/// Nom du dossier de profil de l’aperçu Rust.
pub const PREVIEW: &str = "Asterelle Rust Aperçu";
/// Nom du dossier de profil de la version finale, séparé des deux autres.
pub const FINAL: &str = "Asterelle Rust";
/// Nom du dossier de profil de la version Electron.
pub const STABLE: &str = "Asterelle";

/// Profil d’une version : `X.Y.Z-rust.N` est un aperçu, `X.Y.Z` la version finale.
pub fn folder_for(version: &str) -> &'static str {
    if version.contains("-rust.") { PREVIEW } else { FINAL }
}

/// Dossier des profils : `%APPDATA%` sous Windows, `~/.config` sous Linux.
pub fn base_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ASTERELLE_PROFILS") {
        return Some(dir.into());
    }
    #[cfg(windows)]
    return std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// Problème rencontré à la lecture de `settings.json`.
#[derive(Debug, PartialEq)]
pub struct Problem {
    pub reason: &'static str,
    /// Copie intacte du fichier illisible, vide si la copie a échoué.
    pub copy: PathBuf,
    /// Les écritures restent bloquées pour ne pas écraser l’original.
    pub locked: bool,
}

/// Lit `settings.json` sans jamais perdre son contenu : un fichier corrompu est
/// d’abord copié à côté (`settings.corrompu-<date>.json`).
pub fn load_settings(file: &Path, folder: &Path) -> (Map<String, Value>, Option<Problem>) {
    let raw = match fs::read(file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Map::new(), None),
        Err(_) => return (Map::new(), Some(preserve(file, folder, "lecture"))),
    };
    let text = std::str::from_utf8(&raw).ok().map(|t| t.trim_start_matches('\u{feff}'));
    match text.and_then(|t| serde_json::from_str::<Value>(t).ok()) {
        Some(Value::Object(map)) => (map, None),
        _ => (Map::new(), Some(preserve(file, folder, "contenu"))),
    }
}

fn preserve(file: &Path, folder: &Path, reason: &'static str) -> Problem {
    let stamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true).replace([':', '.'], "-");
    let copy = folder.join(format!("settings.corrompu-{stamp}.json"));
    let copied = fs::metadata(file).is_ok_and(|m| m.is_file())
        && fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&copy)
            .and_then(|mut out| io::copy(&mut fs::File::open(file)?, &mut out))
            .is_ok();
    if copied { Problem { reason, copy, locked: false } } else { Problem { reason, copy: PathBuf::new(), locked: true } }
}

/// Réglages d’un profil. Les clés inconnues sont gardées telles quelles.
pub struct Settings {
    pub file: PathBuf,
    pub values: Map<String, Value>,
    pub problem: Option<Problem>,
}

impl Settings {
    pub fn load(profile: &Path) -> Self {
        let file = profile.join("settings.json");
        let (values, problem) = load_settings(&file, profile);
        Self { file, values, problem }
    }

    /// Enregistre les réglages, sauf si un fichier illisible n’a pas pu être copié.
    pub fn persist(&self) -> Result<()> {
        if self.problem.as_ref().is_some_and(|p| p.locked) {
            bail!("Les réglages ne sont pas enregistrés : l’ancien fichier est illisible et n’a pas pu être copié.");
        }
        fs::create_dir_all(self.file.parent().unwrap())?;
        atomic_write(&self.file, serde_json::to_string_pretty(&self.values)?.as_bytes(), || Ok(()))
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.values.get("root")?.as_str().filter(|s| !s.is_empty()).map(PathBuf::from)
    }

    pub fn set_root(&mut self, root: Option<&Path>) {
        let value = root.map_or(Value::Null, |r| Value::String(r.to_string_lossy().into_owned()));
        self.values.insert("root".into(), value);
    }

    pub fn shortcut(&self) -> String {
        self.values.get("shortcut").and_then(Value::as_str).unwrap_or("CommandOrControl+Alt+N").to_owned()
    }

    /// Installation de Claude Code choisie à la main (`claudeExecutable` de la 0.8.3).
    pub fn claude_executable(&self) -> Option<PathBuf> {
        self.values.get("claudeExecutable")?.as_str().filter(|s| !s.is_empty()).map(PathBuf::from)
    }

    pub fn set_claude_executable(&mut self, file: Option<&Path>) {
        let value = file.map_or(Value::Null, |f| Value::String(f.to_string_lossy().into_owned()));
        self.values.insert("claudeExecutable".into(), value);
    }

    pub fn backup(&self) -> Option<crate::backup::Config> {
        serde_json::from_value(self.values.get("backup")?.clone()).ok()
    }

    pub fn set_backup(&mut self, config: &crate::backup::Config) {
        self.values.insert("backup".into(), serde_json::to_value(config).unwrap_or(Value::Null));
    }

    /// Secret protégé (base64) d’un fournisseur, s’il existe.
    pub fn token(&self, id: &str) -> Option<&str> {
        self.values.get("tokens")?.get(id)?.as_str()
    }

    pub fn set_token(&mut self, id: &str, protected: Option<String>) {
        let tokens = self.values.entry("tokens").or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(map) = tokens {
            match protected {
                Some(p) => map.insert(id.to_owned(), Value::String(p)),
                None => map.remove(id),
            };
        }
    }
}

/// Reprend du profil de la 0.8.3 ce qui n’y est pas déjà : dernier coffre,
/// raccourci, sauvegardes, clés. Les secrets sont rechiffrés par `reprotect`
/// (la 0.8.3 les protège avec la clé de Chromium, l’aperçu avec DPAPI).
/// Le profil d’origine n’est jamais modifié.
pub fn import_stable(stable: &Settings, preview: &mut Settings, reprotect: impl Fn(&str) -> Option<String>) -> Vec<&'static str> {
    let mut taken = Vec::new();
    for (key, label) in [("root", "coffre"), ("shortcut", "raccourci"), ("claudeExecutable", "Claude Code")] {
        if !preview.values.contains_key(key)
            && let Some(v) = stable.values.get(key).filter(|v| !v.is_null())
        {
            preview.values.insert(key.into(), v.clone());
            taken.push(label);
        }
    }
    if !preview.values.contains_key("backup")
        && let Some(mut config) = stable.backup()
        && let Some(key) = reprotect(&config.key)
    {
        config.key = key;
        preview.set_backup(&config);
        taken.push("sauvegardes");
    }
    // Liaison Google Agenda (`calendarOAuth`), chiffrée par `safeStorage` dans la 0.8.3.
    if !preview.values.contains_key("calendarOAuth")
        && let Some(p) = stable.values.get("calendarOAuth").and_then(Value::as_str).and_then(&reprotect)
    {
        preview.values.insert("calendarOAuth".into(), Value::String(p));
        taken.push("Google Agenda");
    }
    if let Some(Value::Object(tokens)) = stable.values.get("tokens") {
        let mut any = false;
        for (id, value) in tokens {
            if preview.token(id).is_none()
                && let Some(p) = value.as_str().and_then(&reprotect)
            {
                preview.set_token(id, Some(p));
                any = true;
            }
        }
        if any {
            taken.push("clés");
        }
    }
    taken
}

/// Marque de session : présente au démarrage, elle signale un arrêt brutal.
pub struct RunMarker {
    file: PathBuf,
    pub prior: bool,
}

impl RunMarker {
    pub fn start(profile: &Path) -> Result<Self> {
        let file = profile.join("session-active.json");
        let prior = file.exists();
        fs::create_dir_all(profile)?;
        let body = serde_json::json!({ "id": uuid::Uuid::new_v4().to_string(), "started": chrono::Utc::now().to_rfc3339() });
        atomic_write(&file, body.to_string().as_bytes(), || Ok(()))?;
        Ok(Self { file, prior })
    }

    pub fn done(&self) {
        let _ = fs::remove_file(&self.file);
    }
}

/// Déchiffre une valeur `safeStorage` d’Electron sous Windows : préfixe `v10`,
/// nonce de 12 octets, puis AES-256-GCM avec la clé de `Local State`.
pub fn chromium_decrypt(key: &[u8], value: &[u8]) -> Result<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit};
    let rest = value.strip_prefix(b"v10").ok_or_else(|| anyhow!("Format de secret inconnu."))?;
    if rest.len() < 12 + 16 {
        bail!("Secret tronqué.");
    }
    let (nonce, sealed) = rest.split_at(12);
    aes_gcm::Aes256Gcm::new_from_slice(key)?
        .decrypt(aes_gcm::Nonce::from_slice(nonce), sealed)
        .map_err(|_| anyhow!("Secret illisible sur cette session."))
}

/// Chiffrement inverse de [`chromium_decrypt`], pour les tests.
pub fn chromium_encrypt(key: &[u8], plain: &[u8], nonce: [u8; 12]) -> Result<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit};
    let sealed = aes_gcm::Aes256Gcm::new_from_slice(key)?
        .encrypt(aes_gcm::Nonce::from_slice(&nonce), plain)
        .map_err(|_| anyhow!("Chiffrement impossible."))?;
    Ok([b"v10".as_slice(), &nonce, &sealed].concat())
}

/// Protection par le système des secrets de l’aperçu.
pub mod secret {
    use anyhow::Result;
    use base64::Engine;

    const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

    /// Le système sait-il protéger un secret pour cette session ?
    pub fn available() -> bool {
        cfg!(windows)
    }

    /// Protège un secret (DPAPI, portée utilisateur) et le rend en base64.
    pub fn protect(plain: &[u8]) -> Result<String> {
        Ok(B64.encode(imp::protect(plain)?))
    }

    pub fn unprotect(value: &str) -> Result<Vec<u8>> {
        imp::unprotect(&B64.decode(value)?)
    }

    /// Clé `safeStorage` de la 0.8.3, lue dans `Local State` du profil stable.
    pub fn chromium_key(stable: &std::path::Path) -> Result<Vec<u8>> {
        let state: serde_json::Value = serde_json::from_slice(&std::fs::read(stable.join("Local State"))?)?;
        let encoded = state["os_crypt"]["encrypted_key"].as_str().ok_or_else(|| anyhow::anyhow!("Clé absente."))?;
        let raw = B64.decode(encoded)?;
        let raw = raw.strip_prefix(b"DPAPI").ok_or_else(|| anyhow::anyhow!("Clé de format inconnu."))?;
        imp::unprotect(raw)
    }

    /// Reprend un secret de la 0.8.3 et le protège pour l’aperçu.
    pub fn reprotect_from_stable(chromium: &[u8], value: &str) -> Option<String> {
        let plain = super::chromium_decrypt(chromium, &B64.decode(value).ok()?).ok()?;
        protect(&plain).ok()
    }

    #[cfg(windows)]
    mod imp {
        use anyhow::{Result, anyhow};
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

        fn run(input: &[u8], protect: bool) -> Result<Vec<u8>> {
            let blob = CRYPT_INTEGER_BLOB { cbData: input.len() as u32, pbData: input.as_ptr() as *mut u8 };
            let mut out = CRYPT_INTEGER_BLOB::default();
            unsafe {
                if protect {
                    CryptProtectData(&blob, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
                } else {
                    CryptUnprotectData(&blob, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
                }
                .map_err(|e| anyhow!("Protection Windows indisponible : {e}"))?;
                let data = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
                let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
                Ok(data)
            }
        }

        pub fn protect(plain: &[u8]) -> Result<Vec<u8>> {
            run(plain, true)
        }

        pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
            run(data, false)
        }
    }

    #[cfg(not(windows))]
    mod imp {
        use anyhow::{Result, bail};

        pub fn protect(_: &[u8]) -> Result<Vec<u8>> {
            bail!("Aucun coffre de secrets système sur cette plateforme : la clé n’est pas enregistrée.")
        }

        pub fn unprotect(_: &[u8]) -> Result<Vec<u8>> {
            bail!("Aucun coffre de secrets système sur cette plateforme.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_settings_are_empty_without_warning() {
        let dir = tempfile::tempdir().unwrap();
        let (values, problem) = load_settings(&dir.path().join("settings.json"), dir.path());
        assert!(values.is_empty() && problem.is_none());
    }

    #[test]
    fn valid_settings_with_bom_load_as_is() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("settings.json"), "\u{feff}{\"root\":\"C:\\\\Notes\",\"shortcut\":\"CommandOrControl+Alt+N\"}").unwrap();
        let settings = Settings::load(dir.path());
        assert!(settings.problem.is_none());
        assert_eq!(settings.root(), Some(PathBuf::from("C:\\Notes")));
    }

    #[test]
    fn corrupt_settings_are_copied_byte_for_byte_before_starting_empty() {
        for content in ["{\"root\":\"C:\\\\Notes\",\"tokens\":{\"openai\":\"AAA", "null", "[]", ""] {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("settings.json");
            fs::write(&file, content).unwrap();
            let settings = Settings::load(dir.path());
            assert!(settings.values.is_empty());
            let problem = settings.problem.as_ref().unwrap();
            assert!(!problem.locked);
            assert_eq!(problem.reason, "contenu");
            assert_eq!(fs::read_to_string(&problem.copy).unwrap(), content, "copie identique");
            assert!(problem.copy.file_name().unwrap().to_string_lossy().starts_with("settings.corrompu-"));
            settings.persist().unwrap();
        }
    }

    #[test]
    fn unreadable_settings_without_copy_lock_writes() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("settings.json")).unwrap();
        let settings = Settings::load(dir.path());
        let problem = settings.problem.as_ref().unwrap();
        assert!(problem.locked && problem.copy.as_os_str().is_empty());
        assert!(settings.persist().is_err(), "aucune écriture tant que l’original n’est pas copié");
        assert!(!fs::read_dir(dir.path()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("corrompu")));
    }

    #[test]
    fn importing_the_stable_profile_copies_missing_values_and_never_writes_it() {
        let dir = tempfile::tempdir().unwrap();
        let stable_dir = dir.path().join("Asterelle");
        fs::create_dir(&stable_dir).unwrap();
        let original = r#"{"root":"D:\\Coffre","tokens":{"openai":"QUJD"},"backup":{"root":"D:\\Coffre","folder":"E:\\Copies","hours":6,"salt":"c2Vs","key":"Y2xl","enabled":true,"last":0},"calendarOAuth":"R09P","inconnu":1}"#;
        fs::write(stable_dir.join("settings.json"), original).unwrap();
        let stable = Settings::load(&stable_dir);
        let mut preview = Settings::load(&dir.path().join("Aperçu"));
        let taken = import_stable(&stable, &mut preview, |v| Some(format!("re:{v}")));
        assert_eq!(taken, ["coffre", "sauvegardes", "Google Agenda", "clés"]);
        assert_eq!(preview.values["calendarOAuth"], "re:R09P");
        assert_eq!(preview.root(), Some(PathBuf::from("D:\\Coffre")));
        assert_eq!(preview.token("openai"), Some("re:QUJD"));
        assert_eq!(preview.backup().unwrap().key, "re:Y2xl");
        assert!(!preview.values.contains_key("inconnu"));
        assert_eq!(fs::read_to_string(stable_dir.join("settings.json")).unwrap(), original);
        assert!(import_stable(&stable, &mut preview, |v| Some(v.to_owned())).is_empty(), "rien n’est repris deux fois");
    }

    #[test]
    fn chromium_secrets_round_trip_and_wrong_keys_fail() {
        let key = [7u8; 32];
        let value = chromium_encrypt(&key, b"sk-test", [1; 12]).unwrap();
        assert!(value.starts_with(b"v10"));
        assert_eq!(chromium_decrypt(&key, &value).unwrap(), b"sk-test");
        assert!(chromium_decrypt(&[8u8; 32], &value).is_err());
        assert!(chromium_decrypt(&key, b"v11abc").is_err());
    }

    #[test]
    fn run_marker_reports_a_previous_crash() {
        let dir = tempfile::tempdir().unwrap();
        let first = RunMarker::start(dir.path()).unwrap();
        assert!(!first.prior);
        let crashed = RunMarker::start(dir.path()).unwrap();
        assert!(crashed.prior, "la session précédente n’a pas été fermée");
        crashed.done();
        assert!(!RunMarker::start(dir.path()).unwrap().prior);
    }
}
