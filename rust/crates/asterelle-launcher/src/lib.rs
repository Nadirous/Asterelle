//! Lanceur d’Asterelle : installe, met à jour et ouvre l’aperçu Rust, à côté de la version stable.
//!
//! - [`catalog`] : versions publiées, un canal par version ;
//! - [`web`] : catalogue et téléchargement contrôlé (HTTPS, taille, SHA-256) ;
//! - [`place`] : versions côte à côte, bascule atomique, retour arrière ;
//! - [`system`] : raccourcis, entrée de désinstallation et version stable, sous Windows ;
//! - [`ui`] : la fenêtre.

pub mod catalog;
pub mod place;
pub mod system;
pub mod ui;
pub mod version;
pub mod web;

use std::path::Path;

use catalog::{Channel, Release};
use place::Place;
use version::Version;
use web::Web;

/// Message d’une erreur de disque.
pub(crate) fn disk_error(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::StorageFull => "Il manque de la place sur le disque.".into(),
        std::io::ErrorKind::PermissionDenied => "Windows refuse l’accès au dossier d’installation.".into(),
        _ => format!("Écriture impossible : {e}."),
    }
}

/// Dernière version d’un canal.
pub fn latest(web: &Web, channel: Channel) -> Result<Option<Release>, String> {
    match web.catalogue(&channel.catalogue())? {
        Some(body) => catalog::pick(channel, &body).map_err(str::to_owned),
        None => Ok(None),
    }
}

/// L’aperçu doit-il passer à cette version ? Jamais à une plus ancienne ni à une version écartée.
pub fn wants(place: &Place, release: &Release) -> bool {
    let skipped = place.state().ecartee.as_deref() == Some(release.version.to_string().as_str());
    !skipped && place.current().is_none_or(|v| v < release.version)
}

/// Télécharge, contrôle, déplie puis active une version de l’aperçu.
pub fn update(web: &Web, place: &Place, release: &Release, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
    let _lock = place.lock()?;
    std::fs::create_dir_all(place.downloads()).map_err(|e| disk_error(&e))?;
    let file = place.downloads().join(&release.file);
    web.download(release, &file, progress)?;
    place.unpack(&release.version, &file)?;
    place.activate(&release.version)?;
    place.prune();
    Ok(())
}

/// Ouvre la version active ; rend le message à montrer si la précédente a dû reprendre sa place.
pub fn start(place: &Place, profiles: Option<&Path>) -> Result<Option<String>, String> {
    let started = place.start(ui::TRIAL)?;
    let Some(bad) = started.abandonnee else { return Ok(None) };
    if let Some(profiles) = profiles {
        restore_profile(profiles, &bad, &started.version)?;
    }
    Ok(Some(ui::fell_back(&bad, &started.version)))
}

/// Retour d’une version finale à un aperçu : son profil est mis de côté, l’aperçu retrouve le sien.
/// La prochaine version finale repartira du profil de l’aperçu.
pub fn restore_profile(profiles: &Path, from: &Version, back: &Version) -> Result<(), String> {
    if from.rust.is_none() && back.rust.is_some() {
        asterelle_core::migration::undo(profiles).map_err(|e| format!("Le profil de la version {from} n’a pas pu être mis de côté : {e}."))?;
    }
    Ok(())
}

/// Installe une archive déjà téléchargée ; son nom donne la version.
pub fn install_file(place: &Place, archive: &Path) -> Result<Version, String> {
    let name = archive.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let version = name.strip_prefix("Asterelle-Rust-Apercu-").and_then(|n| n.strip_suffix("-x64.zip")).and_then(Version::parse);
    let version = version.ok_or("Choisis une archive Asterelle-Rust-Apercu-X.Y.Z-rust.N-x64.zip.")?;
    let _lock = place.lock()?;
    place.unpack(&version, archive)?;
    place.activate(&version)?;
    place.prune();
    Ok(version)
}
