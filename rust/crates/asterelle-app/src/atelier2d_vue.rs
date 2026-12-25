//! Écran de l’Atelier 2D : outils à gauche, carte au centre, réglages du niveau à droite.

use std::hash::{Hash, Hasher};

use asterelle_studios::levels::{Facing, LAYERS, Layer, Level, TILES};
use asterelle_studios::mechanics::{Piece, Pose};
use asterelle_studios::play::{Balance, Play, Way};
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, list_row, meta};
use asterelle_ui::theme::{ActiveTheme, Theme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, PathBuilder, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div, point, px, rgb,
};

use crate::atelier2d::{LevelsState, SPEEDS, Tab, Tool, first_tile, note_title};
use crate::atelier2d_carte::{View, paint, paint_minimap, paint_tile};
use crate::forms::Kind;
use crate::{DOCK_ZONE, Shell, TOP_BAR};

const LEFT: f32 = 260.;
const RIGHT: f32 = 328.;
/// Largeur de fenêtre à partir de laquelle les réglages tiennent à droite de la carte.
const WIDE: f32 = 1200.;

fn small(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(13.)).text_color(t.text_secondary).child(text.into())
}

fn quiet(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(13.)).text_color(t.text_muted).child(text.into())
}

fn heading(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(text.into())
}

/// Bloc d’un volet, séparé du précédent par un filet.
fn block(first: bool, t: &Theme) -> Div {
    div().flex().flex_col().gap(space::S2).when(!first, |d| d.pt(space::S4).border_t_1().border_color(t.hairline))
}

fn panel(id: &'static str, cx: &Context<Shell>) -> Stateful<Div> {
    let t = cx.theme();
    div().id(id).p(space::S4).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S4)
}

type Row = (&'static str, String, String);

impl Shell {
    fn levels(&self) -> &LevelsState {
        self.projets.levels.as_ref().expect("atelier ouvert")
    }

    pub(crate) fn render_levels(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.sync_level();
        let t = cx.theme().clone();
        let Some(project) = self.projets.levels.as_ref().and_then(|s| Project::from_path(&s.project)) else {
            return div().into_any_element();
        };
        let mut list = self.project_levels(&project);
        if let Some((path, ..)) = self.levels().draft.as_ref()
            && !list.iter().any(|l| l.0 == *path)
        {
            list.push((path.clone(), note_title(path)));
        }
        if self.levels().selected.is_none()
            && let Some(first) = list.first().map(|l| l.0.clone())
        {
            if let Some(s) = self.projets.levels.as_mut() {
                s.selected = Some(first);
            }
            self.sync_level();
        }
        let s = self.levels();
        let running = s.run().is_some();
        let selected = s.selected.clone();

        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, w, cx| this.close_levels(w, cx)));
        let mut actions = div().flex().gap(space::S2);
        if s.dirty {
            actions = actions.child(button("enregistrer-niveau", "Enregistrer", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.save_level(w, cx))));
        }
        actions =
            actions.child(button("nouveau-niveau", "Nouveau niveau", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.open_form(Kind::NewLevel, w, cx))));
        if s.draft.is_some() {
            actions = actions.child(
                button("essayer-niveau", if running { "Arrêter l’essai" } else { "Essayer le niveau" }, if running { ButtonKind::Secondary } else { ButtonKind::Primary }, cx)
                    .when(!running, |b| b.child(icon(Icon::Play, 16., t.on_accent)).flex_row_reverse())
                    .on_click(cx.listener(|this, _, w, cx| if this.levels().run().is_some() { this.stop_level_play(cx) } else { this.toggle_level_play(w, cx) })),
            );
        }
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
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Atelier 2D", cx)))
                    .child(meta(project.title.clone(), cx)),
            )
            .child(actions);
        let mut tabs = div().id("niveaux").role(Role::Group).aria_label(tr("Niveaux du projet", cx)).flex().flex_wrap().gap(space::S1);
        for (i, (path, title)) in list.iter().enumerate() {
            let chosen = selected.as_deref() == Some(path.as_str());
            let path = path.clone();
            tabs = tabs.child(
                button(("niveau", i), title.clone(), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(chosen)
                    .on_click(cx.listener(move |this, _, w, cx| this.select_level(&path, w, cx))),
            );
        }

        let page = div()
            .id("atelier-2d")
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
        if list.is_empty() {
            return page.child(self.no_level(cx)).into_any_element();
        }
        if s.draft.is_none() {
            return page
                .child(tabs)
                .child(
                    div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Ce niveau n’est pas lisible : son bloc asterelle-level est abîmé. Ouvre la note pour le réparer.", cx)),
                )
                .into_any_element();
        }
        let viewport = window.viewport_size();
        let wide = f32::from(viewport.width) >= WIDE;
        let width = f32::from(viewport.width) - 48. - LEFT - 16. - if wide { RIGHT + 16. } else { 0. };
        let height = f32::from(viewport.height) - TOP_BAR - DOCK_ZONE - 260.;
        let side = if running { self.play_panel(cx) } else { self.tool_panel(cx) };
        let center = div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S3).child(self.level_toolbar(cx)).child(self.level_board(width, height, cx));
        let inspector = self.inspector(cx);
        page.child(tabs)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(space::S4)
                    .child(div().w(px(LEFT)).flex_none().child(side))
                    .child(center)
                    .map(|d| if wide { d.child(div().w(px(RIGHT)).flex_none().child(inspector)) } else { d }),
            )
            .when(!wide, |d| d.child(self.inspector(cx)))
            .into_any_element()
    }

    fn no_level(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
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
            .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Aucun niveau pour l’instant", cx)))
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(t.text_secondary)
                    .child(tr("Commence par le parcours des cristaux, prêt à jouer, ou crée un terrain libre. Chaque niveau est une note du dossier Niveaux.", cx)),
            )
            .child(div().flex().gap(space::S2).child(
                button("essayer-parcours", "Essayer le parcours des cristaux", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.try_starter_level(w, cx))),
            ))
    }

    /// Commandes au-dessus de la carte et état de la case ou de la partie.
    fn level_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let s = self.levels();
        let mut bar = div().flex().flex_wrap().items_center().gap(space::S1);
        let status = if let Some(j) = s.run() {
            if s.replay.is_none() {
                let paused = j.play.paused;
                bar = bar
                    .child(button("revenir-repere", "Revenir au repère", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                        this.level_command("return", cx);
                    })))
                    .child(
                        button("pause-niveau", if paused { "Reprendre" } else { "Mettre en pause" }, ButtonKind::Ghost, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.pause_level(cx))),
                    );
            } else {
                let more = s.replay.as_ref().is_some_and(|r| r.upcoming().is_some());
                bar = bar
                    .child(
                        button("lire-essai", if s.running { "Mettre en pause" } else { "Lire" }, ButtonKind::Secondary, cx)
                            .when(!more, |b| b.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| this.replay_toggle(cx))),
                    )
                    .child(
                        button("image-suivante", "Avancer d’une commande", ButtonKind::Ghost, cx)
                            .when(!more, |b| b.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| this.replay_seek(false, cx))),
                    )
                    .child(button("debut-essai", "Revenir au début", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.replay_seek(true, cx))));
            }
            j.play.hud(j.level()).unwrap_or_else(|| j.stage().title.clone())
        } else {
            let level = &s.draft.as_ref().expect("niveau ouvert").2;
            let (undo, redo) = (s.can_undo(), s.can_redo());
            bar = bar
                .child(
                    button("annuler-niveau", "Annuler", ButtonKind::Ghost, cx).when(!undo, |b| b.opacity(0.5)).on_click(cx.listener(|this, _, _, cx| this.undo_level(false, cx))),
                )
                .child(
                    button("retablir-niveau", "Rétablir", ButtonKind::Ghost, cx).when(!redo, |b| b.opacity(0.5)).on_click(cx.listener(|this, _, _, cx| this.undo_level(true, cx))),
                )
                .child(button("essayer-ici", "Essayer ici", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| {
                    let at = this.levels().cursor;
                    this.start_level(Some(at), w, cx);
                })))
                .when(s.saved.is_some(), |d| {
                    d.child(button("reprendre-essai", "Reprendre l’essai", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.resume_level(w, cx))))
                })
                .when(s.trace.is_some(), |d| {
                    d.child(button("rejouer-essai", "Revoir le dernier essai", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.replay_level(w, cx))))
                });
            let here: Vec<&str> = LAYERS.into_iter().filter_map(|l| level.cell(l, s.cursor)).filter_map(|k| TILES.iter().find(|x| x.key == k)).map(|x| x.label).collect();
            let mut line = format!("Case {}", level.spot(s.cursor));
            if !here.is_empty() {
                line = format!("{line}, {}", here.join(" et ").to_lowercase());
            }
            if s.segment.is_some() {
                line = format!("{line}. Choisis la seconde extrémité");
            }
            line
        };
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(bar)
            .child(div().id("etat-niveau").role(Role::Status).aria_label(status.clone()).font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(status))
    }

    fn tool_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let s = self.levels();
        let level = &s.draft.as_ref().expect("niveau ouvert").2;
        let tool = s.tool;
        let mut tools = div().id("outils").role(Role::Group).aria_label(tr("Outil", cx)).flex().flex_wrap().gap(space::S1);
        for (i, (x, label)) in Tool::ALL.into_iter().enumerate() {
            let chosen = x == tool;
            tools = tools.child(button(("outil", i), label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).px(space::S3).aria_selected(chosen).on_click(
                cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.projets.levels.as_mut() {
                        s.tool = x;
                        s.segment = None;
                    }
                    cx.notify();
                }),
            ));
        }
        let mut layers = div().id("calques").role(Role::Group).aria_label(tr("Calque", cx)).flex().flex_wrap().gap(space::S1);
        for (i, l) in LAYERS.into_iter().enumerate() {
            let chosen = l == s.layer;
            layers =
                layers.child(button(("calque", i), l.label(), if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).px(space::S3).aria_selected(chosen).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.levels.as_mut() {
                            s.layer = l;
                            s.tile = first_tile(l);
                        }
                        cx.notify();
                    }),
                ));
        }
        let fold = asterelle_core::tags::fold;
        let query = fold(s.search.read(cx).text().trim());
        let found = TILES.iter().filter(|x| if query.is_empty() { x.layer == s.layer } else { fold(&format!("{} {}", x.label, x.group)).contains(&query) });
        let mut palette = div().id("tuiles").role(Role::Group).aria_label(tr("Tuiles", cx)).flex().flex_col().gap(px(2.));
        let mut none = true;
        for (i, tile) in found.enumerate() {
            none = false;
            let chosen = s.tile == tile.key && !matches!(tool, Tool::Erase | Tool::Stamp);
            let (key, layer, hover) = (tile.key, tile.layer, t.raised);
            palette = palette.child(
                div()
                    .id(("tuile", i))
                    .role(Role::RadioButton)
                    .aria_label(tile.label)
                    .aria_selected(chosen)
                    .tab_index(0)
                    .h(px(32.))
                    .px(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .border_1()
                    .border_color(if chosen { t.hairline_strong } else { gpui::transparent_black() })
                    .when(chosen, |d| d.bg(t.raised))
                    .when(!chosen, |d| d.hover(move |s| s.bg(hover)))
                    .focus_visible(|s| s.border_color(t.accent))
                    .child(
                        div()
                            .size(px(20.))
                            .flex_none()
                            .rounded(px(4.))
                            .overflow_hidden()
                            .child(canvas(|_, _, _| {}, move |b, _, window, _| paint_tile(key, b, window)).size_full()),
                    )
                    .child(div().flex_1().text_size(px(14.)).text_color(if chosen { t.text } else { t.text_secondary }).child(tile.label))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(if tile.solid { "bloque" } else { "" }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.levels.as_mut() {
                            s.tile = key;
                            s.layer = layer;
                            if !matches!(s.tool, Tool::Brush | Tool::Segment) {
                                s.tool = Tool::Brush;
                            }
                        }
                        cx.notify();
                    })),
            );
        }
        if none {
            palette = palette.child(quiet("Aucune tuile de ce nom", &t));
        }
        let mut side = panel("outils-niveau", cx)
            .child(block(true, &t).child(meta(format!("{} × {} cases · {} cristaux", level.width, level.height, level.count("crystal")), cx)).child(tools))
            .child(block(false, &t).child(small("Calque", &t)).child(layers));
        if tool == Tool::Stamp {
            return side.child(self.stamp_block(cx)).child(self.view_block(cx));
        }
        side = side.child(
            block(false, &t)
                .child(
                    div()
                        .h(px(36.))
                        .px(space::S3)
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .rounded(radius::CONTROL)
                        .bg(t.raised)
                        .border_1()
                        .border_color(t.hairline)
                        .child(icon(Icon::Search, 16., t.text_muted))
                        .child(div().flex_1().min_w(px(0.)).child(s.search.clone())),
                )
                .child(palette),
        );
        if s.tile == "spawn" && s.layer == Layer::Objects && !matches!(tool, Tool::Erase | Tool::Cursor) {
            let mut row = div().flex().flex_wrap().gap(space::S1);
            for (i, (f, label)) in [(Facing::Up, "Haut"), (Facing::Left, "Gauche"), (Facing::Down, "Bas"), (Facing::Right, "Droite")].into_iter().enumerate() {
                let chosen = s.facing == f;
                row =
                    row.child(button(("orientation", i), label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).px(space::S3).aria_selected(chosen).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if let Some(s) = this.projets.levels.as_mut() {
                                s.facing = f;
                            }
                            cx.notify();
                        }),
                    ));
            }
            side = side.child(block(false, &t).child(small("Orientation du départ", &t)).child(row));
        }
        side.child(self.view_block(cx))
    }

    /// Collisions, sol généré et motifs : ce qui ne dépend pas de la tuile.
    fn view_block(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let s = self.levels();
        let forced = s.layer == Layer::Walls;
        let on = s.collisions || forced;
        block(false, &t)
            .child(
                div()
                    .id("collisions")
                    .role(Role::CheckBox)
                    .aria_label(tr("Afficher les collisions", cx))
                    .aria_selected(on)
                    .tab_index(0)
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .when(!forced, |d| d.cursor_pointer())
                    .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent } else { t.text_muted }))
                    .child(small("Afficher les collisions", &t))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.projets.levels.as_mut() {
                            s.collisions = !s.collisions;
                        }
                        cx.notify();
                    })),
            )
            .child(div().flex().child(
                button("generer-sol", "Générer un sol", ButtonKind::Ghost, cx).px(space::S3).on_click(cx.listener(|this, _, w, cx| this.open_level_form("ground", "", w, cx))),
            ))
    }

    fn stamp_block(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let s = self.levels();
        let level = &s.draft.as_ref().expect("niveau ouvert").2;
        let mut list = div().flex().flex_col().gap(px(2.));
        for (i, x) in s.stamps.iter().enumerate() {
            let (id, chosen) = (x.id.clone(), s.stamp.as_ref() == Some(&x.id));
            list =
                list.child(list_row(("motif", i), Icon::Copy, x.label.clone(), format!("{} × {}", x.width, x.height), chosen, cx).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.projets.levels.as_mut() {
                        s.stamp = Some(id.clone());
                    }
                    cx.notify();
                })));
        }
        let corner = s.mark.filter(|m| m.0 == "stamp").map(|m| m.1);
        let mut out = block(false, &t).child(small("Tampons de motifs", &t));
        if s.stamps.is_empty() {
            out = out.child(quiet("Copie un morceau de ce calque pour le reposer ailleurs", &t));
        } else {
            out = out.child(list);
        }
        if let Some(c) = corner {
            out = out.child(quiet(format!("Premier coin : {}", level.spot(c)), &t)).child(quiet("Déplace le curseur vers l’autre coin", &t));
            return out.child(
                div().flex().child(
                    button("enregistrer-motif", "Enregistrer jusqu’au curseur", ButtonKind::Secondary, cx)
                        .on_click(cx.listener(|this, _, w, cx| this.open_level_form("stamp", "", w, cx))),
                ),
            );
        }
        let remove = s.stamp.clone().filter(|_| !s.stamps.is_empty());
        out.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S1)
                .child(button("coin-motif", "Marquer le premier coin", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.mark_level("stamp", cx))))
                .when_some(remove, |d, id| {
                    d.child(button("retirer-motif", "Retirer le motif", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.remove_stamp(&id, cx))))
                }),
        )
    }

    fn play_panel(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let family = self.game_font(cx);
        let t = cx.theme().clone();
        let s = self.levels();
        let j = s.run().expect("essai en cours");
        let (play, level) = (&j.play, j.level());
        let (got, all) = play.crystals(level);
        let game = level.mechanics.font.as_ref().filter(|_| family.is_some());
        // Les textes du jeu prennent sa police quand elle est lisible par Windows.
        let voice = |text: String, color| {
            div().text_size(px(game.map_or(14., |f| f.size as f32))).when_some(family.clone(), |d, f| d.font_family(SharedString::from(f))).text_color(color).child(text)
        };
        let title = if s.replay.is_some() {
            "Dernier essai"
        } else if play.won {
            "Niveau terminé"
        } else if play.paused {
            "En pause"
        } else {
            "Essai en cours"
        };
        let mut p = panel("essai-niveau", cx).child(
            block(true, &t)
                .child(heading(title, &t))
                .child(meta(j.stage().title.clone(), cx))
                .when(!level.hud.objective.is_empty(), |d| d.child(voice(level.hud.objective.clone(), t.text_secondary)))
                .child(meta(format!("{got} sur {all} cristaux"), cx))
                .when(level.score != Default::default(), |d| d.child(meta(format!("{} points", play.points(level)), cx))),
        );
        let mut talk = block(false, &t);
        let mut says = false;
        for (text, color) in
            [(play.hint.clone(), t.text), (play.reason.clone(), if play.won { t.text } else { t.text_secondary }), (play.prompt(level).unwrap_or_default(), t.text)]
        {
            if !text.is_empty() {
                says = true;
                talk = talk.child(voice(text, color));
            }
        }
        if says {
            p = p.child(talk);
        }
        if let Some(r) = &s.replay {
            let mut row = div().flex().flex_wrap().gap(space::S1);
            for (i, (_, label)) in SPEEDS.into_iter().enumerate() {
                let chosen = s.speed == i;
                row = row.child(button(("vitesse", i), label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).px(space::S3).aria_selected(chosen).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.projets.levels.as_mut() {
                            s.speed = i;
                        }
                        cx.notify();
                    }),
                ));
            }
            return p.child(block(false, &t).child(meta(format!("Commande {} sur {}", r.index, r.trace.steps.len()), cx)).child(small("Vitesse", &t)).child(row));
        }
        if !play.shared.inventory.is_empty() {
            let mut bag = div().id("sac").role(Role::Group).aria_label(tr("Sac du personnage", cx)).flex().flex_wrap().gap(space::S1);
            for (i, item) in play.shared.inventory.iter().enumerate() {
                let chosen = s.slot == Some(i);
                let label = item.as_ref().map_or_else(|| format!("{} vide", i + 1), |x| x.label.clone());
                bag = bag.child(
                    button(("place-sac", i), label, if chosen || item.is_some() { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                        .px(space::S3)
                        .aria_selected(chosen)
                        .when(chosen, |b| b.border_color(t.accent))
                        .on_click(cx.listener(move |this, _, _, cx| this.level_slot(i, cx))),
                );
            }
            p = p.child(block(false, &t).child(small("Sac du personnage", &t)).child(bag));
        }
        if level.minimap.enabled {
            let (level, play) = (level.clone(), play.clone());
            let (w, h) = (LEFT - 34., (LEFT - 34.) * level.height as f32 / level.width as f32);
            p = p.child(
                div()
                    .id("minicarte")
                    .role(Role::Image)
                    .aria_label(tr("Minicarte du parcours", cx))
                    .w(px(w))
                    .h(px(h))
                    .rounded(px(4.))
                    .overflow_hidden()
                    .child(canvas(|_, _, _| {}, move |b, _, window, _| paint_minimap(&level, &play, b, window)).size_full()),
            );
        }
        let mut keys = vec![("Flèches ou ZQSD", "avancer"), ("R", "revenir au repère")];
        if level.mechanics.logic.is_some() || level.mechanics.people.is_some() {
            keys.push(("E", "interagir"));
        }
        if level.mechanics.jump.is_some() {
            keys.push(("Espace", "sauter"));
        }
        keys.extend([("P", "pause"), ("Échap", "arrêter")]);
        let mut help = block(false, &t);
        for (k, what) in keys {
            help = help.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .px(space::S2)
                            .rounded(px(4.))
                            .bg(t.raised)
                            .border_1()
                            .border_color(t.hairline)
                            .font_family(font::MONO)
                            .text_size(px(12.))
                            .text_color(t.text_secondary)
                            .child(k),
                    )
                    .child(quiet(what, &t)),
            );
        }
        p.child(help)
    }

    /// Charge la police du niveau joué et rend son nom de famille.
    fn game_font(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let s = self.projets.levels.as_mut()?;
        let f = s.run()?.level().mechanics.font.as_ref()?;
        let mut hash = std::hash::DefaultHasher::new();
        f.data.hash(&mut hash);
        let key = hash.finish();
        if let Some((k, family)) = &s.font
            && *k == key
        {
            return family.clone();
        }
        // WOFF et WOFF2 ne servent que dans le navigateur du jeu exporté.
        let bytes = f.bytes().filter(|_| matches!(f.format.as_str(), "ttf" | "otf"));
        let family = bytes.and_then(|b| Some((family_name(&b)?, b))).and_then(|(name, b)| cx.text_system().add_fonts(vec![b.into()]).ok().map(|_| name));
        s.font = Some((key, family.clone()));
        family
    }

    fn level_board(&mut self, width: f32, height: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let still = self.reduced_motion;
        let s = self.projets.levels.as_mut().expect("atelier ouvert");
        let marks: Vec<usize> = s.segment.into_iter().chain(s.mark.map(|m| m.1)).collect();
        let collisions = s.collisions || s.layer == Layer::Walls;
        let cursor = Some(s.cursor);
        let run = s.journey.as_mut().or(s.replay.as_mut().map(|r| &mut r.journey));
        let (level, play, frame): (Level, Option<Play>, _) = match run {
            Some(j) => {
                let level = j.level().clone();
                let frame = j.play.view(&level);
                (level, Some(j.play.clone()), frame)
            }
            None => {
                let level = s.draft.as_ref().expect("niveau ouvert").2.clone();
                let frame = (0, 0, level.width, level.height);
                (level, None, frame)
            }
        };
        let cell = (width / frame.2 as f32).min(height / frame.3 as f32).clamp(12., 56.).floor();
        s.art.borrow_mut().prepare(&level);
        let (art, bounds, playing) = (s.art.clone(), s.bounds.clone(), play.is_some());
        let drawing = canvas(
            move |b, _, _| bounds.set(Some(b)),
            move |b, _, window, _| {
                let art = art.borrow();
                let view = View { level: &level, play: play.as_ref(), art: &art, cursor, marks: marks.clone(), collisions: collisions && !playing, window: frame, still };
                paint(&view, b, window);
            },
        );
        div()
            .id("plateau")
            .role(Role::Group)
            .aria_label(if playing { "Niveau en cours d’essai" } else { "Niveau à dessiner" })
            .track_focus(&s.focus.clone())
            .tab_index(0)
            .w(px(cell * frame.2 as f32))
            .h(px(cell * frame.3 as f32))
            .flex_none()
            .rounded(px(4.))
            .overflow_hidden()
            .when(!playing, |d| d.cursor_crosshair())
            .child(drawing.size_full())
            .focus_visible(|s| s.border_1().border_color(t.accent))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    let focus = this.levels().focus.clone();
                    w.focus(&focus, cx);
                    if this.levels().run().is_none()
                        && let Some(i) = this.level_cell_at(e.position)
                    {
                        this.level_press(i, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && let Some(i) = this.level_cell_at(e.position)
                {
                    this.level_drag(i, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.level_release(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.level_release(cx)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let k = &e.keystroke;
                let done = if k.modifiers.control || k.modifiers.platform {
                    match k.key.as_str() {
                        "z" => this.undo_level(k.modifiers.shift, cx),
                        "y" => this.undo_level(true, cx),
                        "s" => this.save_level(w, cx),
                        _ => return,
                    }
                    true
                } else {
                    this.level_key(&k.key, cx)
                };
                if done {
                    cx.stop_propagation();
                }
            }))
    }

    // Réglages du niveau.

    fn inspector(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let tab = self.levels().tab;
        let mut tabs = div().id("volets-niveau").role(Role::TabList).flex().flex_wrap().gap(space::S1);
        for (i, (x, label)) in Tab::ALL.into_iter().enumerate() {
            let chosen = x == tab;
            tabs = tabs.child(button(("volet", i), label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).px(space::S3).aria_selected(chosen).on_click(
                cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.projets.levels.as_mut() {
                        s.tab = x;
                    }
                    cx.notify();
                }),
            ));
        }
        let blocks = if self.levels().run().is_some() {
            vec![block(false, &t).child(quiet("Arrête l’essai pour modifier le niveau", &t))]
        } else {
            match tab {
                Tab::Check => self.check_tab(cx),
                Tab::Links => self.links_tab(cx),
                Tab::Logic => self.logic_tab(cx),
                Tab::People => self.people_tab(cx),
                Tab::Sprites => self.sprites_tab(cx),
                Tab::Game => self.game_tab(cx),
            }
        };
        panel("reglages-niveau", cx).child(tabs).children(blocks)
    }

    fn ask(&self, id: &'static str, label: &'static str, op: &'static str, target: String, cx: &mut Context<Self>) -> Stateful<Div> {
        button(id, label, ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.open_level_form(op, &target, w, cx)))
    }

    /// Lignes modifiables : fiche, clé, libellé.
    fn rows(&self, id: &'static str, rows: Vec<Row>, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let mut list = div().flex().flex_col();
        for (i, (op, key, label)) in rows.into_iter().enumerate() {
            let hover = t.raised;
            list = list.child(
                div()
                    .id((id, i))
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .tab_index(0)
                    .min_h(px(36.))
                    .py(space::S1)
                    .px(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.bg(hover))
                    .child(div().flex_1().min_w(px(0.)).text_size(px(13.)).text_color(t.text).child(label))
                    .child(icon(Icon::ChevronRight, 16., t.text_muted))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_level_form(op, &key, w, cx))),
            );
        }
        list
    }

    /// Bouton « marquer le départ », puis « jusqu’au curseur ».
    fn two_steps(&self, op: &'static str, mark: &'static str, finish: &'static str, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let s = self.levels();
        let level = &s.draft.as_ref().expect("niveau ouvert").2;
        let from = s.mark.filter(|m| m.0 == op).map(|m| m.1);
        let mut out = div().flex().flex_col().gap(space::S2);
        if let Some(c) = from {
            out = out.child(quiet(format!("Départ : {}. Curseur : {}", level.spot(c), level.spot(s.cursor)), &t));
        }
        let ids = [SharedString::from(format!("marquer-{op}")), SharedString::from(format!("creer-{op}"))];
        let [a, b] = ids;
        out.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S1)
                .child(
                    button(a, mark, if from.is_some() { ButtonKind::Ghost } else { ButtonKind::Secondary }, cx)
                        .on_click(cx.listener(move |this, _, _, cx| this.mark_level(op, cx))),
                )
                .when(from.is_some(), |d| d.child(button(b, finish, ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| this.open_level_form(op, "", w, cx))))),
        )
    }

    fn check_tab(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let t = cx.theme().clone();
        let stages = self.level_stages();
        let level = &self.levels().draft.as_ref().expect("niveau ouvert").2;
        let warnings = stages.warnings(level);
        let mut out = block(false, &t).child(heading("Vérifier le parcours", &t));
        if warnings.is_empty() {
            out = out.child(div().flex().items_center().gap(space::S2).child(icon(Icon::CircleCheck, 16., t.positive)).child(small("Aucun problème de parcours détecté", &t)));
        }
        for w in warnings {
            let w = w.trim_end_matches('.').to_owned();
            out = out.child(
                div().flex().items_start().gap(space::S2).child(div().pt(px(2.)).child(icon(Icon::Alert, 16., t.negative))).child(div().flex_1().min_w(px(0.)).child(small(w, &t))),
            );
        }
        vec![out]
    }

    fn links_tab(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let t = cx.theme().clone();
        let stages = self.level_stages();
        let here = self.levels().selected.clone();
        let mut out = vec![block(false, &t).child(heading("Carte des niveaux", &t)).child(quiet("Choisis une sortie du niveau ouvert pour la relier à un autre niveau", &t))];
        for (n, stage) in stages.0.iter().enumerate() {
            let open = here.as_ref() == Some(&stage.path);
            let mut b = block(false, &t).child(
                div()
                    .text_size(px(14.))
                    .font_weight(if open { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                    .text_color(if open { t.text } else { t.text_secondary })
                    .child(stage.title.clone()),
            );
            let exits: Vec<usize> = (0..stage.level.width * stage.level.height).filter(|c| stage.level.cell(Layer::Objects, *c) == Some("exit")).collect();
            if exits.is_empty() {
                b = b.child(quiet("Pas de sortie", &t));
            }
            let label = |c: usize| {
                let to = match stages.way(&stage.level, c) {
                    Way::End => "fin du jeu".to_owned(),
                    Way::To { stage: s, entry } => format!("{}, départ {}", stages.0[s].title, stages.0[s].level.spot(entry)),
                    Way::Broken(why) => why.to_owned(),
                };
                format!("Sortie {} vers {to}", stage.level.spot(c))
            };
            if open {
                b = b.child(self.rows("sortie", exits.into_iter().map(|c| ("link", c.to_string(), label(c).replace("vers fin du jeu", "vers la fin du jeu"))).collect(), cx));
            } else {
                for c in exits {
                    b = b.child(quiet(label(c).replace("vers fin du jeu", "vers la fin du jeu"), &t));
                }
                let path = stage.path.clone();
                b = b.child(
                    div().flex().child(
                        button(("ouvrir-niveau", n), "Ouvrir ce niveau", ButtonKind::Ghost, cx)
                            .px(space::S3)
                            .on_click(cx.listener(move |this, _, w, cx| this.select_level(&path, w, cx))),
                    ),
                );
            }
            out.push(b);
        }
        out
    }

    fn logic_tab(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let t = cx.theme().clone();
        let s = self.levels();
        let level = &s.draft.as_ref().expect("niveau ouvert").2;
        let logic = level.mechanics.logic.clone().unwrap_or_default();
        let rows: Vec<Row> = logic
            .rows(level)
            .into_iter()
            .map(|(p, key, label)| {
                let op = match p {
                    Piece::Variable => "variable",
                    Piece::Zone => "zone",
                    Piece::Rule => "rule",
                    Piece::Switch => "switch",
                    Piece::Item => "item",
                    Piece::Collectible => "collectible",
                };
                (op, key, label)
            })
            .collect();
        let at = s.cursor;
        let on_cell = match level.cell(Layer::Objects, at) {
            Some("switch") => Some(("switch", "Relier l’interrupteur choisi")),
            Some("item") => Some(("item", "Nommer l’objet choisi")),
            Some("crystal") => Some(("collectible", "Régler le cristal choisi")),
            _ => None,
        };
        let mut head = block(false, &t)
            .child(heading("Mécaniques sans code", &t))
            .child(quiet("Une règle relie un moment du jeu à une action : ouvrir une porte, afficher un message ou compter un point", &t));
        if !rows.is_empty() {
            head = head.child(self.rows("mecanique", rows, cx));
        }
        head = head.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S1)
                .child(self.ask("ajouter-regle", "Ajouter une règle", "rule", String::new(), cx))
                .child(self.ask("ajouter-variable", "Ajouter une variable", "variable", String::new(), cx))
                .when_some(on_cell, |d, (op, label)| d.child(self.ask("regler-case", label, op, at.to_string(), cx))),
        );
        let zone = block(false, &t).child(small("Zone", &t)).child(self.two_steps("zone", "Marquer un coin", "Créer la zone jusqu’au curseur", cx));
        let bag = block(false, &t).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(small(if level.mechanics.logic.is_some() { format!("Sac de {} places", logic.slots) } else { "Sac de 4 places".into() }, &t))
                .child(button("regler-sac", "Modifier", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.open_level_form("slots", "", w, cx)))),
        );
        vec![head, zone, bag]
    }

    fn people_tab(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let t = cx.theme().clone();
        let level = &self.levels().draft.as_ref().expect("niveau ouvert").2;
        let people = level.mechanics.people.clone().unwrap_or_default();
        let actors: Vec<Row> = people
            .actors
            .iter()
            .map(|a| {
                let r = &a.route;
                let path = if r.start == r.end { format!("immobile en {}", level.spot(r.start)) } else { format!("de {} à {}", level.spot(r.start), level.spot(r.end)) };
                ("actor", a.id.clone(), format!("{}, {path}", a.name))
            })
            .collect();
        let variants: Vec<Row> = people.variants.iter().map(|v| ("variant", v.id.clone(), format!("{}, cadence {} %", v.name, v.speed))).collect();
        let first = block(false, &t)
            .child(heading("Personnages du niveau", &t))
            .child(quiet("Marque le départ d’une patrouille, puis choisis son arrivée. Garde la même case pour un personnage immobile", &t))
            .when(!actors.is_empty(), |d| d.child(self.rows("personnage", actors, cx)))
            .child(self.two_steps("actor", "Marquer le départ", "Placer jusqu’au curseur", cx));
        let mut looks = block(false, &t).child(small("Apparences", &t));
        if !variants.is_empty() {
            looks = looks.child(self.rows("variante", variants, cx));
        }
        looks = looks.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S1)
                .child(self.ask("creer-variante", "Créer une variante", "variant", String::new(), cx))
                .when(!people.variants.is_empty(), |d| d.child(self.ask("apparence-joueur", "Apparence du joueur", "player", String::new(), cx))),
        );
        vec![first, looks]
    }

    fn sprites_tab(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let t = cx.theme().clone();
        let level = self.levels().draft.as_ref().expect("niveau ouvert").2.clone();
        let sprites = level.mechanics.sprites.unwrap_or_default();
        let import = button("importer-feuille", if sprites.sheet.is_some() { "Remplacer la feuille" } else { "Importer une feuille de sprites" }, ButtonKind::Secondary, cx)
            .on_click(cx.listener(|this, _, w, cx| this.pick_level_file("sheet", w, cx)));
        let mut head = block(false, &t).child(heading("Personnage animé", &t));
        let Some(sheet) = &sprites.sheet else {
            return vec![head.child(quiet("Une feuille PNG, WebP ou JPEG de 1 536 px de côté au plus, découpée en images de même taille", &t)).child(div().flex().child(import))];
        };
        head = head.child(meta(format!("{} images de {} × {} px", sheet.count(), sheet.cell_width, sheet.cell_height), cx));
        let art = self.levels().art.clone();
        let count = sheet.count();
        let ratio = sheet.cell_height as f32 / sheet.cell_width as f32;
        let mut strip = div().flex().flex_wrap().gap(space::S1);
        for i in 0..count.min(24) {
            let art = art.clone();
            strip = strip.child(
                div().w(px(32.)).h(px((32. * ratio).min(48.))).rounded(px(4.)).bg(rgb(0x22263b)).overflow_hidden().child(
                    canvas(
                        |_, _, _| {},
                        move |b, _, window, _| {
                            if let Some(img) = art.borrow().frame(0, i) {
                                let _ = window.paint_image(b, b, gpui::Corners::default(), img, 0, false);
                            }
                        },
                    )
                    .size_full(),
                ),
            );
        }
        head = head.child(strip).child(div().flex().flex_wrap().gap(space::S1).child(import).child(self.ask("nommer-images", "Nommer les images", "labels", String::new(), cx)));
        let clips: Vec<Row> = sprites.clips.iter().map(|c| ("clip", c.id.clone(), format!("{}, {} images à {} par seconde", c.name, c.frames.len(), c.fps))).collect();
        let list = block(false, &t).child(small("Animations", &t)).when(!clips.is_empty(), |d| d.child(self.rows("animation", clips, cx))).child(div().flex().child(self.ask(
            "nouvelle-animation",
            "Nouvelle animation",
            "clip",
            String::new(),
            cx,
        )));
        let mut out = vec![head, list];
        if !sprites.clips.is_empty() {
            let poses: Vec<Row> = Pose::ALL
                .iter()
                .map(|p| ("pose", p.key().to_owned(), format!("{} : {}", p.label(), sprites.state(*p).map_or("personnage par défaut", |c| c.name.as_str()))))
                .collect();
            out.push(block(false, &t).child(small("Animations du personnage", &t)).child(self.rows("pose", poses, cx)));
        }
        out
    }

    fn game_tab(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let t = cx.theme().clone();
        let level = self.levels().draft.as_ref().expect("niveau ouvert").2.clone();
        let m = &level.mechanics;
        let on = |x: bool, yes: String| if x { yes } else { "désactivé".into() };
        let settings: Vec<Row> = vec![
            ("camera", String::new(), format!("Caméra : {}", m.camera.map_or("niveau entier".into(), |c| format!("cadre de {} × {} cases", c.width, c.height)))),
            ("jump", String::new(), format!("Saut : {}", on(m.jump.is_some(), m.jump.map_or(String::new(), |j| format!("{} px en {} ms", j.height, j.rise + j.fall))))),
            (
                "effects",
                String::new(),
                format!("Effets : {}", m.effects.as_ref().map_or("aucun".into(), |e| format!("{}, {}", e.particle.label().to_lowercase(), e.transition.label().to_lowercase()))),
            ),
            (
                "hints",
                String::new(),
                format!(
                    "Aides du joueur : {}",
                    match level.hints.len() {
                        0 => "aucune".into(),
                        1 => "1 message".into(),
                        n => format!("{n} messages"),
                    }
                ),
            ),
            ("hud", String::new(), format!("Minicarte, temps et score : {}", if level.timer > 0 { format!("{} s au plus", level.timer) } else { "sans limite de temps".into() })),
        ];
        let mut head = block(false, &t).child(heading("Réglages du jeu", &t)).child(self.rows("reglage", settings, cx));
        if let Some(j) = m.jump {
            head = head.child(jump_curve(j, &t));
        }
        let mut fonts = block(false, &t).child(small(format!("Police : {}", m.font.as_ref().map_or("d’origine", |f| f.name.as_str())), &t));
        fonts = fonts.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S1)
                .child(button("importer-police", "Choisir une police", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.pick_level_file("font", w, cx))))
                .when(m.font.is_some(), |d| d.child(self.ask("regler-police", "Taille et espacement", "font", String::new(), cx))),
        );
        let rafts: Vec<Row> =
            m.platforms.iter().flatten().map(|p| ("platform", p.id.clone(), format!("{}, de {} à {}", p.name, level.spot(p.route.start), level.spot(p.route.end)))).collect();
        let rafts = block(false, &t).child(small("Plateformes mobiles", &t)).when(!rafts.is_empty(), |d| d.child(self.rows("plateforme", rafts, cx))).child(self.two_steps(
            "platform",
            "Marquer le départ",
            "Créer jusqu’au curseur",
            cx,
        ));
        let mut balance = block(false, &t).child(small("Comparer deux barèmes", &t));
        match &self.levels().balance {
            Some((_, Ok(b))) => {
                balance = balance.child(small(format!("{} s, {}", b.elapsed / 1000, if b.won { "sortie atteinte" } else { "sortie à atteindre" }), &t));
                for (label, rows) in ["Barème actuel", "Barème proposé"].into_iter().zip(&b.rows) {
                    let detail = rows.iter().map(|(l, n, p)| format!("{l} {n} × {p}")).collect::<Vec<_>>().join(", ");
                    balance = balance
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .child(small(label, &t))
                                .child(div().font_family(font::MONO).text_size(px(13.)).text_color(t.text).child(format!("{} pts", Balance::points(rows)))),
                        )
                        .when(!detail.is_empty(), |d| d.child(quiet(detail, &t)));
                }
            }
            Some((_, Err(e))) => balance = balance.child(quiet(e.trim_end_matches('.').to_owned(), &t)),
            None => {}
        }
        balance = balance.child(div().flex().child(self.ask("comparer-baremes", "Proposer un barème", "balance", String::new(), cx)));
        let export = block(false, &t).child(small("Exporter le jeu", &t)).child(quiet("Tous les niveaux du projet dans une page jouable sans connexion", &t)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S1)
                .child(button("exporter-page", "Page web", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.export_level_game(false, w, cx))))
                .child(button("exporter-windows", "Dossier Windows", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.export_level_game(true, w, cx)))),
        );
        vec![head, rafts, fonts, balance, export]
    }
}

/// Hauteur du saut au fil du temps.
fn jump_curve(j: asterelle_studios::mechanics::Jump, t: &Theme) -> impl IntoElement {
    let (grid, ink) = (t.hairline_strong, t.accent);
    div().h(px(64.)).child(
        canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height) - 8.);
                let total = f64::from(j.rise + j.fall);
                let at = |ms: f64| point(b.left() + px((ms / total) as f32 * w), b.top() + px(4. + h * (1. - j.lift(ms) as f32 / j.height as f32)));
                let mut base = PathBuilder::stroke(px(1.));
                base.move_to(point(b.left(), b.top() + px(4. + h)));
                base.line_to(point(b.right(), b.top() + px(4. + h)));
                let mut curve = PathBuilder::stroke(px(2.));
                curve.move_to(at(0.));
                for i in 1..=48 {
                    curve.line_to(at(total * f64::from(i) / 48.));
                }
                for (p, color) in [(base, grid), (curve, ink)] {
                    if let Ok(p) = p.build() {
                        window.paint_path(p, color);
                    }
                }
            },
        )
        .size_full(),
    )
}

/// Nom de famille écrit dans une police TTF ou OTF.
fn family_name(bytes: &[u8]) -> Option<String> {
    let face = ttf_parser::Face::parse(bytes, 0).ok()?;
    let names = || face.names().into_iter().filter(|n| n.is_unicode());
    [16, 1].into_iter().find_map(|id| names().find(|n| n.name_id == id).and_then(|n| n.to_string()))
}
