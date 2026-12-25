//! « Atelier du manuscrit » de la 0.8.2 : plan, variantes d’un chapitre, vérifications et exports.

use std::path::PathBuf;
use std::sync::Arc;

use asterelle_core::Vault;
use asterelle_studios::manuscript::{self, Chapter, Claim, Notebook};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, icon_button, list_row, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
};

use crate::{DOCK_ZONE, Shell, TOP_BAR, View};

pub const NEEDS_NOTE: &str = "Ouvre une note pour travailler son manuscrit";
pub const NO_TITLE: &str = "Ajoute des titres à ta note pour organiser le manuscrit";
/// Lignes du chapitre montrées à côté d’une variante.
const MAX_LINES: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Plan,
    Variants,
    Checks,
    Exports,
}

impl Tab {
    const ALL: [(Self, &'static str); 4] = [(Self::Plan, "Plan"), (Self::Variants, "Variantes"), (Self::Checks, "Vérifications"), (Self::Exports, "Exports")];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    Epub,
    Docx,
}

/// Ce que la note contient, relu quand le coffre change.
struct Reading {
    vault: Arc<Vault>,
    chapters: Vec<Chapter>,
    words: Vec<usize>,
    claims: Vec<Claim>,
}

pub(crate) struct ManuscriptState {
    vault: String,
    from: View,
    pub note: String,
    pub tab: Tab,
    pub chapter: usize,
    reading: Option<Arc<Reading>>,
    name: Entity<TextEditor>,
    text: Entity<TextEditor>,
    /// Affirmation dont on note la source.
    claim: Option<String>,
    link: Entity<TextEditor>,
    preferred: Entity<TextEditor>,
    aliases: Entity<TextEditor>,
    _changed: Vec<Subscription>,
}

impl Shell {
    /// Ouvre l’atelier sur la note en cours.
    pub fn open_manuscript(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.vault.notes().get(self.note.0).map(|n| n.path.clone()) else { return self.tell(NEEDS_NOTE, true, cx) };
        let line = |hint: &'static str, cx: &mut Context<Self>| cx.new(|cx| TextEditor::new("", cx).single_line(hint));
        let (name, link, preferred, aliases) = (line("Version courte", cx), line("https://", cx), line("Anna Morel", cx), line("Anna M., A. Morel", cx));
        let text = cx.new(|cx| TextEditor::new("", cx).placeholder("Une autre façon d’écrire ce chapitre"));
        let changed = [&name, &link, &preferred, &aliases, &text].map(|e| cx.subscribe(e, |_, _, _: &Changed, cx| cx.notify())).into();
        let from = self.view;
        self.go(View::Projets, window, cx);
        self.projets.manuscript = Some(ManuscriptState {
            vault: self.vault_key.clone(),
            from,
            note,
            tab: Tab::Plan,
            chapter: 0,
            reading: None,
            name,
            text,
            claim: None,
            link,
            preferred,
            aliases,
            _changed: changed,
        });
        self.pick_manuscript_chapter(0, cx);
    }

    pub fn close_manuscript(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.manuscript.take() {
            self.go(st.from, window, cx);
        }
    }

    /// L’atelier se ferme avec son coffre ou sa note.
    pub(crate) fn manuscript_is_current(&mut self) -> bool {
        let gone = self.projets.manuscript.as_ref().is_some_and(|st| st.vault != self.vault_key || self.note_at(&st.note).is_none());
        if gone {
            self.projets.manuscript = None;
        }
        self.projets.manuscript.is_some()
    }

    fn manuscript_text(&self) -> Option<(String, &str)> {
        let path = self.projets.manuscript.as_ref()?.note.clone();
        let id = self.note_at(&path)?;
        Some((path, &self.vault.note(id).text))
    }

    fn manuscript_reading(&mut self) -> Option<Arc<Reading>> {
        let old = self.projets.manuscript.as_ref()?.reading.clone().filter(|r| Arc::ptr_eq(&r.vault, &self.vault));
        if old.is_some() {
            return old;
        }
        let (_, text) = self.manuscript_text()?;
        let chapters = manuscript::chapters(text);
        let words = chapters.iter().map(|c| crate::lecture::words(&text[c.body..c.end])).collect();
        let reading = Arc::new(Reading { vault: self.vault.clone(), claims: manuscript::claims(text), chapters, words });
        self.projets.manuscript.as_mut()?.reading = Some(reading.clone());
        Some(reading)
    }

    fn manuscript_key(&self) -> Option<String> {
        Some(manuscript::key(&self.vault_key, &self.projets.manuscript.as_ref()?.note))
    }

    pub fn manuscript_notebook(&self) -> Notebook {
        self.manuscript_key().and_then(|k| self.kv.lock().unwrap().read(&k)).unwrap_or_default()
    }

    fn keep_notebook(&mut self, book: &Notebook, cx: &mut Context<Self>) -> bool {
        let Some(key) = self.manuscript_key() else { return false };
        let kept = self.kv.lock().unwrap().write(&key, book);
        if let Err(e) = &kept {
            self.tell(e.to_string(), true, cx);
        }
        kept.is_ok()
    }

    pub fn pick_manuscript_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.manuscript.as_mut() {
            (st.tab, st.claim) = (tab, None);
            cx.notify();
        }
    }

    /// Choisit un chapitre ; son texte sert de départ à la prochaine variante.
    pub fn pick_manuscript_chapter(&mut self, at: usize, cx: &mut Context<Self>) {
        let text = self
            .manuscript_reading()
            .and_then(|r| r.chapters.get(at).cloned())
            .zip(self.manuscript_text())
            .map_or(String::new(), |(c, (_, t))| t[c.body..c.end].trim().replace("\r\n", "\n"));
        let Some(st) = self.projets.manuscript.as_mut() else { return };
        st.chapter = at;
        for (e, value) in [(st.text.clone(), text), (st.name.clone(), String::new())] {
            e.update(cx, |e, cx| e.set_text(value, cx));
        }
        cx.notify();
    }

    pub fn move_manuscript_chapter(&mut self, at: usize, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, _)) = self.manuscript_text() else { return };
        if !self.draft_open(&path, cx) {
            self.rewrite_note(&path, |t| Ok(manuscript::move_chapter(t, at, down).unwrap_or_else(|| t.to_owned())), "Chapitre déplacé", window, cx);
        }
    }

    /// Remplit la variante en cours (captures et essais).
    pub fn type_manuscript_variant(&mut self, name: &str, text: &str, cx: &mut Context<Self>) {
        let Some(st) = self.projets.manuscript.as_ref() else { return };
        for (e, value) in [(st.name.clone(), name), (st.text.clone(), text)] {
            e.update(cx, |e, cx| e.set_text(value, cx));
        }
    }

    fn manuscript_title(&mut self) -> Option<String> {
        let at = self.projets.manuscript.as_ref()?.chapter;
        self.manuscript_reading()?.chapters.get(at).map(|c| c.title.clone())
    }

    pub fn save_manuscript_variant(&mut self, cx: &mut Context<Self>) {
        let Some(title) = self.manuscript_title() else { return };
        let Some(st) = self.projets.manuscript.as_ref() else { return };
        let (name, text) = (st.name.read(cx).text().to_owned(), st.text.read(cx).text().to_owned());
        let mut book = self.manuscript_notebook();
        match book.save(&title, &name, &text) {
            Ok(()) if self.keep_notebook(&book, cx) => self.tell("Variante enregistrée dans l’atelier", false, cx),
            Ok(()) => {}
            Err(e) => self.tell(e, true, cx),
        }
    }

    pub fn read_manuscript_variant(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(v) = self.manuscript_notebook().versions.into_iter().find(|v| v.id == id) {
            self.type_manuscript_variant(&v.name, &v.text, cx);
        }
    }

    /// Met la variante dans la note ; le texte remplacé devient « Avant … ».
    pub fn insert_manuscript_variant(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.projets.manuscript.as_ref().map(|st| st.chapter) else { return };
        let Some((path, text)) = self.manuscript_text().map(|(p, t)| (p, t.to_owned())) else { return };
        if self.draft_open(&path, cx) {
            return;
        }
        let mut book = self.manuscript_notebook();
        let Some(next) = book.insert(&text, at, id) else { return };
        if self.keep_notebook(&book, cx) {
            self.rewrite_note(&path, |_| Ok(next), "Variante insérée dans la note", window, cx);
        }
    }

    pub fn remove_manuscript_variant(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut book = self.manuscript_notebook();
        book.versions.retain(|v| v.id != id);
        if self.keep_notebook(&book, cx) {
            self.tell("Variante retirée", false, cx);
        }
    }

    /// Ouvre la source d’une affirmation, ou la referme.
    pub fn ask_manuscript_source(&mut self, claim: Option<&str>, cx: &mut Context<Self>) {
        let known = claim.and_then(|k| self.manuscript_notebook().claims.get(k).cloned()).unwrap_or_default();
        let Some(st) = self.projets.manuscript.as_mut() else { return };
        st.claim = claim.map(str::to_owned);
        st.link.clone().update(cx, |e, cx| e.set_text(known, cx));
        cx.notify();
    }

    pub fn save_manuscript_source(&mut self, link: &str, cx: &mut Context<Self>) {
        let Some(claim) = self.projets.manuscript.as_ref().and_then(|st| st.claim.clone()) else { return };
        let mut book = self.manuscript_notebook();
        match book.set_source(&claim, link) {
            Ok(()) if self.keep_notebook(&book, cx) => {
                self.ask_manuscript_source(None, cx);
                self.tell("Source notée", false, cx);
            }
            Ok(()) => {}
            Err(e) => self.tell(e, true, cx),
        }
    }

    pub fn add_manuscript_name(&mut self, preferred: &str, variants: &str, cx: &mut Context<Self>) {
        let mut book = self.manuscript_notebook();
        match book.add_name(preferred, variants) {
            Ok(()) if self.keep_notebook(&book, cx) => {
                let inputs = self.projets.manuscript.as_ref().map(|st| [st.preferred.clone(), st.aliases.clone()]);
                for e in inputs.into_iter().flatten() {
                    e.update(cx, |e, cx| e.set_text("", cx));
                }
                cx.notify();
            }
            Ok(()) => {}
            Err(e) => self.tell(e, true, cx),
        }
    }

    pub fn remove_manuscript_name(&mut self, preferred: &str, cx: &mut Context<Self>) {
        let mut book = self.manuscript_notebook();
        book.names.retain(|n| n.preferred != preferred);
        self.keep_notebook(&book, cx);
        cx.notify();
    }

    fn go_to_manuscript_chapter(&mut self, title: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.projets.manuscript.as_ref().and_then(|st| self.note_at(&st.note)) else { return };
        self.projets.manuscript = None;
        self.open_note(id, window, cx);
        self.reach_in_note(Some(title), cx);
    }

    pub fn export_manuscript(&mut self, kind: Export, cx: &mut Context<Self>) {
        let Some(id) = self.projets.manuscript.as_ref().and_then(|st| self.note_at(&st.note)) else { return };
        let ext = if kind == Export::Epub { "epub" } else { "docx" };
        let name = format!("{}.{ext}", crate::donnees::file_name(&self.vault.note(id).title));
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                let _ = this.update(cx, |this, cx| this.export_manuscript_to(kind, path, cx));
            }
        })
        .detach();
    }

    /// Écrit le livre en arrière-plan : un long manuscrit ne fige pas l’écran.
    pub fn export_manuscript_to(&mut self, kind: Export, path: PathBuf, cx: &mut Context<Self>) {
        let Some(id) = self.projets.manuscript.as_ref().and_then(|st| self.note_at(&st.note)) else { return };
        let vault = self.vault.clone();
        let work = cx.background_spawn(async move {
            let note = vault.note(id);
            let bytes = match kind {
                Export::Epub => manuscript::epub(&note.title, &note.text, &chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
                Export::Docx => manuscript::docx(&note.title, &note.text),
            }?;
            std::fs::write(path, bytes).map_err(|e| format!("Le manuscrit n’a pas pu être enregistré : {e}"))
        });
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| match done {
                Ok(()) => this.tell(if kind == Export::Epub { "Livre EPUB enregistré" } else { "Document Word enregistré" }, false, cx),
                Err(e) => this.tell(e, true, cx),
            });
        })
        .detach();
    }

    /// Manuscrit de démonstration, ouvert dans l’atelier au tour suivant (captures).
    pub fn show_demo_manuscript(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = "# Le phare de Kermorvan\n\nAnna Morel arrive un soir de tempête. Le gardien ne l’attendait plus.\n\n## La traversée\n\nLe bac met quarante minutes par temps calme. Ce soir-là, il en met 95.\n\nAnna M. garde les yeux sur la lampe. Elle compte les éclats, puis les secondes entre deux éclats.\n\n## Le gardien\n\nYann Le Goff vit seul depuis 1987. Il parle peu, et jamais de la lampe.\n\n> On n’éteint pas un phare, on le laisse dormir.\n\n# La lampe\n\n## Le carnet\n\nA. Morel trouve un carnet sous l’escalier. Les relevés s’arrêtent en mars 1994.\n\n## La panne\n\nSelon les études, 80 % des pannes viennent du mercure.\n\n# Retour\n\nLe jour se lève sur une mer plate.\n";
        self.apply_op(crate::actions::Op::Write { path: "Création/Le phare.md".into(), text: text.into(), expected: None }, None, "", window, cx);
    }

    /// Carnet rempli pour les captures : une variante, un nom et une source.
    pub fn fill_demo_manuscript(&mut self, cx: &mut Context<Self>) {
        self.pick_manuscript_chapter(1, cx);
        self.type_manuscript_variant("Plus courte", "Le bac met quarante minutes par temps calme. Ce soir-là, il en met 95.\n\nAnna ne quitte pas la lampe des yeux.", cx);
        self.save_manuscript_variant(cx);
        self.add_manuscript_name("Anna Morel", "Anna M., A. Morel", cx);
        self.notice = None;
    }

    pub(crate) fn render_manuscript(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let height = f32::from(window.viewport_size().height);
        let Some((tab, note)) = self.projets.manuscript.as_ref().map(|st| (st.tab, st.note.clone())) else { return div().into_any_element() };
        let title = self.note_at(&note).map(|id| self.vault.note(id).title.clone()).unwrap_or_default();
        let back = button("retour-manuscrit", "Revenir", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, w, cx| this.close_manuscript(w, cx)));
        let tabs: Vec<_> = Tab::ALL
            .into_iter()
            .enumerate()
            .map(|(i, (tab, label))| (label.into(), div().id(("manuscrit-onglet", i)).tab_index(0).on_click(cx.listener(move |this, _, _, cx| this.pick_manuscript_tab(tab, cx)))))
            .collect();
        let at = Tab::ALL.iter().position(|(t, _)| *t == tab).unwrap_or(0);
        let header = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Atelier du manuscrit", cx)))
                    .child(div().text_size(px(14.)).line_height(px(20.)).text_color(t.text_secondary).child(title)),
            )
            .child(div().id("manuscrit-onglets").role(Role::TabList).child(segmented("manuscrit-segments", tabs, at, cx)));
        let content = match tab {
            Tab::Plan => self.manuscript_plan(cx),
            Tab::Variants => self.manuscript_variants(cx),
            Tab::Checks => self.manuscript_checks(cx),
            Tab::Exports => self.manuscript_exports(cx),
        };
        let tall = (height - TOP_BAR - DOCK_ZONE - 172.).max(240.);
        div()
            .id("manuscrit")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().flex_none().child(back))
            .child(header)
            .child(div().id(("manuscrit-contenu", at)).h(px(tall)).overflow_y_scroll().child(content))
            .into_any_element()
    }

    fn manuscript_plan(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(reading) = self.manuscript_reading() else { return div() };
        let t = cx.theme().clone();
        if reading.chapters.is_empty() {
            return self.quiet(NO_TITLE, cx);
        }
        let mut rows = vec![];
        for (i, c) in reading.chapters.iter().enumerate() {
            let peers = manuscript::siblings(&reading.chapters, i);
            let (first, last) = (peers.first() == Some(&i), peers.last() == Some(&i));
            let (title, hover) = (c.title.clone(), t.raised);
            let words = reading.words[i];
            let step = |id: &'static str, glyph: Icon, label: String, down: bool, on: bool, cx: &mut Context<Self>| {
                // La place reste prise : les flèches s’alignent d’une ligne à l’autre.
                if on {
                    icon_button((id, i), glyph, label, cx).on_click(cx.listener(move |this, _, w, cx| this.move_manuscript_chapter(i, down, w, cx))).into_any_element()
                } else {
                    div().size(px(32.)).into_any_element()
                }
            };
            let up = step("chapitre-monter", Icon::ChevronUp, format!("Monter {title}"), false, !first, cx);
            let down = step("chapitre-descendre", Icon::ChevronDown, format!("Descendre {title}"), true, !last, cx);
            let open = title.clone();
            rows.push(
                div()
                    .id(("chapitre", i))
                    .role(Role::ListItem)
                    .pl(px(12. + 20. * (c.level - 1) as f32))
                    .pr(space::S2)
                    .min_h(px(40.))
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .rounded(radius::ROW)
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .id(("chapitre-ouvrir", i))
                            .role(Role::Button)
                            .aria_label(format!("Ouvrir {title} dans la note"))
                            .tab_index(0)
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .cursor_pointer()
                            .rounded(radius::ROW)
                            .focus_visible(|s| s.border_1().border_color(t.accent))
                            .text_size(px(if c.level == 1 { 16. } else { 14. }))
                            .line_height(px(24.))
                            .when(c.level == 1, |d| d.font_weight(FontWeight::MEDIUM))
                            .text_color(if c.level < 3 { t.text } else { t.text_secondary })
                            .child(title)
                            .on_click(cx.listener(move |this, _, w, cx| this.go_to_manuscript_chapter(open.clone(), w, cx))),
                    )
                    .child(div().flex_none().text_size(px(13.)).text_color(t.text_muted).child(format!("{words} mot{}", if words > 1 { "s" } else { "" })))
                    .child(div().flex().flex_none().child(up).child(down)),
            );
        }
        div().id("plan-manuscrit").max_w(px(840.)).flex().flex_col().gap(px(2.)).children(rows).map(|d| div().child(d.role(Role::List).aria_label(tr("Plan du manuscrit", cx))))
    }

    fn manuscript_variants(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(reading) = self.manuscript_reading() else { return div() };
        let t = cx.theme().clone();
        if reading.chapters.is_empty() {
            return self.quiet("Ajoute d’abord un titre de chapitre dans ta note", cx);
        }
        let last = reading.chapters.len() - 1;
        let Some(st) = self.projets.manuscript.as_mut() else { return div() };
        st.chapter = st.chapter.min(last);
        let (at, name, text) = (st.chapter, st.name.clone(), st.text.clone());
        let chapter = &reading.chapters[at];
        let book = self.manuscript_notebook();
        let mut list = vec![];
        for (i, c) in reading.chapters.iter().enumerate() {
            let kept = book.of_chapter(&c.title).count();
            let trailing = if kept > 0 { kept.to_string() } else { String::new() };
            list.push(
                list_row(("variante-chapitre", i), Icon::File, c.title.clone(), trailing, i == at, cx)
                    .aria_selected(i == at)
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_manuscript_chapter(i, cx))),
            );
        }
        let now = self.manuscript_text().map(|(_, text)| text[chapter.body..chapter.end].trim().to_owned()).unwrap_or_default();
        let total = now.lines().count();
        let heading = |text: &'static str| div().h(px(20.)).text_size(px(13.)).text_color(t.text_secondary).child(text);
        let paper = div()
            .id(("variante-actuelle", at))
            .h(px(320.))
            .p(space::S3)
            .overflow_y_scroll()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(t.hairline)
            .text_size(px(14.))
            .line_height(px(22.))
            .text_color(t.text_secondary)
            .children(now.lines().take(MAX_LINES).map(|l| div().min_h(px(22.)).child(l.to_owned())))
            .when(total == 0, |d| d.child(div().text_color(t.text_muted).child(tr("Ce chapitre n’a pas encore de texte", cx))))
            .when(total > MAX_LINES, |d| d.child(div().text_color(t.text_muted).child(format!("{} lignes de plus", total - MAX_LINES))));
        let typing = div()
            .id("variante-texte")
            .h(px(320.))
            .p(space::S3)
            .overflow_y_scroll()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(t.hairline_strong)
            .bg(t.raised)
            .text_size(px(14.))
            .line_height(px(22.))
            .child(text);
        let mut kept = vec![];
        for (i, v) in book.of_chapter(&chapter.title).enumerate() {
            let (a, b, c) = (v.id.clone(), v.id.clone(), v.id.clone());
            let actions = vec![
                button(("variante-relire", i), "Relire", ButtonKind::Ghost, cx)
                    .aria_label(format!("Relire {}", v.name))
                    .on_click(cx.listener(move |this, _, _, cx| this.read_manuscript_variant(&a, cx))),
                button(("variante-inserer", i), "Insérer dans la note", ButtonKind::Secondary, cx)
                    .aria_label(format!("Insérer {} dans la note", v.name))
                    .on_click(cx.listener(move |this, _, w, cx| this.insert_manuscript_variant(&b, w, cx))),
                icon_button(("variante-retirer", i), Icon::Trash, format!("Retirer {}", v.name), cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_manuscript_variant(&c, cx))),
            ];
            let excerpt: String = v.text.split_whitespace().take(24).collect::<Vec<_>>().join(" ");
            kept.push(self.tool_row(("variante", i), v.name.clone(), excerpt, actions, cx));
        }
        let column = || div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S2);
        div()
            .flex()
            .items_start()
            .gap(space::S6)
            .child(div().id("variantes-chapitres").role(Role::List).aria_label(tr("Chapitres", cx)).w(px(240.)).flex_none().flex().flex_col().gap(space::S1).children(list))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .max_w(px(1120.))
                    .flex()
                    .flex_col()
                    .gap(space::S4)
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(space::S4)
                            .child(column().child(heading("Texte dans la note")).child(paper))
                            .child(column().child(heading("Texte de la variante")).child(typing)),
                    )
                    .child(
                        div().flex().items_end().gap(space::S3).child(div().flex_1().max_w(px(360.)).child(field("Nom de la variante", name, cx))).child(
                            button("variante-garder", "Enregistrer la variante", ButtonKind::Primary, cx)
                                .h(px(40.))
                                .on_click(cx.listener(|this, _, _, cx| this.save_manuscript_variant(cx))),
                        ),
                    )
                    .when(!kept.is_empty(), |d| d.child(div().flex().flex_col().gap(space::S2).child(self.tool_heading("Variantes de ce chapitre", cx)).children(kept))),
            )
    }

    fn manuscript_checks(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(reading) = self.manuscript_reading() else { return div() };
        let t = cx.theme().clone();
        let book = self.manuscript_notebook();
        let Some(st) = self.projets.manuscript.as_ref() else { return div() };
        let (open, link, preferred, aliases) = (st.claim.clone(), st.link.clone(), st.preferred.clone(), st.aliases.clone());
        let mut claims = vec![];
        for (i, c) in reading.claims.iter().enumerate() {
            let source = book.claims.get(&c.key).cloned();
            let (key, asked) = (c.key.clone(), open.as_ref() == Some(&c.key));
            let mut actions = vec![];
            if let Some(url) = source.clone() {
                actions
                    .push(button(("source-ouvrir", i), "Ouvrir", ButtonKind::Ghost, cx).aria_label(tr("Ouvrir la source", cx)).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))));
            }
            actions.push(
                button(("source-noter", i), if source.is_some() { "Modifier la source" } else { "Noter une source" }, ButtonKind::Secondary, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.ask_manuscript_source((!asked).then_some(key.as_str()), cx))),
            );
            let detail = match &source {
                Some(url) => format!("{}, source notée : {url}", c.chapter),
                None => format!("{}, à vérifier", c.chapter),
            };
            let row = self.tool_row(("affirmation", i), c.sentence.clone(), detail, actions, cx);
            let form = asked.then(|| {
                let typed = link.clone();
                div().flex().items_end().gap(space::S3).pb(space::S3).child(div().flex_1().child(field("Lien de vérification", link.clone(), cx))).child(
                    button("source-garder", "Enregistrer la source", ButtonKind::Primary, cx).h(px(40.)).on_click(cx.listener(move |this, _, _, cx| {
                        let link = typed.read(cx).text().to_owned();
                        this.save_manuscript_source(&link, cx)
                    })),
                )
            });
            claims.push(div().flex().flex_col().gap(space::S3).child(row).children(form));
        }
        let found = self.manuscript_text().map(|(_, text)| manuscript::names(text, &book.names)).unwrap_or_default();
        let mut names = vec![];
        for (i, n) in book.names.iter().enumerate() {
            let seen: Vec<_> = found.iter().filter(|f| f.preferred == n.preferred).collect();
            let mut detail = match seen.len() {
                0 => format!("Aucune occurrence de {}", n.variants.join(", ")),
                1 => format!("« {} » dans {}", seen[0].variant, seen[0].chapter),
                k => {
                    let mut places: Vec<String> = vec![];
                    for f in &seen {
                        let place = format!("« {} » dans {}", f.variant, f.chapter);
                        if !places.contains(&place) {
                            places.push(place);
                        }
                    }
                    let more = places.len().saturating_sub(4);
                    places.truncate(4);
                    format!("{k} fois : {}{}", places.join(", "), if more > 0 { format!(" et {more} autres endroits") } else { String::new() })
                }
            };
            if found.len() == 200 && !seen.is_empty() {
                detail += " (200 premières trouvées)";
            }
            let who = n.preferred.clone();
            let remove =
                icon_button(("nom-retirer", i), Icon::Trash, format!("Retirer {who}"), cx).on_click(cx.listener(move |this, _, _, cx| this.remove_manuscript_name(&who, cx)));
            names.push(self.tool_row(("nom", i), n.preferred.clone(), detail, vec![remove], cx).cursor_default());
        }
        let (a, b) = (preferred.clone(), aliases.clone());
        let none = claims.is_empty();
        div().child(
            div()
                .max_w(px(840.))
                .flex()
                .flex_col()
                .gap(space::S2)
                .text_color(t.text)
                .child(self.tool_heading("Affirmations à vérifier", cx))
                .children(claims)
                .when(none, |d| d.child(self.quiet("Aucune affirmation chiffrée ou sans référence repérée", cx)))
                .child(self.tool_heading("Noms et appellations", cx).pt(space::S6))
                .children(names)
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap(space::S3)
                        .pt(space::S2)
                        .child(div().w(px(240.)).flex_none().child(field("Nom à conserver", preferred, cx)))
                        .child(div().flex_1().min_w(px(0.)).child(field("Variantes à repérer, séparées par une virgule", aliases, cx)))
                        .child(button("nom-ajouter", "Vérifier ce nom", ButtonKind::Secondary, cx).h(px(40.)).on_click(cx.listener(move |this, _, _, cx| {
                            let (preferred, variants) = (a.read(cx).text().to_owned(), b.read(cx).text().to_owned());
                            this.add_manuscript_name(&preferred, &variants, cx)
                        }))),
                ),
        )
    }

    fn manuscript_exports(&mut self, cx: &mut Context<Self>) -> Div {
        let mut rows = vec![];
        for (i, (kind, title, detail)) in [
            (Export::Epub, "Livre EPUB", "Pour une liseuse : sommaire, un fichier par chapitre et notes à la fin"),
            (Export::Docx, "Document Word", "Titres, citations et vraies notes de bas de page, à relire ou annoter"),
        ]
        .into_iter()
        .enumerate()
        {
            let label: SharedString = if kind == Export::Epub { "Exporter en EPUB" } else { "Exporter en DOCX" }.into();
            let go = button(("exporter", i), label, ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| this.export_manuscript(kind, cx)));
            rows.push(self.tool_row(("export", i), title, detail, vec![go], cx));
        }
        div().child(div().max_w(px(760.)).flex().flex_col().gap(space::S2).children(rows).child(self.quiet("Les exports reprennent la version enregistrée de la note", cx)))
    }
}
