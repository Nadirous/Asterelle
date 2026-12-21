//! Lecture du catalogue et téléchargement : HTTPS seulement, vers les adresses de GitHub,
//! avec taille et empreinte contrôlées avant de garder le fichier.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use url::Url;

use crate::catalog::Release;

const HOSTS: [&str; 4] = ["api.github.com", "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
pub const OFFLINE: &str = "GitHub ne répond pas. Vérifie ta connexion, puis réessaie.";
pub const BUSY: &str = "GitHub limite les recherches pour le moment. Réessaie dans une heure.";
pub const REDIRECT: &str = "Redirection invalide.";
pub const TOO_BIG: &str = "Le catalogue de mises à jour est trop volumineux.";
pub const ALTERED: &str = "Le fichier reçu ne correspond pas à son empreinte SHA-256. Il a été effacé.";
pub const CUT: &str = "Le téléchargement s’est interrompu. Réessaie.";

pub struct Web {
    agent: ureq::Agent,
    /// Serveur local des tests : remplace GitHub.
    local: Option<Url>,
}

impl Default for Web {
    fn default() -> Self {
        Self::new()
    }
}

impl Web {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(30))
            .user_agent("Asterelle Launcher/2.0")
            .build();
        Self { agent, local: None }
    }

    /// Serveur de la machine, pour les tests.
    #[doc(hidden)]
    pub fn local(base: &str) -> Self {
        Self { local: Url::parse(base).ok(), ..Self::new() }
    }

    fn trusted(&self, url: &Url) -> bool {
        match &self.local {
            Some(l) => url.host_str() == Some("127.0.0.1") && url.port() == l.port(),
            None => url.scheme() == "https" && url.port().is_none() && url.username().is_empty() && url.host_str().is_some_and(|h| HOSTS.contains(&h)),
        }
    }

    /// Réponse, `None` si l’adresse n’existe pas.
    fn get(&self, address: &str) -> Result<Option<ureq::Response>, String> {
        let mut url = Url::parse(address).map_err(|_| REDIRECT)?;
        if let Some(l) = &self.local {
            let _ = url.set_scheme("http");
            let _ = url.set_host(l.host_str());
            let _ = url.set_port(l.port());
        }
        for _ in 0..6 {
            if !self.trusted(&url) {
                return Err(REDIRECT.into());
            }
            let reply = self.agent.get(url.as_str()).set("Accept", "application/vnd.github+json, application/octet-stream").set("Cache-Control", "no-cache").call();
            match reply {
                Ok(r) if (300..400).contains(&r.status()) => {
                    url = r.header("Location").and_then(|l| url.join(l).ok()).ok_or(REDIRECT)?;
                }
                Ok(r) => return Ok(Some(r)),
                Err(ureq::Error::Status(404, _)) => return Ok(None),
                Err(ureq::Error::Status(403 | 429, _)) => return Err(BUSY.into()),
                Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub a répondu avec l’erreur {code}. Réessaie plus tard.")),
                Err(ureq::Error::Transport(_)) => return Err(OFFLINE.into()),
            }
        }
        Err(REDIRECT.into())
    }

    /// Catalogue, 4 Mo au plus. `None` si rien n’est publié.
    pub fn catalogue(&self, address: &str) -> Result<Option<Vec<u8>>, String> {
        let Some(reply) = self.get(address)? else { return Ok(None) };
        let mut body = Vec::new();
        reply.into_reader().take(4_000_001).read_to_end(&mut body).map_err(|_| OFFLINE)?;
        if body.len() > 4_000_000 { Err(TOO_BIG.into()) } else { Ok(Some(body)) }
    }

    /// Écrit le fichier dans `to` ; un fichier incomplet ou altéré est effacé.
    pub fn download(&self, release: &Release, to: &Path, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
        let result = self.fetch(release, to, progress);
        if result.is_err() {
            let _ = std::fs::remove_file(to);
        }
        result
    }

    fn fetch(&self, release: &Release, to: &Path, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
        let reply = self.get(&release.url())?.ok_or("Cette version n’est plus en ligne. Vérifie les versions.")?;
        let mut from = reply.into_reader();
        let mut out = File::create(to).map_err(|e| crate::disk_error(&e))?;
        let mut hash = Sha256::new();
        let mut done = 0u64;
        let mut buffer = vec![0; 128 * 1024];
        loop {
            let n = from.read(&mut buffer).map_err(|_| CUT)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > release.size {
                return Err(ALTERED.into());
            }
            hash.update(&buffer[..n]);
            out.write_all(&buffer[..n]).map_err(|e| crate::disk_error(&e))?;
            progress(done);
        }
        out.sync_all().map_err(|e| crate::disk_error(&e))?;
        if done < release.size {
            return Err(CUT.into());
        }
        if hex(&hash.finalize()) == release.sha256 { Ok(()) } else { Err(ALTERED.into()) }
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_over_https_is_trusted() {
        let web = Web::new();
        let ok = |u: &str| web.trusted(&Url::parse(u).unwrap());
        assert!(ok("https://api.github.com/repos/x") && ok("https://release-assets.githubusercontent.com/f"));
        for bad in ["http://github.com/x", "https://github.com.exemple.fr/x", "https://github.com:8443/x", "https://moi@github.com/x", "https://exemple.fr/", "http://127.0.0.1:80/"] {
            assert!(!ok(bad), "{bad}");
        }
    }
}
