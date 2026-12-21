//! Versions publiées, lues dans les releases GitHub. L’aperçu Rust vit dans des préversions :
//! le canal stable (`releases/latest`) ne les voit jamais.

use serde::Deserialize;

use crate::version::Version;

pub const REPO: &str = "Nadirous/Asterelle";
pub const NO_DIGEST: &str = "La dernière version n’a pas d’empreinte SHA-256.";
pub const UNREADABLE: &str = "Le catalogue de mises à jour est illisible.";
pub const BAD_FILE: &str = "Le catalogue de mises à jour annonce un fichier invalide.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    /// Asterelle 0.8.x, installée par son propre programme d’installation.
    Stable,
    /// Asterelle Rust Aperçu, dépliée par ce lanceur.
    Preview,
}

impl Channel {
    pub fn catalogue(self) -> String {
        match self {
            Self::Stable => format!("https://api.github.com/repos/{REPO}/releases/latest"),
            Self::Preview => format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
        }
    }

    pub fn file(self, v: &Version) -> String {
        match self {
            Self::Stable => format!("Asterelle-Setup-{v}-x64.exe"),
            Self::Preview => format!("Asterelle-Rust-Apercu-{v}-x64.zip"),
        }
    }

    /// Taille maximale acceptée.
    fn limit(self) -> u64 {
        match self {
            Self::Stable => 400_000_000,
            Self::Preview => 120_000_000,
        }
    }
}

/// Fichier à télécharger, déjà contrôlé.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub channel: Channel,
    pub version: Version,
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

impl Release {
    /// Adresse reconstruite : celle du catalogue n’est pas suivie.
    pub fn url(&self) -> String {
        format!("https://github.com/{REPO}/releases/download/v{}/{}", self.version, self.file)
    }
}

#[derive(Deserialize)]
struct Entry {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

/// Version la plus récente d’un canal, ou `None` si rien n’est publié.
pub fn pick(channel: Channel, body: &[u8]) -> Result<Option<Release>, &'static str> {
    let entries: Vec<Entry> = match channel {
        Channel::Stable => vec![serde_json::from_slice(body).map_err(|_| UNREADABLE)?],
        Channel::Preview => serde_json::from_slice(body).map_err(|_| UNREADABLE)?,
    };
    let preview = channel == Channel::Preview;
    let best = entries
        .into_iter()
        .filter(|e| !e.draft && e.prerelease == preview)
        .filter_map(|e| Some((Version::parse(e.tag_name.strip_prefix('v')?)?, e)))
        .filter(|(v, _)| v.rust.is_some() == preview)
        .max_by(|a, b| a.0.cmp(&b.0));
    let Some((version, entry)) = best else { return Ok(None) };
    let file = channel.file(&version);
    let Some(asset) = entry.assets.into_iter().find(|a| a.name == file) else { return Ok(None) };
    let sha256 = asset.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).ok_or(NO_DIGEST)?.to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) || asset.size == 0 || asset.size > channel.limit() {
        return Err(BAD_FILE);
    }
    Ok(Some(Release { channel, version, file, size: asset.size, sha256 }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(tag: &str, pre: bool, file: &str, digest: Option<&str>) -> serde_json::Value {
        json!({ "tag_name": tag, "draft": false, "prerelease": pre, "assets": [{ "name": "autre.txt", "size": 3, "digest": null }, { "name": file, "size": 1000, "digest": digest }] })
    }

    #[test]
    fn each_channel_only_sees_its_own_versions() {
        let d = format!("sha256:{}", "A1".repeat(32));
        let stable = entry("v0.8.3", false, "Asterelle-Setup-0.8.3-x64.exe", Some(&d));
        let list = json!([
            stable,
            entry("v0.9.0-rust.2", true, "Asterelle-Rust-Apercu-0.9.0-rust.2-x64.zip", Some(&d)),
            entry("v0.9.0-rust.10", true, "Asterelle-Rust-Apercu-0.9.0-rust.10-x64.zip", Some(&d)),
            entry("v0.9.0-rust.11", false, "Asterelle-Rust-Apercu-0.9.0-rust.11-x64.zip", Some(&d)),
            entry("v0.9.0-rc.1", true, "x", None),
        ]);
        let found = pick(Channel::Preview, list.to_string().as_bytes()).unwrap().unwrap();
        assert_eq!(found.version.to_string(), "0.9.0-rust.10");
        assert_eq!(found.sha256, "a1".repeat(32));
        assert_eq!(found.url(), "https://github.com/Nadirous/Asterelle/releases/download/v0.9.0-rust.10/Asterelle-Rust-Apercu-0.9.0-rust.10-x64.zip");
        let found = pick(Channel::Stable, stable.to_string().as_bytes()).unwrap().unwrap();
        assert_eq!((found.version.to_string().as_str(), found.file.as_str()), ("0.8.3", "Asterelle-Setup-0.8.3-x64.exe"));
        // Le canal stable refuse un aperçu, même annoncé comme dernière version.
        let odd = entry("v0.9.0-rust.1", false, "Asterelle-Setup-0.9.0-rust.1-x64.exe", Some(&d));
        assert_eq!(pick(Channel::Stable, odd.to_string().as_bytes()), Ok(None));
        assert_eq!(pick(Channel::Preview, b"[]"), Ok(None));
    }

    #[test]
    fn a_release_without_a_sound_digest_is_refused() {
        let file = "Asterelle-Setup-0.8.3-x64.exe";
        let one = |d: Option<&str>| pick(Channel::Stable, entry("v0.8.3", false, file, d).to_string().as_bytes());
        assert_eq!(one(None), Err(NO_DIGEST));
        assert_eq!(one(Some("md5:abc")), Err(NO_DIGEST));
        assert_eq!(one(Some("sha256:abc")), Err(BAD_FILE));
        assert_eq!(pick(Channel::Stable, b"<html>"), Err(UNREADABLE));
    }
}
