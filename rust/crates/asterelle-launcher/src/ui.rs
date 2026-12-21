//! Fenêtre du lanceur : la version stable et l’aperçu Rust, l’une sous l’autre, devant le ciel
//! d’Asterelle. Une version installée se met à jour seule tant que la case reste cochée.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon};
use asterelle_ui::scene::{self, Scene};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render, Role, StatefulInteractiveElement, Styled, Window,
    div, px, relative,
};

use crate::catalog::{Channel, Release};
use crate::place::Place;
use crate::system::System;
use crate::version::Version;
use crate::web::Web;

/// Recherche des versions tant que la fenêtre reste ouverte.
const EVERY: Duration = Duration::from_secs(15 * 60);
/// Temps laissé à une nouvelle version pour prouver qu’elle démarre.
pub const TRIAL: Duration = Duration::from_secs(5);
pub const BOTH: [Channel; 2] = [Channel::Stable, Channel::Preview];

pub struct Host {
    pub web: Web,
    pub place: Place,
    /// Dossier des profils ; `None` hors d’une vraie machine.
    pub profiles: Option<std::path::PathBuf>,
    pub system: Box<dyn System>,
    /// L’aperçu vient d’être retiré : le lanceur s’effacera en se fermant.
    pub removed: AtomicBool,
}

#[derive(Clone, Debug, Default)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    Downloading {
        done: Arc<AtomicU64>,
        total: u64,
    },
    Opening,
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub installed: Option<Version>,
    pub latest: Option<Release>,
    pub phase: Phase,
    /// Texte sous le nom, et s’il annonce un problème.
    pub message: Option<(String, bool)>,
}

impl Row {
    pub fn busy(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Versions,
    /// Ouvert par « Applications installées ».
    Uninstall,
    Removed,
}

pub struct Launcher {
    host: Arc<Host>,
    scene: Entity<Scene>,
    focus: FocusHandle,
    pub rows: [Row; 2],
    pub previous: Option<Version>,
    pub automatic: bool,
    pub screen: Screen,
    failure: Option<String>,
}

fn at(channel: Channel) -> usize {
    usize::from(channel == Channel::Preview)
}

impl Launcher {
    pub fn new(host: Arc<Host>, screen: Screen, notice: Option<String>, cx: &mut Context<Self>) -> Self {
        let mut out = Self {
            scene: cx.new(|_| Scene::new(Some(host.place.root.join("scene")))),
            focus: cx.focus_handle(),
            rows: Default::default(),
            previous: None,
            automatic: true,
            screen,
            failure: None,
            host,
        };
        out.refresh();
        if let Some(text) = notice {
            out.rows[1].message = Some((text, true));
        }
        out
    }

    /// Relit ce qui est installé.
    pub fn refresh(&mut self) {
        self.rows[0].installed = self.host.system.stable().map(|s| s.version);
        self.rows[1].installed = self.host.place.current();
        self.previous = self.host.place.previous();
        self.automatic = self.host.place.state().automatique;
    }

    pub fn row(&self, channel: Channel) -> &Row {
        &self.rows[at(channel)]
    }

    /// Une version plus récente que celle qui est installée, sans celles qui ont été écartées.
    pub fn update_for(&self, channel: Channel) -> Option<&Release> {
        let row = self.row(channel);
        let release = row.latest.as_ref()?;
        let newer = row.installed.as_ref().is_none_or(|v| *v < release.version);
        (newer && (channel == Channel::Stable || crate::wants(&self.host.place, release))).then_some(release)
    }

    /// Cherche au démarrage, puis tous les quarts d’heure.
    pub fn watch(&mut self, cx: &mut Context<Self>) {
        self.check(cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(EVERY).await;
                if this.update(cx, |this, cx| this.check(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// « Vérifier les versions ».
    pub fn check(&mut self, cx: &mut Context<Self>) {
        for channel in BOTH {
            if self.row(channel).busy() {
                continue;
            }
            self.rows[at(channel)].phase = Phase::Checking;
            let host = self.host.clone();
            cx.spawn(async move |this, cx| {
                let found = cx.background_spawn(async move { crate::latest(&host.web, channel) }).await;
                let _ = this.update(cx, |this, cx| {
                    this.refresh();
                    let row = &mut this.rows[at(channel)];
                    row.phase = Phase::Idle;
                    match found {
                        Ok(latest) => {
                            row.latest = latest;
                            row.message = None;
                        }
                        Err(e) => row.message = Some((e, true)),
                    }
                    if this.automatic && this.row(channel).installed.is_some() && this.update_for(channel).is_some() {
                        this.install(channel, cx);
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// Télécharge et installe la dernière version du canal.
    pub fn install(&mut self, channel: Channel, cx: &mut Context<Self>) {
        let Some(release) = self.row(channel).latest.clone().filter(|_| !self.row(channel).busy()) else { return };
        let done = Arc::new(AtomicU64::new(0));
        let row = &mut self.rows[at(channel)];
        row.phase = Phase::Downloading { done: done.clone(), total: release.size };
        row.message = None;
        let host = self.host.clone();
        let version = release.version.clone();
        cx.spawn(async move |this, cx| {
            let work = cx.background_spawn(async move {
                let mut progress = |n| done.store(n, Ordering::Relaxed);
                match channel {
                    Channel::Preview => {
                        crate::update(&host.web, &host.place, &release, &mut progress)?;
                        host.system.register(&host.place, &release.version)
                    }
                    Channel::Stable => {
                        let _lock = host.place.lock()?;
                        let dir = host.place.downloads();
                        std::fs::create_dir_all(&dir).map_err(|e| crate::disk_error(&e))?;
                        let setup = dir.join(&release.file);
                        let result = host.web.download(&release, &setup, &mut progress).and_then(|()| host.system.install_stable(&setup));
                        let _ = std::fs::remove_dir_all(dir);
                        result
                    }
                }
            });
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.refresh();
                let row = &mut this.rows[at(channel)];
                row.phase = Phase::Idle;
                row.message = Some(match result {
                    Ok(()) => (format!("La version {version} est prête"), false),
                    Err(e) => (e, true),
                });
                cx.notify();
            });
        })
        .detach();
        self.tick(channel, cx);
        cx.notify();
    }

    /// Redessine l’avancement pendant un téléchargement.
    fn tick(&self, channel: Channel, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(120)).await;
                let going = this.update(cx, |this, cx| {
                    cx.notify();
                    matches!(this.row(channel).phase, Phase::Downloading { .. })
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn open(&mut self, channel: Channel, cx: &mut Context<Self>) {
        if self.row(channel).busy() {
            return;
        }
        self.rows[at(channel)].phase = Phase::Opening;
        let host = self.host.clone();
        cx.spawn(async move |this, cx| {
            let work = cx.background_spawn(async move {
                match channel {
                    Channel::Stable => host.system.stable().ok_or("Asterelle est introuvable. Installe-la de nouveau.".to_owned()).and_then(|s| host.system.open(&s.exe)).map(|()| None),
                    Channel::Preview => crate::start(&host.place, host.profiles.as_deref()),
                }
            });
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.refresh();
                let row = &mut this.rows[at(channel)];
                row.phase = Phase::Idle;
                row.message = match result {
                    Ok(None) => None,
                    Ok(Some(text)) | Err(text) => Some((text, true)),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Retour à la version précédente de l’aperçu.
    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.row(Channel::Preview).busy() {
            return;
        }
        let from = self.row(Channel::Preview).installed.clone();
        let result = self.host.place.lock().and_then(|_lock| {
            let back = self.host.place.rollback()?;
            if let (Some(from), Some(profiles)) = (&from, &self.host.profiles) {
                crate::restore_profile(profiles, from, &back)?;
            }
            Ok(back)
        });
        self.refresh();
        self.rows[1].message = Some(match result {
            Ok(v) => (format!("La version {v} a repris sa place"), false),
            Err(e) => (e, true),
        });
        cx.notify();
    }

    pub fn toggle_automatic(&mut self, cx: &mut Context<Self>) {
        let mut state = self.host.place.state();
        state.automatique = !state.automatique;
        match self.host.place.set_state(&state) {
            Ok(()) => self.automatic = state.automatique,
            Err(e) => self.rows[1].message = Some((e, true)),
        }
        cx.notify();
    }

    pub fn uninstall(&mut self, cx: &mut Context<Self>) {
        match self.host.place.uninstall() {
            Ok(()) => {
                self.host.system.unregister(&self.host.place);
                self.host.removed.store(true, Ordering::Relaxed);
                self.screen = Screen::Removed;
            }
            Err(e) => self.failure = Some(e),
        }
        cx.notify();
    }

    fn status(&self, channel: Channel) -> (String, bool) {
        let row = self.row(channel);
        match &row.phase {
            Phase::Checking if row.installed.is_none() => return ("Recherche de la version à installer".into(), false),
            Phase::Downloading { done, total } => {
                let done = done.load(Ordering::Relaxed);
                return if done >= *total { ("Installation en cours".into(), false) } else { (format!("Téléchargement, {} Mo sur {}", megabytes(done), megabytes(*total)), false) };
            }
            Phase::Opening => return ("Ouverture".into(), false),
            _ => {}
        }
        if let Some(m) = &row.message {
            return m.clone();
        }
        match (&row.installed, self.update_for(channel)) {
            (Some(v), Some(r)) => (format!("Version {v} installée, {} disponible", r.version), false),
            (Some(v), None) => (format!("Version {v} installée"), false),
            (None, Some(r)) => (format!("Version {} à installer, {} Mo", r.version, megabytes(r.size)), false),
            (None, None) => ("Aucune version publiée pour le moment".into(), false),
        }
    }

    fn render_row(&self, channel: Channel, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let row = self.row(channel);
        let (name, about) = match channel {
            Channel::Stable => ("Asterelle", "La version stable, à utiliser tous les jours"),
            Channel::Preview => ("Asterelle Rust Aperçu", "La prochaine version, à essayer. Elle ouvre le même coffre avec ses propres réglages"),
        };
        let (status, problem) = self.status(channel);
        let update = self.update_for(channel).is_some();
        let main = if channel == Channel::Stable { ButtonKind::Primary } else { ButtonKind::Secondary };
        let mut actions = div().flex().flex_none().items_center().gap(space::S2);
        if !row.busy() && update && row.installed.is_some() {
            actions = actions.child(button(("maj", at(channel)), "Mettre à jour", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.install(channel, cx))));
        }
        if row.installed.is_some() {
            actions = actions.child(button(("ouvrir", at(channel)), "Ouvrir", main, cx).when(row.busy(), |b| b.opacity(0.5)).on_click(cx.listener(move |this, _, _, cx| this.open(channel, cx))));
        } else if update {
            actions = actions.child(button(("installer", at(channel)), "Installer", main, cx).when(row.busy(), |b| b.opacity(0.5)).on_click(cx.listener(move |this, _, _, cx| this.install(channel, cx))));
        }
        let bar = match &row.phase {
            Phase::Downloading { done, total } => Some((done.load(Ordering::Relaxed) as f32 / (*total).max(1) as f32).clamp(0., 1.)),
            _ => None,
        };
        let line = || div().text_size(px(13.)).line_height(px(20.));
        div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .px(space::S5)
            .py(space::S4)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S5)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().text_size(px(16.)).line_height(px(24.)).text_color(t.text).child(name))
                            .child(line().text_color(t.text_secondary).child(about))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(space::S2)
                                    .when(problem, |d| d.child(icon(Icon::Alert, 16., t.negative)))
                                    .child(line().min_w(px(0.)).text_color(if problem { t.text } else { t.text_muted }).child(status)),
                            ),
                    )
                    .child(actions),
            )
            .when_some(bar, |d, f| d.child(div().h(px(4.)).w_full().rounded(px(2.)).bg(t.raised).child(div().h_full().w(relative(f)).rounded(px(2.)).bg(t.accent))))
            .when_some(self.previous.clone().filter(|_| channel == Channel::Preview && !row.busy()), |d, v| {
                d.child(
                    div().flex().ml(-space::S4).child(button("revenir", format!("Revenir à la version {v}"), ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.go_back(cx)))),
                )
            })
            .into_any_element()
    }

    fn render_versions(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let on = self.automatic;
        let checking = self.rows.iter().any(|r| matches!(r.phase, Phase::Checking));
        let toggle = div()
            .id("automatique")
            .role(Role::CheckBox)
            .aria_label("Mettre à jour automatiquement")
            .aria_selected(on)
            .tab_index(0)
            .flex()
            .items_center()
            .gap(space::S2)
            .h(px(36.))
            .px(space::S2)
            .ml(-space::S2)
            .rounded(radius::CONTROL)
            .cursor_pointer()
            .focus_visible(|s| s.border_2().border_color(t.accent))
            .text_size(px(14.))
            .text_color(t.text_secondary)
            .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent } else { t.text_muted }))
            .child("Mettre à jour automatiquement")
            .on_click(cx.listener(|this, _, _, cx| this.toggle_automatic(cx)));
        div()
            .flex()
            .flex_col()
            .rounded(radius::PANEL)
            .overflow_hidden()
            .bg(t.card)
            .border_1()
            .border_color(t.hairline_strong)
            .child(self.render_row(Channel::Stable, cx))
            .child(div().h(px(1.)).mx(space::S5).bg(t.hairline))
            .child(self.render_row(Channel::Preview, cx))
            .child(
                div().px(space::S5).py(space::S3).border_t_1().border_color(t.hairline).flex().items_center().justify_between().child(toggle).child(
                    button("verifier", if checking { "Recherche en cours" } else { "Vérifier les versions" }, ButtonKind::Ghost, cx)
                        .mr(-space::S4)
                        .on_click(cx.listener(|this, _, _, cx| this.check(cx))),
                ),
            )
            .into_any_element()
    }

    fn render_uninstall(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let removed = self.screen == Screen::Removed;
        let text = if removed {
            "Asterelle Rust Aperçu est retirée. Tes notes, ton profil et la version stable sont intacts."
        } else {
            "Le programme et ses raccourcis partent. Tes notes, ton profil et la version stable restent."
        };
        let actions = if removed {
            div().child(button("fermer", "Fermer", ButtonKind::Primary, cx).on_click(|_, window, _| window.remove_window()))
        } else {
            div()
                .flex()
                .gap(space::S2)
                .child(button("annuler", "Annuler", ButtonKind::Ghost, cx).on_click(|_, window, _| window.remove_window()))
                .child(button("retirer", "Retirer Asterelle Rust Aperçu", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.uninstall(cx))))
        };
        div()
            .flex()
            .flex_col()
            .gap(space::S4)
            .p(space::S5)
            .rounded(radius::PANEL)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline_strong)
            .child(div().text_size(px(14.)).line_height(px(22.)).text_color(t.text_secondary).child(text))
            .when_some(self.failure.clone(), |d, e| {
                d.child(div().flex().items_center().gap(space::S2).child(icon(Icon::Alert, 16., t.negative)).child(div().text_size(px(13.)).text_color(t.text).child(e)))
            })
            .child(div().flex().justify_end().child(actions))
            .into_any_element()
    }
}

/// Message d’un retour arrière décidé au démarrage.
pub fn fell_back(bad: &Version, back: &Version) -> String {
    format!("La version {bad} s’arrêtait au démarrage. La version {back} a repris sa place")
}

/// Mégaoctets, à la française.
fn megabytes(bytes: u64) -> String {
    let tenths = (bytes + 50_000) / 100_000;
    if tenths >= 1000 { ((tenths + 5) / 10).to_string() } else { format!("{},{}", tenths / 10, tenths % 10) }
}

impl Focusable for Launcher {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let size = window.viewport_size();
        let scale = window.scale_factor();
        self.scene.update(cx, |s, cx| s.request((f32::from(size.width), f32::from(size.height)), scale, cx));
        let (title, body) = match self.screen {
            Screen::Versions => ("Asterelle sur cet ordinateur", self.render_versions(cx)),
            Screen::Uninstall => ("Retirer l’aperçu Rust", self.render_uninstall(cx)),
            Screen::Removed => ("L’aperçu est parti", self.render_uninstall(cx)),
        };
        div()
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(t.deep)
            .font_family(font::UI)
            .text_color(t.text)
            .child(scene::backdrop(&self.scene, cx))
            .child(
                div()
                    .id("lanceur")
                    .relative()
                    .size_full()
                    .overflow_y_scroll()
                    .p(space::S8)
                    .flex()
                    .flex_col()
                    .justify_end()
                    .gap(space::S5)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(40.)).child(title))
                    .child(body),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_written_in_french() {
        assert_eq!([0, 16_140_000, 99_960_000, 174_644_448].map(megabytes), ["0,0", "16,1", "100", "175"]);
    }
}
