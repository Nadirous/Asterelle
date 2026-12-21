//! Vie d’une installation, contre un serveur de la machine : mise à jour, fichier altéré,
//! coupure, archive piégée, retour arrière, version qui ne démarre pas, désinstallation.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use asterelle_launcher::catalog::{Channel, Release};
use asterelle_launcher::place::{BAD_ARCHIVE, EXE, LOCKED, NOTHING_BEFORE, Place};
use asterelle_launcher::system::{StableApp, System};
use asterelle_launcher::ui::{Host, Launcher, Screen};
use asterelle_launcher::version::Version;
use asterelle_launcher::web::{ALTERED, CUT, REDIRECT, Web};
use asterelle_launcher::{install_file, latest, restore_profile, update, wants};
use gpui::TestAppContext;
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

/// Réponse servie : code, en-têtes supplémentaires, corps, longueur annoncée.
type Reply = (u16, String, Vec<u8>, usize);

#[derive(Clone)]
struct Server {
    base: String,
    replies: Arc<Mutex<HashMap<String, Reply>>>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let replies: Arc<Mutex<HashMap<String, Reply>>> = Arc::default();
        let known = replies.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
                let path = lines.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().to_owned();
                let _ = lines.find(String::is_empty);
                let (code, headers, body, length) = known.lock().unwrap().get(&path).cloned().unwrap_or((404, String::new(), Vec::new(), 0));
                let _ = write!(stream, "HTTP/1.1 {code} X\r\nContent-Length: {length}\r\nConnection: close\r\n{headers}\r\n");
                let _ = stream.write_all(&body);
            }
        });
        Self { base, replies }
    }

    fn web(&self) -> Web {
        Web::local(&self.base)
    }

    fn serve(&self, path: &str, body: &[u8]) {
        self.replies.lock().unwrap().insert(path.into(), (200, String::new(), body.to_vec(), body.len()));
    }

    /// Publie des préversions : numéro et archive.
    fn publish(&self, versions: &[(&str, &[u8])]) {
        let mut entries = Vec::new();
        for (v, body) in versions {
            let file = format!("Asterelle-Rust-Apercu-{v}-x64.zip");
            self.serve(&format!("/Nadirous/Asterelle/releases/download/v{v}/{file}"), body);
            entries.push(serde_json::json!({
                "tag_name": format!("v{v}"), "prerelease": true, "draft": false,
                "assets": [{ "name": file, "size": body.len(), "digest": format!("sha256:{}", sha(body)) }]
            }));
        }
        self.serve("/repos/Nadirous/Asterelle/releases?per_page=30", &serde_json::to_vec(&entries).unwrap());
    }
}

fn sha(body: &[u8]) -> String {
    Sha256::digest(body).iter().map(|b| format!("{b:02x}")).collect()
}

fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn app(script: &str) -> Vec<u8> {
    archive(&[(EXE, script), ("Licences/LISEZMOI.txt", "Licences")])
}

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn setup() -> (tempfile::TempDir, Place, Server) {
    let dir = tempfile::tempdir().unwrap();
    let place = Place::new(dir.path().join("Asterelle Rust Aperçu"));
    (dir, place, Server::start())
}

/// Cherche puis installe la dernière version.
fn get(server: &Server, place: &Place) -> Result<Release, String> {
    let release = latest(&server.web(), Channel::Preview)?.ok_or("rien")?;
    update(&server.web(), place, &release, &mut |_| {})?;
    Ok(release)
}

const ONE: &str = "0.9.0-rust.1";
const TWO: &str = "0.9.0-rust.2";
const THREE: &str = "0.9.0-rust.3";

#[test]
fn an_update_replaces_the_version_and_keeps_the_last_one() {
    let (_dir, place, server) = setup();
    assert_eq!(latest(&server.web(), Channel::Preview).unwrap(), None);
    server.publish(&[(ONE, &app("un"))]);
    get(&server, &place).unwrap();
    assert_eq!(std::fs::read_to_string(place.folder(&v(ONE)).join("Licences/LISEZMOI.txt")).unwrap(), "Licences");
    for (number, body) in [(TWO, "deux"), (THREE, "trois")] {
        server.publish(&[(ONE, &app("un")), (number, &app(body))]);
        let mut seen = 0;
        let release = latest(&server.web(), Channel::Preview).unwrap().unwrap();
        assert!(wants(&place, &release));
        update(&server.web(), &place, &release, &mut |n| seen = n).unwrap();
        assert_eq!(seen, release.size);
        assert!(!wants(&place, &release));
    }
    assert_eq!((place.current(), place.previous()), (Some(v(THREE)), Some(v(TWO))));
    // La plus ancienne et le téléchargement sont partis.
    assert_eq!(place.installed(), [v(TWO), v(THREE)]);
    assert!(!place.downloads().exists());
}

#[test]
fn a_bad_download_never_touches_the_installed_version() {
    let (_dir, place, server) = setup();
    server.publish(&[(ONE, &app("un"))]);
    get(&server, &place).unwrap();
    let good = app("deux");
    let path = format!("/Nadirous/Asterelle/releases/download/v{TWO}/Asterelle-Rust-Apercu-{TWO}-x64.zip");
    let mut altered = good.clone();
    altered[40] ^= 1;
    let half = good[..good.len() / 2].to_vec();
    let away = "Location: http://exemple.fr/fichier.zip\r\n".to_owned();
    for (reply, expected) in [
        ((200, String::new(), altered.clone(), altered.len()), ALTERED),
        ((200, String::new(), half.clone(), good.len()), CUT),
        ((200, String::new(), half.clone(), half.len()), CUT),
        ((302, away, Vec::new(), 0), REDIRECT),
    ] {
        server.publish(&[(TWO, &good)]);
        server.replies.lock().unwrap().insert(path.clone(), reply);
        assert_eq!(get(&server, &place).unwrap_err(), expected);
        assert_eq!((place.current(), place.installed()), (Some(v(ONE)), vec![v(ONE)]));
        assert_eq!(std::fs::read_dir(place.downloads()).unwrap().count(), 0);
    }
    // La même version passe dès que le fichier est bon.
    server.publish(&[(TWO, &good)]);
    get(&server, &place).unwrap();
    assert_eq!(place.current(), Some(v(TWO)));
}

#[test]
fn an_unsafe_or_incomplete_archive_is_refused() {
    let (dir, place, server) = setup();
    for (body, why) in [
        (archive(&[(EXE, "un"), ("../evade.txt", "x")]), "chemin qui sort"),
        (archive(&[(EXE, "un"), ("/tmp/evade.txt", "x"), ("C:/../../evade.txt", "x")]), "chemin absolu"),
        (archive(&[("LISEZMOI.txt", "sans application")]), "sans exécutable"),
        (b"pas une archive".to_vec(), "pas un zip"),
    ] {
        server.publish(&[(ONE, &body)]);
        assert_eq!(get(&server, &place).unwrap_err(), BAD_ARCHIVE, "{why}");
        assert_eq!(std::fs::read_dir(place.versions()).unwrap().count(), 0, "{why}");
    }
    assert!(!dir.path().join("evade.txt").exists() && !place.root.join("evade.txt").exists());
}

#[test]
fn an_offline_archive_installs_by_name() {
    let (dir, place, _server) = setup();
    let file = dir.path().join(format!("Asterelle-Rust-Apercu-{ONE}-x64.zip"));
    std::fs::write(&file, app("un")).unwrap();
    assert_eq!(install_file(&place, &file).unwrap(), v(ONE));
    let other = dir.path().join("autre.zip");
    std::fs::copy(&file, &other).unwrap();
    assert!(install_file(&place, &other).unwrap_err().contains("Asterelle-Rust-Apercu"));
    // Une seule installation à la fois.
    let lock = place.lock().unwrap();
    assert_eq!(install_file(&place, &file).unwrap_err(), LOCKED);
    drop(lock);
    install_file(&place, &file).unwrap();
}

#[test]
fn a_rollback_is_not_undone_by_the_next_check() {
    let (_dir, place, server) = setup();
    server.publish(&[(ONE, &app("un"))]);
    get(&server, &place).unwrap();
    assert_eq!(place.rollback().unwrap_err(), NOTHING_BEFORE);
    server.publish(&[(TWO, &app("deux"))]);
    let two = get(&server, &place).unwrap();
    assert_eq!(place.rollback().unwrap(), v(ONE));
    assert_eq!((place.current(), place.previous()), (Some(v(ONE)), None));
    assert!(!wants(&place, &two));
    // La suivante est proposée, et l’installation à la main de la version écartée reste possible.
    server.publish(&[(THREE, &app("trois"))]);
    assert!(wants(&place, &latest(&server.web(), Channel::Preview).unwrap().unwrap()));
    update(&server.web(), &place, &two, &mut |_| {}).unwrap();
    assert_eq!(place.state().ecartee, None);
}

#[test]
fn an_interrupted_install_or_a_lost_state_still_opens_a_complete_version() {
    let (_dir, place, server) = setup();
    server.publish(&[(ONE, &app("un"))]);
    get(&server, &place).unwrap();
    // Coupure pendant la copie : dossier sans marque de fin.
    std::fs::create_dir_all(place.folder(&v(TWO))).unwrap();
    std::fs::write(place.folder(&v(TWO)).join(EXE), "à moitié").unwrap();
    std::fs::write(place.root.join("lanceur.json"), "{ cassé").unwrap();
    assert_eq!(place.current(), Some(v(ONE)));
    server.publish(&[(TWO, &app("deux"))]);
    get(&server, &place).unwrap();
    assert_eq!(std::fs::read_to_string(place.folder(&v(TWO)).join(EXE)).unwrap(), "deux");
}

#[test]
fn uninstalling_leaves_everything_else() {
    let (dir, place, server) = setup();
    server.publish(&[(ONE, &app("un"))]);
    get(&server, &place).unwrap();
    let vault = dir.path().join("Mon coffre/Note.md");
    std::fs::create_dir_all(vault.parent().unwrap()).unwrap();
    std::fs::write(&vault, "intacte").unwrap();
    place.uninstall().unwrap();
    assert_eq!((place.current(), place.versions().exists()), (None, false));
    assert_eq!(std::fs::read_to_string(&vault).unwrap(), "intacte");
    place.uninstall().unwrap();
}

#[cfg(unix)]
#[test]
fn a_version_that_fails_at_startup_gives_way_to_the_last_one() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, place, server) = setup();
    let runnable = |n: &str| std::fs::set_permissions(place.folder(&v(n)).join(EXE), std::fs::Permissions::from_mode(0o755)).unwrap();
    let trial = Duration::from_millis(600);
    server.publish(&[(ONE, &app("#!/bin/sh\necho un >> lances.txt\nsleep 2\n"))]);
    get(&server, &place).unwrap();
    runnable(ONE);
    assert_eq!(place.start(trial).unwrap().abandonnee, None);
    // Déjà validée : ouverture sans attente.
    let start = Instant::now();
    place.start(Duration::from_secs(5)).unwrap();
    assert!(start.elapsed() < Duration::from_millis(500));
    server.publish(&[(TWO, &app("#!/bin/sh\nexit 3\n"))]);
    let two = get(&server, &place).unwrap();
    runnable(TWO);
    let started = place.start(trial).unwrap();
    assert_eq!((started.version, started.abandonnee), (v(ONE), Some(v(TWO))));
    assert!(!wants(&place, &two));
    let runs = place.folder(&v(ONE)).join("lances.txt");
    let end = Instant::now() + Duration::from_secs(5);
    while std::fs::read_to_string(&runs).unwrap_or_default().lines().count() < 3 {
        assert!(Instant::now() < end, "la version précédente n’a pas été relancée");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn going_back_from_a_final_version_gives_the_preview_its_own_profile() {
    let base = tempfile::tempdir().unwrap();
    let last = base.path().join("Asterelle Rust");
    std::fs::create_dir(&last).unwrap();
    restore_profile(base.path(), &v(TWO), &v(ONE)).unwrap();
    restore_profile(base.path(), &v("0.9.1"), &v("0.9.0")).unwrap();
    assert!(last.exists());
    restore_profile(base.path(), &v("0.9.0"), &v(TWO)).unwrap();
    assert!(!last.exists());
    assert_eq!(std::fs::read_dir(base.path()).unwrap().count(), 1, "mis de côté, pas effacé");
}

/// Machine simulée : note ce que le lanceur lui demande.
#[derive(Clone, Default)]
struct Fake {
    stable: Arc<Mutex<Option<StableApp>>>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl System for Fake {
    fn stable(&self) -> Option<StableApp> {
        self.stable.lock().unwrap().clone()
    }
    fn install_stable(&self, setup: &Path) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("installe {}", std::fs::read_to_string(setup).unwrap()));
        *self.stable.lock().unwrap() = Some(StableApp { version: v("0.8.3"), exe: PathBuf::from("Asterelle.exe") });
        Ok(())
    }
    fn open(&self, exe: &Path) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("ouvre {}", exe.display()));
        Ok(())
    }
    fn register(&self, _: &Place, version: &Version) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("inscrit {version}"));
        Ok(())
    }
    fn unregister(&self, _: &Place) {
        self.calls.lock().unwrap().push("désinscrit".into());
    }
    fn leave(&self, _: &Place) {}
}

#[gpui::test]
fn the_window_installs_opens_and_updates_by_itself(cx: &mut TestAppContext) {
    let (_dir, place, server) = setup();
    cx.executor().allow_parking();
    cx.update(|cx| cx.set_global(asterelle_ui::Theme::nuit()));
    let setup = b"programme stable";
    server.serve("/Nadirous/Asterelle/releases/download/v0.8.3/Asterelle-Setup-0.8.3-x64.exe", setup);
    let stable = serde_json::json!({ "tag_name": "v0.8.3", "assets": [{ "name": "Asterelle-Setup-0.8.3-x64.exe", "size": setup.len(), "digest": format!("sha256:{}", sha(setup)) }] });
    server.serve("/repos/Nadirous/Asterelle/releases/latest", &serde_json::to_vec(&stable).unwrap());
    server.publish(&[(ONE, &app("un"))]);
    let fake = Fake::default();
    let host = Arc::new(Host { web: server.web(), place: place.clone(), profiles: None, system: Box::new(fake.clone()), removed: false.into() });
    let (view, cx) = cx.add_window_view(|_, cx| Launcher::new(host, Screen::Versions, None, cx));
    view.update(cx, |l, cx| l.check(cx));
    cx.run_until_parked();
    view.update(cx, |l, cx| {
        // Rien n’est installé sans demande.
        assert!(l.rows.iter().all(|r| r.installed.is_none()) && l.update_for(Channel::Stable).is_some() && l.update_for(Channel::Preview).is_some());
        l.install(Channel::Stable, cx);
        l.install(Channel::Preview, cx);
        assert!(l.row(Channel::Preview).busy());
    });
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    view.update(cx, |l, cx| {
        assert_eq!((&l.row(Channel::Stable).installed, &l.row(Channel::Preview).installed), (&Some(v("0.8.3")), &Some(v(ONE))));
        assert_eq!(l.row(Channel::Preview).message.as_ref().unwrap().0, format!("La version {ONE} est prête"));
        l.open(Channel::Stable, cx);
    });
    cx.run_until_parked();
    // Une nouvelle version s’installe seule à la recherche suivante, puis on revient en arrière.
    server.publish(&[(TWO, &app("deux"))]);
    view.update(cx, |l, cx| l.check(cx));
    cx.run_until_parked();
    view.update(cx, |l, cx| {
        assert_eq!((&l.row(Channel::Preview).installed, &l.previous), (&Some(v(TWO)), &Some(v(ONE))));
        l.go_back(cx);
        l.check(cx);
    });
    cx.run_until_parked();
    view.update(cx, |l, cx| {
        assert_eq!(l.row(Channel::Preview).installed, Some(v(ONE)));
        // Case décochée : la version suivante est seulement proposée.
        l.toggle_automatic(cx);
        server.publish(&[(THREE, &app("trois"))]);
        l.check(cx);
    });
    cx.run_until_parked();
    view.update(cx, |l, cx| {
        assert_eq!(l.row(Channel::Preview).installed, Some(v(ONE)));
        assert_eq!(l.update_for(Channel::Preview).unwrap().version, v(THREE));
        l.uninstall(cx);
        assert_eq!(l.screen, Screen::Removed);
    });
    let calls = fake.calls.lock().unwrap().clone();
    let has = |c: &str| calls.iter().any(|x| x == c);
    assert!(has("installe programme stable") && has(&format!("inscrit {TWO}")) && has("ouvre Asterelle.exe") && has("désinscrit"), "{calls:?}");
    assert_eq!(place.current(), None);
}
