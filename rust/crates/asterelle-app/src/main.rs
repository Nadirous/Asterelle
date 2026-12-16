#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use asterelle_app::{Options, Shell, init};

/// Prénom affiché dans le salut : celui du compte du système, sans nom de famille.
fn whoami_first_name() -> String {
    let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default();
    let first = user.split(['.', ' ', '_', '-']).next().unwrap_or("");
    let mut chars = first.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars.flat_map(char::to_lowercase)).collect(),
        None => String::new(),
    }
}
use asterelle_ui::{Assets, Theme, load_fonts};
use gpui::{AppContext, Bounds, Focusable, TitlebarOptions, WindowBounds, WindowOptions, px, size};

fn main() {
    gpui_platform::application().with_assets(Assets).run(|cx| {
        if let Err(e) = load_fonts(cx) {
            eprintln!("Polices non chargées : {e}");
        }
        let paper = std::env::var("ASTERELLE_THEME").is_ok_and(|v| v == "papier");
        cx.set_global(if paper { Theme::papier() } else { Theme::nuit() });
        init(cx);
        let cache = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
            .map(|d| d.join("Asterelle").join("scene"));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.), px(900.)), cx))),
            titlebar: Some(TitlebarOptions { title: Some("Asterelle".into()), ..Default::default() }),
            window_min_size: Some(size(px(1024.), px(700.))),
            app_id: Some("asterelle".into()),
            ..Default::default()
        };
        let opened = asterelle_core::profile::base_dir()
            .ok_or_else(|| anyhow::anyhow!("dossier de profil introuvable"))
            .and_then(|base| asterelle_core::store::startup(&base));
        let (vault, store, notice, kv, profile) = match opened {
            Ok(start) => {
                let notice = asterelle_app::startup_notice(&start);
                // La marque de session est retirée à la fermeture normale.
                let marker = start.marker;
                cx.on_app_quit(move |_| {
                    marker.done();
                    async {}
                })
                .detach();
                (start.loaded.vault, Some((start.store, start.loaded.revs)), notice, start.kv, Some((start.profile, start.settings)))
            }
            Err(e) => (
                asterelle_core::demo::vault(),
                None,
                Some(asterelle_app::Notice { text: format!("Coffre non ouvert : {e}. Démonstration en mémoire.").into(), problem: true }),
                asterelle_core::kv::Kv::memory(),
                None,
            ),
        };
        // Raccourci global de capture lu dans settings.json, comme la 0.8.3.
        let shortcut = profile.as_ref().map_or_else(|| asterelle_core::shortcut::DEFAULT.to_owned(), |(_, s)| s.shortcut());
        let first_name = std::env::var("ASTERELLE_PRENOM").unwrap_or_else(|_| whoami_first_name());
        let opening = cx.open_window(options, |window, cx| {
            let shell = cx.new(|cx| {
                Shell::new(
                    Options {
                        vault,
                        kv,
                        profile,
                        store,
                        notice,
                        first_name,
                        scene_cache: cache,
                        clock: None,
                        reduced_motion: std::env::var("ASTERELLE_MOUVEMENT_REDUIT").is_ok(),
                        secrets: asterelle_app::Secrets::system(),
                        first_launch_guide: true,
                        // Claude Code et Codex de l’utilisateur ; simulés sur demande (démonstrations).
                        clients: if std::env::var("ASTERELLE_CLIENTS_SIMULES").is_ok() {
                            asterelle_app::agents::Clients::Simulated
                        } else {
                            asterelle_app::agents::Clients::Installed
                        },
                    },
                    cx,
                )
            });
            window.focus(&shell.focus_handle(cx), cx);
            shell
        });
        cx.spawn(async move |cx| {
            let handle = match opening.await {
                Ok(handle) => handle,
                Err(e) => return eprintln!("Fenêtre non ouverte : {e}"),
            };
            cx.update(|cx| {
                if let Err(message) = asterelle_app::hotkey::register(&shortcut, handle, cx) {
                    // Le raccourci manque, l’application reste utilisable : on le dit sans masquer un autre message.
                    let _ = handle.update(cx, |shell, _, cx| {
                        if shell.notice.is_none() {
                            shell.notice = Some(asterelle_app::Notice { text: message.into(), problem: true });
                            cx.notify();
                        }
                    });
                }
            });
        })
        .detach();
        cx.activate(true);
    });
}
