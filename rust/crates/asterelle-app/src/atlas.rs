//! Atlas : quatre projections, filtre à la syntaxe de la 0.8.3, repères de lecture et voisinage.

use std::sync::Arc;

use asterelle_atlas::Galaxy;
use asterelle_atlas::graph::{Facts, Insights, insights};
use asterelle_atlas::model::Projection;
use asterelle_core::NoteId;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, meta, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::{DOCK_ZONE, Shell, TOP_BAR};

/// Clé de la 0.8.3 pour la projection choisie (`galaxy`, `space`, `brain`, `network`).
pub(crate) const MODE_KEY: &str = "atlas-mode";

pub(crate) fn projection_key(p: Projection) -> &'static str {
    match p {
        Projection::Galaxie => "galaxy",
        Projection::Univers => "space",
        Projection::Cerveau => "brain",
        Projection::Reseau => "network",
    }
}

pub(crate) fn projection_from_key(key: &str) -> Option<Projection> {
    Projection::ALL.into_iter().find(|p| projection_key(*p) == key)
}

pub(crate) struct AtlasState {
    pub filter: Entity<TextEditor>,
    pub projection: Projection,
    /// Mode cinéma (C) : la carte seule, sans panneaux.
    pub cinema: bool,
    /// Carte gardée ouverte : elle s’ajoute au texte du filtre.
    pub map: Option<crate::outils_notes::SavedMap>,
    facts: Option<Arc<Facts>>,
    insights: Option<Arc<Insights>>,
    _changed: Subscription,
}

impl AtlasState {
    pub fn new(cx: &mut Context<Shell>) -> Self {
        let filter = cx.new(|cx| TextEditor::new("", cx).single_line("Filtrer : mot, #étiquette, dossier:, liens:>3"));
        let changed = cx.subscribe(&filter, |this: &mut Shell, _, _: &Changed, cx| this.apply_atlas_filter(cx));
        Self { filter, projection: Projection::Galaxie, cinema: false, map: None, facts: None, insights: None, _changed: changed }
    }

    /// Le coffre a changé : les index sont à refaire.
    pub fn forget(&mut self) {
        self.facts = None;
        self.insights = None;
    }
}

impl Shell {
    /// Champ du filtre de l’Atlas.
    pub fn atlas_filter(&self) -> Entity<TextEditor> {
        self.atlas.filter.clone()
    }

    pub fn set_projection(&mut self, projection: Projection, cx: &mut Context<Self>) {
        self.remember_projection(projection);
        let galaxy = self.galaxy().clone();
        galaxy.update(cx, |g, cx| g.set_projection(projection, cx));
        cx.notify();
    }

    /// Retient la projection comme la 0.8.3 (`store.write('atlas-mode', mode)`).
    pub(crate) fn remember_projection(&mut self, projection: Projection) {
        self.atlas.projection = projection;
        let _ = self.kv.lock().unwrap().write(MODE_KEY, projection_key(projection));
    }

    pub(crate) fn atlas_facts(&mut self) -> Arc<Facts> {
        let vault = self.vault.clone();
        self.atlas.facts.get_or_insert_with(|| Arc::new(Facts::new(&vault))).clone()
    }

    fn atlas_insights(&mut self) -> Arc<Insights> {
        let vault = self.vault.clone();
        self.atlas.insights.get_or_insert_with(|| Arc::new(insights(&vault, |id| vault.note(id).folder.clone(), 5))).clone()
    }

    /// Applique le texte du filtre à l’Atlas du coffre.
    pub(crate) fn apply_atlas_filter(&mut self, cx: &mut Context<Self>) {
        let text = self.atlas.filter.read(cx).text().to_owned();
        let typed = (!text.trim().is_empty()).then(|| self.atlas_facts().filter(&text));
        let mask = match (typed, self.atlas_map_mask()) {
            (Some(a), Some(b)) => Some(a.iter().zip(&b).map(|(a, b)| *a && *b).collect()),
            (a, b) => a.or(b),
        };
        self.galaxy.update(cx, |g, cx| g.set_filter(mask.as_deref(), cx));
        cx.notify();
    }

    /// Après un rechargement du coffre : la nouvelle galaxie reprend projection et filtre.
    pub(crate) fn restore_atlas(&mut self, cx: &mut Context<Self>) {
        self.atlas.forget();
        let projection = self.atlas.projection;
        self.galaxy.update(cx, |g, cx| g.set_projection(projection, cx));
        self.apply_atlas_filter(cx);
    }

    fn select_in_atlas(&mut self, id: NoteId, cx: &mut Context<Self>) {
        self.galaxy.update(cx, |g, cx| g.select_note(Some(id), cx));
    }

    pub(crate) fn render_atlas(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let (view_w, view_h) = (f32::from(viewport.width), f32::from(viewport.height));
        let t = cx.theme().clone();
        let galaxy: Entity<Galaxy> = self.galaxy().clone();
        // Le panneau des repères occupe la gauche hors Galaxie : la carte se centre à côté.
        let cinema = self.atlas.cinema;
        let panel = !cinema && !self.large_atlas && galaxy.read(cx).projection() != Projection::Galaxie;
        let inset = if panel { 24.0 + 360.0 + 16.0 } else { 0.0 };
        if galaxy.read(cx).inset_left != inset {
            galaxy.update(cx, |g, _| g.inset_left = inset);
        }
        let g = galaxy.read(cx);
        let projection = g.projection();
        let waiting = projection == Projection::Reseau && !g.network_ready();
        let kept = g.filtered_count();
        let total = g.model().note_count;
        let near = g.neighbourhood();
        let selected = if self.large_atlas { None } else { g.selected_note() };

        let projections = segmented(
            "atlas-projection",
            Projection::ALL.map(|p| {
                let id = SharedString::from(format!("atlas-projection-{}", p.label()));
                (SharedString::from(p.label()), div().id(id).on_click(cx.listener(move |this, _, _, cx| this.set_projection(p, cx))))
            }),
            Projection::ALL.iter().position(|p| *p == projection).unwrap_or(0),
            cx,
        );
        let glass = || div().rounded(radius::CARD).bg(t.deep.opacity(0.82)).border_1().border_color(t.hairline);

        // « Côté du panneau d’informations » : la fiche passe à gauche, les outils à droite.
        let swap = self.prefs.values["inspectorSide"] == serde_json::json!("left");
        let info_width = px(self.prefs.values["inspectorWidth"].as_f64().unwrap_or(235.) as f32 + 85.);
        let mut left = div()
            .absolute()
            .top(px(TOP_BAR + 16.))
            .map(|d| if swap { d.right(space::S6) } else { d.left(space::S6) })
            .w(px(360.))
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(
                glass()
                    .p(space::S2)
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().flex().child(projections))
                    .when(waiting, |d| d.child(meta("Disposition en cours", cx).px(space::S2))),
            );

        if !self.large_atlas {
            let filtering = self.atlas.map.is_some() || !self.atlas.filter.read(cx).text().trim().is_empty();
            left = left.child(
                glass()
                    .px(space::S3)
                    .py(space::S2)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(icon(Icon::Search, 16., t.text_muted))
                    .child(div().flex_1().text_size(px(14.)).child(self.atlas.filter.clone()))
                    .child(meta(if filtering { format!("{kept} sur {total}") } else { String::new() }, cx)),
            );
            if let Some(map) = &self.atlas.map {
                let label = format!("Carte : {}", map.name);
                left = left.child(
                    glass()
                        .pl(space::S3)
                        .pr(space::S1)
                        .h(px(40.))
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .child(icon(Icon::Orbit, 16., t.text_muted))
                        .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(14.)).text_color(t.text).child(label))
                        .child(icon_button("atlas-carte-fermer", Icon::X, "Afficher tout l’Atlas", cx).on_click(cx.listener(|this, _, _, cx| this.set_atlas_map(None, cx)))),
                );
            }
            // Les repères tiennent entre le filtre et la barre d’aide ; les listes raccourcissent sinon.
            let room = view_h - TOP_BAR - if self.atlas.map.is_some() { 68.0 } else { 16.0 } - if waiting { 152.0 } else { 128.0 } - DOCK_ZONE - 56.0;
            if projection != Projection::Galaxie && room >= 140.0 {
                left = left.child(self.render_insights(room, cx));
            }
        }

        let detail = selected.map(|id| {
            let n = self.vault.note(id);
            let direct = near.iter().filter(|(_, d)| *d == 1).count();
            let second = near.iter().filter(|(_, d)| *d == 2).count();
            let mut card = div()
                .absolute()
                .top(px(TOP_BAR + 16.))
                .map(|d| if swap { d.left(space::S6) } else { d.right(space::S6) })
                .w(info_width)
                .p(space::S5)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(t.hairline_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(meta(n.folder.clone(), cx))
                .child(div().font_family(font::DISPLAY).text_size(px(24.)).line_height(px(30.)).text_color(t.text).child(n.title.clone()))
                .child(div().text_size(px(14.)).line_height(px(21.)).text_color(t.text_secondary).child(n.summary().to_owned()));
            if projection != Projection::Galaxie {
                let line = match (direct, second) {
                    (0, _) => "Aucune note liée".to_owned(),
                    (d, 0) => format!("{d} {} à un lien", if d == 1 { "note" } else { "notes" }),
                    (d, s) => format!("{d} à un lien, {s} à deux liens"),
                };
                card = card.child(div().flex().items_center().gap(space::S2).child(icon(Icon::Link, 16., t.text_muted)).child(meta(line, cx)));
            }
            card.child(
                div()
                    .flex()
                    .gap(space::S2)
                    .child(button("atlas-ouvrir", "Ouvrir", ButtonKind::Primary, cx).on_click(cx.listener(move |this, _, w, cx| this.open_note(id, w, cx))))
                    .child(button("atlas-duo", "Mode Duo", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| {
                        this.note = id;
                        this.open_duo(None, cx);
                    }))),
            )
        });

        // Hors Galaxie, la barre d’aide ne passe qu’à droite des repères, s’il reste la place.
        let hint_left = if inset > 0.0 { inset } else { 24.0 };
        let show_hint = !cinema && view_w - hint_left > 880.0;
        let hint = div()
            .absolute()
            .left(px(hint_left))
            .bottom(px(DOCK_ZONE + 8.))
            .flex()
            .gap(space::S4)
            .py(space::S1)
            .px(space::S3)
            .rounded(radius::CONTROL)
            .bg(t.deep.opacity(0.78))
            .text_size(px(12.))
            .text_color(t.text_muted)
            .child(tr("Molette pour zoomer, glisser pour se déplacer, double-clic pour ouvrir", cx))
            .child(div().flex().items_center().gap(space::S1).child(icon(Icon::Enter, 14., t.text_muted)).child(tr("ouvre l’étoile choisie", cx)))
            .child(tr("1 à 4 projection, T titres, C cinéma, G rejouer", cx));

        div()
            .id("atlas")
            .relative()
            .size_full()
            .bg(t.deep)
            .child(div().absolute().inset_0().pt(px(TOP_BAR)).child(galaxy))
            .children((!cinema).then_some(left))
            .children(detail.filter(|_| !cinema))
            .children(show_hint.then_some(hint))
            .font_weight(FontWeight::NORMAL)
    }

    /// Repères de lecture : notes pivots, ponts entre constellations, notes isolées.
    fn render_insights(&mut self, room: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let found = self.atlas_insights();
        let vault = self.vault.clone();
        let row = |key: String, id: NoteId, trailing: String, cx: &mut Context<Self>| {
            div()
                .id(SharedString::from(key))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Montrer {}", vault.note(id).title)))
                .h(px(32.))
                .px(space::S2)
                .flex()
                .items_center()
                .gap(space::S2)
                .rounded(radius::CONTROL)
                .cursor_pointer()
                .hover(|s| s.bg(cx.theme().raised))
                .on_click(cx.listener(move |this, _, _, cx| this.select_in_atlas(id, cx)))
                .child(div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).text_color(cx.theme().text).child(vault.note(id).title.clone()))
                .child(meta(trailing, cx))
        };
        let mut panel = div().rounded(radius::CARD).bg(t.deep.opacity(0.82)).border_1().border_color(t.hairline).p(space::S3).flex().flex_col().gap(space::S1);
        let heading = |text: &str, cx: &Context<Self>| div().pt(space::S1).pb(px(2.)).px(space::S2).text_size(px(12.)).text_color(cx.theme().text_secondary).child(text.to_owned());
        // Deux titres de 28 px, une ligne de pied de 28 px, des lignes de 36 px partagées entre les deux listes.
        let rows = (((room - 24.0 - 2.0 * 28.0 - 28.0) / 36.0).floor().max(2.0) as usize).min(10);
        let (hubs, bridges) = (rows.div_ceil(2), rows / 2);
        if !found.hubs.is_empty() {
            panel = panel.child(heading("Notes pivots", cx));
            for r in found.hubs.iter().take(hubs) {
                panel = panel.child(row(format!("pivot-{}", r.note.0), r.note, format!("{} liens", r.degree), cx));
            }
        }
        if !found.bridges.is_empty() {
            panel = panel.child(heading("Ponts entre constellations", cx));
            for r in found.bridges.iter().take(bridges) {
                let reach = if r.reach == 1 { "1 autre".to_owned() } else { format!("{} autres", r.reach) };
                panel = panel.child(row(format!("pont-{}", r.note.0), r.note, reach, cx));
            }
        }
        let orphans = found.orphans.len();
        panel.child(
            div()
                .pt(space::S2)
                .px(space::S2)
                .text_size(px(12.))
                .text_color(t.text_muted)
                .child(match orphans {
                    0 => "Aucune note isolée".to_owned(),
                    1 => "1 note isolée, à filtrer avec liens:0".to_owned(),
                    n => format!("{n} notes isolées, à filtrer avec liens:0"),
                }),
        )
    }
}
