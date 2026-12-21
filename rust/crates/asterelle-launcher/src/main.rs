#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Sans argument : la fenêtre du lanceur.
//! `--ouvrir` ouvre l’aperçu tout de suite, puis cherche une mise à jour en arrière-plan.
//! `--installer <archive>` installe un ZIP déjà téléchargé. `--desinstaller [--silencieux]` retire l’aperçu.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use asterelle_core::profile::base_dir;
use asterelle_launcher::catalog::Channel;
use asterelle_launcher::place::Place;
use asterelle_launcher::system::{Machine, System};
use asterelle_launcher::ui::{Host, Launcher, Screen};
use asterelle_launcher::web::Web;
use asterelle_ui::{Assets, Theme, load_fonts};
use gpui::{AppContext, Bounds, Focusable, TitlebarOptions, WindowBounds, WindowOptions, px, size};

const HELP: &str = "Commandes : --ouvrir, --installer <archive.zip>, --desinstaller [--silencieux]";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next().map(|a| a.to_string_lossy().into_owned());
    let Some(place) = Place::system() else { return fail("Dossier d’installation introuvable.") };
    match command.as_deref() {
        None => window(place, Screen::Versions, None),
        Some("--ouvrir") => open(place),
        Some("--installer") => match args.next() {
            Some(archive) => install(&place, PathBuf::from(archive)),
            None => fail(HELP),
        },
        Some("--desinstaller") if args.next().is_some_and(|a| a == "--silencieux") => match place.uninstall() {
            Ok(()) => {
                Machine.unregister(&place);
                Machine.leave(&place);
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
        Some("--desinstaller") => window(place, Screen::Uninstall, None),
        Some(_) => fail(HELP),
    }
}

fn fail(text: &str) -> ExitCode {
    eprintln!("{text}");
    ExitCode::FAILURE
}

fn install(place: &Place, archive: PathBuf) -> ExitCode {
    let done = asterelle_launcher::install_file(place, &archive).and_then(|v| Machine.register(place, &v).map(|()| v));
    match done {
        Ok(v) => {
            println!("Version {v} installée dans {}", place.root.display());
            ExitCode::SUCCESS
        }
        Err(e) => fail(&e),
    }
}

/// Ouvre d’abord, met à jour ensuite : la nouvelle version sert à la prochaine ouverture.
fn open(place: Place) -> ExitCode {
    let notice = asterelle_launcher::start(&place, base_dir().as_deref()).unwrap_or_else(Some);
    if notice.is_some() {
        return window(place, Screen::Versions, notice);
    }
    if place.state().automatique {
        let web = Web::new();
        // Une recherche sans réponse ne dérange pas : l’application est ouverte, le lanceur réessaiera.
        if let Ok(Some(release)) = asterelle_launcher::latest(&web, Channel::Preview)
            && asterelle_launcher::wants(&place, &release)
        {
            let result = asterelle_launcher::update(&web, &place, &release, &mut |_| {}).and_then(|()| Machine.register(&place, &release.version));
            if let Err(e) = result {
                return fail(&e);
            }
        }
    }
    ExitCode::SUCCESS
}

fn window(place: Place, screen: Screen, notice: Option<String>) -> ExitCode {
    gpui_platform::application().with_assets(Assets).run(move |cx| {
        if let Err(e) = load_fonts(cx) {
            eprintln!("Polices non chargées : {e}");
        }
        cx.set_global(Theme::nuit());
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(880.), px(640.)), cx))),
            titlebar: Some(TitlebarOptions { title: Some("Lanceur Asterelle".into()), ..Default::default() }),
            window_min_size: Some(size(px(800.), px(560.))),
            app_id: Some("asterelle-lanceur".into()),
            ..Default::default()
        };
        let host = Arc::new(Host { web: Web::new(), place, profiles: base_dir(), system: Box::new(Machine), removed: false.into() });
        let leaving = host.clone();
        cx.on_app_quit(move |_| {
            if leaving.removed.load(Ordering::Relaxed) {
                leaving.system.leave(&leaving.place);
            }
            async {}
        })
        .detach();
        let opening = cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| {
                let mut launcher = Launcher::new(host, screen, notice, cx);
                if screen == Screen::Versions {
                    launcher.watch(cx);
                }
                launcher
            });
            window.focus(&view.focus_handle(cx), cx);
            view
        });
        cx.spawn(async move |_| {
            if let Err(e) = opening.await {
                eprintln!("Fenêtre non ouverte : {e}");
            }
        })
        .detach();
        cx.activate(true);
    });
    ExitCode::SUCCESS
}
