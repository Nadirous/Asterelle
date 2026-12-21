//! Ce que le lanceur demande à Windows : version stable installée, raccourcis du menu Démarrer,
//! entrée « Applications installées ». Tout reste dans la session de l’utilisateur.

use std::path::{Path, PathBuf};

use crate::place::Place;
use crate::version::Version;

/// Copie du lanceur gardée dans le dossier d’installation.
pub const SELF: &str = "Lanceur.exe";

/// Version stable trouvée sur la machine.
#[derive(Clone, Debug, PartialEq)]
pub struct StableApp {
    pub version: Version,
    pub exe: PathBuf,
}

pub trait System: Send + Sync {
    fn stable(&self) -> Option<StableApp>;
    /// Lance le programme d’installation officiel sans fenêtre et attend sa fin.
    fn install_stable(&self, setup: &Path) -> Result<(), String>;
    fn open(&self, exe: &Path) -> Result<(), String>;
    /// Copie le lanceur, crée les raccourcis et l’entrée de désinstallation.
    fn register(&self, place: &Place, version: &Version) -> Result<(), String>;
    fn unregister(&self, place: &Place);
    /// Efface le dossier du lanceur une fois celui-ci fermé.
    fn leave(&self, place: &Place);
}

/// Copie le lanceur à sa place ; l’ancien, peut-être ouvert, est mis de côté puis effacé plus tard.
pub fn settle_launcher(place: &Place, from: &Path) -> Result<PathBuf, String> {
    let target = place.root.join(SELF);
    let disk = |e: std::io::Error| crate::disk_error(&e);
    for e in std::fs::read_dir(&place.root).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("Lanceur.ancien-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let same = |a: &Path, b: &Path| a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    if same(from, &target) {
        return Ok(target);
    }
    std::fs::create_dir_all(&place.root).map_err(disk)?;
    let next = place.root.join(format!("Lanceur.nouveau-{}.exe", uuid::Uuid::new_v4().simple()));
    std::fs::copy(from, &next).map_err(disk)?;
    let aside = place.root.join(format!("Lanceur.ancien-{}.exe", uuid::Uuid::new_v4().simple()));
    let had = target.exists();
    if had && let Err(e) = std::fs::rename(&target, &aside) {
        let _ = std::fs::remove_file(&next);
        return Err(disk(e));
    }
    if let Err(e) = std::fs::rename(&next, &target) {
        if had {
            let _ = std::fs::rename(&aside, &target);
        }
        let _ = std::fs::remove_file(&next);
        return Err(disk(e));
    }
    let _ = std::fs::remove_file(&aside);
    Ok(target)
}

/// Le lanceur livré avec la version active, sinon celui qui tourne.
fn launcher_source(place: &Place, version: &Version) -> Option<PathBuf> {
    Some(place.folder(version).join(SELF)).filter(|p| p.is_file()).or_else(|| std::env::current_exe().ok())
}

pub struct Machine;

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};
    use windows_registry::CURRENT_USER;

    use super::{Machine, StableApp, System, launcher_source, settle_launcher};
    use crate::place::{FOLDER, Place};
    use crate::version::Version;

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200;
    const NO_WINDOW: u32 = 0x0800_0000;

    fn menu() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Start Menu\Programs"))
    }

    /// Raccourcis : l’application, puis le lanceur.
    fn links() -> Vec<(PathBuf, &'static str, &'static str)> {
        let Some(menu) = menu() else { return Vec::new() };
        vec![
            (menu.join("Asterelle Rust Aperçu.lnk"), "--ouvrir", "Ouvrir Asterelle Rust Aperçu"),
            (menu.join("Lanceur Asterelle.lnk"), "", "Installer et mettre à jour Asterelle"),
        ]
    }

    fn link(at: &Path, target: &Path, arguments: &str, about: &str) -> windows::core::Result<()> {
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let made = (|| {
                let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                shell.SetPath(&HSTRING::from(target))?;
                shell.SetArguments(&HSTRING::from(arguments))?;
                shell.SetDescription(&HSTRING::from(about))?;
                shell.SetIconLocation(&HSTRING::from(target), 0)?;
                if let Some(dir) = target.parent() {
                    shell.SetWorkingDirectory(&HSTRING::from(dir))?;
                }
                shell.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
            })();
            if started {
                CoUninitialize();
            }
            made
        }
    }

    impl System for Machine {
        fn stable(&self) -> Option<StableApp> {
            let key = CURRENT_USER.open(format!(r"{UNINSTALL}\Asterelle")).ok()?;
            let version = Version::parse(&key.get_string("DisplayVersion").ok()?)?;
            let exe = PathBuf::from(key.get_string("InstallLocation").ok()?).join("Asterelle.exe");
            exe.is_file().then_some(StableApp { version, exe })
        }

        fn install_stable(&self, setup: &Path) -> Result<(), String> {
            let status = Command::new(setup).arg("/S").creation_flags(NO_WINDOW).status().map_err(|e| crate::disk_error(&e))?;
            if status.success() { Ok(()) } else { Err("L’installation a échoué. L’ancienne version reste en place.".into()) }
        }

        fn open(&self, exe: &Path) -> Result<(), String> {
            let mut command = Command::new(exe);
            if let Some(dir) = exe.parent() {
                command.current_dir(dir);
            }
            command.creation_flags(DETACHED).spawn().map(drop).map_err(|e| crate::disk_error(&e))
        }

        fn register(&self, place: &Place, version: &Version) -> Result<(), String> {
            let from = launcher_source(place, version).ok_or("Lanceur introuvable.")?;
            let target = settle_launcher(place, &from)?;
            for (at, arguments, about) in links() {
                link(&at, &target, arguments, about).map_err(|e| format!("Raccourci non créé : {}.", e.message()))?;
            }
            let write = || -> windows_registry::Result<()> {
                let key = CURRENT_USER.create(format!(r"{UNINSTALL}\{FOLDER}"))?;
                let quoted = format!("\"{}\"", target.display());
                key.set_string("DisplayName", FOLDER)?;
                key.set_string("DisplayVersion", version.to_string())?;
                key.set_string("DisplayIcon", target.display().to_string())?;
                key.set_string("Publisher", "Asterelle")?;
                key.set_string("InstallLocation", place.root.display().to_string())?;
                key.set_string("UninstallString", format!("{quoted} --desinstaller"))?;
                key.set_string("QuietUninstallString", format!("{quoted} --desinstaller --silencieux"))?;
                key.set_u32("NoModify", 1)?;
                key.set_u32("NoRepair", 1)
            };
            write().map_err(|e| format!("Entrée « Applications installées » non créée : {}.", e.message()))
        }

        fn unregister(&self, _: &Place) {
            for (at, ..) in links() {
                let _ = std::fs::remove_file(at);
            }
            let _ = CURRENT_USER.remove_tree(format!(r"{UNINSTALL}\{FOLDER}"));
        }

        fn leave(&self, place: &Place) {
            // Le lanceur ne peut pas s’effacer lui-même : une commande le fait après sa fermeture.
            if place.root.file_name().is_some_and(|n| n == FOLDER) {
                let _ = Command::new("cmd")
                    .raw_arg(r#"/d /c "ping -n 4 127.0.0.1 >nul & rmdir /s /q "%ASTERELLE_DOSSIER%"""#)
                    .env("ASTERELLE_DOSSIER", &place.root)
                    .current_dir(std::env::temp_dir())
                    .creation_flags(NO_WINDOW)
                    .spawn();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    /// Hors Windows, seul l’aperçu déplié dans son dossier existe.
    impl System for Machine {
        fn stable(&self) -> Option<StableApp> {
            None
        }
        fn install_stable(&self, _: &Path) -> Result<(), String> {
            Err("La version stable s’installe seulement sous Windows.".into())
        }
        fn open(&self, exe: &Path) -> Result<(), String> {
            std::process::Command::new(exe).spawn().map(drop).map_err(|e| crate::disk_error(&e))
        }
        fn register(&self, place: &Place, version: &Version) -> Result<(), String> {
            launcher_source(place, version).ok_or("Lanceur introuvable.").map(drop).map_err(str::to_owned)
        }
        fn unregister(&self, _: &Place) {}
        fn leave(&self, _: &Place) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_replaces_itself_and_leaves_one_copy() {
        let dir = tempfile::tempdir().unwrap();
        let place = Place::new(dir.path().join("Aperçu"));
        let (one, two) = (dir.path().join("un.exe"), dir.path().join("deux.exe"));
        std::fs::write(&one, "un").unwrap();
        std::fs::write(&two, "deux").unwrap();
        let at = settle_launcher(&place, &one).unwrap();
        assert_eq!(settle_launcher(&place, &two).unwrap(), at);
        assert_eq!(settle_launcher(&place, &at).unwrap(), at);
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "deux");
        assert_eq!(std::fs::read_dir(&place.root).unwrap().count(), 1);
    }
}
