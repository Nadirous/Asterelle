//! Musique : favoris Spotify, Apple Music et Deezer, comme `music-dock.mjs` de la 0.8.3.
//!
//! La 0.8.3 jouait les liens dans un lecteur web intégré. L’aperçu Rust n’embarque aucune vue
//! web : « Écouter » ouvre le morceau dans l’application ou le navigateur du service (D-19).
//! Les favoris restent sous la même clé (`music-favorites`), repris tels quels.

use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, icon_button, meta};
use asterelle_ui::editor::{Newline, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use serde::{Deserialize, Serialize};

use crate::{Shell, TOP_BAR};

pub const FAVORITES_KEY: &str = "music-favorites";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Spotify,
    Apple,
    Deezer,
}

impl Service {
    pub fn name(self) -> &'static str {
        match self {
            Service::Spotify => "Spotify",
            Service::Apple => "Apple Music",
            Service::Deezer => "Deezer",
        }
    }
}

/// Lien musical reconnu : adresse officielle sans paramètres de partage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicLink {
    pub service: Service,
    /// `track`, `song`, `album` ou `playlist`.
    pub kind: String,
    pub url: String,
    pub embed: String,
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "album" => "Album",
        "playlist" => "Playlist",
        _ => "Morceau",
    }
}

fn digits(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit())
}

fn lower2(s: &str) -> bool {
    s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase())
}

/// `musicLink()` de la 0.8.3 : n’accepte que les adresses HTTPS officielles, sans port ni identifiants.
pub fn music_link(input: &str) -> Option<MusicLink> {
    if input.len() > 500 {
        return None;
    }
    let rest = input.trim().strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, after) = rest.split_at(end);
    if authority.contains(['@', ':']) || authority.is_empty() {
        return None;
    }
    let host = authority.to_ascii_lowercase();
    let (path, query) = {
        let no_frag = after.split('#').next().unwrap_or("");
        match no_frag.split_once('?') {
            Some((p, q)) => (p, q),
            None => (no_frag, ""),
        }
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    let typed = |t: &str, list: &[&str]| list.contains(&t);
    match host.as_str() {
        "open.spotify.com" => {
            let mut p = parts.as_slice();
            if let Some(first) = p.first()
                && let Some(loc) = first.strip_prefix("intl-")
                && (lower2(loc) || loc.len() == 5 && lower2(&loc[..2]) && &loc[2..3] == "-" && lower2(&loc[3..]))
            {
                p = &p[1..];
            }
            if p.first() == Some(&"embed") {
                p = &p[1..];
            }
            let [kind, id] = p else { return None };
            if !typed(kind, &["track", "album", "playlist"]) || id.len() != 22 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return None;
            }
            Some(MusicLink {
                service: Service::Spotify,
                kind: kind.to_string(),
                url: format!("https://open.spotify.com/{kind}/{id}"),
                embed: format!("https://open.spotify.com/embed/{kind}/{id}"),
            })
        }
        "music.apple.com" | "embed.music.apple.com" => {
            let (region, kind, id) = match parts.as_slice() {
                [r, k, id] => (*r, *k, *id),
                [r, k, slug, id] if !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b"%._~-".contains(&b)) => (*r, *k, *id),
                _ => return None,
            };
            let playlist_id = id.strip_prefix("pl.").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
            if !lower2(region) || !typed(kind, &["album", "song", "playlist"]) || !(digits(id, 20) || playlist_id) {
                return None;
            }
            let track = query.split('&').find_map(|kv| kv.strip_prefix("i=")).filter(|t| digits(t, 20));
            let detail = match track {
                Some(t) if kind == "album" => format!("/{region}/{kind}/{id}?i={t}"),
                _ => format!("/{region}/{kind}/{id}"),
            };
            Some(MusicLink {
                service: Service::Apple,
                kind: kind.to_owned(),
                url: format!("https://music.apple.com{detail}"),
                embed: format!("https://embed.music.apple.com{detail}"),
            })
        }
        "www.deezer.com" | "deezer.com" => {
            let p = match parts.as_slice() {
                [lang, rest @ ..] if lower2(lang) && rest.len() == 2 => rest,
                all => all,
            };
            let [kind, id] = p else { return None };
            if !typed(kind, &["track", "album", "playlist"]) || !digits(id, 20) {
                return None;
            }
            Some(MusicLink {
                service: Service::Deezer,
                kind: kind.to_string(),
                url: format!("https://www.deezer.com/{kind}/{id}"),
                embed: format!("https://widget.deezer.com/widget/dark/{kind}/{id}"),
            })
        }
        _ => None,
    }
}

/// Favori tel qu’enregistré par la 0.8.3.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub link: MusicLink,
    pub title: String,
}

pub(crate) struct MusicState {
    pub open: bool,
    pub items: Vec<Favorite>,
    /// Adresse du favori en cours d’écoute.
    pub playing: Option<String>,
    pub status: Option<String>,
    pub url: Entity<TextEditor>,
    pub title: Entity<TextEditor>,
    pub focus: FocusHandle,
    /// Dernière adresse confiée au système (pour les tests et l’affichage).
    pub opened: Option<String>,
}

impl MusicState {
    pub fn new(saved: Option<Vec<serde_json::Value>>, cx: &mut Context<Shell>) -> Self {
        // Comme la 0.8.3 : un favori illisible ou d’une source inconnue est ignoré.
        let items = saved
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| serde_json::from_value::<Saved>(v).ok())
            .filter_map(|s| music_link(&s.url).map(|link| Favorite { link, title: s.title.chars().take(100).collect() }))
            .collect();
        let url = cx.new(|cx| TextEditor::new("", cx).single_line("https://open.spotify.com/…"));
        let title = cx.new(|cx| TextEditor::new("", cx).single_line("Facultatif"));
        Self { open: false, items, playing: None, status: None, url, title, focus: cx.focus_handle(), opened: None }
    }
}

impl Shell {
    pub fn toggle_music(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.music.open = !self.music.open;
        if self.music.open {
            let url = self.music.url.focus_handle(cx);
            window.focus(&url, cx);
        } else {
            window.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    fn save_favorites(&mut self, items: Vec<Favorite>) -> bool {
        let saved: Vec<Saved> = items.iter().map(|f| Saved { url: f.link.url.clone(), title: f.title.clone() }).collect();
        if self.kv.lock().unwrap().write(FAVORITES_KEY, saved).is_err() {
            self.music.status = Some("Impossible d’enregistrer les favoris sur cet appareil".into());
            return false;
        }
        self.music.items = items;
        true
    }

    /// « Ajouter » : valide l’adresse, refuse les doublons, garde le titre (100 caractères).
    pub fn add_favorite(&mut self, cx: &mut Context<Self>) {
        let raw = self.music.url.read(cx).text().to_owned();
        let Some(link) = music_link(&raw) else {
            self.music.status = Some(
                "Copie l’adresse complète d’un morceau, d’un album ou d’une playlist. Si le lien est raccourci, ouvre-le dans ton navigateur et copie l’adresse finale."
                    .into(),
            );
            cx.notify();
            return;
        };
        if self.music.items.iter().any(|f| f.link.url == link.url) {
            self.music.status = Some("Ce lien figure déjà dans tes favoris".into());
            cx.notify();
            return;
        }
        let typed = self.music.title.read(cx).text().trim().to_owned();
        let title = if typed.is_empty() { format!("{} · {}", kind_label(&link.kind), link.service.name()) } else { typed.chars().take(100).collect() };
        let mut items = vec![Favorite { link, title }];
        items.extend(self.music.items.iter().cloned());
        if self.save_favorites(items) {
            self.music.url.update(cx, |e, cx| e.set_text("", cx));
            self.music.title.update(cx, |e, cx| e.set_text("", cx));
            self.music.status = Some("Favori ajouté".into());
        }
        cx.notify();
    }

    pub fn remove_favorite(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(gone) = self.music.items.get(index).cloned() else { return };
        let items = self.music.items.iter().filter(|f| **f != gone).cloned().collect();
        if self.save_favorites(items) {
            if self.music.playing.as_deref() == Some(&gone.link.url) {
                self.music.playing = None;
            }
            self.music.status = Some("Favori retiré".into());
        }
        cx.notify();
    }

    /// « Écouter » : ouvre le favori chez son service.
    pub fn play_favorite(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(url) = self.mark_playing(index, cx) {
            cx.open_url(&url);
            self.music.opened = Some(url);
        }
    }

    /// Marque le favori comme en écoute sans rien confier au système (captures).
    pub fn mark_playing(&mut self, index: usize, cx: &mut Context<Self>) -> Option<String> {
        let f = self.music.items.get(index).cloned()?;
        self.music.playing = Some(f.link.url.clone());
        self.music.status = Some(format!("Ouvert dans {} · {}", f.link.service.name(), f.title));
        cx.notify();
        Some(f.link.url)
    }

    pub fn music_items(&self) -> &[Favorite] {
        &self.music.items
    }

    pub fn music_status(&self) -> Option<&str> {
        self.music.status.as_deref()
    }

    pub fn music_open(&self) -> bool {
        self.music.open
    }

    /// Champs « Adresse » et « Titre » du panneau.
    pub fn music_fields(&self) -> (Entity<TextEditor>, Entity<TextEditor>) {
        (self.music.url.clone(), self.music.title.clone())
    }

    pub(crate) fn render_music(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let mut list = div().flex().flex_col().gap(px(2.));
        if self.music.items.is_empty() {
            list = list.child(div().py(space::S3).text_size(px(13.)).text_color(t.text_muted).child(tr("Tes favoris apparaîtront ici", cx)));
        }
        for (i, f) in self.music.items.iter().enumerate() {
            let playing = self.music.playing.as_deref() == Some(&f.link.url);
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .child(
                        div()
                            .id(SharedString::from(format!("musique-{i}")))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format!("Écouter {}", f.title)))
                            .tab_index(0)
                            .flex_1()
                            .min_w_0()
                            .h(px(44.))
                            .px(space::S2)
                            .flex()
                            .items_center()
                            .gap(space::S3)
                            .rounded(radius::CONTROL)
                            .cursor_pointer()
                            .when(playing, |d| d.bg(t.raised))
                            .hover(|s| s.bg(cx.theme().raised))
                            .focus_visible(|s| s.border_2().border_color(cx.theme().accent))
                            .on_click(cx.listener(move |this, _, _, cx| this.play_favorite(i, cx)))
                            .child(icon(Icon::Play, 16., if playing { t.accent } else { t.text_muted }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(14.)).text_color(t.text).child(f.title.clone()))
                                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(f.link.service.name())),
                            ),
                    )
                    .child(
                        icon_button(SharedString::from(format!("musique-retirer-{i}")), Icon::Trash, format!("Retirer {}", f.title), cx)
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_favorite(i, cx))),
                    ),
            );
        }
        let (url, title) = (self.music.url.clone(), self.music.title.clone());
        div()
            .id("musique")
            .track_focus(&self.music.focus)
            .key_context("Feuille")
            .absolute()
            .top(px(TOP_BAR + 8.))
            .right(space::S6)
            .w(px(380.))
            .max_h(px(560.))
            .overflow_y_scroll()
            .p(space::S5)
            .rounded(radius::PANEL)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline_strong)
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(space::S4)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    this.music.open = false;
                    w.focus(&this.focus_handle, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Newline, _, cx| this.add_favorite(cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_family(font::DISPLAY).text_size(px(22.)).text_color(t.text).child(tr("Musique", cx)))
                    .child(icon_button("musique-fermer", Icon::X, "Fermer la musique", cx).on_click(cx.listener(|this, _, w, cx| this.toggle_music(w, cx)))),
            )
            .child(list)
            .child(div().h(px(1.)).bg(t.hairline))
            .child(field("Adresse d’un morceau, d’un album ou d’une playlist", url, cx))
            .child(field("Titre", title, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S3)
                    .child(meta("Spotify, Apple Music, Deezer", cx))
                    .child(button("musique-ajouter", "Ajouter", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.add_favorite(cx)))),
            )
            .children(self.music.status.clone().map(|s| div().text_size(px(13.)).line_height(px(19.)).text_color(t.text_secondary).child(s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_urls_are_kept_without_share_parameters() {
        let s = music_link("https://open.spotify.com/intl-fr/track/11dFghVXANMlKmJXsNCbNl?si=test").unwrap();
        assert_eq!(s.url, "https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl");
        assert_eq!(s.embed, "https://open.spotify.com/embed/track/11dFghVXANMlKmJXsNCbNl");
        let a = music_link("https://music.apple.com/fr/album/discovery/697194953?i=697195811&l=fr").unwrap();
        assert_eq!(a.embed, "https://embed.music.apple.com/fr/album/697194953?i=697195811");
        let d = music_link("https://www.deezer.com/fr/playlist/3135558?utm_source=share").unwrap();
        assert_eq!(d.embed, "https://widget.deezer.com/widget/dark/playlist/3135558");
        assert_eq!(music_link("https://music.apple.com/fr/playlist/pl.u-abc123").unwrap().kind, "playlist");
    }

    #[test]
    fn ambiguous_urls_and_unknown_sources_are_refused() {
        for url in [
            "https://open.spotify.com.attacker.test/track/11dFghVXANMlKmJXsNCbNl",
            "https://fake@open.spotify.com/track/11dFghVXANMlKmJXsNCbNl",
            "javascript:alert(1)",
            "http://www.deezer.com/track/3135558",
            "https://music.apple.com:123/fr/album/697194953",
            "https://www.deezer.com/fr/artist/27",
            "https://open.spotify.com/track/court",
        ] {
            assert_eq!(music_link(url), None, "{url}");
        }
    }
}
