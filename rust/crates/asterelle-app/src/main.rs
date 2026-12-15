#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use asterelle_app::{Options, Shell, init};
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
        cx.open_window(options, |window, cx| {
            let shell = cx.new(|cx| {
                Shell::new(
                    Options {
                        vault: asterelle_core::demo::vault(),
                        first_name: "Nadir".into(),
                        scene_cache: cache,
                        clock: None,
                        reduced_motion: std::env::var("ASTERELLE_MOUVEMENT_REDUIT").is_ok(),
                    },
                    cx,
                )
            });
            window.focus(&shell.focus_handle(cx), cx);
            shell
        })
        .detach();
        cx.activate(true);
    });
}
