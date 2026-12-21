//! Atelier 2D d’un projet de jeu : niveaux en cases (format de la 0.8.2), pinceau par
//! calque, essai jouable au clavier. Les niveaux restent des notes de `<projet>/Niveaux/`.

use std::time::Duration;

use asterelle_studios::levels::{self, Facing, LAYERS, Layer, Level, Play, TILES, Tile, is_level_note, tile_of};
use asterelle_studios::projects::Project;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::actions::Op;
use crate::forms::Kind;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Brush,
    Erase,
}

pub(crate) struct LevelsState {
    /// Fiche du projet de jeu.
    pub project: String,
    pub selected: Option<String>,
    /// Niveau en cours d’édition, le texte de la note lu et s’il reste à enregistrer.
    pub draft: Option<(String, String, Level)>,
    pub dirty: bool,
    pub layer: Layer,
    pub tool: Tool,
    pub tile: &'static str,
    pub play: Option<Play>,
    pub focus: FocusHandle,
    /// Nombre de pas de chrono en cours (un seul à la fois).
    ticking: bool,
}

impl LevelsState {
    pub fn new(project: String, cx: &mut Context<Shell>) -> Self {
        Self {
            project,
            selected: None,
            draft: None,
            dirty: false,
            layer: Layer::Ground,
            tool: Tool::Brush,
            tile: "grass",
            play: None,
            focus: cx.focus_handle(),
            ticking: false,
        }
    }
}

fn first_tile(layer: Layer) -> &'static str {
    TILES.iter().find(|t| t.layer == layer).map_or("grass", |t| t.key)
}

impl Shell {
    /// Notes de niveau du projet, par titre.
    pub fn project_levels(&self, project: &Project) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .vault
            .notes()
            .iter()
            .filter(|n| is_level_note(&project.folder, &n.path, &n.text))
            .map(|n| (n.path.clone(), n.title.clone()))
            .collect();
        out.sort_by_key(|a| a.1.to_lowercase());
        out
    }

    /// Un essai de niveau est en cours.
    pub fn level_playing(&self) -> bool {
        self.projets.levels.as_ref().is_some_and(|s| s.play.is_some())
    }

    pub fn open_levels(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        let state = LevelsState::new(project.to_owned(), cx);
        self.projets.open = Some(project.to_owned());
        self.projets.levels = Some(state);
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_levels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_level(window, cx);
        self.projets.levels = None;
        cx.notify();
    }

    pub fn select_level(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.save_level(window, cx);
        if let Some(s) = self.projets.levels.as_mut() {
            s.selected = Some(path.to_owned());
            s.draft = None;
            s.dirty = false;
            s.play = None;
        }
        cx.notify();
    }

    /// Relit le niveau choisi si la note a changé et qu’aucune retouche n’attend.
    fn sync_level(&mut self) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some(path) = s.selected.clone() else { return };
        let Some(note) = self.vault.notes().iter().find(|n| n.path == path) else {
            // Un niveau tout juste créé attend son écriture sur le disque.
            if !matches!(&s.draft, Some((p, ..)) if *p == path) {
                s.selected = None;
                s.draft = None;
            }
            return;
        };
        let fresh = !matches!(&s.draft, Some((p, text, _)) if *p == path && *text == note.text);
        if fresh && !s.dirty {
            s.draft = Level::parse(&note.text).map(|l| (path, note.text.clone(), l));
        }
    }

    /// Enregistre le niveau retouché dans sa note.
    pub fn save_level(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        if !s.dirty {
            return;
        }
        let Some((path, _, level)) = s.draft.clone() else { return };
        s.dirty = false;
        self.rewrite_note(&path, |t| Ok(level.write_into(t)), "Niveau enregistré", window, cx);
        if let Some(s) = self.projets.levels.as_mut()
            && let Some(note) = self.vault.notes().iter().find(|n| n.path == path)
        {
            // En mémoire, l’écriture est faite : le brouillon suit la note.
            s.draft = Some((path, note.text.clone(), level));
        }
    }

    pub fn paint_level(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(s) = self.projets.levels.as_mut() else { return };
        if s.play.is_some() {
            return;
        }
        let tile = match s.tool {
            Tool::Brush => tile_of(s.tile).filter(|t| t.layer == s.layer),
            Tool::Erase => None,
        };
        let layer = s.layer;
        if let Some((_, _, level)) = s.draft.as_mut()
            && level.paint(layer, index, tile)
        {
            s.dirty = true;
            cx.notify();
        }
    }

    /// Lance l’essai (après enregistrement) ou l’arrête.
    pub fn toggle_level_play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let playing = self.projets.levels.as_ref().is_some_and(|s| s.play.is_some());
        if playing {
            if let Some(s) = self.projets.levels.as_mut() {
                s.play = None;
            }
            cx.notify();
            return;
        }
        self.save_level(window, cx);
        let Some(s) = self.projets.levels.as_mut() else { return };
        let Some((_, _, level)) = s.draft.as_ref() else { return };
        match Play::start(level) {
            Some(play) => {
                let timed = level.timer > 0;
                s.play = Some(play);
                window.focus(&s.focus, cx);
                if timed && !s.ticking {
                    s.ticking = true;
                    self.tick_level(cx);
                }
            }
            None => {
                let problem = level.problems().first().copied().unwrap_or("Le départ est bloqué : libère sa case pour essayer le niveau.");
                self.notice = Some(Notice { text: problem.into(), problem: true });
            }
        }
        cx.notify();
    }

    fn tick_level(&mut self, cx: &mut Context<Self>) {
        let timer = cx.background_executor().timer(Duration::from_millis(250));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                let Some(s) = this.projets.levels.as_mut() else { return };
                let level = s.draft.as_ref().map(|d| d.2.clone());
                match (s.play.as_mut(), level) {
                    (Some(play), Some(level)) if !play.won => {
                        play.tick(&level, 250);
                        cx.notify();
                        this.tick_level(cx);
                    }
                    _ => {
                        if let Some(s) = this.projets.levels.as_mut() {
                            s.ticking = false;
                        }
                    }
                }
            });
        })
        .detach();
    }

    pub fn level_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.projets.levels.as_mut() else { return false };
        let Some(level) = s.draft.as_ref().map(|d| d.2.clone()) else { return false };
        let Some(play) = s.play.as_mut() else { return false };
        let facing = match key {
            "up" | "w" | "z" => Some(Facing::Up),
            "down" | "s" => Some(Facing::Down),
            "left" | "a" | "q" => Some(Facing::Left),
            "right" | "d" => Some(Facing::Right),
            _ => None,
        };
        match (facing, key) {
            (Some(f), _) => {
                play.step(&level, f);
            }
            (None, "r") => play.back(&level),
            (None, "escape") => s.play = None,
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(crate) fn create_level(&mut self, title: &str, width: usize, height: usize, starter: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projets.levels.as_ref().and_then(|s| Project::from_path(&s.project)) else { return };
        let id = levels::fresh_id();
        let level = if starter { Level::starter(width, height, &id) } else { Level::empty(width, height, &id) };
        let taken = |p: &str| self.vault.notes().iter().any(|n| n.path.to_lowercase() == p.to_lowercase());
        match level.map_err(str::to_owned).and_then(|l| levels::new_level_note(&project.folder, title, &l, taken)) {
            Ok((path, text)) => {
                self.save_level(window, cx);
                self.apply_op(Op::Write { path: path.clone(), text: text.clone(), expected: None }, None, "Niveau créé", window, cx);
                self.adopt_level(path, text);
            }
            Err(e) => self.notice = Some(Notice { text: e.into(), problem: true }),
        }
        cx.notify();
    }

    /// Prend un niveau tout juste écrit comme niveau choisi, sans attendre le disque.
    fn adopt_level(&mut self, path: String, text: String) {
        if let Some(s) = self.projets.levels.as_mut() {
            s.selected = Some(path.clone());
            s.draft = Level::parse(&text).map(|l| (path, text, l));
            s.dirty = false;
            s.play = None;
        }
    }

    /// « Essayer le parcours » : crée le parcours des cristaux s’il n’y a aucun niveau, puis lance l’essai.
    pub fn try_starter_level(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projets.levels.as_ref().and_then(|s| Project::from_path(&s.project)) else { return };
        let existing = self.project_levels(&project).first().map(|l| l.0.clone());
        let path = match existing {
            Some(p) => p,
            None => {
                let path = format!("{}/Niveaux/{}.md", project.folder, levels::STARTER_TITLE);
                let level = Level::starter(18, 12, &levels::fresh_id()).expect("taille valide");
                let text = level.write_into(&format!("# {}\n", levels::STARTER_TITLE));
                self.apply_op(
                    Op::Write { path: path.clone(), text: text.clone(), expected: None },
                    None,
                    "Le parcours est enregistré dans ton projet. Arrête l’essai pour le modifier.",
                    window,
                    cx,
                );
                self.adopt_level(path, text);
                self.toggle_level_play(window, cx);
                return;
            }
        };
        self.select_level(&path, window, cx);
        self.sync_level();
        self.toggle_level_play(window, cx);
    }

    pub(crate) fn render_levels(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.sync_level();
        let t = cx.theme().clone();
        let Some(project) = self.projets.levels.as_ref().and_then(|s| Project::from_path(&s.project)) else {
            return div().into_any_element();
        };
        let mut list = self.project_levels(&project);
        if let Some((path, ..)) = self.projets.levels.as_ref().and_then(|s| s.draft.as_ref())
            && !list.iter().any(|l| l.0 == *path)
        {
            let title = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".md").to_owned();
            list.push((path.clone(), title));
        }
        if self.projets.levels.as_ref().is_some_and(|s| s.selected.is_none())
            && let Some(first) = list.first().map(|l| l.0.clone())
        {
            if let Some(s) = self.projets.levels.as_mut() {
                s.selected = Some(first);
            }
            self.sync_level();
        }
        let s = self.projets.levels.as_ref().expect("atelier ouvert");
        let playing = s.play.is_some();
        let selected = s.selected.clone();

        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .on_click(cx.listener(|this, _, w, cx| this.close_levels(w, cx)));
        let mut actions = div().flex().gap(space::S2);
        if s.dirty {
            actions = actions.child(button("enregistrer-niveau", "Enregistrer", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.save_level(w, cx))));
        }
        if s.draft.is_some() {
            actions = actions.child(
                button("essayer-niveau", if playing { "Arrêter l’essai" } else { "Essayer le niveau" }, ButtonKind::Secondary, cx)
                    .when(!playing, |b| b.child(icon(Icon::Play, 16., t.text_secondary)).flex_row_reverse())
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_level_play(w, cx))),
            );
        }
        actions = actions.child(button("nouveau-niveau", "Nouveau niveau", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.open_form(Kind::NewLevel, w, cx))));

        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child("Atelier 2D"))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(actions);

        let mut tabs = div().flex().flex_wrap().gap(space::S2);
        for (i, (path, title)) in list.iter().enumerate() {
            let chosen = selected.as_deref() == Some(path.as_str());
            let path = path.clone();
            tabs = tabs.child(
                button(("niveau", i), title.clone(), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(chosen)
                    .on_click(cx.listener(move |this, _, w, cx| this.select_level(&path, w, cx))),
            );
        }

        let page = div().id("atelier-2d").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4).child(div().flex().child(back)).child(header);
        if list.is_empty() {
            return page
                .child(
                    div()
                        .id("niveaux-vide")
                        .p(space::S6)
                        .rounded(radius::CARD)
                        .bg(t.card)
                        .border_1()
                        .border_color(t.hairline)
                        .flex()
                        .flex_col()
                        .gap(space::S3)
                        .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child("Aucun niveau pour l’instant"))
                        .child(div().text_size(px(14.)).text_color(t.text_secondary).child(
                            "Commence par le parcours des cristaux, prêt à jouer, ou crée un terrain libre. Chaque niveau est une note du dossier Niveaux.",
                        ))
                        .child(
                            div().flex().gap(space::S2).child(
                                button("essayer-parcours", "Essayer le parcours des cristaux", ButtonKind::Secondary, cx)
                                    .on_click(cx.listener(|this, _, w, cx| this.try_starter_level(w, cx))),
                            ),
                        ),
                )
                .into_any_element();
        }
        let Some((_, _, level)) = s.draft.clone() else {
            return page
                .child(tabs)
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child("Ce niveau n’est pas lisible : son bloc asterelle-level est abîmé. Ouvre la note pour le réparer."))
                .into_any_element();
        };
        let viewport = window.viewport_size();
        let side = 260.;
        let avail_w = f32::from(viewport.width) - 48. - side - 16.;
        let avail_h = f32::from(viewport.height) - TOP_BAR - 16. - DOCK_ZONE - 260.;
        let cell = (avail_w / level.width as f32).min(avail_h / level.height as f32).clamp(8., 40.).floor();
        let board = self.level_board(&level, cell, cx);
        let side_panel = if playing { self.play_panel(&level, cx) } else { self.tool_panel(&level, cx) };
        page.child(tabs)
            .child(div().flex().items_start().gap(space::S4).child(div().w(px(side)).flex_none().child(side_panel)).child(board))
            .into_any_element()
    }

    fn tool_panel(&self, level: &Level, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.levels.as_ref().expect("atelier ouvert");
        let layer_index = LAYERS.iter().position(|l| *l == s.layer).unwrap_or(0);
        let mut layers = div().id("calques").role(Role::Group).aria_label("Calque").flex().flex_wrap().gap(space::S1);
        for (i, l) in LAYERS.into_iter().enumerate() {
            let chosen = i == layer_index;
            layers = layers.child(
                button(("calque", i), l.label(), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(chosen).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if let Some(s) = this.projets.levels.as_mut() {
                            s.layer = l;
                            s.tile = first_tile(l);
                            s.tool = Tool::Brush;
                        }
                        cx.notify();
                    },
                )),
            );
        }
        let mut palette = div().flex().flex_col().gap(px(2.));
        let tool = s.tool;
        for (i, tile) in TILES.iter().filter(|x| x.layer == s.layer).enumerate() {
            let chosen = tool == Tool::Brush && s.tile == tile.key;
            let key = tile.key;
            let hover = t.raised;
            palette = palette.child(
                div()
                    .id(("tuile", i))
                    .role(Role::RadioButton)
                    .aria_label(tile.label)
                    .aria_selected(chosen)
                    .tab_index(0)
                    .h(px(28.))
                    .px(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .when(chosen, |d| d.bg(t.raised).border_1().border_color(t.hairline_strong))
                    .when(!chosen, |d| d.hover(move |s| s.bg(hover)))
                    .focus_visible(|s| s.border_1().border_color(t.accent))
                    .child(div().size(px(16.)).rounded(px(4.)).bg(rgb(tile.color)).border_1().border_color(t.hairline_strong))
                    .child(div().flex_1().text_size(px(14.)).text_color(if chosen { t.text } else { t.text_secondary }).child(tile.label))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(if tile.solid { "bloque" } else { "" }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.levels.as_mut() {
                            s.tile = key;
                            s.tool = Tool::Brush;
                        }
                        cx.notify();
                    })),
            );
        }
        let erase = button("gomme", "Gomme", if tool == Tool::Erase { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).on_click(cx.listener(|this, _, _, cx| {
            if let Some(s) = this.projets.levels.as_mut() {
                s.tool = Tool::Erase;
            }
            cx.notify();
        }));
        let problems = level.problems();
        panel("outils-niveau", cx)
            .child(meta(format!("{} × {} cases · {} cristaux", level.width, level.height, level.count("crystal")), cx))
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Calque"))
            .child(layers)
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child("Tuiles"))
            .child(palette)
            .child(div().flex().child(erase))
            .children(problems.into_iter().map(|p| div().text_size(px(13.)).text_color(t.negative).child(p)))
    }

    fn play_panel(&self, level: &Level, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.levels.as_ref().expect("atelier ouvert");
        let play = s.play.as_ref().expect("essai en cours");
        let (got, all) = play.crystals(level);
        let mut p = panel("essai-niveau", cx)
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(if play.won { "Niveau terminé" } else { "Essai en cours" }))
            .when(!level.hud.objective.is_empty(), |d| d.child(div().text_size(px(14.)).text_color(t.text_secondary).child(level.hud.objective.clone())))
            .child(meta(format!("Cristaux {got} sur {all}"), cx))
            .child(meta(format!("Points {}", play.points(level)), cx));
        if level.timer > 0 {
            let left = (u64::from(level.timer) * 1000).saturating_sub(play.elapsed) / 1000;
            p = p.child(meta(format!("Temps {}:{:02}", left / 60, left % 60), cx));
        }
        if !play.shared.inventory.is_empty() {
            let items: Vec<String> = play.shared.inventory.iter().enumerate().map(|(i, x)| format!("{} · {}", i + 1, x.as_ref().map_or("Vide", |x| x.label.as_str()))).collect();
            p = p.child(div().text_size(px(13.)).text_color(t.text_secondary).child(format!("Sac : {}", items.join(", "))));
        }
        if !play.hint.is_empty() {
            p = p.child(div().p(space::S3).rounded(radius::CONTROL).bg(t.raised).text_size(px(14.)).text_color(t.text).child(play.hint.clone()));
        }
        if !play.reason.is_empty() {
            p = p.child(div().text_size(px(14.)).text_color(if play.won { t.text } else { t.text_secondary }).child(play.reason.clone()));
        }
        p.child(div().text_size(px(13.)).text_color(t.text_muted).child("Flèches ou ZQSD pour avancer, R pour revenir au repère, Échap pour arrêter"))
            .child(div().flex().child(button("revenir-repere", "Revenir au repère", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                this.level_key("r", cx);
            }))))
    }

    fn level_board(&self, level: &Level, cell: f32, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let s = self.projets.levels.as_ref().expect("atelier ouvert");
        let play = s.play.as_ref();
        let mut rows = div().flex().flex_col().gap(px(1.));
        for y in 0..level.height {
            let mut row = div().flex().gap(px(1.));
            for x in 0..level.width {
                let i = y * level.width + x;
                let ground = level.cell(Layer::Ground, i).and_then(tile_of);
                let decor = level.cell(Layer::Decor, i).and_then(tile_of);
                let object = level.cell(Layer::Objects, i).and_then(tile_of).filter(|o| !(o.key == "crystal" && play.is_some_and(|p| p.collected.contains(&i))));
                let wall = level.cell(Layer::Walls, i).and_then(tile_of);
                let here = play.is_some_and(|p| p.index == i);
                let mut c = div()
                    .id(("case", i))
                    .size(px(cell))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(ground.map_or(t.raised, |g| rgb(g.color).into()))
                    .when_some(wall, |d, w: &Tile| d.border_2().border_color(rgb(w.color)))
                    .when(play.is_none(), |d| {
                        d.cursor_pointer()
                            .hover(|s| s.opacity(0.85))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.paint_level(i, cx)))
                            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                                if e.dragging() {
                                    this.paint_level(i, cx);
                                }
                            }))
                    });
                if let Some(d) = decor {
                    c = c.child(div().absolute().top(px(cell * 0.15)).left(px(cell * 0.15)).size(px(cell * 0.7)).rounded(px(cell * 0.2)).bg(rgb(d.color)));
                }
                if let Some(o) = object {
                    let size = if o.key == "exit" || o.key == "spawn" { 0.62 } else { 0.42 };
                    c = c.child(
                        div()
                            .absolute()
                            .top(px(cell * (1. - size) / 2.))
                            .left(px(cell * (1. - size) / 2.))
                            .size(px(cell * size))
                            .rounded(px(if o.key == "exit" { cell * 0.12 } else { cell }))
                            .bg(rgb(o.color))
                            .border_1()
                            .border_color(rgb(0x2a1f2d)),
                    );
                }
                if here {
                    c = c.child(div().absolute().top(px(cell * 0.18)).left(px(cell * 0.18)).size(px(cell * 0.64)).rounded(px(cell)).bg(rgb(0x1d1626)).border_2().border_color(rgb(0xfff4ea)));
                }
                row = row.child(c);
            }
            rows = rows.child(row);
        }
        let focus = s.focus.clone();
        div()
            .id("plateau")
            .role(Role::Group)
            .aria_label(if play.is_some() { "Niveau en cours d’essai" } else { "Niveau à dessiner" })
            .track_focus(&focus)
            .p(px(1.))
            .rounded(radius::CONTROL)
            .bg(t.hairline_strong)
            .when(play.is_some(), |d| d.border_2().border_color(t.accent))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if this.level_key(&e.keystroke.key, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(rows)
    }
}

fn panel(id: &'static str, cx: &Context<Shell>) -> gpui::Stateful<gpui::Div> {
    let t = cx.theme();
    div().id(id).p(space::S4).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
}
