//! « Photos » du montage : planche de photos locales, tri, retouche et comparaison de netteté.
//! Les images restent dans leurs fichiers ; seules les notes prises vont dans `Montage.md`.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use asterelle_studios::montage::Book;
use asterelle_studios::montage_photos::{self as photos, FLAGS, Photo, RATIOS, Settings};
use asterelle_ui::assets::TITLE_FONT;
use asterelle_ui::components::{ButtonKind, button, meta, segmented};
use asterelle_ui::langue::tr;
use asterelle_ui::theme::ActiveTheme;
use asterelle_ui::theme::{radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Bounds, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, PathPromptOptions, Pixels, Point, RenderImage,
    SharedString, Stateful, StatefulInteractiveElement, Styled, StyledImage, Window, canvas, div, img, px,
};
use image::RgbaImage;

use crate::Shell;
use crate::curseur::{Place, Range, labelled, slider};
use crate::montage::section;
use crate::tournage::frame;

/// Côté de l’image de travail, comme dans la 0.8.2.
const WORK: u32 = 1150;
const EXPORT: u32 = 3200;

/// Photo ajoutée à la planche.
pub struct Entry {
    pub id: String,
    pub name: String,
    path: PathBuf,
    thumb: RgbaImage,
    picture: Option<Arc<RenderImage>>,
}

/// Photo ouverte dans la retouche.
pub struct Opened {
    pub id: String,
    image: Arc<RgbaImage>,
    pub draft: Settings,
    pub stars: i64,
    pub flag: &'static str,
    pub original: bool,
    /// Le prochain clic sur l’image prélève la balance des blancs.
    pub sampling: bool,
    pub message: SharedString,
    picture: Option<Arc<RenderImage>>,
    view: Rc<Cell<Bounds<Pixels>>>,
    bars: [Place; 8],
    pub compare: Option<Compare>,
}

/// Même zone de deux photos, côte à côte.
pub struct Compare {
    pub peer: String,
    images: Option<Arc<(RgbaImage, RgbaImage)>>,
    /// Point comparé, en pour cent, et zoom de 1 à 7.
    pub at: [f64; 3],
    zones: Vec<(Arc<RenderImage>, f64)>,
}

#[derive(Default)]
pub struct AlbumState {
    pub entries: Vec<Entry>,
    pub best_first: bool,
    /// Couleur de tri montrée ; toutes les photos sinon.
    pub flag: Option<&'static str>,
    pub open: Option<Opened>,
    pub busy: bool,
    /// Images remplacées, à retirer de la mémoire graphique au prochain rendu.
    old: Vec<Arc<RenderImage>>,
}

fn label(list: &[(&'static str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|(k, _)| *k == id).map_or("", |(_, l)| *l)
}

/// Nom du fichier sans son extension ni caractère interdit.
pub(crate) fn visible(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| if s.is_empty() { name } else { s });
    stem.chars().map(|c| if "<>:\"|?*\\/".contains(c) || c.is_control() { '-' } else { c }).collect()
}

fn read_photo(path: &Path, max: u32) -> Option<RgbaImage> {
    photos::open(&std::fs::read(path).ok()?, max)
}

/// Lit un fichier pour la planche : sa référence, son nom et sa vignette.
fn entry(path: PathBuf) -> Option<(String, String, PathBuf, RgbaImage)> {
    let data = std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= photos::FILE_BYTES)?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let changed = data.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    let thumb = photos::thumbnail(&read_photo(&path, WORK)?);
    Some((photos::reference(&name, data.len(), changed), name, path, thumb))
}

impl Shell {
    fn album(&mut self) -> Option<&mut AlbumState> {
        self.projets.montage.as_mut().map(|s| &mut s.album)
    }

    fn opened(&mut self) -> Option<&mut Opened> {
        self.album()?.open.as_mut()
    }

    /// Notes prises sur une photo, ou celles d’une photo neuve.
    fn photo_notes(book: &Book, id: &str) -> Photo {
        photos::read(book.photos.as_ref()).ok().and_then(|l| l.into_iter().find(|p| p.id == id)).unwrap_or_else(|| Photo::new(id))
    }

    /// Ajoute des photos à la planche ; les fichiers illisibles ou en trop sont comptés.
    pub fn add_photos(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(a) = self.album().filter(|a| !a.busy) else { return };
        a.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (mut added, mut ignored) = (0, 0);
            for path in paths {
                let read = cx.background_executor().spawn(async move { entry(path) }).await;
                let kept = this.update(cx, |this, cx| {
                    let Some(a) = this.album() else { return None };
                    let Some((id, name, path, thumb)) = read else { return Some(false) };
                    if a.entries.iter().any(|e| e.id == id) {
                        return Some(true);
                    }
                    if a.entries.len() >= photos::ALBUM {
                        return Some(false);
                    }
                    let picture = frame(thumb.clone());
                    a.entries.push(Entry { id, name, path, thumb, picture });
                    cx.notify();
                    added += 1;
                    Some(true)
                });
                match kept {
                    Ok(Some(true)) => {}
                    Ok(Some(false)) => ignored += 1,
                    _ => return,
                }
            }
            let _ = this.update(cx, |this, cx| {
                if let Some(a) = this.album() {
                    a.busy = false;
                }
                let plural = |n: i32| if n > 1 { "s" } else { "" };
                let mut text = format!("{added} photo{} ajoutée{}", plural(added), plural(added));
                if ignored > 0 {
                    text += &format!(", {ignored} fichier{} ignoré{} : format, taille ou planche pleine", plural(ignored), plural(ignored));
                }
                this.tell(text, ignored > 0, cx);
            });
        })
        .detach();
    }

    fn pick_photos(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let _ = this.update(cx, |this, cx| this.add_photos(paths, cx));
        })
        .detach();
    }

    /// Photos montrées, dans l’ordre choisi, avec leurs notes.
    pub fn shown_photos(&self, book: &Book) -> Vec<(usize, Photo)> {
        let Some(a) = self.projets.montage.as_ref().map(|s| &s.album) else { return vec![] };
        let notes = photos::read(book.photos.as_ref()).unwrap_or_default();
        let mut rows: Vec<(usize, Photo)> = a
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (i, notes.iter().find(|p| p.id == e.id).cloned().unwrap_or_else(|| Photo::new(&e.id))))
            .filter(|(_, p)| a.flag.is_none_or(|f| f == p.flag))
            .collect();
        let name = |i: usize| asterelle_search::fold(&a.entries[i].name);
        rows.sort_by(|(i, p), (j, q)| if a.best_first { q.stars.cmp(&p.stars) } else { std::cmp::Ordering::Equal }.then_with(|| name(*i).cmp(&name(*j))));
        rows
    }

    /// Ouvre une photo dans la retouche.
    pub fn open_photo(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        let Some(path) = self.album().and_then(|a| a.entries.iter().find(|e| e.id == id).map(|e| e.path.clone())) else { return };
        let id = id.to_owned();
        cx.spawn(async move |this, cx| {
            let image = cx.background_executor().spawn(async move { read_photo(&path, WORK) }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(image) = image else { return this.tell("Cette photo est illisible", true, cx) };
                let Photo { stars, flag, settings, .. } = Self::photo_notes(&book, &id);
                let Some(a) = this.album() else { return };
                if let Some(o) = a.open.take() {
                    a.old.extend(o.picture);
                }
                a.open = Some(Opened {
                    id,
                    image: Arc::new(image),
                    draft: settings,
                    stars,
                    flag,
                    original: false,
                    sampling: false,
                    message: SharedString::default(),
                    picture: None,
                    view: Rc::default(),
                    bars: Default::default(),
                    compare: None,
                });
                this.paint_photo(cx);
            });
        })
        .detach();
    }

    /// Redessine l’aperçu avec les réglages du moment.
    fn paint_photo(&mut self, cx: &mut Context<Self>) {
        if let Some(a) = self.album()
            && let Some(o) = a.open.as_mut()
        {
            let settings = if o.original { Settings::default() } else { o.draft.clone() };
            let next = frame(photos::render(&o.image, &settings, 960));
            a.old.extend(std::mem::replace(&mut o.picture, next));
        }
        cx.notify();
    }

    /// Change un réglage de la retouche et montre le résultat.
    pub fn set_photo(&mut self, change: impl FnOnce(&mut Opened), cx: &mut Context<Self>) {
        if let Some(o) = self.opened() {
            o.message = SharedString::default();
            change(o);
        }
        self.paint_photo(cx);
    }

    /// Prélève la balance des blancs au point cliqué, donné entre 0 et 1 dans l’aperçu.
    pub fn sample_white(&mut self, (x, y): (f64, f64), cx: &mut Context<Self>) {
        self.set_photo(
            |o| {
                if !std::mem::take(&mut o.sampling) {
                    return;
                }
                let f = photos::crop(o.image.width(), o.image.height(), &o.draft);
                o.draft.white = photos::white_gains(photos::sample(&o.image, f.x + f.w * x, f.y + f.h * y));
                o.message = "Balance des blancs corrigée à partir de la zone choisie".into();
            },
            cx,
        );
    }

    /// Note la photo ouverte dans le carnet ; les anciens réglages restent dans ses versions.
    pub fn save_photo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(o) = self.opened() else { return };
        let (id, stars, flag, settings) = (o.id.clone(), o.stars, o.flag, o.draft.clone());
        self.commit_montage(
            move |book| {
                let mut list = photos::read(book.photos.as_ref())?;
                photos::save(&mut list, &id, stars, flag, settings)?;
                book.photos = Some(photos::write(&list));
                Ok(())
            },
            "Photo enregistrée",
            window,
            cx,
        );
    }

    /// Charge une version gardée ; elle n’est notée qu’à l’enregistrement.
    pub fn restore_photo(&mut self, version: usize, cx: &mut Context<Self>) {
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        let Some(id) = self.opened().map(|o| o.id.clone()) else { return };
        let Some(old) = Self::photo_notes(&book, &id).history.get(version).cloned() else { return };
        self.set_photo(
            |o| {
                (o.draft, o.original) = (old, false);
                o.message = "Version précédente chargée. Enregistre pour la garder.".into();
            },
            cx,
        );
    }

    /// Photo retouchée en pleine taille, au plus 3 200 pixels de côté.
    fn export_photo(&mut self, cx: &mut Context<Self>) {
        let Some(a) = self.album() else { return };
        let Some(o) = &a.open else { return };
        let Some(e) = a.entries.iter().find(|e| e.id == o.id) else { return };
        let (path, settings, name) = (e.path.clone(), o.draft.clone(), format!("{} - retouche.png", visible(&e.name)));
        cx.spawn(async move |this, cx| {
            let bytes = cx.background_executor().spawn(async move { retouched(&path, &settings) }).await;
            let _ = this.update(cx, |this, cx| match bytes {
                Some(b) => this.save_export(name, b, "Retouche exportée", cx),
                None => this.tell("Cette photo est illisible", true, cx),
            });
        })
        .detach();
    }

    /// Planche PNG des photos montrées.
    pub fn contact_sheet(&self, book: &Book) -> Option<Vec<u8>> {
        let a = &self.projets.montage.as_ref()?.album;
        let shown = self.shown_photos(book);
        let cells: Vec<photos::Cell> =
            shown.iter().map(|(i, p)| photos::Cell { thumb: &a.entries[*i].thumb, name: &a.entries[*i].name, stars: p.stars, flag: p.flag }).collect();
        photos::png(&photos::contact(&cells, TITLE_FONT)?)
    }

    /// Ouvre la comparaison de netteté avec une autre photo, ou la ferme.
    pub fn compare_photo(&mut self, peer: Option<String>, cx: &mut Context<Self>) {
        let Some(a) = self.album() else { return };
        let Some(o) = a.open.as_mut() else { return };
        let at = o.compare.as_ref().map_or([50., 50., 3.], |c| c.at);
        if let Some(c) = o.compare.take() {
            a.old.extend(c.zones.into_iter().map(|z| z.0));
        }
        cx.notify();
        let Some(peer) = peer else { return };
        let path = |id: &str| a.entries.iter().find(|e| e.id == id).map(|e| e.path.clone());
        let (Some(first), Some(second)) = (path(&o.id), path(&peer)) else { return };
        o.compare = Some(Compare { peer: peer.clone(), images: None, at, zones: vec![] });
        cx.spawn(async move |this, cx| {
            let pair = cx.background_executor().spawn(async move { Some((read_photo(&first, u32::MAX)?, read_photo(&second, u32::MAX)?)) }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(c) = this.opened().and_then(|o| o.compare.as_mut()).filter(|c| c.peer == peer) else { return };
                match pair {
                    Some(p) => c.images = Some(Arc::new(p)),
                    None => return this.tell("Une photo de comparaison est illisible", true, cx),
                }
                this.paint_compare(cx);
            });
        })
        .detach();
    }

    fn paint_compare(&mut self, cx: &mut Context<Self>) {
        if let Some(a) = self.album()
            && let Some(c) = a.open.as_mut().and_then(|o| o.compare.as_mut())
            && let Some(images) = &c.images
        {
            let zones = photos::compare(&images.0, &images.1, c.at[0], c.at[1], c.at[2]);
            let next = zones.into_iter().filter_map(|(zone, score)| Some((frame(zone)?, score))).collect();
            a.old.extend(std::mem::replace(&mut c.zones, next).into_iter().map(|z| z.0));
        }
        cx.notify();
    }

    /// Netteté mesurée sur la zone de chaque photo.
    pub fn compared(&self) -> Vec<f64> {
        let zones = |c: &Compare| c.zones.iter().map(|z| z.1).collect();
        self.projets.montage.as_ref().and_then(|s| s.album.open.as_ref()?.compare.as_ref()).map(zones).unwrap_or_default()
    }

    pub(crate) fn render_album(&mut self, book: &Book, wide: bool, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if let Some(a) = self.album() {
            for old in a.old.drain(..) {
                let _ = window.drop_image(old);
            }
        }
        let sheet = self.sheet_card(book, cx);
        let Some(photo) = self.photo_card(book, cx) else { return vec![sheet.into_any_element()] };
        let row = if wide {
            div().flex().items_start().gap(space::S4).child(div().flex_1().min_w(px(0.)).child(sheet)).child(div().w(px(620.)).flex_none().child(photo))
        } else {
            div().flex().flex_col().gap(space::S4).child(photo).child(sheet)
        };
        vec![row.into_any_element()]
    }

    fn sheet_card(&self, book: &Book, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let add = button("ajouter-photos", "Ajouter des photos", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.pick_photos(cx)));
        let mut card = section("planche-photos", "Planche de photos", Some(add.into_any_element()), cx);
        let Some(a) = self.projets.montage.as_ref().map(|s| &s.album) else { return card };
        if a.entries.is_empty() {
            let text = if a.busy { "Lecture des photos…" } else { "Les photos restent dans leurs fichiers. Seuls ton tri et tes retouches vont dans le carnet." };
            return card.child(self.quiet(tr(text, cx), cx));
        }
        let sorts = ["Nom du fichier", "Les mieux notées"].into_iter().enumerate();
        let sorts = sorts
            .map(|(i, l)| {
                let pick = cx.listener(move |this, _, _, cx| {
                    if let Some(a) = this.album() {
                        a.best_first = i == 1;
                    }
                    cx.notify();
                });
                (l.into(), div().id(("tri-photos", i)).on_click(pick))
            })
            .collect::<Vec<_>>();
        let flags: Vec<Option<&'static str>> = std::iter::once(None).chain(FLAGS.iter().map(|f| Some(f.0))).collect();
        let at = flags.iter().position(|f| *f == a.flag).unwrap_or(0);
        let filters = flags
            .into_iter()
            .enumerate()
            .map(|(i, f)| {
                let pick = cx.listener(move |this, _, _, cx| {
                    if let Some(a) = this.album() {
                        a.flag = f;
                    }
                    cx.notify();
                });
                (f.map_or("Toutes", |f| label(&FLAGS, f)).into(), div().id(("filtre-photos", i)).on_click(pick))
            })
            .collect::<Vec<_>>();
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(segmented("tri-photos", sorts, usize::from(a.best_first), cx))
                .child(segmented("filtre-photos", filters, at, cx)),
        );
        let shown = self.shown_photos(book);
        if shown.is_empty() {
            return card.child(self.quiet(tr("Aucune photo dans cette sélection", cx), cx));
        }
        let selected = a.open.as_ref().map(|o| o.id.clone());
        let cells = shown.iter().map(|(i, p)| {
            let e = &a.entries[*i];
            let on = selected.as_deref() == Some(&e.id);
            let id = e.id.clone();
            let detail = if p.flag == "none" { format!("{}/5", p.stars) } else { format!("{}/5, {}", p.stars, tr(label(&FLAGS, p.flag), cx).to_lowercase()) };
            div()
                .id(("photo", *i))
                .role(gpui::Role::Button)
                .aria_label(e.name.clone())
                .aria_selected(on)
                .tab_index(0)
                .w(px(168.))
                .p(space::S2)
                .flex()
                .flex_col()
                .gap(space::S1)
                .rounded(radius::CONTROL)
                .border_1()
                .border_color(if on { t.accent } else { t.hairline })
                .when(on, |d| d.bg(t.raised))
                .cursor_pointer()
                .hover(|s| s.bg(t.raised))
                .focus_visible(|s| s.border_color(t.accent))
                .children(e.picture.clone().map(|p| img(p).w_full().h(px(85.)).rounded(px(4.)).object_fit(gpui::ObjectFit::Cover)))
                .child(div().text_size(px(13.)).text_color(t.text).truncate().child(e.name.clone()))
                .child(meta(detail, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.open_photo(&id, cx)))
        });
        let cells = cells.collect::<Vec<_>>();
        card.child(div().flex().flex_wrap().gap(space::S2).children(cells)).child(div().flex().ml(px(-16.)).child(
            button("exporter-planche", "Exporter la planche PNG", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                let Some((_, _, Ok(book))) = this.montage_book() else { return };
                if let Some(bytes) = this.contact_sheet(&book) {
                    this.save_export("Planche de photos.png".into(), bytes, "Planche de photos exportée", cx);
                }
            })),
        ))
    }

    fn photo_card(&self, book: &Book, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = cx.theme().clone();
        let a = &self.projets.montage.as_ref()?.album;
        let o = a.open.as_ref()?;
        let e = a.entries.iter().find(|e| e.id == o.id)?;
        let notes = Self::photo_notes(book, &o.id);
        let close = button("fermer-photo", "Fermer", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
            this.compare_photo(None, cx);
            if let Some(a) = this.album()
                && let Some(o) = a.open.take()
            {
                a.old.extend(o.picture);
            }
        }));
        let mut card = div()
            .id("retouche")
            .p(space::S5)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(div().flex().items_center().justify_between().gap(space::S2).child(div().flex_1().min_w(px(0.)).truncate().text_size(px(18.)).text_color(t.text).child(e.name.clone())).child(close));

        // Aperçu : la forme suit le recadrage, dans 578 × 400 au plus.
        let f = photos::crop(o.image.width(), o.image.height(), &if o.original { Settings::default() } else { o.draft.clone() });
        let scale = (578. / f.w).min(400. / f.h) as f32;
        let (w, h) = (f.w as f32 * scale, f.h as f32 * scale);
        let (cell, view) = (o.view.clone(), o.view.clone());
        let sampling = o.sampling;
        let preview = div()
            .id("apercu-photo")
            .role(gpui::Role::Image)
            .aria_label("Retouche de la photo")
            .relative()
            .w(px(w))
            .h(px(h))
            .rounded(radius::CONTROL)
            .overflow_hidden()
            .children(o.picture.clone().map(|p| img(p).size_full().object_fit(gpui::ObjectFit::Fill)))
            .child(canvas(move |b, _, _| cell.set(b), |_, _, _, _| {}).absolute().inset_0())
            .when(sampling, |d| d.cursor_crosshair())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let b = view.get();
                    let Point { x, y } = e.position - b.origin;
                    this.sample_white((f64::from(x) / f64::from(b.size.width).max(1.), f64::from(y) / f64::from(b.size.height).max(1.)), cx);
                }),
            );
        card = card.child(div().w_full().flex().justify_center().rounded(radius::CONTROL).bg(t.deep).child(preview));
        let hint: SharedString = if sampling { tr("Clique sur une zone censée être grise ou blanche", cx) } else { o.message.clone() };
        if !hint.is_empty() {
            card = card.child(div().text_size(px(13.)).text_color(t.accent_ink).child(hint));
        }

        let stars = (0..=5).map(|n: i64| (n.to_string().into(), div().id(("etoiles", n as usize)).on_click(cx.listener(move |this, _, _, cx| this.set_photo(|o| o.stars = n, cx))))).collect::<Vec<_>>();
        let flags = FLAGS.iter().enumerate().map(|(i, &(k, l))| (l.into(), div().id(("couleur-tri", i)).on_click(cx.listener(move |this, _, _, cx| this.set_photo(|o| o.flag = k, cx))))).collect::<Vec<_>>();
        let ratios = RATIOS.iter().enumerate().map(|(i, &(k, l))| (l.into(), div().id(("format-photo", i)).on_click(cx.listener(move |this, _, _, cx| this.set_photo(|o| o.draft.ratio = k, cx))))).collect::<Vec<_>>();
        let line = |label: &'static str, control: Div, cx: &gpui::App| {
            div().flex().flex_col().gap(space::S1).child(div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(tr(label, cx))).child(div().flex().child(control))
        };
        card = card
            .child(line("Étoiles", segmented("etoiles", stars, o.stars as usize, cx), cx))
            .child(line("Couleur de tri", segmented("couleur-tri", flags, FLAGS.iter().position(|f| f.0 == o.flag).unwrap_or(0), cx), cx))
            .child(line("Format de recadrage", segmented("format-photo", ratios, RATIOS.iter().position(|r| r.0 == o.draft.ratio).unwrap_or(0), cx), cx));

        let d = &o.draft;
        type Set = fn(&mut Settings, i64);
        let bars: [(&'static str, i64, f64, f64, &str, Set); 5] = [
            ("Centrer horizontalement", d.x, 0., 100., " %", |s, v| s.x = v),
            ("Centrer verticalement", d.y, 0., 100., " %", |s, v| s.y = v),
            ("Taille du cadre", d.size, 20., 100., " %", |s, v| s.size = v),
            ("Exposition du ciel", d.sky, -80., 80., "", |s, v| s.sky = v),
            ("Limite verticale du ciel", d.horizon, 10., 90., " %", |s, v| s.horizon = v),
        ];
        for (i, (label, value, min, max, unit, set)) in bars.into_iter().enumerate() {
            let range = Range { min, max, step: 1. };
            let bar = slider(("reglage-photo", i), label, value as f64, range, &o.bars[i], move |this: &mut Shell, v, cx| this.set_photo(|o| set(&mut o.draft, v.round() as i64), cx), cx);
            card = card.child(labelled(label, format!("{value}{unit}"), bar, cx));
        }
        let white = d.white != [100; 3];
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(button("prelever-blanc", "Prélever la balance des blancs", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| {
                    this.set_photo(|o| (o.sampling, o.original) = (true, false), cx)
                })))
                .when(white, |d| {
                    d.child(button("annuler-blanc", "Réinitialiser la balance", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.set_photo(|o| o.draft.white = [100; 3], cx))))
                }),
        );
        if !notes.history.is_empty() {
            let versions = (0..notes.history.len()).map(|i| button(("version-photo", i), format!("Version {}", i + 1), ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.restore_photo(i, cx)))).collect::<Vec<_>>();
            card = card.child(line("Versions précédentes", div().flex().flex_wrap().ml(px(-16.)).children(versions), cx));
        }
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(button("enregistrer-photo", "Enregistrer la retouche", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.save_photo(w, cx))))
                .child(
                    button("voir-original", if o.original { "Voir la retouche" } else { "Voir l’original" }, ButtonKind::Secondary, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.set_photo(|o| o.original = !o.original, cx))),
                )
                .child(button("exporter-photo", "Exporter cette retouche", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export_photo(cx)))),
        );
        let peers: Vec<(String, String)> = a.entries.iter().filter(|p| p.id != o.id).map(|p| (p.id.clone(), p.name.clone())).collect();
        if peers.is_empty() {
            return Some(card);
        }
        let Some(c) = &o.compare else {
            let first = peers[0].0.clone();
            return Some(card.child(div().flex().ml(px(-16.)).child(
                button("comparer", "Comparer la netteté", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.compare_photo(Some(first.clone()), cx))),
            )));
        };
        let at = peers.iter().position(|p| p.0 == c.peer).unwrap_or(0);
        let next = peers[(at + 1) % peers.len()].0.clone();
        card = card.child(
            div()
                .pt(space::S3)
                .border_t_1()
                .border_color(t.hairline)
                .flex()
                .items_center()
                .gap(space::S2)
                .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(14.)).text_color(t.text).child(format!("Netteté face à {}", peers[at].1)))
                .when(peers.len() > 1, |d| {
                    d.child(button("autre-photo", "Photo suivante", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.compare_photo(Some(next.clone()), cx))))
                })
                .child(button("fermer-comparaison", "Fermer la comparaison", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.compare_photo(None, cx)))),
        );
        let names = [e.name.clone(), peers[at].1.clone()];
        let zones = c.zones.iter().zip(names).map(|((zone, score), name)| {
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .w(px(210.))
                .child(img(zone.clone()).size(px(210.)).rounded(radius::CONTROL))
                .child(div().text_size(px(13.)).text_color(t.text).truncate().child(name))
                .child(meta(format!("Netteté {}", score.round() as i64), cx))
        });
        let zones = zones.collect::<Vec<_>>();
        card = if zones.is_empty() { card.child(self.quiet(tr("Lecture des deux photos…", cx), cx)) } else { card.child(div().flex().gap(space::S4).children(zones)) };
        let bars = [("Point horizontal comparé", 5., 95., " %"), ("Point vertical comparé", 5., 95., " %"), ("Zoom à la même échelle", 1., 7., "×")];
        for (i, (label, min, max, unit)) in bars.into_iter().enumerate() {
            let set = move |this: &mut Shell, v: f64, cx: &mut Context<Shell>| {
                if let Some(c) = this.opened().and_then(|o| o.compare.as_mut()) {
                    c.at[i] = v.round();
                }
                this.paint_compare(cx);
            };
            let bar = slider(("zone-comparee", i), label, c.at[i], Range { min, max, step: 1. }, &o.bars[5 + i], set, cx);
            card = card.child(labelled(label, format!("{}{unit}", c.at[i]), bar, cx));
        }
        Some(card)
    }
}

/// PNG d’une photo avec ses réglages, lue en pleine taille.
pub fn retouched(path: &Path, settings: &Settings) -> Option<Vec<u8>> {
    photos::png(&photos::render(&read_photo(path, u32::MAX)?, settings, EXPORT))
}

#[cfg(test)]
mod tests {
    #[test]
    fn exported_names_stay_valid() {
        assert_eq!(super::visible("IMG:12.final.jpg"), "IMG-12.final");
        assert_eq!(super::visible(".jpg"), ".jpg");
    }
}
