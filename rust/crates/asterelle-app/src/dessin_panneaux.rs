//! Atelier des couleurs, références et formats, et référence qui flotte sur la toile.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use asterelle_studios::drawing::{self, Drawing, Scene};
use asterelle_studios::drawing_raster::{self as raster, HARMONIES};
use asterelle_studios::{projects::Project, study_tools};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, icon_button, meta, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, PathPromptOptions, Pixels, Point,
    RenderImage, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, canvas, div, img, point, px, relative, rgb,
};
use serde_json::json;

use crate::Shell;
use crate::dessin::{hex, parse_hex};
use crate::dessin_fiches::{MANY_REFS, slices};
use crate::dessin_toile::{Art, Look, frame};
use crate::dessin_vue::{check, choice, input_box, label, swatch};
use crate::revisions::section;

const BAD_COLOR: &str = "Choisis une couleur au format hexadécimal.";
const TABS: [&str; 4] = ["Références par angle", "Essais de cadrage", "Rapport de tailles", "Exporter par tranches"];
/// Côté des vignettes de cadrage, comme la 0.8.2.
const THUMB: usize = 340;
const FLOAT: f32 = 240.;

/// Dimensions d’une toile déjà lue, avec la longueur et la révision de sa note.
type Measured = (usize, Option<String>, Option<(i64, i64)>);

/// Ce que montre l’atelier : la toile ou un de ses panneaux.
pub(crate) enum Board {
    Canvas,
    Colors(Box<Palette>),
    References(Box<Formats>),
}

pub(crate) struct Palette {
    scenes: [Rc<Scene>; 2],
    arts: [Rc<RefCell<Art>>; 2],
    /// Version de l’aperçu, pour ne le repeindre que s’il change.
    rev: u64,
    base: Entity<TextEditor>,
    first: Entity<TextEditor>,
    second: Entity<TextEditor>,
    name: Entity<TextEditor>,
    pub harmony: &'static str,
    pub reference: Vec<String>,
    pub variant: Vec<String>,
    pub dose: f64,
    _watch: [Subscription; 3],
}

#[derive(Default)]
pub(crate) struct Formats {
    pub tab: usize,
    pub silhouettes: bool,
    pub cuts: (i64, i64),
    /// Dimensions lues d’une toile, tant que son texte garde la même longueur et la même version.
    sizes: HashMap<String, Measured>,
}

impl Palette {
    pub fn new(scene: &Rc<Scene>, color: &str, title: &str, cx: &mut Context<Shell>) -> Self {
        let mut reference: Vec<String> = Vec::new();
        for c in scene.layers.iter().flat_map(|l| &l.strokes).filter_map(|e| e["color"].as_str()).filter(|c| parse_hex(c).is_some()) {
            if reference.len() < 5 && !reference.iter().any(|r| r == c) {
                reference.push(c.to_owned());
            }
        }
        if reference.is_empty() {
            reference = raster::harmony(color, "neighbors");
        }
        let mut line = |text: &str| {
            let text = text.to_owned();
            cx.new(|cx| TextEditor::new(text, cx).single_line("#25243a"))
        };
        let (base, first, second, name) = (line(color), line(color), line("#e4a344"), line(title));
        let watch = [&base, &first, &second].map(|e| cx.subscribe(e, |_, _, _: &Changed, cx| cx.notify()));
        let mut p = Self {
            scenes: [scene.clone(), scene.clone()],
            arts: Default::default(),
            rev: 0,
            base,
            first,
            second,
            name,
            harmony: "neighbors",
            reference,
            variant: raster::harmony(color, "opposite"),
            dose: 50.,
            _watch: watch,
        };
        p.refresh();
        p
    }

    /// Refait la toile de l’autre ambiance avec les couleurs les plus proches.
    fn refresh(&mut self) {
        let mut scene = (*self.scenes[0]).clone();
        for e in scene.layers.iter_mut().flat_map(|l| &mut l.strokes) {
            if let Some(c) = e["color"].as_str().filter(|c| parse_hex(c).is_some()) {
                let new = &self.variant[raster::nearest(c, &self.reference) % self.variant.len()];
                let mut edit = (**e).clone();
                edit["color"] = json!(new);
                *e = Arc::new(edit);
            }
        }
        self.scenes[1] = Rc::new(scene);
        self.rev += 1;
    }

    /// Cinq teintes du premier au deuxième pigment ; la troisième est le mélange choisi.
    fn mixes(&self, cx: &gpui::App) -> Option<[String; 5]> {
        let read = |e: &Entity<TextEditor>| parse_hex(e.read(cx).text()).map(hex);
        let (a, b, k) = (read(&self.first)?, read(&self.second)?, self.dose / 100.);
        let mix = |k: f64| raster::pigment(&a, &b, k);
        Some([a.clone(), mix(k * 0.5), mix(k), mix((1. + k) * 0.5), b.clone()])
    }
}

/// Image réduite d’une part de la toile, prête pour GPUI.
fn thumb(flat: &raster::Raster, [x, y, w, h]: [usize; 4], silhouette: bool) -> Option<Arc<RenderImage>> {
    let mut part = flat.crop(x, y, w, h).shrink(THUMB);
    if silhouette {
        part.silhouette([0x25, 0x20, 0x38]);
    }
    let mut data = part.straight();
    for p in data.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    frame(part.w, part.h, data)
}

/// Image montrée entière dans une boîte `w` × `h`.
fn contained(image: &Arc<RenderImage>, w: f32, h: f32) -> gpui::Img {
    let size = image.size(0);
    let (iw, ih) = (i32::from(size.width).max(1) as f32, i32::from(size.height).max(1) as f32);
    let k = (w / iw).min(h / ih);
    img(image.clone()).w(px(iw * k)).h(px(ih * k))
}

fn size_text(w: impl std::fmt::Display, h: impl std::fmt::Display) -> String {
    format!("{w} × {h} px")
}

/// `_d` : nom de fichier tiré du titre.
fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '-' }).collect();
    let short: String = clean.trim().chars().take(55).collect();
    if short.is_empty() { "Toile".into() } else { short }
}

/// Libellé au-dessus d’un réglage qui a déjà ses propres cadres.
fn titled(name: &'static str, content: impl IntoElement, t: &Theme) -> Div {
    div().flex().flex_col().gap(space::S2).child(label(name, t)).child(content)
}

impl Shell {
    fn palette(&mut self) -> Option<&mut Palette> {
        match &mut self.projets.drawing.as_mut()?.board {
            Board::Colors(p) => Some(p),
            _ => None,
        }
    }

    fn formats(&mut self) -> Option<&mut Formats> {
        match &mut self.projets.drawing.as_mut()?.board {
            Board::References(f) => Some(f),
            _ => None,
        }
    }

    pub fn open_references(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.drawing.as_mut() {
            s.board = Board::References(Box::new(Formats { cuts: (2, 2), ..Formats::default() }));
        }
        cx.notify();
    }

    /// Onglet des références ouvert par son rang.
    pub fn show_references(&mut self, tab: usize, cx: &mut Context<Self>) {
        if let Some(f) = self.formats() {
            f.tab = tab.min(TABS.len() - 1);
        }
        cx.notify();
    }

    /// Contenu du panneau ouvert à la place de la toile.
    pub(crate) fn drawing_board_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let wide = f32::from(window.viewport_size().width) >= 1200.;
        match self.projets.drawing.as_ref().map(|s| &s.board) {
            Some(Board::Colors(_)) => self.color_page(wide, cx).into_any_element(),
            Some(Board::References(_)) => self.reference_page(cx).into_any_element(),
            _ => div().into_any_element(),
        }
    }

    // Atelier des couleurs.

    fn color_page(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let Some(s) = self.projets.drawing.as_ref() else { return div() };
        let Board::Colors(p) = &s.board else { return div() };
        let base = parse_hex(p.base.read(cx).text()).unwrap_or(0);
        let mut kinds = div().flex().flex_wrap().gap(space::S1);
        for (i, (key, name)) in HARMONIES.into_iter().enumerate() {
            kinds = kinds.child(choice(("harmonie", i), name, p.harmony == key, cx).on_click(cx.listener(move |this, _, _, cx| this.explore_harmony(key, cx))));
        }
        let start = section("depart-couleurs", cx).child(
            div()
                .flex()
                .flex_wrap()
                .items_end()
                .gap(space::S4)
                .child(div().w(px(200.)).flex_none().child(self.color_field("couleur-depart", "Couleur de départ", base, p.base.clone(), cx)))
                .child(titled("Harmonie", kinds, &t))
                .child(
                    button("image-couleurs", "Prélever dans une image", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.pick_drawing_image(false, w, cx))),
                ),
        );
        let looks = [
            ("Palette de référence", &p.reference, "garder-reference", "Garder la palette de référence"),
            ("Autre ambiance", &p.variant, "garder-variante", "Garder l’autre palette"),
        ];
        let mut compare = div().flex().gap(space::S4);
        for (i, (title, colors, id, keep)) in looks.into_iter().enumerate() {
            let (art, scene, rev) = (p.arts[i].clone(), p.scenes[i].clone(), p.rev);
            let ratio = scene.height as f32 / scene.width as f32;
            let room = if wide { 560. } else { 360. };
            let (w, h) = if ratio * room > 360. { (360. / ratio, 360.) } else { (room, room * ratio) };
            let sheet = div().w(px(w)).h(px(h)).child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, _| {
                        art.borrow_mut().paint(&scene, rev, Look::default(), b, window);
                    },
                )
                .size_full(),
            );
            let chosen = colors.clone();
            compare = compare.child(
                section(if i == 0 { "couleurs-reference" } else { "couleurs-variante" }, cx)
                    .flex_1()
                    .min_w(px(0.))
                    .child(label(title, &t))
                    .child(self.swatch_row(if i == 0 { "ref" } else { "var" }, colors, cx))
                    .child(div().w_full().rounded(radius::ROW).bg(t.deep).p(space::S3).flex().justify_center().child(sheet))
                    .child(div().flex().child(button(id, keep, ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| this.keep_palette(&chosen, cx))))),
            );
        }
        let mixes = p.mixes(cx);
        let mut pigments = section("pigments", cx).child(label("Mélange de pigments", &t)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S4)
                .child(div().w(px(200.)).child(self.color_field("pigment-1", "Premier pigment", parse_hex(p.first.read(cx).text()).unwrap_or(0), p.first.clone(), cx)))
                .child(div().w(px(200.)).child(self.color_field("pigment-2", "Deuxième pigment", parse_hex(p.second.read(cx).text()).unwrap_or(0), p.second.clone(), cx)))
                .child(div().flex_1().min_w(px(200.)).child(self.drawing_dial("dose", cx))),
        );
        if let Some(mixes) = mixes {
            let mut band = div().h(px(56.)).flex().rounded(radius::ROW).overflow_hidden();
            for c in &mixes {
                band = band.child(div().flex_1().h_full().bg(rgb(parse_hex(c).unwrap_or(0))));
            }
            let kept = [mixes[2].clone()];
            pigments =
                pigments.child(band).child(self.swatch_row("mix", &mixes, cx)).child(div().flex().child(
                    button("garder-melange", "Garder la teinte mélangée", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| this.keep_palette(&kept, cx))),
                ));
        } else {
            pigments = pigments.child(label(BAD_COLOR.trim_end_matches('.'), &t));
        }
        let export = section("nuancier", cx).child(
            div()
                .flex()
                .items_end()
                .gap(space::S4)
                .child(div().w(px(320.)).child(field(
                    "Nom du nuancier",
                    div().flex().child(input_box("nom-nuancier", "Nom du nuancier", p.name.clone(), &t).font_family(font::UI)),
                    cx,
                )))
                .child(button("exporter-ase", "Exporter le nuancier ASE", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.export_swatches(w, cx)))),
        );
        div().flex().flex_col().gap(space::S4).child(start).child(compare).child(pigments).child(export)
    }

    fn color_field(&self, id: &'static str, name: &'static str, color: u32, input: Entity<TextEditor>, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let row = div()
            .flex()
            .items_center()
            .gap(space::S2)
            .child(div().size(px(32.)).flex_none().rounded(radius::ROW).bg(rgb(color)).border_1().border_color(t.hairline_strong))
            .child(input_box(id, name, input, &t));
        titled(name, row, &t)
    }

    /// Couleurs à cliquer pour peindre avec.
    fn swatch_row(&self, id: &'static str, colors: &[String], cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let now = self.projets.drawing.as_ref().map(|s| s.brush.color);
        let mut row = div().flex().flex_wrap().gap(space::S2);
        for (i, c) in colors.iter().filter_map(|c| parse_hex(c)).enumerate() {
            row = row.child(swatch(SharedString::from(format!("{id}-{i}")), c, now == Some(c), &t).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.projets.drawing.as_mut() {
                    s.paint_with(c, cx);
                }
                this.notice = Some(crate::Notice { text: format!("Couleur de la brosse · {}", hex(c)).into(), problem: false });
                cx.notify();
            })));
        }
        row
    }

    /// « Explorer l’harmonie » : autre ambiance tirée de la couleur de départ.
    pub fn explore_harmony(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        let Some(base) = self.palette().map(|p| p.base.clone()) else { return };
        let Some(color) = parse_hex(base.read(cx).text()).map(hex) else { return self.drawing_problem(BAD_COLOR, cx) };
        if let Some(p) = self.palette() {
            p.harmony = kind;
            p.variant = raster::harmony(&color, kind);
            p.refresh();
        }
        cx.notify();
    }

    fn keep_palette(&mut self, colors: &[String], cx: &mut Context<Self>) {
        self.keep_drawing_colors(colors, cx);
        if let (Some(s), Some(c)) = (self.projets.drawing.as_mut(), colors.first().and_then(|c| parse_hex(c))) {
            s.paint_with(c, cx);
        }
        self.drawing_say(if colors.len() > 1 { "Palette ajoutée aux couleurs de l’atelier" } else { "Couleur ajoutée à l’atelier" }, cx);
    }

    fn export_swatches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.palette() else { return };
        let (name, colors) = (p.name.clone(), p.variant.clone());
        let name = Some(name.read(cx).text().trim().to_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Nuancier".into());
        let bytes = raster::swatches(&name, &colors);
        self.save_drawing_file(&name, "ase", bytes, "Fichier exporté", window, cx);
    }

    /// Demande une image : référence à garder, ou couleurs à prélever.
    fn pick_drawing_image(&mut self, reference: bool, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = if reference { "Choisir un croquis ou une image" } else { "Choisir une image de référence" };
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(prompt.into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| if reference { this.load_drawing_reference(&path, window, cx) } else { this.load_palette_image(&path, cx) });
        })
        .detach();
    }

    /// Prélève cinq couleurs dominantes d’une image.
    pub fn load_palette_image(&mut self, path: &Path, cx: &mut Context<Self>) {
        let size = std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len());
        if size.is_some_and(|n| n > 15_000_000) {
            return self.drawing_problem("Choisis une image de moins de 15 Mo.", cx);
        }
        let read = size.and_then(|_| std::fs::read(path).ok()).and_then(|b| image::load_from_memory(&b).ok());
        let colors = read.map(|i| raster::sample(&i.resize_exact(128, 128, image::imageops::FilterType::Triangle).to_rgba8())).unwrap_or_default();
        let Some(first) = colors.first().cloned() else { return self.drawing_problem("L’image est transparente ou illisible.", cx) };
        let Some(p) = self.palette() else { return };
        let text = format!("{} couleurs prélevées", colors.len());
        p.variant = raster::harmony(&first, p.harmony);
        p.reference = colors;
        p.refresh();
        let base = p.base.clone();
        base.update(cx, |e, cx| e.set_text(first, cx));
        self.notice = Some(crate::Notice { text: text.into(), problem: false });
        cx.notify();
    }

    // Références et formats.

    fn reference_page(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(tab) = self.formats().map(|f| f.tab) else { return div() };
        let items: Vec<_> = TABS
            .into_iter()
            .enumerate()
            .map(|(i, name)| (SharedString::from(name), div().id(("onglet-reference", i)).on_click(cx.listener(move |this, _, _, cx| this.show_references(i, cx)))))
            .collect();
        let body = match tab {
            0 => self.reference_cards(cx),
            1 => self.crop_cards(cx),
            2 => self.size_report(cx),
            _ => self.slice_page(cx),
        };
        div().flex().flex_col().gap(space::S4).child(div().flex().child(segmented("references", items, tab, cx))).child(body)
    }

    fn drawing_card(&self, id: impl Into<gpui::ElementId>, title: String, image: Option<Arc<RenderImage>>, t: &Theme) -> gpui::Stateful<Div> {
        let view = div().h(px(220.)).rounded(radius::ROW).bg(t.deep).p(space::S3).flex().items_center().justify_center().map(|d| match &image {
            Some(i) => d.child(div().rounded(px(4.)).overflow_hidden().bg(rgb(0xeeeaf0)).child(contained(i, 260., 196.))),
            None => d.child(label("Image illisible", t)),
        });
        div()
            .id(id)
            .w(px(316.))
            .p(space::S4)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(view)
            .child(div().truncate().text_size(px(15.)).text_color(t.text).child(title))
    }

    fn drop_button(&self, i: usize, id: &str, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let id = id.to_owned();
        button(("retirer-reference", i), "Retirer", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.remove_reference(&id, w, cx)))
    }

    /// Retire une référence, un cadrage ou un livrable de la toile.
    pub fn remove_reference(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_drawing(
            |d| {
                if let Some(r) = d.references.as_mut() {
                    r.refs.retain(|x| x.id != id);
                    r.crops.retain(|x| x.id != id);
                    r.sizes.retain(|x| x.id != id);
                }
                Ok(())
            },
            "",
            window,
            cx,
        );
        if let Some(s) = self.projets.drawing.as_mut().filter(|s| s.float.as_ref().is_some_and(|f| f.0 == id)) {
            s.float = None;
        }
    }

    fn intro(&self, text: &'static str, action: gpui::Stateful<Div>, t: &Theme) -> Div {
        div().flex().items_center().justify_between().gap(space::S4).child(label(text, t)).child(action)
    }

    fn reference_picture(&mut self, id: &str) -> Option<Arc<RenderImage>> {
        let s = self.projets.drawing.as_mut()?;
        if let Some(i) = s.pictures.get(id) {
            return i.clone();
        }
        let source = s.work.as_ref()?.drawing.references.as_ref()?.refs.iter().find(|r| r.id == id)?.source.clone();
        let image = crate::mise_en_page::render_image(&source, 1.);
        s.pictures.insert(id.to_owned(), image.clone());
        image
    }

    fn reference_cards(&mut self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let mut refs = self
            .projets
            .drawing
            .as_ref()
            .and_then(|s| s.work.as_ref()?.drawing.references.as_ref())
            .map(|r| r.refs.iter().map(|r| (r.id.clone(), r.name.clone(), r.angle)).collect::<Vec<_>>())
            .unwrap_or_default();
        refs.sort_by_key(|r| r.2);
        let add = button("garder-reference-image", "Garder une référence", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.pick_drawing_image(true, w, cx)));
        let mut cards = div().flex().flex_wrap().gap(space::S4);
        for (i, (id, name, angle)) in refs.iter().enumerate() {
            let image = self.reference_picture(id);
            let float = id.clone();
            cards = cards.child(
                self.drawing_card(("reference", i), format!("{name} · {angle}°"), image, &t).child(
                    div()
                        .flex()
                        .gap(space::S1)
                        .child(
                            button(("garder-visible", i), "Garder visible", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.float_reference(&float, w, cx))),
                        )
                        .child(self.drop_button(i, id, cx)),
                ),
            );
        }
        div().flex().flex_col().gap(space::S4).child(self.intro("Croquis et photos du modèle, rangés par angle de vue", add, &t)).child(cards)
    }

    /// Prépare l’image choisie puis demande son nom et son angle.
    pub fn load_drawing_reference(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let full = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()?.drawing.references.as_ref()).is_some_and(|r| r.refs.len() >= drawing::MAX_REFS);
        if full {
            return self.drawing_problem(MANY_REFS, cx);
        }
        let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= 12_000_000);
        let bytes = if small { std::fs::read(path).unwrap_or_default() } else { Vec::new() };
        match study_tools::prepare_image(&bytes) {
            Ok(data) if drawing::ref_source(&data) => self.open_drawing_form("reference", Some(data), window, cx),
            Ok(_) => self.drawing_problem("Choisis une référence plus légère.", cx),
            Err(e) => self.drawing_problem(e, cx),
        }
    }

    /// « Garder visible » : la référence flotte sur la toile.
    pub fn float_reference(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let size = window.viewport_size();
        if let Some(s) = self.projets.drawing.as_mut() {
            s.float = Some((id.to_owned(), point(size.width - px(FLOAT + 320.), px(320.))));
            s.board = Board::Canvas;
        }
        cx.notify();
    }

    pub(crate) fn floating_reference(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.theme().clone();
        let (id, at) = self.projets.drawing.as_ref()?.float.clone()?;
        let title = self.projets.drawing.as_ref()?.work.as_ref()?.drawing.references.as_ref()?.refs.iter().find(|r| r.id == id).map(|r| format!("{} · {}°", r.name, r.angle))?;
        let image = self.reference_picture(&id)?;
        let size = window.viewport_size();
        // La fiche reste toujours entière dans la fenêtre.
        let at = point(at.x.clamp(px(0.), (size.width - px(FLOAT)).max(px(0.))), at.y.clamp(px(0.), (size.height - px(280.)).max(px(0.))));
        let grip = div()
            .id("deplacer-reference")
            .role(Role::Button)
            .aria_label(tr("Déplacer la référence avec les flèches", cx))
            .tab_index(0)
            .flex_1()
            .min_w(px(0.))
            .h(px(32.))
            .flex()
            .items_center()
            .cursor_grab()
            .rounded(radius::ROW)
            .focus_visible(|s| s.bg(t.raised))
            .child(div().truncate().text_size(px(13.)).text_color(t.text_secondary).child(title))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if let Some(s) = this.projets.drawing.as_mut() {
                        s.float_drag = Some(e.position);
                        s.float = s.float.take().map(|f| (f.0, at));
                    }
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                let by = match e.keystroke.key.as_str() {
                    "left" => (-16., 0.),
                    "right" => (16., 0.),
                    "up" => (0., -16.),
                    "down" => (0., 16.),
                    _ => return,
                };
                this.move_reference(at + point(px(by.0), px(by.1)), cx);
                cx.stop_propagation();
            }));
        let card = div()
            .id("reference-flottante")
            .role(Role::Group)
            .aria_label(tr("Référence flottante", cx))
            .absolute()
            .left(at.x)
            .top(at.y)
            .w(px(FLOAT))
            .p(space::S3)
            .occlude()
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline_strong)
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(div().flex().items_center().gap(space::S1).child(grip).child(icon_button("fermer-reference", Icon::X, "Fermer la référence", cx).on_click(cx.listener(
                |this, _, _, cx| {
                    if let Some(s) = this.projets.drawing.as_mut() {
                        s.float = None;
                    }
                    cx.notify();
                },
            ))))
            .child(div().flex().justify_center().child(contained(&image, FLOAT - 26., 212.).rounded(px(4.))));
        Some(card.into_any_element())
    }

    fn move_reference(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(f) = self.projets.drawing.as_mut().and_then(|s| s.float.as_mut()) {
            f.1 = to;
        }
        cx.notify();
    }

    /// Vignette d’une part de la toile, gardée tant que la toile ne change pas.
    fn drawing_thumb(&mut self, area: [usize; 4], silhouette: bool) -> Option<Arc<RenderImage>> {
        let s = self.projets.drawing.as_mut()?;
        let w = s.work.as_ref()?;
        let head = format!("vue {} ", w.rev);
        let key = format!("{head}{area:?} {silhouette}");
        if let Some(i) = s.pictures.get(&key) {
            return i.clone();
        }
        s.pictures.retain(|k, _| !k.starts_with("vue ") || k.starts_with(&head));
        let mut art = s.art.borrow_mut();
        art.sync(&w.scene, w.rev);
        let image = thumb(art.flat()?, area, silhouette);
        s.pictures.insert(key, image.clone());
        image
    }

    fn crop_cards(&mut self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let Some(silhouettes) = self.formats().map(|f| f.silhouettes) else { return div() };
        let crops = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()?.drawing.references.as_ref()).map(|r| r.crops.clone()).unwrap_or_default();
        let add = button("nouveau-cadrage", "Nouveau cadrage", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.open_drawing_form("crop", None, w, cx)));
        let mut cards = div().flex().flex_wrap().gap(space::S4);
        for (i, c) in crops.iter().enumerate() {
            let area = [c.x, c.y, c.w, c.h].map(|v| v as usize);
            let image = self.drawing_thumb([area[0], area[1], area[2].max(1), area[3].max(1)], silhouettes);
            cards = cards.child(
                self.drawing_card(("cadrage", i), c.name.clone(), image, &t)
                    .child(div().flex().items_center().justify_between().child(meta(size_text(c.w, c.h), cx)).child(self.drop_button(i, &c.id, cx))),
            );
        }
        let side = check("silhouettes", "Comparer en silhouettes", silhouettes, &t).on_click(cx.listener(|this, _, _, cx| {
            if let Some(f) = this.formats() {
                f.silhouettes = !f.silhouettes;
            }
            cx.notify();
        }));
        div()
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(self.intro("Plusieurs cadrages d’une même toile, côte à côte", add, &t))
            .when(!crops.is_empty(), |d| d.child(div().flex().child(side)))
            .child(cards)
    }

    /// Largeur et hauteur d’une toile du coffre.
    fn drawing_size(&mut self, path: &str) -> Option<(i64, i64)> {
        let id = self.note_at(path)?;
        let rev = self.revs.get(id.0).cloned();
        let len = self.vault.note(id).text.len();
        if let Some((l, r, size)) = self.formats()?.sizes.get(path)
            && (*l, r) == (len, &rev)
        {
            return *size;
        }
        let size = Drawing::parse(&self.vault.note(id).text).map(|d| (d.width, d.height));
        self.formats()?.sizes.insert(path.to_owned(), (len, rev, size));
        size
    }

    fn size_report(&mut self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let sizes = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()?.drawing.references.as_ref()).map(|r| r.sizes.clone()).unwrap_or_default();
        let boards = self.projets.drawing.as_ref().and_then(|s| Project::from_path(&s.project)).map(|p| self.project_drawings(&p)).unwrap_or_default();
        let add = button("nouveau-livrable", "Suivre un livrable", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.open_drawing_form("size", None, w, cx)));
        let mut rows = section("rapport-tailles", cx).gap(px(0.));
        for (i, e) in sizes.iter().enumerate() {
            let found = boards.iter().find(|b| b.0 == e.target);
            let real = found.and_then(|b| self.drawing_size(&b.0));
            let (state, color, ic) = match real {
                Some(r) if r == (e.w, e.h) => ("Conforme", t.positive, Icon::Check),
                Some(_) => ("À ajuster", t.negative, Icon::Pencil),
                None => ("Toile introuvable", t.negative, Icon::X),
            };
            let found = found.map_or_else(String::new, |b| format!("{} · ", b.1));
            let detail = format!("{found}attendu {}{}", size_text(e.w, e.h), real.map(|r| format!(" · mesuré {}", size_text(r.0, r.1))).unwrap_or_default());
            rows = rows.child(
                div()
                    .py(space::S3)
                    .when(i > 0, |d| d.border_t_1().border_color(t.hairline))
                    .flex()
                    .items_center()
                    .gap(space::S4)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().text_size(px(15.)).text_color(t.text).child(e.name.clone()))
                            .child(meta(detail, cx)),
                    )
                    .child(div().flex().items_center().gap(space::S2).text_size(px(13.)).text_color(color).child(icon(ic, 16., color)).child(state))
                    .child(self.drop_button(i, &e.id, cx)),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(self.intro("Dimensions attendues de chaque livrable, comparées à sa toile", add, &t))
            .when(!sizes.is_empty(), |d| d.child(rows))
    }

    fn slice_page(&mut self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let Some((columns, rows)) = self.formats().map(|f| f.cuts) else { return div() };
        let Some((w, h, dpi)) = self.projets.drawing.as_ref().and_then(|s| s.work.as_ref()).map(|w| (w.drawing.width, w.drawing.height, w.drawing.dpi)) else { return div() };
        let all = slices(w, h, columns, rows);
        let mut distinct: Vec<String> = Vec::new();
        for (_, [.., w, h]) in &all {
            let text = size_text(w, h);
            if !distinct.contains(&text) {
                distinct.push(text);
            }
        }
        let count = if all.len() == 1 { "1 tranche".to_owned() } else { format!("{} tranches", all.len()) };
        let k = (640. / w as f32).min(400. / h as f32);
        let mut sheet = div().relative().w(px(w as f32 * k)).h(px(h as f32 * k)).bg(rgb(0xeeeaf0));
        if let Some(i) = self.drawing_thumb([0, 0, w as usize, h as usize], false) {
            sheet = sheet.child(img(i).size_full());
        }
        for (_, [x, y, ..]) in &all {
            if *y == 0 && *x > 0 {
                sheet = sheet.child(div().absolute().top_0().h_full().w(px(1.)).left(relative(*x as f32 / w as f32)).bg(rgb(0x284d82)));
            }
            if *x == 0 && *y > 0 {
                sheet = sheet.child(div().absolute().left_0().w_full().h(px(1.)).top(relative(*y as f32 / h as f32)).bg(rgb(0x284d82)));
            }
        }
        let settings =
            section("reglages-tranches", cx)
                .w(px(280.))
                .flex_none()
                .child(self.drawing_dial("tranches-colonnes", cx))
                .child(self.drawing_dial("tranches-lignes", cx))
                .child(meta(format!("{} · {dpi} ppp", size_text(w, h)), cx))
                .child(meta(format!("{count} · {}", distinct.join(" · ")), cx))
                .child(div().flex().child(
                    button("exporter-tranches", "Exporter les tranches en ZIP", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.export_slices(w, cx))),
                ));
        div().flex().items_start().gap(space::S4).child(settings).child(section("apercu-tranches", cx).flex_1().min_w(px(0.)).items_center().bg(t.deep).child(sheet))
    }

    /// Archive des tranches : une image par case et leurs dimensions.
    pub fn slice_archive(&mut self) -> Result<(String, Vec<u8>), String> {
        let (columns, rows) = self.formats().map_or((2, 2), |f| f.cuts);
        let s = self.projets.drawing.as_ref().ok_or(crate::dessin::UNREADABLE)?;
        let w = s.work.as_ref().ok_or(crate::dessin::UNREADABLE)?;
        let mut art = s.art.borrow_mut();
        art.sync(&w.scene, w.rev);
        let flat = art.flat().ok_or(crate::dessin::UNREADABLE)?;
        let mut files = Vec::new();
        let mut table = vec!["Fichier;X;Y;Largeur;Hauteur".to_owned()];
        for (name, [x, y, sw, sh]) in slices(w.drawing.width, w.drawing.height, columns, rows) {
            files.push((name.clone(), flat.crop(x, y, sw, sh).png(w.drawing.dpi)?));
            table.push(format!("{name};{x};{y};{sw};{sh}"));
        }
        files.push(("Dimensions.csv".into(), table.join("\n").into_bytes()));
        let zip = asterelle_core::zip::stored(&files).map_err(|e| e.to_string())?;
        Ok((format!("{} - tranches", file_name(&w.title)), zip))
    }

    fn export_slices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.slice_archive() {
            Ok((name, zip)) => self.save_drawing_file(&name, "zip", zip, "Fichier exporté", window, cx),
            Err(e) => self.drawing_problem(&e, cx),
        }
    }
}
