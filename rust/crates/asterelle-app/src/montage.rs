//! « Ouvrir le montage » d’un projet vidéo : repères et chapitres, liste de plans, timeline des
//! extraits A/B et sous-titres, tous gardés dans `Montage.md` au format de la 0.8.2.

use asterelle_studios::montage::{self, Book, Kind as Lane};
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::forms::{Kind, Track};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct MontageState {
    pub project: String,
    /// Version affichée de la timeline : « A » ou « B ».
    pub variant: &'static str,
    /// Une écriture du carnet est en cours.
    pub busy: bool,
}

fn seconds_text(ms: i64) -> String {
    let s = format!("{:.3}", ms as f64 / 1000.);
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

impl Shell {
    pub fn open_montage(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.montage = Some(MontageState { project: project.to_owned(), variant: "A", busy: false });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_montage(&mut self, cx: &mut Context<Self>) {
        self.projets.montage = None;
        cx.notify();
    }

    /// Chemin, texte de la note (vide si absente) et carnet lu.
    pub fn montage_book(&self) -> Option<(String, String, Result<Book, &'static str>)> {
        let s = self.projets.montage.as_ref()?;
        let project = Project::from_path(&s.project)?;
        let path = montage::book_path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.clone()).unwrap_or_default();
        let book = Book::parse(&text);
        Some((path, text, book))
    }

    pub fn set_montage_variant(&mut self, b: bool, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.montage.as_mut() {
            s.variant = if b { "B" } else { "A" };
        }
        cx.notify();
    }

    /// Ouvre le formulaire d’un élément, neuf ou existant (`id`).
    pub fn edit_montage_item(&mut self, track: Track, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        let variant_b = self.projets.montage.as_ref().is_some_and(|s| s.variant == "B");
        let values = match (track, id) {
            (Track::Markers, Some(id)) => book.markers.iter().find(|m| m.id == id).map(|m| vec![m.title.clone(), seconds_text(m.at)]),
            (Track::Shots, Some(id)) => {
                book.shots.iter().find(|s| s.id == id).map(|s| vec![s.title.clone(), seconds_text(s.length), s.place.clone(), s.keywords.clone()])
            }
            (Track::Cuts | Track::Subtitles, Some(id)) => {
                let lane = if track == Track::Cuts { Lane::Cuts } else { Lane::Subtitles };
                book.list(lane).iter().find(|s| s.id == id).map(|s| vec![s.title.clone(), seconds_text(s.start), seconds_text(s.end)])
            }
            (Track::Markers, None) => Some(vec![String::new(), "0".into()]),
            (Track::Shots, None) => Some(vec![String::new(), "5".into()]),
            (Track::Cuts, None) => Some(vec![String::new(), "0".into(), "5".into()]),
            (Track::Subtitles, None) => Some(vec![String::new(), "0".into(), "3".into()]),
        };
        let Some(values) = values else { return };
        let variant_b = match (track, id) {
            (Track::Cuts, Some(id)) => book.list(Lane::Cuts).iter().any(|c| c.id == id && c.variant == "B"),
            _ => variant_b,
        };
        self.open_form(Kind::Montage { track, id: id.map(str::to_owned), values, variant_b }, window, cx);
    }

    /// Écrit le carnet modifié par `change`, jamais par-dessus une version plus récente.
    fn commit_montage(&mut self, change: impl FnOnce(&mut Book) -> Result<(), String>, done: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.montage.as_ref().is_none_or(|s| s.busy) {
            self.notice = Some(Notice { text: "Attends l’enregistrement du carnet de montage.".into(), problem: true });
            cx.notify();
            return;
        }
        let Some((path, text, book)) = self.montage_book() else { return };
        let mut book = match book {
            Ok(b) => b,
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
                return;
            }
        };
        if let Err(e) = change(&mut book) {
            self.notice = Some(Notice { text: e.into(), problem: true });
            cx.notify();
            return;
        }
        let base = if text.is_empty() { "# Montage\n".to_owned() } else { text };
        let next = book.write_into(&base);
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(s) = self.projets.montage.as_mut() {
            s.busy = true;
        }
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(s) = this.projets.montage.as_mut() {
                s.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: next, expected }, None, done, Some(release), window, cx);
    }

    /// Ajoute, remplace ou retire un élément (formulaire « Enregistrer » ou « Retirer »).
    pub(crate) fn save_montage_item(&mut self, track: Track, id: Option<String>, item: Value, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        let done = if remove { "Élément retiré" } else { "Carnet de montage enregistré" };
        self.commit_montage(
            move |book| {
                if remove {
                    let id = id.ok_or("Rouvre cette fiche depuis le carnet de montage actif.")?;
                    return if book.remove(&id) { Ok(()) } else { Err("Cet élément a déjà été retiré.".into()) };
                }
                match track {
                    Track::Markers => {
                        let m = montage::marker(&item)?;
                        if book.markers.iter().any(|k| k.id != m.id && k.at == m.at) {
                            return Err(montage::MARKER_TAKEN.into());
                        }
                        let at = book.markers.iter().position(|k| Some(&k.id) == id.as_ref());
                        upsert(&mut book.markers, at, m, 250)?;
                    }
                    Track::Shots => {
                        let s = montage::shot(&item)?;
                        let at = book.shots.iter().position(|k| Some(&k.id) == id.as_ref());
                        upsert(&mut book.shots, at, s, 250)?;
                    }
                    Track::Cuts | Track::Subtitles => {
                        let lane = if track == Track::Cuts { Lane::Cuts } else { Lane::Subtitles };
                        let s = montage::span(&item, lane)?;
                        let list = book.list_mut(lane).get_or_insert_with(Vec::new);
                        let at = list.iter().position(|k| Some(&k.id) == id.as_ref());
                        upsert(list, at, s, 120)?;
                    }
                }
                Ok(())
            },
            done,
            window,
            cx,
        );
    }

    /// « Avancer » (`up`) ou « Reculer » un extrait dans sa version.
    pub fn move_montage_cut(&mut self, id: &str, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let variant = self.projets.montage.as_ref().map_or("A", |s| s.variant);
        let id = id.to_owned();
        self.commit_montage(
            move |book| {
                let cuts = book.cuts.as_mut().ok_or("Aucun extrait à déplacer.")?;
                let same: Vec<usize> = cuts.iter().enumerate().filter(|(_, c)| c.variant == variant).map(|(i, _)| i).collect();
                let at = same.iter().position(|&i| cuts[i].id == id).ok_or("Cet extrait a déjà été retiré.")?;
                let other = if up { at.checked_sub(1) } else { Some(at + 1) }.and_then(|o| same.get(o)).ok_or("Cet extrait est déjà au bout.")?;
                cuts.swap(same[at], *other);
                Ok(())
            },
            "Extrait déplacé",
            window,
            cx,
        );
    }

    /// Texte de l’export demandé (chapitres ou sous-titres WebVTT) pour une vidéo de `duration` ms.
    pub fn montage_export(&self, chapters: bool, duration: i64) -> Result<String, String> {
        let (_, _, book) = self.montage_book().ok_or("Rouvre le carnet de montage.")?;
        let book = book?;
        if chapters {
            return montage::chapters(&book.markers, duration).map_err(str::to_owned);
        }
        let variant = self.projets.montage.as_ref().map_or("A", |s| s.variant);
        let segments = montage::segments(&book, variant, duration)?;
        montage::subtitles_vtt(book.list(Lane::Subtitles), &segments).map_err(str::to_owned)
    }

    pub(crate) fn run_montage_export(&mut self, chapters: bool, duration: i64, cx: &mut Context<Self>) {
        let text = match self.montage_export(chapters, duration) {
            Ok(t) => t,
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
                return;
            }
        };
        let title = self.projets.montage.as_ref().and_then(|s| Project::from_path(&s.project)).map(|p| p.title).unwrap_or_default();
        let name = format!("{} — {title}.vtt", if chapters { "Chapitres" } else { "Sous-titres" });
        let done = if chapters { "Chapitres exportés." } else { "Sous-titres exportés." };
        let dir = dirs_home();
        let answer = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok(()) => Notice { text: done.into(), problem: false },
                    Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_montage(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(project) = self.projets.montage.as_ref().and_then(|s| Project::from_path(&s.project)) else {
            return div().into_any_element();
        };
        let variant = self.projets.montage.as_ref().map_or("A", |s| s.variant);
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_montage(cx)));
        let header = div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Montage", cx)))
            .child(meta(project.title.clone(), cx));
        let page = div()
            .id("montage")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().child(back))
            .child(header);
        let Some((path, _, book)) = self.montage_book() else { return page.into_any_element() };
        let book = match book {
            Ok(b) => b,
            Err(e) => {
                return page
                    .child(div().text_size(px(15.)).text_color(t.negative).child(e))
                    .child(
                        div().flex().child(
                            button("ouvrir-carnet", "Ouvrir la note", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
        };
        let card = |id: &'static str, title: &'static str, cx: &mut Context<Self>| {
            let t = cx.theme().clone();
            div()
                .id(id)
                .p(space::S5)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(div().text_size(px(18.)).text_color(t.text).child(title))
        };
        let small = |text: &str, cx: &mut Context<Self>| div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(text.to_owned());
        let row = |id: (&'static str, usize), time: String, title: String, extra: Option<String>, cx: &mut Context<Self>| {
            let t = cx.theme().clone();
            div()
                .id(id)
                .min_h(px(36.))
                .flex()
                .items_center()
                .gap(space::S3)
                .child(div().w(px(104.)).flex_none().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(time))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(14.)).text_color(t.text).child(title))
                        .when_some(extra, |d, e| d.child(div().text_size(px(12.)).text_color(t.text_muted).child(e))),
                )
        };

        // Vidéo et repères.
        let mut markers = book.markers.clone();
        markers.sort_by_key(|m| m.at);
        let mut video = card("video-reperes", "Vidéo et repères", cx)
            .child(small("La lecture de la vidéo arrive dans une prochaine version. Place tes repères en secondes : ils servent aux chapitres.", cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(
                        button("ajouter-repere", "Ajouter un repère", ButtonKind::Primary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.edit_montage_item(Track::Markers, None, w, cx))),
                    )
                    .child(
                        button("exporter-chapitres", "Exporter les chapitres", ButtonKind::Secondary, cx).when(markers.is_empty(), |b| b.opacity(0.5)).when(
                            !markers.is_empty(),
                            |b| {
                                let guess = seconds_text(book.known_end() + 1000);
                                b.on_click(
                                    cx.listener(move |this, _, w, cx| this.open_form(Kind::MontageExport { chapters: true, duration: guess.clone() }, w, cx)),
                                )
                            },
                        ),
                    ),
            );
        if markers.is_empty() {
            video = video.child(small("Ajoute un repère pour retrouver un passage ou préparer les chapitres.", cx));
        }
        for (i, m) in markers.iter().enumerate() {
            let id = m.id.clone();
            video = video.child(
                row(("repere", i), montage::clock(m.at), m.title.clone(), None, cx).child(
                    button(("modifier-repere", i), "Modifier", ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Markers, Some(&id), w, cx))),
                ),
            );
        }

        // Liste de plans, groupée par lieu.
        let mut shots = card("liste-plans", "Liste de plans", cx).child(
            div().flex().child(
                button("ajouter-plan", "Ajouter un plan", ButtonKind::Secondary, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.edit_montage_item(Track::Shots, None, w, cx))),
            ),
        );
        if book.shots.is_empty() {
            shots = shots.child(small("Note les plans à tourner et la durée prévue de chacun.", cx));
        } else {
            let total: i64 = book.shots.iter().map(|s| s.length).sum();
            shots = shots.child(
                div()
                    .flex()
                    .gap(space::S2)
                    .text_size(px(14.))
                    .text_color(t.text_secondary)
                    .child(tr("Durée cible totale", cx))
                    .child(div().font_family(font::MONO).text_color(t.text).child(montage::clock(total))),
            );
            let mut places: Vec<(String, Vec<&montage::Shot>)> = Vec::new();
            for s in &book.shots {
                let place = if s.place.is_empty() { "Lieu à préciser".to_owned() } else { s.place.clone() };
                match places.iter_mut().find(|p| p.0 == place) {
                    Some(p) => p.1.push(s),
                    None => places.push((place, vec![s])),
                }
            }
            let mut n = 0;
            for (place, list) in places {
                shots = shots.child(div().pt(space::S2).text_size(px(13.)).text_color(t.text_muted).child(place));
                for s in list {
                    let id = s.id.clone();
                    let extra = (!s.keywords.is_empty()).then(|| s.keywords.clone());
                    shots = shots.child(
                        row(("plan", n), montage::clock(s.length), s.title.clone(), extra, cx).child(
                            button(("modifier-plan", n), "Modifier", ButtonKind::Ghost, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Shots, Some(&id), w, cx))),
                        ),
                    );
                    n += 1;
                }
            }
        }

        // Timeline du montage.
        let cuts = book.list(Lane::Cuts);
        let current: Vec<&montage::Span> = cuts.iter().filter(|c| c.variant == variant).collect();
        let mut versions =
            div().flex().items_center().gap(space::S1).child(div().pr(space::S1).text_size(px(13.)).text_color(t.text_secondary).child(tr("Version du montage", cx)));
        for (i, v) in ["A", "B"].into_iter().enumerate() {
            let chosen = v == variant;
            versions = versions.child(
                button(("version", i), format!("Version {v}"), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(chosen)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_montage_variant(i == 1, cx))),
            );
        }
        let lengths = if cuts.is_empty() {
            String::new()
        } else {
            ["A", "B"]
                .iter()
                .map(|v| {
                    let total: i64 = cuts.iter().filter(|c| c.variant == *v).map(|c| c.end - c.start).sum();
                    format!("Version {v} · {}", montage::clock(total))
                })
                .collect::<Vec<_>>()
                .join("  /  ")
        };
        let mut track = card("timeline", "Timeline du montage", cx).child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(space::S3)
                .child(versions)
                .child(
                    button("ajouter-extrait", "Ajouter un extrait", ButtonKind::Primary, cx)
                        .on_click(cx.listener(|this, _, w, cx| this.edit_montage_item(Track::Cuts, None, w, cx))),
                )
                .child(div().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(lengths)),
        );
        if current.is_empty() {
            track = track.child(small("Ajoute des extraits pour construire une coupe à partir de la vidéo.", cx));
        } else {
            let total: i64 = current.iter().map(|c| c.end - c.start).sum::<i64>().max(1);
            let mut bar = div().id("ordre-extraits").h(px(40.)).w_full().flex().gap(px(2.));
            for (i, c) in current.iter().enumerate() {
                let id = c.id.clone();
                let weight = ((c.end - c.start) as f32 / total as f32 * 100.).max(1.);
                let hover = t.hairline_strong;
                bar = bar.child(
                    div()
                        .id(("bloc-extrait", i))
                        .flex_grow(1.)
                        .flex_basis(gpui::relative(weight / 100.))
                        .min_w(px(24.))
                        .h_full()
                        .px(space::S2)
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .bg(t.raised)
                        .border_1()
                        .border_color(t.hairline)
                        .hover(move |s| s.border_color(hover))
                        .cursor_pointer()
                        .overflow_hidden()
                        .child(div().text_size(px(12.)).text_color(t.text_secondary).whitespace_nowrap().text_ellipsis().child(c.title.clone()))
                        .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Cuts, Some(&id), w, cx))),
                );
            }
            track = track.child(bar);
            let last = current.len() - 1;
            for (i, c) in current.iter().enumerate() {
                let (up, down, edit) = (c.id.clone(), c.id.clone(), c.id.clone());
                let mut r = row(("extrait", i), format!("{} – {}", montage::short(c.start), montage::short(c.end)), c.title.clone(), None, cx);
                // Emplacements fixes : « Avancer » et « Reculer » restent alignés d’une ligne à l’autre.
                let slot = || div().w(px(104.)).flex().justify_end();
                r = r.child(slot().when(i > 0, |d| {
                    d.child(
                        button(("avancer", i), "Avancer", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.move_montage_cut(&up, true, w, cx))),
                    )
                }));
                r = r.child(slot().when(i < last, |d| {
                    d.child(
                        button(("reculer", i), "Reculer", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.move_montage_cut(&down, false, w, cx))),
                    )
                }));
                track = track.child(
                    r.child(
                        button(("modifier-extrait", i), "Modifier", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Cuts, Some(&edit), w, cx))),
                    ),
                );
            }
        }
        let subs = book.list(Lane::Subtitles);
        track = track.child(div().pt(space::S3).text_size(px(15.)).text_color(t.text).child(tr("Sous-titres", cx))).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(
                    button("ajouter-sous-titre", "Ajouter un sous-titre", ButtonKind::Secondary, cx)
                        .on_click(cx.listener(|this, _, w, cx| this.edit_montage_item(Track::Subtitles, None, w, cx))),
                )
                .child(
                    button("exporter-sous-titres", "Exporter les sous-titres VTT", ButtonKind::Secondary, cx).when(subs.is_empty(), |b| b.opacity(0.5)).when(
                        !subs.is_empty(),
                        |b| {
                            let guess = seconds_text(book.known_end() + 1000);
                            b.on_click(
                                cx.listener(move |this, _, w, cx| this.open_form(Kind::MontageExport { chapters: false, duration: guess.clone() }, w, cx)),
                            )
                        },
                    ),
                ),
        );
        let mut sorted: Vec<&montage::Span> = subs.iter().collect();
        sorted.sort_by_key(|s| s.start);
        for (i, s) in sorted.iter().enumerate() {
            let id = s.id.clone();
            let rate = s.title.encode_utf16().count() as f64 * 1000. / (s.end - s.start) as f64;
            let rate = format!("{} car./s", format!("{:.1}", rate).trim_end_matches(".0").replace('.', ","));
            track = track.child(
                row(("sous-titre", i), format!("{} – {}", montage::short(s.start), montage::short(s.end)), s.title.clone(), Some(rate), cx).child(
                    button(("modifier-sous-titre", i), "Modifier", ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Subtitles, Some(&id), w, cx))),
                ),
            );
        }

        let wide = f32::from(window.viewport_size().width) >= 1180.;
        let top = if wide {
            div().flex().items_start().gap(space::S4).child(div().flex_1().child(video)).child(div().flex_1().child(shots))
        } else {
            div().flex().flex_col().gap(space::S4).child(video).child(shots)
        };
        page.child(top).child(track).into_any_element()
    }
}

/// Remplace l’élément `at` ou ajoute le nouveau, dans la limite de la piste.
fn upsert<T>(list: &mut Vec<T>, at: Option<usize>, item: T, max: usize) -> Result<(), String> {
    match at {
        Some(i) => list[i] = item,
        None if list.len() >= max => return Err("Le carnet a atteint sa limite pour cette piste.".into()),
        None => list.push(item),
    }
    Ok(())
}

pub(crate) fn dirs_home() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(std::path::PathBuf::from).unwrap_or_else(|| ".".into())
}
