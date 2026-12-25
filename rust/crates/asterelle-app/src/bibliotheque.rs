//! « Documents de référence » (classe `o7` de la 0.8.2) : manuels en PDF et scans gardés dans le
//! profil, lus page par page, annotés, cherchés et recopiés dans une note.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use asterelle_studios::library::{self, Document, Shelf};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, icon_button, meta, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use futures::StreamExt;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Bounds, Context, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, PathPromptOptions, Pixels,
    RenderImage, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Task, Window, canvas, div, img, px, relative,
};

use crate::actions::Op;
use crate::ocr::{self, Language};
use crate::{DOCK_ZONE, Shell, TOP_BAR, View};

pub const SAVED_PDF: &str = "PDF enregistré et texte indexé";
pub const SAVED_SCAN: &str = "Scan enregistré";
const FOLDER: &str = "Références";

pub(crate) struct LibraryState {
    vault: String,
    /// Écran à retrouver en fermant.
    from: View,
    /// `None` sans profil (démonstration) : les documents restent en mémoire.
    shelf: Option<Shelf>,
    pub rows: Vec<Document>,
    pub search: Entity<TextEditor>,
    pub reader: Option<Reader>,
    /// Contenu des documents gardés en mémoire.
    memory: HashMap<String, Arc<Vec<u8>>>,
    pub status: Option<(SharedString, bool)>,
    /// Import en cours.
    pub busy: bool,
    save: Option<Task<()>>,
    _changed: Subscription,
}

pub(crate) struct Reader {
    pub id: String,
    pub page: usize,
    pub image: Option<Arc<RenderImage>>,
    pub error: Option<SharedString>,
    /// Emplacement de la prochaine annotation, en pour cent.
    pub spot: (u8, u8),
    pub placed: bool,
    pub number: Entity<TextEditor>,
    pub tags: Entity<TextEditor>,
    pub mark: Entity<TextEditor>,
    language: Language,
    reading: bool,
    paper: Rc<Cell<Bounds<Pixels>>>,
    /// Seule la dernière page demandée s’affiche.
    request: u64,
    _changed: [Subscription; 2],
}

/// Image GPUI d’une page (RVBA → BVRA).
fn render_image(p: library::Picture) -> Option<Arc<RenderImage>> {
    let mut data = p.rgba;
    for c in data.as_chunks_mut::<4>().0 {
        c.swap(0, 2);
    }
    crate::dessin_toile::frame(p.width as usize, p.height as usize, data)
}

impl Shell {
    pub fn open_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shelf = self.profile.as_ref().map(|(dir, _)| Shelf::new(dir, &self.vault_key));
        let search = cx.new(|cx| TextEditor::new("", cx).single_line("Titre, étiquette ou contenu"));
        let changed = cx.subscribe(&search, |_, _, _: &Changed, cx| cx.notify());
        let from = self.view;
        self.go(View::Projets, window, cx);
        self.projets.library = Some(LibraryState {
            vault: self.vault_key.clone(),
            from,
            rows: shelf.as_ref().map(Shelf::list).unwrap_or_default(),
            shelf,
            search,
            reader: None,
            memory: HashMap::new(),
            status: None,
            busy: false,
            save: None,
            _changed: changed,
        });
    }

    pub fn close_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_library_tags(cx);
        if let Some(st) = self.projets.library.take() {
            self.go(st.from, window, cx);
        }
    }

    /// La bibliothèque suit le coffre ouvert : changer de coffre la ferme.
    pub(crate) fn library_is_current(&mut self) -> bool {
        if self.projets.library.as_ref().is_some_and(|st| st.vault != self.vault_key) {
            self.projets.library = None;
        }
        self.projets.library.is_some()
    }

    fn library_status(&mut self, text: impl Into<SharedString>, problem: bool, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.library.as_mut() {
            st.status = Some((text.into(), problem));
        }
        cx.notify();
    }

    pub fn pick_library_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.library.as_ref().is_none_or(|st| st.busy) {
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Importer un document".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = paths.await else { return };
            let Some(file) = paths.pop() else { return };
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bytes = cx
                .background_spawn(async move {
                    let fits = std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= library::MAX_BYTES as u64);
                    if fits { std::fs::read(&file).unwrap_or_default() } else { vec![] }
                })
                .await;
            let _ = this.update(cx, |this, cx| this.import_library_document(name, bytes, cx));
        })
        .detach();
    }

    /// Copie et indexe un document hors du fil de l’interface, puis l’ouvre.
    pub fn import_library_document(&mut self, name: String, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let Some(st) = self.projets.library.as_mut().filter(|st| !st.busy) else { return };
        st.busy = true;
        st.status = Some(("Lecture du document…".into(), false));
        cx.notify();
        let (shelf, vault) = (st.shelf.clone(), st.vault.clone());
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let work = cx.background_spawn(async move {
            let mut progress = |page, total| {
                if page % 5 == 0 {
                    let _ = tx.unbounded_send((page, total));
                }
            };
            match shelf {
                Some(shelf) => shelf.import(&name, bytes, &mut progress).map(|d| (d, None)),
                None => library::read_document(&name, &bytes, &mut progress).map(|d| (d, Some(Arc::new(bytes)))),
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some((page, total)) = rx.next().await {
                let _ = this.update(cx, |this, cx| this.library_status(format!("Indexation · {page} sur {total} pages"), false, cx));
            }
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(st) = this.projets.library.as_mut().filter(|st| st.vault == vault) else { return };
                st.busy = false;
                match result {
                    Err(e) => this.library_status(e, true, cx),
                    Ok((d, bytes)) => {
                        if let Some(bytes) = bytes {
                            st.memory.insert(d.id.clone(), bytes);
                        }
                        let (id, scan) = (d.id.clone(), d.kind == library::Kind::Scan);
                        st.rows.push(d);
                        library::sort(&mut st.rows);
                        this.library_status(if scan { SAVED_SCAN } else { SAVED_PDF }, false, cx);
                        this.read_library_document(&id, 1, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn library_document(&self) -> Option<&Document> {
        let st = self.projets.library.as_ref()?;
        let id = &st.reader.as_ref()?.id;
        st.rows.iter().find(|d| d.id == *id)
    }

    pub fn read_library_document(&mut self, id: &str, page: usize, cx: &mut Context<Self>) {
        self.keep_library_tags(cx);
        let Some(doc) = self.projets.library.as_ref().and_then(|st| st.rows.iter().find(|d| d.id == id)).cloned() else { return };
        let number = cx.new(|cx| TextEditor::new(page.to_string(), cx).single_line("1"));
        let tags = cx.new(|cx| TextEditor::new(doc.tags.clone(), cx).single_line("Matière, chapitre…"));
        let mark = cx.new(|cx| TextEditor::new("", cx).single_line("Exercice à reprendre"));
        let changed = [
            cx.subscribe(&number, |this: &mut Self, e, _: &Changed, cx| {
                let wanted = e.read(cx).text().trim().parse::<usize>().ok();
                let current = this.projets.library.as_ref().and_then(|st| st.reader.as_ref()).map(|r| r.page);
                let count = this.library_document().map_or(0, |d| d.count);
                if let Some(page) = wanted.filter(|p| (1..=count).contains(p) && Some(*p) != current) {
                    this.show_library_page(page, cx);
                }
            }),
            cx.subscribe(&tags, |this: &mut Self, _, _: &Changed, cx| {
                // Écrit après une courte pause, pas à chaque lettre.
                let task = cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(400)).await;
                    let _ = this.update(cx, |this, cx| this.keep_library_tags(cx));
                });
                if let Some(st) = this.projets.library.as_mut() {
                    st.save = Some(task);
                }
            }),
        ];
        let Some(st) = self.projets.library.as_mut() else { return };
        st.reader = Some(Reader {
            id: id.to_owned(),
            page,
            image: None,
            error: None,
            spot: (50, 50),
            placed: false,
            number,
            tags,
            mark,
            language: Language::French,
            reading: false,
            paper: Rc::default(),
            request: 0,
            _changed: changed,
        });
        self.show_library_page(page, cx);
    }

    /// Affiche une page (`m` de la 0.8.2) : elle est dessinée en arrière-plan.
    pub fn show_library_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let Some(doc) = self.library_document() else { return };
        let (kind, page) = (doc.kind, page.clamp(1, doc.count));
        let doc = doc.clone();
        let Some(st) = self.projets.library.as_mut() else { return };
        let (shelf, memory) = (st.shelf.clone(), st.memory.get(&doc.id).cloned());
        let Some(r) = st.reader.as_mut() else { return };
        r.page = page;
        r.request += 1;
        (r.spot, r.placed, r.error) = ((50, 50), false, None);
        let (request, id, number) = (r.request, r.id.clone(), r.number.clone());
        number.update(cx, |e, cx| {
            if e.text() != page.to_string() {
                e.set_text(page.to_string(), cx);
            }
        });
        let work = cx.background_spawn(async move {
            let bytes = match (memory, shelf) {
                (Some(bytes), _) => bytes.to_vec(),
                (None, Some(shelf)) => shelf.bytes(&doc)?,
                _ => return Err(library::GONE.to_owned()),
            };
            library::picture(kind, bytes, page)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(r) = this.projets.library.as_mut().and_then(|st| st.reader.as_mut()).filter(|r| r.id == id && r.request == request) else { return };
                match result {
                    Ok(p) => r.image = render_image(p),
                    Err(e) => (r.image, r.error) = (None, Some(e.into())),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Modifie la fiche du document ouvert et l’écrit.
    fn change_library_document(&mut self, change: impl FnOnce(&mut Document) -> Result<bool, String>, cx: &mut Context<Self>) -> bool {
        let Some(st) = self.projets.library.as_mut() else { return false };
        let Some(id) = st.reader.as_ref().map(|r| r.id.clone()) else { return false };
        let Some(doc) = st.rows.iter_mut().find(|d| d.id == id) else { return false };
        let mut next = doc.clone();
        let done = change(&mut next).and_then(|changed| {
            if changed && let Some(shelf) = &st.shelf {
                shelf.save(&next)?;
            }
            Ok(changed)
        });
        match done {
            Ok(changed) => {
                if changed {
                    *doc = next;
                    cx.notify();
                }
                changed
            }
            Err(e) => {
                self.library_status(e, true, cx);
                false
            }
        }
    }

    /// Garde les étiquettes tapées.
    pub(crate) fn keep_library_tags(&mut self, cx: &mut Context<Self>) {
        let Some(tags) = self.projets.library.as_ref().and_then(|st| st.reader.as_ref()).map(|r| r.tags.read(cx).text().to_owned()) else { return };
        self.change_library_document(
            |d| {
                let before = d.tags.clone();
                d.set_tags(&tags);
                Ok(d.tags != before)
            },
            cx,
        );
    }

    /// Choisit l’emplacement de l’annotation sous la souris.
    pub fn place_library_mark(&mut self, at: gpui::Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = self.projets.library.as_mut().and_then(|st| st.reader.as_mut()) else { return };
        let b = r.paper.get();
        if b.size.width <= px(0.) || b.size.height <= px(0.) {
            return;
        }
        let part = |v: Pixels, size: Pixels| (f32::from(v) / f32::from(size) * 100.).round().clamp(2., 98.) as u8;
        r.spot = (part(at.x - b.origin.x, b.size.width), part(at.y - b.origin.y, b.size.height));
        r.placed = true;
        let focus = gpui::Focusable::focus_handle(r.mark.read(cx), cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub fn annotate_library_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, spot, mark)) = self.projets.library.as_ref().and_then(|st| st.reader.as_ref()).map(|r| (r.page, r.spot, r.mark.clone())) else { return };
        let text = mark.read(cx).text().to_owned();
        if text.trim().is_empty() {
            let focus = gpui::Focusable::focus_handle(mark.read(cx), cx);
            window.focus(&focus, cx);
            return;
        }
        if self.change_library_document(|d| d.annotate(page, spot, &text), cx) {
            mark.update(cx, |e, cx| e.set_text("", cx));
            if let Some(r) = self.projets.library.as_mut().and_then(|st| st.reader.as_mut()) {
                (r.spot, r.placed) = ((50, 50), false);
            }
        }
    }

    /// Reconnaît le texte de la page avec l’outil de Windows, sur cet ordinateur.
    pub fn recognize_library_page(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.library_document().cloned() else { return };
        let Some(st) = self.projets.library.as_mut() else { return };
        let (shelf, memory) = (st.shelf.clone(), st.memory.get(&doc.id).cloned());
        let Some(r) = st.reader.as_mut().filter(|r| !r.reading) else { return };
        r.reading = true;
        let (page, language, id) = (r.page, r.language, r.id.clone());
        st.status = Some(("Reconnaissance du texte sur cet ordinateur…".into(), false));
        cx.notify();
        let work = cx.background_spawn(async move {
            let bytes = match (memory, shelf) {
                (Some(bytes), _) => bytes.to_vec(),
                (None, Some(shelf)) => shelf.bytes(&doc)?,
                _ => return Err(library::GONE.to_owned()),
            };
            ocr::recognize(library::picture(doc.kind, bytes, page)?, language)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(r) = this.projets.library.as_mut().and_then(|st| st.reader.as_mut()).filter(|r| r.id == id) else { return };
                r.reading = false;
                match result {
                    Err(e) => this.library_status(e, true, cx),
                    Ok(text) => {
                        let kept = this.change_library_document(
                            |d| {
                                d.set_text(page, &text);
                                Ok(true)
                            },
                            cx,
                        );
                        if kept {
                            this.library_status("Texte du scan indexé", false, cx);
                        }
                    }
                }
            });
        })
        .detach();
    }

    /// « Créer une note avec cette page » : note dans `Références`, sans écraser une autre.
    pub fn note_from_library_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.projets.library.as_ref().and_then(|st| st.reader.as_ref()).map(|r| r.page) else { return };
        let Some((title, text)) = self.library_document().filter(|d| !d.text(page).is_empty()).map(|d| d.note(page)) else { return };
        self.keep_library_tags(cx);
        let path = asterelle_core::store::free_path(&self.vault, FOLDER, &title);
        self.projets.library = None;
        self.apply_op(Op::Write { path: path.clone(), text, expected: None }, Some(path), "Note créée depuis la page", window, cx);
    }

    pub(crate) fn render_library(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let wide = width >= 1200.;
        let Some(st) = self.projets.library.as_ref() else { return div().into_any_element() };
        let busy = st.busy;
        let status = st.status.clone();
        let empty = st.rows.is_empty();
        let back = button("retour-documents", "Revenir", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, w, cx| this.close_library(w, cx)));
        let import = button("importer-document", if busy { "Import en cours" } else { "Importer un document" }, ButtonKind::Primary, cx)
            .child(icon(Icon::Plus, 16., t.on_accent))
            .flex_row_reverse()
            .when(busy, |b| b.opacity(0.6))
            .on_click(cx.listener(|this, _, w, cx| this.pick_library_document(w, cx)));
        let header = div()
            .flex()
            .flex_none()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Documents de référence", cx)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(space::S2)
                    .child(button("garder-article", "Garder un article", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.ask_article(w, cx))))
                    .child(import),
            );
        let page = div()
            .id("documents")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().flex_none().child(back))
            .child(header)
            .when_some(status, |d, (text, problem)| {
                d.child(
                    div()
                        .id("documents-etat")
                        .role(Role::Status)
                        .aria_label(text.clone())
                        .flex_none()
                        .text_size(px(14.))
                        .text_color(if problem { t.negative } else { t.text_secondary })
                        .child(text),
                )
            });
        if empty {
            return page
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .p(space::S6)
                        .rounded(radius::CARD)
                        .border_1()
                        .border_color(t.hairline)
                        .bg(t.card)
                        .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Aucun document importé dans ce coffre", cx)))
                        .child(
                            div()
                                .max_w(px(560.))
                                .text_size(px(14.))
                                .line_height(px(22.))
                                .text_color(t.text_secondary)
                                .child(tr("Importe un manuel en PDF ou la photo d’une page. Tu pourras chercher dans son texte, l’annoter et en tirer une note. Le fichier reste sur cet ordinateur.", cx)),
                        ),
                )
                .into_any_element();
        }
        // Le bas des colonnes s’arrête au-dessus du dock.
        let tall = (height - TOP_BAR - DOCK_ZONE - 140.).max(240.);
        let list = self.library_list(if wide { 280. } else { 240. }, tall, cx);
        let reader = self.library_reader(wide, width - 48. - 16. - if wide { 280. } else { 240. }, tall, cx);
        page.child(div().flex().flex_1().min_h(px(0.)).items_start().gap(space::S4).child(list).child(reader)).into_any_element()
    }

    fn library_list(&self, width: f32, tall: f32, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(st) = self.projets.library.as_ref() else { return div().into_any_element() };
        let query = st.search.read(cx).text().to_owned();
        let open = st.reader.as_ref().map(|r| r.id.clone());
        let mut rows = vec![];
        for (i, d) in st.rows.iter().enumerate().filter(|(_, d)| d.matches(&query)) {
            let on = open.as_ref() == Some(&d.id);
            // Une recherche ouvre la première page qui contient les mots.
            let (id, page) = (d.id.clone(), d.page_with(&query));
            let detail = match page {
                Some(p) if d.count > 1 => format!("Trouvé page {p}"),
                _ => d.summary(),
            };
            let hover = t.raised;
            rows.push(
                div()
                    .id(("document", i))
                    .debug_selector(move || format!("document-{i}"))
                    .role(Role::ListItem)
                    .aria_label(format!("{}, {detail}", d.title))
                    .aria_selected(on)
                    .tab_index(0)
                    .px(space::S3)
                    .py(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .rounded(radius::ROW)
                    .border_1()
                    .border_color(if on { t.hairline_strong } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .focus_visible(|s| s.border_color(t.accent))
                    .when(on, |d| d.bg(t.raised))
                    .when(!on, |d| d.hover(move |s| s.bg(hover)))
                    .child(icon(if d.kind == library::Kind::Pdf { Icon::BookOpen } else { Icon::File }, 16., if on { t.text } else { t.text_muted }))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(div().truncate().text_size(px(14.)).text_color(if on { t.text } else { t.text_secondary }).child(d.title.clone()))
                            .child(div().truncate().text_size(px(12.)).text_color(t.text_muted).child(detail)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.read_library_document(&id, page.unwrap_or(1), cx))),
            );
        }
        let none = rows.is_empty();
        div()
            .w(px(width))
            .h(px(tall))
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(field("Chercher dans les documents", st.search.clone(), cx))
            .child(
                div()
                    .id("liste-documents")
                    .role(Role::List)
                    .aria_label(tr("Documents importés", cx))
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .children(rows)
                    .when(none, |d| d.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Aucun document trouvé", cx)))),
            )
            .into_any_element()
    }

    fn library_reader(&self, wide: bool, width: f32, tall: f32, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let (Some(doc), Some(r)) = (self.library_document(), self.projets.library.as_ref().and_then(|st| st.reader.as_ref())) else {
            return div()
                .flex_1()
                .h(px(tall))
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius::CARD)
                .border_1()
                .border_color(t.hairline)
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Choisis un document pour le lire", cx)))
                .into_any_element();
        };
        let panel = if wide { 300. } else { width };
        let column = if wide { width - panel - 16. } else { width };
        let paper = column.min(820.);
        let (page, count) = (r.page, doc.count);
        let turn = |id: &'static str, ic: Icon, label: &'static str, to: Option<usize>, cx: &mut Context<Self>| {
            icon_button(id, ic, label, cx)
                .when(to.is_none(), |b| b.opacity(0.4))
                .when_some(to, |b, to| b.on_click(cx.listener(move |this, _, _, cx| this.show_library_page(to, cx))))
        };
        let bar = div()
            .flex()
            .flex_none()
            .w(px(paper))
            .items_center()
            .gap(space::S2)
            .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(doc.title.clone()))
            .when(count > 1, |d| {
                d.child(turn("page-precedente", Icon::ChevronLeft, "Page précédente", (page > 1).then(|| page - 1), cx))
                    .child(
                        div()
                            .w(px(52.))
                            .h(px(32.))
                            .px(space::S2)
                            .flex()
                            .items_center()
                            .rounded(radius::CONTROL)
                            .border_1()
                            .border_color(t.hairline_strong)
                            .bg(t.raised)
                            .child(div().flex_1().child(r.number.clone())),
                    )
                    .child(meta(format!("sur {count}"), cx))
                    .child(turn("page-suivante", Icon::ChevronRight, "Page suivante", (page < count).then_some(page + 1), cx))
            });
        // La feuille : toujours claire, c’est elle qui porte la lumière de l’écran.
        let sheet = match (&r.image, &r.error) {
            (Some(image), _) => {
                let size = image.size(0);
                let h = paper * i32::from(size.height) as f32 / i32::from(size.width).max(1) as f32;
                let dot =
                    |x: u8, y: u8| div().absolute().left(relative(f32::from(x) / 100.)).top(relative(f32::from(y) / 100.)).ml(px(-10.)).mt(px(-10.)).size(px(20.)).rounded_full();
                let marks: Vec<_> = doc
                    .marks_on(page)
                    .enumerate()
                    .map(|(i, m)| {
                        dot(m.x, m.y)
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(gpui::rgb(0x3b2140))
                            .text_size(px(12.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(gpui::white())
                            .child((i + 1).to_string())
                    })
                    .collect();
                let measured = r.paper.clone();
                div()
                    .id("page-document")
                    .debug_selector(|| "page-document".into())
                    .role(Role::Image)
                    .aria_label(format!("Page {page} de {}", doc.title))
                    .relative()
                    .flex_none()
                    .w(px(paper))
                    .h(px(h))
                    .bg(gpui::white())
                    .cursor_crosshair()
                    .child(img(image.clone()).w(px(paper)).h(px(h)))
                    .child(canvas(move |b, _, _| measured.set(b), |_, _, _, _| {}).absolute().inset_0())
                    .children(marks)
                    .when(r.placed, |d| d.child(dot(r.spot.0, r.spot.1).border_2().border_color(gpui::rgb(0x3b2140))))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, w, cx| {
                            // Sans cela, l’écran reprend le focus et la saisie n’arrive pas dans le champ.
                            w.prevent_default();
                            this.place_library_mark(e.position, w, cx);
                        }),
                    )
                    .into_any_element()
            }
            (None, Some(e)) => div().text_size(px(14.)).text_color(t.negative).child(e.clone()).into_any_element(),
            _ => div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Ouverture de la page…", cx)).into_any_element(),
        };
        let side = self.library_side(doc, r, panel, cx);
        let scroll = |id: &'static str, w: f32| div().id(id).w(px(w)).h(px(tall)).flex_none().overflow_y_scroll().flex().flex_col().gap(space::S3);
        if wide {
            div().flex().gap(space::S4).child(scroll("lecture-document", column).child(bar).child(sheet)).child(scroll("outils-document", panel).child(side)).into_any_element()
        } else {
            scroll("lecture-document", column).child(bar).child(sheet).child(side).into_any_element()
        }
    }

    fn library_side(&self, doc: &Document, r: &Reader, width: f32, cx: &mut Context<Self>) -> gpui::Div {
        let t = cx.theme().clone();
        let page = r.page;
        let text = doc.text(page).to_owned();
        let title = |s: &'static str| div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(s);
        let marks: Vec<_> = doc
            .marks_on(page)
            .enumerate()
            .map(|(i, m)| {
                div()
                    .flex()
                    .gap(space::S2)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .child(div().w(px(20.)).flex_none().text_color(t.text_muted).child((i + 1).to_string()))
                    .child(div().flex_1().min_w(px(0.)).text_color(t.text_secondary).child(m.text.clone()))
            })
            .collect();
        let annotate = button("annoter-page", "Annoter la page", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.annotate_library_page(w, cx)));
        let content =
            if text.is_empty() {
                let picks: Vec<_> = [("Français", "scan-francais", Language::French), ("Anglais", "scan-anglais", Language::English)]
                    .into_iter()
                    .map(|(label, id, l)| (SharedString::from(label), div().id(id).on_click(cx.listener(move |this, _, _, cx| this.set_library_language(l, cx)))))
                    .collect();
                let reading = r.reading;
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Aucun texte indexé à cette page", cx)))
                    .child(div().flex().child(segmented("langue-scan", picks, usize::from(r.language == Language::English), cx)))
                    .child(
                        div().flex().child(
                            button("reconnaitre-texte", if reading { "Lecture en cours" } else { "Reconnaître le texte" }, ButtonKind::Secondary, cx)
                                .when(reading, |b| b.opacity(0.6))
                                .on_click(cx.listener(|this, _, _, cx| this.recognize_library_page(cx))),
                        ),
                    )
            } else {
                div().flex().flex_col().gap(space::S3).child(div().text_size(px(14.)).line_height(px(22.)).text_color(t.text_secondary).child(text)).child(div().flex().child(
                    button("note-page", "Créer une note avec cette page", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.note_from_library_page(w, cx))),
                ))
            };
        div()
            .w(px(width))
            .flex()
            .flex_col()
            .gap(space::S5)
            .child(field("Étiquettes du document", r.tags.clone(), cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(title("Annotations de la page"))
                    .children(marks)
                    .child(field(if r.placed { "À l’endroit choisi sur la page" } else { "Clique sur la page pour choisir l’endroit" }, r.mark.clone(), cx))
                    .child(div().flex().child(annotate)),
            )
            .child(div().flex().flex_col().gap(space::S3).child(title("Texte de la page")).child(content))
    }

    /// Page affichée (ou refusée), et aucun import en cours.
    pub fn library_ready(&self) -> bool {
        self.projets.library.as_ref().is_some_and(|st| !st.busy && st.reader.as_ref().is_some_and(|r| r.image.is_some() || r.error.is_some()))
    }

    /// Pose une annotation sur la page ouverte (captures et essais).
    pub fn mark_library_page(&mut self, spot: (u8, u8), text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = self.projets.library.as_mut().and_then(|st| st.reader.as_mut()) else { return };
        (r.spot, r.placed) = (spot, true);
        let mark = r.mark.clone();
        mark.update(cx, |e, cx| e.set_text(text, cx));
        self.annotate_library_page(window, cx);
    }

    pub fn search_library(&mut self, query: &str, cx: &mut Context<Self>) {
        if let Some(search) = self.projets.library.as_ref().map(|st| st.search.clone()) {
            search.update(cx, |e, cx| e.set_text(query, cx));
        }
    }

    pub fn tag_library_document(&mut self, tags: &str, cx: &mut Context<Self>) {
        if let Some(e) = self.projets.library.as_ref().and_then(|st| st.reader.as_ref()).map(|r| r.tags.clone()) {
            e.update(cx, |e, cx| e.set_text(tags, cx));
            self.keep_library_tags(cx);
        }
    }

    pub fn set_library_language(&mut self, language: Language, cx: &mut Context<Self>) {
        if let Some(r) = self.projets.library.as_mut().and_then(|st| st.reader.as_mut()) {
            r.language = language;
            cx.notify();
        }
    }
}
