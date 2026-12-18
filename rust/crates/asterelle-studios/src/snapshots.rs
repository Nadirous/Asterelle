//! Points de retour d’un projet de jeu (`project-snapshots.mjs` de la 0.8.2) : copies par
//! empreinte SHA-256 dans le profil, index `versions.json`, comparaison avec les fichiers actuels
//! ou une autre version, vérification des copies, archive portable et restauration choisie,
//! précédée d’un point « Avant de restaurer » et annulée si une écriture échoue.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use asterelle_core::disk::{atomic_write, validate_path};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

const MAX_BYTES: u64 = 140_000_000;
const MAX_FILE: u64 = 60_000_000;
const MAX_FILES: usize = 450;
const MAX_VERSIONS: usize = 70;
const TEXT_LIMIT: u64 = 180_000;

/// Extensions suivies : médias des ressources, code, données et versions jouables.
const PROJECT_EXT: [&str; 31] = [
    "png", "jpg", "jpeg", "webp", "gif", "svg", "glb", "gltf", "fbx", "obj", "blend", "wav", "mp3", "ogg", "flac", "m4a", "aac", "lua", "luau", "json", "md",
    "txt", "toml", "csv", "rbxl", "rbxlx", "html", "webm", "rbxm", "rbxmx", "mp4",
];
const TEXT_EXT: [&str; 10] = ["lua", "luau", "json", "md", "txt", "toml", "csv", "rbxlx", "rbxmx", "html"];

/// Types de version (`gT`).
pub const KINDS: [(&str, &str); 3] = [("test", "Version de test"), ("published", "Version publiée"), ("recovery", "Point avant restauration")];
/// États d’un fichier comparé (`_T`).
pub const STATES: [(&str, &str); 4] =
    [("new", "Ajouté depuis la version"), ("missing", "Absent de la référence"), ("same", "Identique"), ("changed", "Modifié")];

/// Empreinte et taille d’un fichier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    pub hash: String,
    pub size: u64,
}

/// Version enregistrée.
#[derive(Clone, Debug)]
pub struct Version {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Millisecondes depuis 1970.
    pub at: i64,
    pub files: BTreeMap<String, Meta>,
}

impl Version {
    pub fn count(&self) -> usize {
        self.files.len()
    }
    pub fn size(&self) -> u64 {
        self.files.values().map(|m| m.size).sum()
    }
}

/// Ligne de comparaison : `new`, `missing`, `same` ou `changed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub file: String,
    pub state: &'static str,
    pub before: Option<Meta>,
    pub after: Option<Meta>,
}

/// Projet suivi : racine du coffre et dossier du projet (`Projets/Jeux/Nom`).
pub struct Scope<'a> {
    pub root: &'a Path,
    pub folder: &'a str,
}

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn ext(file: &str) -> String {
    Path::new(file).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

fn supported(file: &str) -> bool {
    PROJECT_EXT.contains(&ext(file).as_str())
}

fn label(name: &str) -> String {
    name.trim().encode_utf16().take(100).collect::<Vec<u16>>().pipe(|u| String::from_utf16_lossy(&u))
}

trait Pipe: Sized {
    fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
        f(self)
    }
}
impl<T> Pipe for T {}

/// Ordre `localeCompare(…, 'fr')` simplifié : sans casse ni accents, puis octets.
fn collate(a: &str, b: &str) -> std::cmp::Ordering {
    use unicode_normalization::UnicodeNormalization;
    let fold = |s: &str| s.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase();
    fold(a).cmp(&fold(b)).then_with(|| a.cmp(b))
}

impl Scope<'_> {
    /// `trustedRelative` : fichier du projet, d’un type suivi, au chemin sûr.
    fn trusted(&self, file: &str) -> Result<String> {
        if !file.starts_with(&format!("{}/", self.folder)) || !supported(file) {
            bail!("Choisis un fichier du projet à restaurer.");
        }
        Ok(validate_path(file, false)?.to_owned())
    }

    fn local(&self, file: &str) -> PathBuf {
        file.split('/').fold(self.root.to_path_buf(), |p, part| p.join(part))
    }
}

/// Dépôt des versions dans le profil (`Versions de projets`).
pub struct Snapshots {
    pub profile: PathBuf,
}

impl Snapshots {
    pub fn new(profile: impl Into<PathBuf>) -> Self {
        Self { profile: profile.into() }
    }

    fn directory(&self, scope: &Scope) -> PathBuf {
        let key = serde_json::to_string(&[scope.root.to_string_lossy().as_ref(), scope.folder]).unwrap_or_default();
        self.profile.join(digest(key.as_bytes()))
    }
    fn blobs(&self, scope: &Scope) -> PathBuf {
        self.directory(scope).join("fichiers")
    }
    fn index(&self, scope: &Scope) -> PathBuf {
        self.directory(scope).join("versions.json")
    }

    /// Versions enregistrées, la plus récente d’abord.
    pub fn versions(&self, scope: &Scope) -> Result<Vec<Version>> {
        let raw = match fs::read(self.index(scope)) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        parse_index(&raw, scope).ok_or_else(|| anyhow::anyhow!("L’index des versions de ce projet est illisible."))
    }

    /// `scan` : fichiers suivis du dossier, copiés dans le dépôt si `write`.
    pub fn scan(&self, scope: &Scope, write: bool) -> Result<BTreeMap<String, Meta>> {
        let mut pending = vec![scope.local(scope.folder)];
        let mut files = BTreeMap::new();
        let (mut size, mut count, mut dirs) = (0u64, 0usize, 1usize);
        let mut i = 0;
        while i < pending.len() {
            let folder = pending[i].clone();
            i += 1;
            if !fs::symlink_metadata(&folder)?.is_dir() {
                bail!("Un dossier du projet a changé pendant la lecture.");
            }
            for entry in fs::read_dir(&folder)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let kind = entry.file_type()?;
                if name.starts_with('.') || kind.is_symlink() {
                    continue;
                }
                let full = entry.path();
                if kind.is_dir() {
                    if dirs >= 1250 {
                        bail!("Le projet contient plus de 1 250 dossiers.");
                    }
                    dirs += 1;
                    pending.push(full);
                    continue;
                }
                let Ok(rel) = full.strip_prefix(scope.root) else { continue };
                let short = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
                if !kind.is_file() || !supported(&short) {
                    continue;
                }
                let short = scope.trusted(&short)?;
                let stat = fs::symlink_metadata(&full)?;
                count += 1;
                if stat.len() > MAX_FILE || size + stat.len() > MAX_BYTES || count > MAX_FILES {
                    bail!("La version dépasse 450 fichiers, 60 Mo par fichier ou 140 Mo au total.");
                }
                let data = fs::read(&full)?;
                if data.len() as u64 != stat.len() {
                    bail!("Un fichier a changé pendant la lecture. Réessaie.");
                }
                let hash = digest(&data);
                size += data.len() as u64;
                if write {
                    let blob = self.blobs(scope).join(&hash);
                    let fine = fs::symlink_metadata(&blob).is_ok_and(|m| m.is_file() && m.len() == data.len() as u64)
                        && fs::read(&blob).is_ok_and(|b| digest(&b) == hash);
                    if !fine {
                        if fs::symlink_metadata(&blob).is_ok_and(|m| !m.is_file()) {
                            bail!("Un fichier de sauvegarde est indisponible.");
                        }
                        atomic_write(&blob, &data, || Ok(()))?;
                    }
                }
                files.insert(short, Meta { hash, size: data.len() as u64 });
            }
        }
        Ok(files)
    }

    fn create_version(&self, scope: &Scope, name: &str, kind: &str) -> Result<Version> {
        let versions = self.versions(scope)?;
        if versions.len() >= MAX_VERSIONS {
            bail!("Le projet a atteint 70 points de retour.");
        }
        fs::create_dir_all(self.blobs(scope))?;
        let files = self.scan(scope, true)?;
        let record =
            Version { id: uuid::Uuid::new_v4().to_string(), name: name.to_owned(), kind: kind.to_owned(), at: chrono::Utc::now().timestamp_millis(), files };
        let mut all = vec![record.clone()];
        all.extend(versions);
        atomic_write(&self.index(scope), serde_json::to_string(&Value::Array(all.iter().map(to_json).collect()))?.as_bytes(), || Ok(()))?;
        Ok(record)
    }

    /// « Enregistrer un point de retour » (version de test ou publiée).
    pub fn create(&self, scope: &Scope, name: &str, kind: &str) -> Result<Vec<Version>> {
        let title = label(name);
        if title.is_empty() || !["test", "published"].contains(&kind) {
            bail!("Nomme la version de test ou la version publiée.");
        }
        self.create_version(scope, &title, kind)?;
        self.versions(scope)
    }

    fn find(&self, scope: &Scope, id: &str) -> Result<Version> {
        self.versions(scope)?.into_iter().find(|v| v.id == id).ok_or_else(|| anyhow::anyhow!("Version introuvable pour ce projet."))
    }

    /// Copie vérifiée d’un fichier enregistré.
    pub fn blob(&self, scope: &Scope, meta: &Meta) -> Result<Vec<u8>> {
        if !is_hash(&meta.hash) {
            bail!("Empreinte invalide.");
        }
        let file = self.blobs(scope).join(&meta.hash);
        let stat =
            fs::symlink_metadata(&file).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { anyhow::anyhow!("Copie absente.") } else { e.into() })?;
        if !stat.is_file() || stat.len() != meta.size {
            bail!("La taille de la copie a changé.");
        }
        let data = fs::read(&file)?;
        if digest(&data) != meta.hash {
            bail!("L’empreinte de la copie ne correspond plus.");
        }
        Ok(data)
    }

    /// Compare une version aux fichiers actuels (`current`) ou à une autre version.
    pub fn compare(&self, scope: &Scope, id: &str, reference: &str) -> Result<Vec<Row>> {
        let before = self.find(scope, id)?.files;
        let after = if reference == "current" { self.scan(scope, false)? } else { self.find(scope, reference)?.files };
        Ok(diff(&before, &after))
    }

    /// Textes à comparer (`None` pour un fichier binaire ou de plus de 180 000 octets).
    pub fn text_diff(&self, scope: &Scope, id: &str, file: &str, reference: &str) -> Result<Option<(String, String)>> {
        let name = scope.trusted(file)?;
        if !TEXT_EXT.contains(&ext(&name).as_str()) {
            return Ok(None);
        }
        let before = self.find(scope, id)?.files.get(&name).cloned();
        let current = reference == "current";
        let after = if current { None } else { self.find(scope, reference)?.files.get(&name).cloned() };
        if before.as_ref().is_some_and(|m| m.size > TEXT_LIMIT) || after.as_ref().is_some_and(|m| m.size > TEXT_LIMIT) {
            return Ok(None);
        }
        let path = scope.local(&name);
        if current && fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > TEXT_LIMIT {
            return Ok(None);
        }
        let left = before.map(|m| self.blob(scope, &m)).transpose()?.unwrap_or_default();
        let right = match after {
            Some(m) => self.blob(scope, &m)?,
            None if current => fs::read(&path).unwrap_or_default(),
            None => Vec::new(),
        };
        Ok(Some((String::from_utf8_lossy(&left).into_owned(), String::from_utf8_lossy(&right).into_owned())))
    }

    /// « Vérifier les copies » : nombre de fichiers et problèmes trouvés.
    pub fn verify(&self, scope: &Scope, id: &str) -> Result<(usize, Vec<(String, String)>)> {
        let version = self.find(scope, id)?;
        let problems = version.files.iter().filter_map(|(file, meta)| self.blob(scope, meta).err().map(|e| (file.clone(), e.to_string()))).collect();
        Ok((version.files.len(), problems))
    }

    /// « Exporter le projet en ZIP » : `Manifeste Asterelle.json` et `Projet/…`.
    pub fn portable(&self, scope: &Scope, id: &str) -> Result<Vec<u8>> {
        let version = self.find(scope, id)?;
        let project = scope.folder.rsplit('/').next().unwrap_or(scope.folder);
        let cut = scope.folder.len() + 1;
        let date = chrono::DateTime::from_timestamp_millis(version.at).unwrap_or_default().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
        let manifest = json!({
            "format": "asterelle-projet",
            "version": 1,
            "project": project,
            "point": {"name": version.name, "date": date, "kind": version.kind},
            "files": version.files.iter().map(|(p, m)| json!({"hash": m.hash, "size": m.size, "path": &p[cut..]})).collect::<Vec<_>>(),
        });
        let mut files = Vec::new();
        for (path, meta) in &version.files {
            files.push((format!("Projet/{}", &path[cut..]), self.blob(scope, meta)?));
        }
        files.push(("Manifeste Asterelle.json".to_owned(), serde_json::to_string_pretty(&manifest)?.into_bytes()));
        asterelle_core::zip::stored(&files)
    }

    /// Restaure les fichiers choisis (`file`, empreinte actuelle vue à la comparaison).
    pub fn restore(&self, scope: &Scope, id: &str, selection: &[(String, Option<String>)]) -> Result<(usize, String)> {
        if selection.is_empty() || selection.len() > MAX_FILES {
            bail!("Sélectionne les fichiers à restaurer.");
        }
        let version = self.find(scope, id)?;
        let live = self.scan(scope, false)?;
        let mut staged = Vec::new();
        let mut seen = HashSet::new();
        for (file, current) in selection {
            let path = scope.trusted(file)?;
            if !seen.insert(path.clone()) {
                continue;
            }
            let meta = version.files.get(&path);
            let hash = live.get(&path).map(|m| m.hash.clone());
            if meta.is_none() || hash != *current || hash.as_deref() == meta.map(|m| m.hash.as_str()) {
                bail!("Le projet a changé depuis la comparaison. Actualise les différences.");
            }
            let meta = meta.cloned().expect("copie");
            let data = self.blob(scope, &meta)?;
            staged.push((path, hash, meta, data));
        }
        let recovery = self.create_version(scope, &format!("Avant de restaurer {}", version.name), "recovery")?;
        let mut written: Vec<&(String, Option<String>, Meta, Vec<u8>)> = Vec::new();
        let mut failure = None;
        for item in &staged {
            let (path, hash, _, data) = item;
            let local = scope.local(path);
            if let Some(parent) = local.parent()
                && let Err(e) = fs::create_dir_all(parent)
            {
                failure = Some(e.into());
                break;
            }
            let expected = hash.clone();
            let check = || -> Result<()> {
                let now = fs::read(&local).ok().map(|b| digest(&b));
                if now != expected {
                    bail!("Un fichier a changé pendant la restauration.");
                }
                Ok(())
            };
            match atomic_write(&local, data, check) {
                Ok(()) => written.push(item),
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        if let Some(error) = failure {
            let mut problems = Vec::new();
            for (path, hash, meta, _) in written.into_iter().rev() {
                let local = scope.local(path);
                let undone = (|| -> Result<()> {
                    let now = fs::read(&local)?;
                    if digest(&now) != meta.hash {
                        bail!("modifié");
                    }
                    match hash {
                        Some(_) => atomic_write(&local, &self.blob(scope, &recovery.files[path])?, || Ok(()))?,
                        None => fs::remove_file(&local)?,
                    }
                    Ok(())
                })();
                if undone.is_err() {
                    problems.push(path.clone());
                }
            }
            if !problems.is_empty() {
                bail!("Restauration interrompue. Le point de retour « {} » contient tes fichiers précédents.", recovery.name);
            }
            bail!("Restauration interrompue. Les changements effectués ont été annulés. {error}");
        }
        Ok((staged.len(), recovery.id))
    }
}

fn to_json(v: &Version) -> Value {
    let files: Map<String, Value> = v.files.iter().map(|(k, m)| (k.clone(), json!({"hash": m.hash, "size": m.size}))).collect();
    json!({"id": v.id, "name": v.name, "kind": v.kind, "at": v.at, "files": files})
}

fn parse_index(raw: &[u8], scope: &Scope) -> Option<Vec<Version>> {
    let list: Vec<Value> = serde_json::from_slice::<Value>(raw).ok()?.as_array()?.clone();
    if list.len() > MAX_VERSIONS {
        return None;
    }
    let mut known = HashSet::new();
    let mut out = Vec::new();
    for v in list {
        let id = v["id"].as_str()?;
        let shaped = id.len() == 36 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f' | b'-'));
        let name = label(v["name"].as_str()?);
        let at = v["at"].as_f64().filter(|n| n.is_finite())?;
        let kind = v["kind"].as_str().filter(|k| KINDS.iter().any(|(x, _)| x == k))?;
        let files = v["files"].as_object()?;
        if !shaped || !known.insert(id.to_owned()) || name.is_empty() || files.len() > MAX_FILES {
            return None;
        }
        let mut map = BTreeMap::new();
        for (path, meta) in files {
            scope.trusted(path).ok()?;
            let hash = meta["hash"].as_str().filter(|h| is_hash(h))?;
            let size = meta["size"].as_u64().filter(|s| *s <= MAX_FILE)?;
            map.insert(path.clone(), Meta { hash: hash.to_owned(), size });
        }
        out.push(Version { id: id.to_owned(), name: v["name"].as_str()?.to_owned(), kind: kind.to_owned(), at: at as i64, files: map });
    }
    Some(out)
}

/// `diff` : fichiers des deux côtés, triés.
pub fn diff(before: &BTreeMap<String, Meta>, after: &BTreeMap<String, Meta>) -> Vec<Row> {
    let mut paths: Vec<&String> = before.keys().chain(after.keys()).collect::<HashSet<_>>().into_iter().collect();
    paths.sort_by(|a, b| collate(a, b));
    paths
        .into_iter()
        .map(|file| {
            let (b, a) = (before.get(file).cloned(), after.get(file).cloned());
            let state = match (&b, &a) {
                (None, _) => "new",
                (_, None) => "missing",
                (Some(x), Some(y)) if x.hash == y.hash => "same",
                _ => "changed",
            };
            Row { file: file.clone(), state, before: b, after: a }
        })
        .collect()
}

/// Résultat de « Vérifier un transfert » : projet, fichiers vérifiés et fichiers `changed` ou `missing`.
pub type Transfer = (String, usize, Vec<(String, &'static str)>);

/// « Vérifier un transfert » : dossier décompressé avec `Manifeste Asterelle.json` et `Projet/`.
pub fn verify_transfer(folder: &Path) -> Result<Transfer> {
    let manifest = folder.join("Manifeste Asterelle.json");
    if fs::symlink_metadata(&manifest)?.len() > 500_000 {
        bail!("Le manifeste de transfert est trop volumineux.");
    }
    let data: Value = serde_json::from_slice(&fs::read(&manifest)?)?;
    let files = data["files"].as_array().filter(|f| data["format"] == "asterelle-projet" && data["version"] == 1 && f.len() <= MAX_FILES);
    let Some(files) = files else { bail!("Ce dossier ne contient pas un manifeste de projet Asterelle compatible.") };
    let mut seen = HashSet::new();
    let mut problems = Vec::new();
    for entry in files {
        let path = validate_path(entry["path"].as_str().unwrap_or(""), false)?.to_owned();
        let hash = entry["hash"].as_str().unwrap_or("");
        let size = entry["size"].as_u64().filter(|s| *s <= MAX_FILE);
        if !seen.insert(path.clone()) || !is_hash(hash) || size.is_none() {
            bail!("Un fichier du manifeste est illisible.");
        }
        let local = path.split('/').fold(folder.join("Projet"), |p, part| p.join(part));
        match fs::read(&local) {
            Ok(bytes) => {
                if Some(bytes.len() as u64) != size || digest(&bytes) != hash {
                    problems.push((path, "changed"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => problems.push((path, "missing")),
            Err(e) => return Err(e.into()),
        }
    }
    Ok((label(data["project"].as_str().unwrap_or("")), seen.len(), problems))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, tempfile::TempDir) {
        let vault = tempfile::tempdir().unwrap();
        let folder = vault.path().join("Projets/Jeux/Phare");
        fs::create_dir_all(folder.join("scripts")).unwrap();
        fs::write(folder.join("Phare.md"), "# Phare\n").unwrap();
        fs::write(folder.join("scripts/saut.lua"), "local h = 7\n").unwrap();
        fs::write(folder.join("titre.png"), [1, 2, 3]).unwrap();
        fs::write(folder.join("notes.bin"), [9]).unwrap();
        (vault, tempfile::tempdir().unwrap())
    }

    #[test]
    fn a_version_keeps_copies_and_compares_with_current_files() {
        let (vault, profile) = setup();
        let scope = Scope { root: vault.path(), folder: "Projets/Jeux/Phare" };
        let snaps = Snapshots::new(profile.path());
        assert!(snaps.create(&scope, "  ", "test").is_err());
        let list = snaps.create(&scope, "Démo du jeudi", "test").unwrap();
        assert_eq!((list.len(), list[0].count(), list[0].kind.as_str()), (1, 3, "test"));
        let folder = vault.path().join("Projets/Jeux/Phare");
        fs::write(folder.join("scripts/saut.lua"), "local h = 9\n").unwrap();
        fs::remove_file(folder.join("titre.png")).unwrap();
        fs::write(folder.join("fin.md"), "# Fin\n").unwrap();
        let rows = snaps.compare(&scope, &list[0].id, "current").unwrap();
        let states: Vec<(&str, &str)> = rows.iter().map(|r| (r.file.rsplit('/').next().unwrap(), r.state)).collect();
        assert_eq!(states, vec![("fin.md", "new"), ("Phare.md", "same"), ("saut.lua", "changed"), ("titre.png", "missing")]);
        let (left, right) = snaps.text_diff(&scope, &list[0].id, "Projets/Jeux/Phare/scripts/saut.lua", "current").unwrap().unwrap();
        assert_eq!((left.as_str(), right.as_str()), ("local h = 7\n", "local h = 9\n"));
        assert_eq!(snaps.text_diff(&scope, &list[0].id, "Projets/Jeux/Phare/titre.png", "current").unwrap(), None);
        assert_eq!(snaps.verify(&scope, &list[0].id).unwrap(), (3, vec![]));
    }

    #[test]
    fn restoring_creates_a_recovery_point_and_refuses_stale_choices() {
        let (vault, profile) = setup();
        let scope = Scope { root: vault.path(), folder: "Projets/Jeux/Phare" };
        let snaps = Snapshots::new(profile.path());
        let id = snaps.create(&scope, "v1", "published").unwrap()[0].id.clone();
        let lua = vault.path().join("Projets/Jeux/Phare/scripts/saut.lua");
        fs::write(&lua, "local h = 9\n").unwrap();
        let png = vault.path().join("Projets/Jeux/Phare/titre.png");
        fs::remove_file(&png).unwrap();
        let rows = snaps.compare(&scope, &id, "current").unwrap();
        let pick: Vec<(String, Option<String>)> =
            rows.iter().filter(|r| r.state != "same").map(|r| (r.file.clone(), r.after.as_ref().map(|m| m.hash.clone()))).collect();
        // Le fichier change encore après la comparaison : refus.
        fs::write(&lua, "local h = 10\n").unwrap();
        assert_eq!(snaps.restore(&scope, &id, &pick).unwrap_err().to_string(), "Le projet a changé depuis la comparaison. Actualise les différences.");
        let rows = snaps.compare(&scope, &id, "current").unwrap();
        let pick: Vec<(String, Option<String>)> =
            rows.iter().filter(|r| r.state != "same").map(|r| (r.file.clone(), r.after.as_ref().map(|m| m.hash.clone()))).collect();
        let (n, recovery) = snaps.restore(&scope, &id, &pick).unwrap();
        assert_eq!(n, 2);
        assert_eq!(fs::read_to_string(&lua).unwrap(), "local h = 7\n");
        assert_eq!(fs::read(&png).unwrap(), vec![1, 2, 3]);
        let versions = snaps.versions(&scope).unwrap();
        assert_eq!((versions[0].id.as_str(), versions[0].name.as_str(), versions[0].kind.as_str()), (recovery.as_str(), "Avant de restaurer v1", "recovery"));
        assert!(versions[0].files.values().any(|m| m.hash == digest(b"local h = 10\n")), "le point garde la version remplacée");
    }

    #[test]
    fn tampered_copies_and_transfers_are_reported() {
        let (vault, profile) = setup();
        let scope = Scope { root: vault.path(), folder: "Projets/Jeux/Phare" };
        let snaps = Snapshots::new(profile.path());
        let id = snaps.create(&scope, "v1", "test").unwrap()[0].id.clone();
        let zip = snaps.portable(&scope, &id).unwrap();
        let out = tempfile::tempdir().unwrap();
        let archive = out.path().join("Projet Asterelle.zip");
        fs::write(&archive, &zip).unwrap();
        if std::process::Command::new("unzip").arg("-q").arg(&archive).arg("-d").arg(out.path().join("x")).status().is_ok_and(|s| s.success()) {
            let (project, checked, problems) = verify_transfer(&out.path().join("x")).unwrap();
            assert_eq!((project.as_str(), checked, problems.len()), ("Phare", 3, 0));
            fs::write(out.path().join("x/Projet/scripts/saut.lua"), "autre").unwrap();
            fs::remove_file(out.path().join("x/Projet/titre.png")).unwrap();
            let (_, _, problems) = verify_transfer(&out.path().join("x")).unwrap();
            assert_eq!(problems, vec![("scripts/saut.lua".to_owned(), "changed"), ("titre.png".to_owned(), "missing")]);
        }
        let blob = snaps.blobs(&scope).join(digest(b"# Phare\n"));
        fs::write(&blob, "# Autre\n").unwrap();
        let (checked, problems) = snaps.verify(&scope, &id).unwrap();
        assert_eq!((checked, problems), (3, vec![("Projets/Jeux/Phare/Phare.md".to_owned(), "L’empreinte de la copie ne correspond plus.".to_owned())]));
        fs::write(snaps.index(&scope), "[{\"id\":\"x\"}]").unwrap();
        assert_eq!(snaps.versions(&scope).unwrap_err().to_string(), "L’index des versions de ce projet est illisible.");
    }
}
