//! Données de l’application hors des notes : agenda, brouillons, préférences,
//! travaux récents… La 0.8.3 les gardait dans le `localStorage` d’Electron
//! (clés `asterelle:…`). L’aperçu Rust les garde dans `etat.json`, avec les
//! mêmes clés et les mêmes valeurs JSON, et les reprend au premier lancement.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

use crate::disk::atomic_write;

const NAMESPACE: &str = "asterelle:";

fn decode(raw: &[u8]) -> Option<String> {
    match raw.split_first()? {
        // Latin-1 : un octet par caractère.
        (1, rest) => Some(rest.iter().map(|&b| b as char).collect()),
        // UTF-16 petit-boutiste.
        (0, rest) if rest.len().is_multiple_of(2) => {
            let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            String::from_utf16(&units).ok()
        }
        _ => None,
    }
}

/// Lit le `localStorage` d’un profil Electron (`Local Storage/leveldb`) sans
/// l’écrire : la base est copiée dans un dossier temporaire avant d’être ouverte.
/// Renvoie les clés `asterelle:…` de l’origine `file://`, sans le préfixe.
pub fn read_local_storage(leveldb: &Path) -> Result<BTreeMap<String, String>> {
    let copy = tempfile::tempdir()?;
    for entry in fs::read_dir(leveldb).context("stockage local introuvable")?.flatten() {
        let name = entry.file_name();
        if name != "LOCK" && entry.file_type().is_ok_and(|t| t.is_file()) {
            fs::copy(entry.path(), copy.path().join(&name))?;
        }
    }
    let options = rusty_leveldb::Options { create_if_missing: false, ..Default::default() };
    let mut db = rusty_leveldb::DB::open(copy.path(), options).map_err(|e| anyhow::anyhow!("stockage local illisible : {e}"))?;
    let mut iter = db.new_iter().map_err(|e| anyhow::anyhow!("{e}"))?;
    let mut out = BTreeMap::new();
    let prefix = b"_file://\0";
    let (mut key, mut value) = (Vec::new(), Vec::new());
    while rusty_leveldb::LdbIterator::advance(&mut iter) {
        if !rusty_leveldb::LdbIterator::current(&iter, &mut key, &mut value) {
            continue;
        }
        let Some(name) = key.strip_prefix(prefix).and_then(decode) else { continue };
        let Some(name) = name.strip_prefix(NAMESPACE) else { continue };
        if let Some(value) = decode(&value) {
            out.insert(name.to_owned(), value);
        }
    }
    Ok(out)
}

/// Magasin clé → valeur JSON, écrit de façon atomique.
pub struct Kv {
    /// `None` : magasin en mémoire (démonstration sans profil, tests).
    file: Option<PathBuf>,
    values: BTreeMap<String, Value>,
}

impl Kv {
    pub fn open(profile: &Path) -> Self {
        let file = profile.join("etat.json");
        let values = fs::read(&file).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
        Self { file: Some(file), values }
    }

    pub fn memory() -> Self {
        Self { file: None, values: BTreeMap::new() }
    }

    pub fn read<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        serde_json::from_value(self.values.get(key)?.clone()).ok()
    }

    pub fn raw(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn write(&mut self, key: &str, value: impl serde::Serialize) -> Result<()> {
        self.values.insert(key.to_owned(), serde_json::to_value(value)?);
        self.persist()
    }

    pub fn remove(&mut self, key: &str) -> Result<()> {
        if self.values.remove(key).is_some() {
            self.persist()?;
        }
        Ok(())
    }

    fn persist(&self) -> Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        fs::create_dir_all(file.parent().unwrap())?;
        atomic_write(file, &serde_json::to_vec(&self.values)?, || Ok(()))
    }

    /// Reprend les clés de la 0.8.3 absentes ici. Les valeurs illisibles sont ignorées.
    pub fn import(&mut self, stable: &BTreeMap<String, String>) -> Result<usize> {
        let mut taken = 0;
        for (key, text) in stable {
            if !self.values.contains_key(key)
                && let Ok(value) = serde_json::from_str::<Value>(text)
            {
                self.values.insert(key.clone(), value);
                taken += 1;
            }
        }
        if taken > 0 {
            self.persist()?;
        }
        Ok(taken)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/localstorage-electron")
    }

    #[test]
    fn reads_the_local_storage_written_by_electron_without_touching_it() {
        let before: Vec<_> = fs::read_dir(fixture()).unwrap().map(|e| e.unwrap().file_name()).collect();
        let values = read_local_storage(&fixture()).unwrap();
        assert_eq!(values.len(), 3, "{values:?}");
        assert_eq!(values["theme"], "\"Aurora\"");
        assert!(values["events:C:\\Notes"].contains("Révision optique"));
        assert!(values["drafts:C:\\Notes"].contains("brouillon é 日本 ✓"), "UTF-16 décodé");
        assert!(!values.contains_key("autre:cle"));
        let after: Vec<_> = fs::read_dir(fixture()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(before, after, "le profil d’origine n’est pas modifié");
    }

    #[test]
    fn kv_imports_once_and_keeps_local_values() {
        let dir = tempfile::tempdir().unwrap();
        let mut kv = Kv::open(dir.path());
        kv.write("theme", "Mono").unwrap();
        let taken = kv.import(&read_local_storage(&fixture()).unwrap()).unwrap();
        assert_eq!(taken, 2);
        assert_eq!(kv.read::<String>("theme").as_deref(), Some("Mono"), "la valeur locale gagne");
        let again = Kv::open(dir.path());
        let events: Vec<Value> = again.read("events:C:\\Notes").unwrap();
        assert_eq!(events[0]["time"], "14:00");
    }
}
