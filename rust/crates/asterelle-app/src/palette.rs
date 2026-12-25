//! Palette Ctrl+K : notes, commandes et question à l’assistant dans un seul champ.
//! Elle remplace l’ancien Ctrl+J : la dernière ligne envoie la saisie à l’assistant.

use std::sync::Arc;
use std::time::Instant;

use asterelle_core::NoteId;
use asterelle_search::{Entry, fold, search_top};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{icon, keycap};
use asterelle_ui::editor::{self, Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, actions,
    div, px,
};

use crate::View;

actions!(palette, [Fermer]);

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Go(View),
    Duo,
    Assistant,
    Coworking,
    Memoire(crate::memoire::Tab),
    ToggleTheme,
    NewNote,
    NewProject,
    Capture,
    Music,
    Guide,
    Invitation,
    Library,
    NoteTools,
    Manuscript,
    Sorting,
    Tables,
    Article,
    FocusClock,
    Note(NoteId),
    Ask(String),
}

pub enum PaletteEvent {
    Run(Command),
    Dismiss,
}

#[derive(Clone)]
pub struct Item {
    pub icon: Icon,
    pub label: SharedString,
    pub detail: SharedString,
    pub command: Command,
}

/// Ce que la palette sait du coffre : l’index de recherche et les titres.
#[derive(Clone)]
pub struct Catalog {
    pub entries: Arc<Vec<Entry>>,
    pub titles: Arc<Vec<SharedString>>,
    pub folders: Arc<Vec<SharedString>>,
    pub recent: Arc<Vec<NoteId>>,
}

pub struct Palette {
    catalog: Catalog,
    field: Entity<TextEditor>,
    items: Vec<Item>,
    selected: usize,
    paper: bool,
    /// Durée du dernier calcul de résultats, en millisecondes.
    pub last_query_ms: f32,
    _changed: Subscription,
}

impl EventEmitter<PaletteEvent> for Palette {}

impl Focusable for Palette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

fn commands(paper: bool) -> Vec<Item> {
    let item = |icon, label: &'static str, command| Item { icon, label: label.into(), detail: SharedString::default(), command };
    vec![
        item(Icon::House, "Aller au Bureau", Command::Go(View::Bureau)),
        item(Icon::NotebookPen, "Ouvrir les notes", Command::Go(View::Notes)),
        item(Icon::Orbit, "Ouvrir l’Atlas", Command::Go(View::Atlas)),
        item(Icon::Calendar, "Ouvrir l’agenda", Command::Go(View::Agenda)),
        item(Icon::Journal, "Écrire le journal du jour", Command::Go(View::Journal)),
        item(Icon::Spaces, "Voir les espaces", Command::Go(View::Espaces)),
        item(Icon::Hammer, "Mon atelier", Command::Go(View::Projets)),
        item(Icon::FilePlus, "Nouvelle note", Command::NewNote),
        item(Icon::Plus, "Nouveau projet", Command::NewProject),
        item(Icon::Inbox, "Capture rapide", Command::Capture),
        item(Icon::FolderInput, "Tri des captures", Command::Sorting),
        item(Icon::Settings, "Ouvrir les réglages", Command::Go(View::Reglages)),
        item(Icon::Compare, "Mode Duo", Command::Duo),
        item(Icon::Messages, "Assistant", Command::Assistant),
        item(Icon::Terminal, "Coworking avec Claude Code", Command::Coworking),
        item(Icon::Brain, "Ma mémoire", Command::Memoire(crate::memoire::Tab::Vue)),
        item(Icon::Link, "Relier deux idées", Command::Memoire(crate::memoire::Tab::Relier)),
        item(Icon::Network, "Correspondances", Command::Memoire(crate::memoire::Tab::Correspondances)),
        item(Icon::Link, "Ouvrir une invitation", Command::Invitation),
        item(Icon::BookOpen, "Documents de référence", Command::Library),
        item(Icon::SlidersHorizontal, "Outils des notes", Command::NoteTools),
        item(Icon::BookOpen, "Atelier du manuscrit", Command::Manuscript),
        item(Icon::Panels, "Tables de données", Command::Tables),
        item(Icon::Archive, "Garder un article", Command::Article),
        item(Icon::Clock, "Démarrer un minuteur", Command::FocusClock),
        item(Icon::Music, "Musique", Command::Music),
        item(Icon::BookOpen, "Premiers pas", Command::Guide),
        if paper {
            item(Icon::Moon, "Passer au thème nuit", Command::ToggleTheme)
        } else {
            item(Icon::Sun, "Passer au thème papier", Command::ToggleTheme)
        },
    ]
}

impl Palette {
    pub fn new(catalog: Catalog, query: &str, paper: bool, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let mut e = TextEditor::new(query, cx).single_line("Rechercher une note ou une action");
            e.revision = 0;
            e
        });
        let changed = cx.subscribe(&field, |this, _, _: &Changed, cx| {
            this.refresh(cx);
            cx.notify();
        });
        let mut palette = Self { catalog, field, items: Vec::new(), selected: 0, paper, last_query_ms: 0.0, _changed: changed };
        palette.refresh(cx);
        palette
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.set_text(query, cx));
        self.refresh(cx);
    }

    fn refresh(&mut self, cx: &App) {
        let started = Instant::now();
        let query = self.field.read(cx).text().trim().to_owned();
        let note_item = |id: NoteId, catalog: &Catalog| Item {
            icon: Icon::File,
            label: catalog.titles[id.0].clone(),
            detail: catalog.folders[id.0].clone(),
            command: Command::Note(id),
        };
        let mut items = Vec::new();
        if query.is_empty() {
            items.extend(commands(self.paper));
            items.extend(self.catalog.recent.iter().take(5).map(|&id| note_item(id, &self.catalog)));
        } else {
            let folded = fold(&query);
            items.extend(commands(self.paper).into_iter().filter(|c| fold(&c.label).contains(&folded)).take(3));
            items.extend(search_top(&self.catalog.entries, &query, 8).iter().map(|h| note_item(NoteId(h.index()), &self.catalog)));
            items.push(Item {
                icon: Icon::Messages,
                label: "Demander à l’assistant".into(),
                detail: query.clone().into(),
                command: Command::Ask(query),
            });
        }
        self.items = items;
        self.selected = 0;
        self.last_query_ms = started.elapsed().as_secs_f32() * 1000.0;
    }

    fn run(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.items.get(index) {
            cx.emit(PaletteEvent::Run(item.command.clone()));
        }
    }

    fn on_enter(&mut self, _: &editor::Newline, _: &mut Window, cx: &mut Context<Self>) {
        self.run(self.selected, cx);
    }

    fn on_up(&mut self, _: &editor::Up, _: &mut Window, cx: &mut Context<Self>) {
        self.selected = self.selected.checked_sub(1).unwrap_or(self.items.len().saturating_sub(1));
        cx.notify();
    }

    fn on_down(&mut self, _: &editor::Down, _: &mut Window, cx: &mut Context<Self>) {
        self.selected = if self.selected + 1 >= self.items.len() { 0 } else { self.selected + 1 };
        cx.notify();
    }

    fn on_close(&mut self, _: &Fermer, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(PaletteEvent::Dismiss);
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let rows = self.items.iter().enumerate().map(|(i, item)| {
            let selected = i == self.selected;
            let hover = t.raised;
            div()
                .id(("resultat", i))
                .role(Role::ListItem)
                .aria_label(item.label.clone())
                .h(px(40.))
                .px(space::S3)
                .flex()
                .items_center()
                .gap(space::S3)
                .rounded(radius::ROW)
                .cursor_pointer()
                .when(selected, |s| s.bg(t.raised).border_1().border_color(t.hairline_strong))
                .when(!selected, |s| s.hover(move |s| s.bg(hover)))
                .on_click(cx.listener(move |this, _, _, cx| this.run(i, cx)))
                .child(icon(item.icon, 16., if selected { t.text } else { t.text_muted }))
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(14.))
                        .font_weight(if selected { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                        .text_color(if selected { t.text } else { t.text_secondary })
                        .child(item.label.clone()),
                )
                .child(
                    div()
                        .max_w(px(220.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.))
                        .text_color(t.text_muted)
                        .child(item.detail.clone()),
                )
        });
        div()
            .key_context("Palette")
            .on_action(cx.listener(Self::on_enter))
            .on_action(cx.listener(Self::on_up))
            .on_action(cx.listener(Self::on_down))
            .on_action(cx.listener(Self::on_close))
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .h(px(56.))
                    .px(space::S4)
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .border_b_1()
                    .border_color(t.hairline)
                    .child(icon(Icon::Search, 18., t.text_muted))
                    .child(div().flex_1().child(self.field.clone())),
            )
            .child(
                div()
                    .id("resultats")
                    .role(Role::List)
                    .p(space::S2)
                    .max_h(px(400.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(rows),
            )
            .child(
                div()
                    .h(px(40.))
                    .px(space::S4)
                    .flex()
                    .items_center()
                    .gap(space::S4)
                    .border_t_1()
                    .border_color(t.hairline)
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(div().flex().items_center().gap(space::S1).child(keycap("↑", cx)).child(keycap("↓", cx)).child(tr("choisir", cx)))
                    .child(div().flex().items_center().gap(space::S1).child(keycap("Entrée", cx)).child(tr("ouvrir", cx)))
                    .child(div().flex().items_center().gap(space::S1).child(keycap("Échap", cx)).child(tr("fermer", cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asterelle_core::synthetic;
    use gpui::TestAppContext;

    fn catalog(vault: &asterelle_core::Vault) -> Catalog {
        crate::catalog(vault)
    }

    #[gpui::test]
    fn typing_finds_notes_and_always_offers_to_ask(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(asterelle_ui::Theme::nuit()));
        let vault = asterelle_core::demo::vault();
        let cat = catalog(&vault);
        let (palette, cx) = cx.add_window_view(|_, cx| Palette::new(cat, "", false, cx));
        palette.update(cx, |p, cx| {
            assert_eq!(p.items()[0].command, Command::Go(View::Bureau));
            p.set_query("interferences", cx);
            let first = &p.items()[0];
            assert_eq!(first.label.as_ref(), "Interférences", "accents ignorés à la saisie");
            assert_eq!(p.items().last().map(|i| i.command.clone()), Some(Command::Ask("interferences".into())));
        });
    }

    #[gpui::test]
    fn arrows_wrap_and_enter_runs_the_selection(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(asterelle_ui::Theme::nuit()));
        let vault = asterelle_core::demo::vault();
        let cat = catalog(&vault);
        let (palette, cx) = cx.add_window_view(|_, cx| Palette::new(cat, "atlas", false, cx));
        let ran = std::rc::Rc::new(std::cell::RefCell::new(None));
        let log = ran.clone();
        cx.update(|_, cx| {
            cx.subscribe(&palette, move |_, e: &PaletteEvent, _| {
                if let PaletteEvent::Run(c) = e {
                    *log.borrow_mut() = Some(c.clone());
                }
            })
            .detach();
        });
        palette.update_in(cx, |p, w, cx| {
            p.on_up(&editor::Up, w, cx);
            assert_eq!(p.selected(), p.items().len() - 1);
            p.on_down(&editor::Down, w, cx);
            assert_eq!(p.selected(), 0);
            p.on_enter(&editor::Newline, w, cx);
        });
        assert_eq!(*ran.borrow(), Some(Command::Go(View::Atlas)));
    }

    #[gpui::test]
    fn ten_thousand_notes_are_searched_in_one_pass(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(asterelle_ui::Theme::nuit()));
        let vault = synthetic::vault(10_000, 7);
        let cat = catalog(&vault);
        let (palette, cx) = cx.add_window_view(|_, cx| Palette::new(cat, "", false, cx));
        palette.update(cx, |p, cx| {
            p.set_query("liens", cx);
            // 3 commandes au plus, 8 notes, la question : la liste reste courte quel que soit le coffre.
            assert!(p.items().len() <= 12);
            assert!(p.items().iter().any(|i| matches!(i.command, Command::Note(_))));
        });
    }
}
