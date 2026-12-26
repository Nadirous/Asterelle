//! « Ouvrir le montage » d’un projet vidéo : repères et chapitres, timeline des extraits A/B, titres,
//! sous-titres et coupe depuis les paroles, tous gardés dans `Montage.md` au format de la 0.8.2.

use std::collections::HashSet;
use std::path::Path;

use asterelle_studios::montage::{self, Book, Kind as Lane, Segment, Span};
use asterelle_studios::{levels, montage_shoot};
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta, segmented};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, Role, Stateful, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::{Value, json};

use crate::actions::{AfterOp, Op};
use crate::forms::{Choice, Kind, Submit, Track};
use crate::album::AlbumState;
use crate::studio_son::SoundState;
use crate::tournage::ShootState;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub(crate) struct MontageState {
    pub project: String,
    /// Version affichée de la timeline : « A » ou « B ».
    pub variant: &'static str,
    /// Une écriture du carnet est en cours.
    pub busy: bool,
    pub tab: Tab,
    pub shoot: ShootState,
    pub album: AlbumState,
    pub sound: SoundState,
    /// « Couper depuis les paroles » ouvert.
    pub words: Option<Words>,
}

/// Onglets du montage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Cut,
    Shoot,
    Photos,
    Sound,
}

impl Tab {
    pub const ALL: [(Tab, &'static str); 4] = [(Tab::Cut, "Montage"), (Tab::Shoot, "Tournage"), (Tab::Photos, "Photos"), (Tab::Sound, "Son")];
}

/// Passages d’une transcription à retirer de la version affichée.
#[derive(Default)]
pub(crate) struct Words {
    pub cues: Vec<Span>,
    pub picked: HashSet<String>,
    /// Accord pour remplacer les extraits de l’autre version.
    pub replace: bool,
    pub error: Option<String>,
}

const ANCHORS: [(&str, &str); 3] = [("center", "Centre"), ("lower", "Bas de l’image"), ("upper", "Haut de l’image")];
const STYLES: [(&str, &str); 3] = [("dark", "Clair sur fond sombre"), ("light", "Sombre sur fond clair"), ("color", "Bandeau de couleur")];
const IMAGE_BYTES: u64 = 400_000;
const BAD_IMAGE: &str = "Choisis un visuel PNG, JPEG ou WebP de 400 Ko maximum.";
const FULL: &str = "La timeline contient déjà trop d’extraits pour ajouter cette version.";

/// Autre version du montage, où va la coupe faite depuis les paroles.
fn other(variant: &str) -> &'static str {
    if variant == "A" { "B" } else { "A" }
}

fn choice(title: &str, list: &[(&str, &str)], selected: &str) -> Choice {
    Choice {
        title: title.into(),
        options: list.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect(),
        selected: list.iter().position(|(k, _)| *k == selected).unwrap_or(0),
    }
}

/// Fiche remplie d’un titre à incruster.
pub(crate) fn build_title(id: &str, base: &Value, fields: &[(String, String)], remove: bool) -> Result<Submit, String> {
    let old = (!id.is_empty()).then(|| id.to_owned());
    if remove {
        return Ok(Submit::Montage { track: Track::Titles, id: old, item: Value::Null, remove: true });
    }
    let mut item = json!({ "id": old.clone().unwrap_or_else(levels::fresh_id), "image": base["image"].as_str().unwrap_or("") });
    for (k, v) in fields {
        item[k] = if matches!(k.as_str(), "start" | "end") { montage::seconds(v)?.into() } else { v.clone().into() };
    }
    montage::span(&item, Lane::Titles)?;
    Ok(Submit::Montage { track: Track::Titles, id: old, item, remove: false })
}

/// Carte de l’atelier : titre à gauche, action à droite.
pub(crate) fn section(id: &'static str, title: &'static str, action: Option<AnyElement>, cx: &gpui::App) -> Stateful<Div> {
    let t = cx.theme();
    div().id(id).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3).child(
        div()
            .min_h(px(40.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(space::S2)
            .child(div().text_size(px(18.)).text_color(t.text).child(tr(title, cx)))
            .children(action),
    )
}

fn seconds_text(ms: i64) -> String {
    let s = format!("{:.3}", ms as f64 / 1000.);
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

impl Shell {
    pub fn open_montage(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        self.projets.montage = Some(MontageState { project: project.to_owned(), variant: "A", busy: false, tab: Tab::Cut, shoot: ShootState::new(cx), album: AlbumState::default(), sound: SoundState::new(cx), words: None });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_montage(&mut self, cx: &mut Context<Self>) {
        self.leave_sound(cx);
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

    pub fn show_montage_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.leave_sound(cx);
        if let Some(s) = self.projets.montage.as_mut() {
            s.tab = tab;
        }
        cx.notify();
    }

    /// Fiche d’un titre à incruster, neuf ou existant.
    fn edit_title(&mut self, book: &Book, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let old = id.and_then(|id| book.list(Lane::Titles).iter().find(|s| s.id == id));
        if id.is_some() && old.is_none() {
            return;
        }
        let extra = |key: &str| old.and_then(|s| s.extra.get(key)).and_then(Value::as_str).unwrap_or("").to_owned();
        let values = [
            ("title", "Titre", old.map(|s| s.title.clone()).unwrap_or_default()),
            ("start", "Début (s)", seconds_text(old.map_or(0, |s| s.start))),
            ("end", "Fin (s)", seconds_text(old.map_or(3000, |s| s.end))),
            ("secondary", "Nom ou complément", extra("secondary")),
            ("date", "Date affichée", extra("date")),
        ];
        let kind = Kind::Venture {
            op: "montage-titre",
            tool: "",
            id: old.map(|s| s.id.clone()).unwrap_or_default(),
            title: "Titre à incruster".into(),
            values: values.into_iter().map(|(k, l, v)| (k.to_owned(), l.to_owned(), v, false)).collect(),
            choices: vec![("anchor".into(), choice("Placement", &ANCHORS, &extra("anchor"))), ("style".into(), choice("Apparence", &STYLES, &extra("style")))],
            notes: vec![],
            confirm: "Enregistrer".into(),
            removable: old.is_some(),
            base: Box::new(json!({ "image": extra("image") })),
            today: String::new(),
        };
        self.open_form(kind, window, cx);
    }

    /// Visuel d’un titre, gardé dans le carnet ; `None` le retire.
    pub fn set_title_image(&mut self, id: &str, path: Option<&Path>, window: &mut Window, cx: &mut Context<Self>) {
        let image = match path {
            None => String::new(),
            Some(p) => {
                let small = std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= IMAGE_BYTES);
                match small.then(|| std::fs::read(p).ok()).flatten().ok_or(BAD_IMAGE).and_then(|b| montage_shoot::data_url(&b).ok_or(BAD_IMAGE)) {
                    Ok(i) => i,
                    Err(e) => return self.tell(e, true, cx),
                }
            }
        };
        let id = id.to_owned();
        self.commit_montage(
            move |book| {
                let title = book.titles.as_mut().and_then(|l| l.iter_mut().find(|s| s.id == id)).ok_or("Ce titre a déjà été retiré.")?;
                match image.is_empty() {
                    true => title.extra.remove("image"),
                    false => title.extra.insert("image".into(), image.into()),
                };
                Ok(())
            },
            "Carnet de montage enregistré",
            window,
            cx,
        );
    }

    fn pick_title_image(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, w, cx| this.set_title_image(&id, Some(&path), w, cx));
        })
        .detach();
    }

    /// Durée de la vidéo, ou la fin la plus tardive connue tant qu’aucune vidéo n’est ouverte.
    fn montage_length(&self, book: &Book) -> i64 {
        let words = self.projets.montage.as_ref().and_then(|s| s.words.as_ref()).and_then(|w| w.cues.iter().map(|c| c.end).max()).unwrap_or(0);
        book.known_end().max(words).max(1)
    }

    /// Ouvre « Couper depuis les paroles », ou le referme.
    pub fn toggle_words(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.montage.as_mut() {
            s.words = if s.words.is_some() { None } else { Some(Words::default()) };
        }
        cx.notify();
    }

    fn show_cues(&mut self, cues: Result<Vec<Span>, String>, cx: &mut Context<Self>) {
        if let Some(w) = self.projets.montage.as_mut().and_then(|s| s.words.as_mut()) {
            w.picked.clear();
            (w.cues, w.error) = match cues {
                Ok(c) => (c, None),
                Err(e) => (vec![], Some(e)),
            };
        }
        cx.notify();
    }

    /// Transcription SRT ou VTT choisie sur le disque.
    pub fn load_transcript(&mut self, path: &Path, cx: &mut Context<Self>) {
        let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= 500_000);
        let cues = if small {
            std::fs::read(path).map_err(|_| montage::BAD_TRANSCRIPT.to_owned()).and_then(|b| montage::transcript(&String::from_utf8_lossy(&b)).map_err(str::to_owned))
        } else {
            Err("Choisis un fichier SRT ou VTT de 500 Ko maximum.".to_owned())
        };
        self.show_cues(cues, cx);
    }

    pub fn use_subtitles_as_words(&mut self, cx: &mut Context<Self>) {
        if let Some((_, _, Ok(book))) = self.montage_book() {
            let mut cues = book.list(Lane::Subtitles).to_vec();
            cues.sort_by_key(|c| c.start);
            self.show_cues(Ok(cues), cx);
        }
    }

    fn pick_transcript(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| this.load_transcript(&path, cx));
        })
        .detach();
    }

    pub fn toggle_word(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(w) = self.projets.montage.as_mut().and_then(|s| s.words.as_mut())
            && !w.picked.remove(id)
        {
            w.picked.insert(id.to_owned());
        }
        cx.notify();
    }

    pub fn allow_words_replace(&mut self, cx: &mut Context<Self>) {
        if let Some(w) = self.projets.montage.as_mut().and_then(|s| s.words.as_mut()) {
            w.replace = !w.replace;
        }
        cx.notify();
    }

    /// Coupe obtenue en retirant les passages cochés de la version affichée.
    pub fn words_cut(&self, book: &Book) -> Result<Vec<Span>, String> {
        let s = self.projets.montage.as_ref().ok_or("Rouvre le carnet de montage.")?;
        let w = s.words.as_ref().ok_or("Rouvre la transcription.")?;
        let segments = montage::segments(book, s.variant, self.montage_length(book))?;
        let picked: Vec<(i64, i64)> = w.cues.iter().filter(|c| w.picked.contains(&c.id)).map(|c| (c.start, c.end)).collect();
        Ok(montage::cut_words(&segments, &picked, other(s.variant), levels::fresh_id)?)
    }

    /// Écrit la coupe dans l’autre version ; la version de départ est gardée telle quelle.
    pub fn create_words_cut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        let (Some(s), next) = (self.projets.montage.as_ref(), self.words_cut(&book)) else { return };
        let (variant, target) = (s.variant, other(s.variant));
        let next = match next {
            Ok(n) => n,
            Err(e) => return self.tell(e, true, cx),
        };
        if book.list(Lane::Cuts).iter().any(|c| c.variant == target) && !s.words.as_ref().is_some_and(|w| w.replace) {
            return self.tell(format!("Accepte de remplacer les extraits de la version {target}."), true, cx);
        }
        let length = self.montage_length(&book);
        self.commit_montage(
            move |book| {
                let kept = match book.list(Lane::Cuts).is_empty() {
                    true => montage::segments(book, variant, length)?
                        .into_iter()
                        .map(|Segment { start, end, title }| montage::span(&json!({ "id": levels::fresh_id(), "title": title, "start": start, "end": end, "variant": variant }), Lane::Cuts))
                        .collect::<Result<Vec<_>, _>>()?,
                    false => book.list(Lane::Cuts).iter().filter(|c| c.variant != target).cloned().collect(),
                };
                if kept.len() + next.len() > 120 {
                    return Err(FULL.into());
                }
                book.cuts = Some(kept.into_iter().chain(next).collect());
                Ok(())
            },
            "Coupe créée depuis les paroles",
            window,
            cx,
        );
        if let Some(s) = self.projets.montage.as_mut() {
            s.variant = target;
            s.words = None;
        }
    }

    /// Ouvre le formulaire d’un élément, neuf ou existant (`id`).
    pub fn edit_montage_item(&mut self, track: Track, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        if track == Track::Titles {
            return self.edit_title(&book, id, window, cx);
        }
        let variant_b = self.projets.montage.as_ref().is_some_and(|s| s.variant == "B");
        let values = match (track, id) {
            (Track::Markers, Some(id)) => book.markers.iter().find(|m| m.id == id).map(|m| vec![m.title.clone(), seconds_text(m.at)]),
            (Track::Shots, Some(id)) => {
                book.shots.iter().find(|s| s.id == id).map(|s| vec![s.title.clone(), seconds_text(s.length), s.place.clone(), s.keywords.clone()])
            }
            (Track::Cuts | Track::Subtitles | Track::Titles, Some(id)) => {
                let lane = if track == Track::Cuts { Lane::Cuts } else { Lane::Subtitles };
                book.list(lane).iter().find(|s| s.id == id).map(|s| vec![s.title.clone(), seconds_text(s.start), seconds_text(s.end)])
            }
            (Track::Markers, None) => Some(vec![String::new(), "0".into()]),
            (Track::Shots, None) => Some(vec![String::new(), "5".into()]),
            (Track::Cuts, None) => Some(vec![String::new(), "0".into(), "5".into()]),
            (Track::Subtitles | Track::Titles, None) => Some(vec![String::new(), "0".into(), "3".into()]),
        };
        let Some(values) = values else { return };
        let variant_b = match (track, id) {
            (Track::Cuts, Some(id)) => book.list(Lane::Cuts).iter().any(|c| c.id == id && c.variant == "B"),
            _ => variant_b,
        };
        self.open_form(Kind::Montage { track, id: id.map(str::to_owned), values, variant_b }, window, cx);
    }

    /// Écrit le carnet modifié par `change`, jamais par-dessus une version plus récente.
    pub(crate) fn commit_montage(&mut self, change: impl FnOnce(&mut Book) -> Result<(), String>, done: &'static str, window: &mut Window, cx: &mut Context<Self>) {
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
                    Track::Cuts | Track::Subtitles | Track::Titles => {
                        let lane = match track {
                            Track::Cuts => Lane::Cuts,
                            Track::Titles => Lane::Titles,
                            _ => Lane::Subtitles,
                        };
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
        let tab = self.projets.montage.as_ref().map_or(Tab::Cut, |s| s.tab);
        let tabs = Tab::ALL.into_iter().enumerate().map(|(i, (tab, label))| (label.into(), div().id(("onglet-montage", i)).on_click(cx.listener(move |this, _, _, cx| this.show_montage_tab(tab, cx))))).collect::<Vec<_>>();
        let page = page.child(div().flex().child(segmented("onglets-montage", tabs, Tab::ALL.iter().position(|t| t.0 == tab).unwrap_or(0), cx)));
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
        let wide = f32::from(window.viewport_size().width) >= 1180.;
        if tab == Tab::Shoot {
            let cards = self.render_shoot(&book, wide, cx);
            return page.children(cards).into_any_element();
        }
        if tab == Tab::Photos {
            let cards = self.render_album(&book, wide, window, cx);
            return page.children(cards).into_any_element();
        }
        if tab == Tab::Sound {
            let cards = self.render_sound(wide, cx);
            return page.children(cards).into_any_element();
        }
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
        let ready = !markers.is_empty();
        let mut video = section("video-reperes", "Vidéo et repères", None, cx)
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
                    .child(button("exporter-chapitres", "Exporter les chapitres", ButtonKind::Secondary, cx).when(!ready, |b| b.opacity(0.5)).when(ready, |b| {
                        let guess = seconds_text(book.known_end() + 1000);
                        b.on_click(cx.listener(move |this, _, w, cx| this.open_form(Kind::MontageExport { chapters: true, duration: guess.clone() }, w, cx)))
                    })),
            );
        if !ready {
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
        let paroles = button("paroles", "Couper depuis les paroles", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.toggle_words(cx)));
        let mut track = section("timeline", "Timeline du montage", Some(paroles.into_any_element()), cx).child(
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
        // Titres et sous-titres.
        let subs = book.list(Lane::Subtitles);
        let has_subs = !subs.is_empty();
        let mut texts = section("titres-sous-titres", "Titres et sous-titres", None, cx).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(
                    button("ajouter-titre", "Ajouter un titre", ButtonKind::Secondary, cx)
                        .on_click(cx.listener(|this, _, w, cx| this.edit_montage_item(Track::Titles, None, w, cx))),
                )
                .child(
                    button("ajouter-sous-titre", "Ajouter un sous-titre", ButtonKind::Secondary, cx)
                        .on_click(cx.listener(|this, _, w, cx| this.edit_montage_item(Track::Subtitles, None, w, cx))),
                )
                .child(button("exporter-sous-titres", "Exporter les sous-titres VTT", ButtonKind::Ghost, cx).when(!has_subs, |b| b.opacity(0.5)).when(has_subs, |b| {
                    let guess = seconds_text(book.known_end() + 1000);
                    b.on_click(cx.listener(move |this, _, w, cx| this.open_form(Kind::MontageExport { chapters: false, duration: guess.clone() }, w, cx)))
                })),
        );
        let mut titles: Vec<&Span> = book.list(Lane::Titles).iter().collect();
        titles.sort_by_key(|s| s.start);
        for (i, s) in titles.iter().enumerate() {
            let (edit, image) = (s.id.clone(), s.id.clone());
            let extra = |key: &str| s.extra.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
            let has_image = !extra("image").is_empty();
            let place = ANCHORS.iter().find(|a| a.0 == extra("anchor")).map_or("", |a| a.1);
            let detail = [extra("secondary"), extra("date"), place.to_owned()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ");
            texts = texts.child(
                row(("titre", i), format!("{} – {}", montage::short(s.start), montage::short(s.end)), s.title.clone(), Some(detail), cx)
                    .child(if has_image {
                        button(("visuel-titre", i), "Retirer le visuel", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.set_title_image(&image, None, w, cx)))
                    } else {
                        button(("visuel-titre", i), "Choisir un visuel", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.pick_title_image(image.clone(), w, cx)))
                    })
                    .child(
                        button(("modifier-titre", i), "Modifier", ButtonKind::Ghost, cx)
                            .aria_label(format!("Modifier {}", s.title))
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Titles, Some(&edit), w, cx))),
                    ),
            );
        }
        let mut sorted: Vec<&Span> = subs.iter().collect();
        sorted.sort_by_key(|s| s.start);
        for (i, s) in sorted.iter().enumerate() {
            let id = s.id.clone();
            let rate = s.title.encode_utf16().count() as f64 * 1000. / (s.end - s.start) as f64;
            let rate = format!("{} car./s", format!("{:.1}", rate).trim_end_matches(".0").replace('.', ","));
            texts = texts.child(
                row(("sous-titre", i), format!("{} – {}", montage::short(s.start), montage::short(s.end)), s.title.clone(), Some(rate), cx).child(
                    button(("modifier-sous-titre", i), "Modifier", ButtonKind::Ghost, cx)
                        .aria_label(format!("Modifier {}", s.title))
                        .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Subtitles, Some(&id), w, cx))),
                ),
            );
        }
        if titles.is_empty() && !has_subs {
            texts = texts.child(small("Un titre s’incruste dans l’image, un sous-titre suit les paroles", cx));
        }

        let words = self.words_card(&book, cx);
        let top = if wide {
            div().flex().items_start().gap(space::S4).child(div().flex_1().min_w(px(0.)).child(video)).child(div().flex_1().min_w(px(0.)).child(texts))
        } else {
            div().flex().flex_col().gap(space::S4).child(video).child(texts)
        };
        page.child(top).child(track).children(words).into_any_element()
    }

    /// « Couper depuis les paroles » : passages à cocher, aperçu de la coupe, création.
    fn words_card(&self, book: &Book, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = cx.theme().clone();
        let s = self.projets.montage.as_ref()?;
        let w = s.words.as_ref()?;
        let target = other(s.variant);
        let close = button("fermer-paroles", "Fermer", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.toggle_words(cx)));
        let mut card = section("couper-paroles", "Couper depuis les paroles", Some(close.into_any_element()), cx)
            .child(self.quiet(format!("Coche les passages à retirer de la version {}. La coupe obtenue sera dans la version {target}.", s.variant), cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(button("choisir-transcription", "Choisir une transcription", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.pick_transcript(cx))))
                    .when(!book.list(Lane::Subtitles).is_empty(), |d| {
                        d.child(
                            button("paroles-sous-titres", "Utiliser les sous-titres du carnet", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(|this, _, _, cx| this.use_subtitles_as_words(cx))),
                        )
                    }),
            );
        if let Some(e) = &w.error {
            return Some(card.child(div().text_size(px(14.)).text_color(t.negative).child(e.clone())));
        }
        if w.cues.is_empty() {
            return Some(card.child(self.quiet(tr("Fichier SRT ou VTT, 500 Ko au plus", cx), cx)));
        }
        let rows: Vec<_> = w
            .cues
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let id = c.id.clone();
                let on = w.picked.contains(&c.id);
                let hover = t.raised;
                div()
                    .id(("passage", i))
                    .role(Role::CheckBox)
                    .aria_label(c.title.clone())
                    .aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
                    .tab_index(0)
                    .focus_visible(|s| s.bg(hover))
                    .px(space::S2)
                    .min_h(px(36.))
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent_ink } else { t.text_muted }))
                    .child(div().w(px(56.)).flex_none().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(montage::short(c.start)))
                    .child(div().flex_1().min_w(px(0.)).text_size(px(14.)).text_color(if on { t.text_muted } else { t.text }).when(on, |d| d.line_through()).child(c.title.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_word(&id, cx)))
            })
            .collect();
        card = card.child(div().id("liste-passages").max_h(px(320.)).overflow_y_scroll().flex().flex_col().children(rows));
        let occupied = book.list(Lane::Cuts).iter().any(|c| c.variant == target);
        if occupied {
            card = card.child(
                button("remplacer-version", format!("Remplacer les extraits de la version {target}"), ButtonKind::Ghost, cx)
                    .child(icon(if w.replace { Icon::SquareCheck } else { Icon::Square }, 16., if w.replace { t.accent_ink } else { t.text_muted }))
                    .flex_row_reverse()
                    .justify_end()
                    .ml(px(-16.))
                    .on_click(cx.listener(|this, _, _, cx| this.allow_words_replace(cx))),
            );
        }
        let preview = if w.picked.is_empty() { Err(format!("{} passages chargés", w.cues.len())) } else { self.words_cut(book) };
        let ready = preview.is_ok() && (!occupied || w.replace);
        let status = match &preview {
            Ok(p) => {
                let total: i64 = p.iter().map(|c| c.end - c.start).sum();
                format!("{} extraits conservés, {}", p.len(), montage::clock(total))
            }
            Err(e) => e.clone(),
        };
        let create = button("creer-coupe", format!("Créer la coupe {target}"), ButtonKind::Primary, cx);
        let create = if ready { create.on_click(cx.listener(|this, _, w, cx| this.create_words_cut(w, cx))) } else { create.opacity(0.5) };
        Some(card.child(div().flex().flex_wrap().items_center().gap(space::S3).child(create).child(div().text_size(px(13.)).text_color(t.text_secondary).child(status))))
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
