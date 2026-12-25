//! Feuille « Ma mémoire » : vue d’ensemble, Relier deux idées, Correspondances.
//!
//! Portage de `natif/os/renderer/panels.mjs` (mémoire, itinéraire) et `relations.mjs`
//! (correspondances) de la branche `codex/asterelle-os`. Tout est calculé sur l’ordinateur,
//! sans IA ; seul « Examiner avec le Duo » prépare une demande, qui reste à confirmer.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use asterelle_agents::matches::{Suggestion, itinerary, suggestions};
use asterelle_agents::memory::{Memory, Row, link, nice, search, strip, title};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, list_row, meta, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::star::working_star;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, Focusable, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Vue,
    Relier,
    Correspondances,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Depart,
    Arrivee,
    Origine,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MemoireEvent {
    Close,
    OpenNote(String),
    /// Note-pont à créer dans `Mémoire/Passerelles`.
    Bridge { title: String, text: String },
    /// Préparer une demande au Duo sur ces sources : rien ne part sans confirmation.
    AskDuo { paths: Vec<String>, goal: String },
}

pub struct Memoire {
    memory: Arc<Memory>,
    pub tab: Tab,
    pub a: Option<String>,
    pub b: Option<String>,
    /// Extrémité en cours de choix (recherche affichée).
    pub choosing: Option<Side>,
    pub offset: usize,
    query: Entity<TextEditor>,
    pub origin: Option<String>,
    /// `None` pendant le calcul.
    pub hits: Option<Vec<Suggestion>>,
    pub chosen: usize,
    stop: Arc<AtomicBool>,
    generation: u64,
    work: Option<Task<()>>,
    _query: Subscription,
}

impl EventEmitter<MemoireEvent> for Memoire {}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n > 1 { "s" } else { "" })
}

impl Memoire {
    pub fn new(memory: Arc<Memory>, selected: Option<String>, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextEditor::new("", cx).single_line("Titre, contenu, #tag, dossier:Cours"));
        let sub = cx.subscribe(&query, |_, _, _: &Changed, cx| cx.notify());
        let fallback = memory.recent.first().map(|&i| memory.rows[i].path().to_owned());
        let selected = selected.filter(|p| memory.get(p).is_some()).or(fallback);
        Self {
            memory,
            tab: Tab::Vue,
            a: selected.clone(),
            b: None,
            choosing: None,
            offset: 0,
            query,
            origin: selected,
            hits: Some(Vec::new()),
            chosen: 0,
            stop: Arc::new(AtomicBool::new(false)),
            generation: 0,
            work: None,
            _query: sub,
        }
    }

    pub fn memory(&self) -> &Arc<Memory> {
        &self.memory
    }

    /// Le coffre a changé : les extrémités qui n’existent plus sont retirées, les correspondances recalculées.
    pub fn set_memory(&mut self, memory: Arc<Memory>, cx: &mut Context<Self>) {
        self.memory = memory;
        for p in [&mut self.a, &mut self.b, &mut self.origin] {
            if p.as_ref().is_some_and(|p| self.memory.get(p).is_none()) {
                *p = None;
            }
        }
        if self.tab == Tab::Correspondances {
            self.explore(cx);
        }
        cx.notify();
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.choosing = None;
        if tab == Tab::Correspondances {
            self.explore(cx);
        }
        cx.notify();
    }

    pub fn choose(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        self.choosing = Some(side);
        self.query.update(cx, |q, cx| q.set_text("", cx));
        let focus = self.query.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub fn set_point(&mut self, path: String, cx: &mut Context<Self>) {
        match self.choosing.take() {
            Some(Side::Depart) => self.a = Some(path),
            Some(Side::Arrivee) => self.b = Some(path),
            Some(Side::Origine) => {
                self.origin = Some(path);
                self.explore(cx);
            }
            None => {}
        }
        self.offset = 0;
        cx.notify();
    }

    /// Itinéraire entre les deux extrémités : chemin le plus court ou vide.
    pub fn chain(&self) -> Vec<String> {
        match (&self.a, &self.b) {
            (Some(a), Some(b)) => self.memory.route(a, b),
            _ => Vec::new(),
        }
    }

    /// Lance la comparaison locale en arrière-plan ; une nouvelle demande arrête la précédente.
    pub fn explore(&mut self, cx: &mut Context<Self>) {
        self.stop.store(true, Ordering::SeqCst);
        self.generation += 1;
        self.chosen = 0;
        let Some(origin) = self.origin.clone() else {
            self.hits = Some(Vec::new());
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        self.hits = None;
        let generation = self.generation;
        let memory = self.memory.clone();
        let task = cx.background_spawn(async move { suggestions(&memory, &origin, &|| stop.load(Ordering::SeqCst)) });
        self.work = Some(cx.spawn(async move |this, cx| {
            let hits = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.hits = Some(hits);
                    this.work = None;
                    cx.notify();
                }
            });
        }));
    }

    fn pick(&mut self, i: usize, cx: &mut Context<Self>) {
        self.chosen = i;
        cx.notify();
    }

    fn pair(&self) -> Option<(String, String, Vec<String>)> {
        let hit = self.hits.as_ref()?.get(self.chosen)?;
        Some((self.origin.clone()?, hit.path.clone(), hit.reasons.clone()))
    }

    pub fn bridge_from_match(&mut self, cx: &mut Context<Self>) {
        if let Some((x, y, reasons)) = self.pair() {
            let text = format!("## Deux points de départ\n\n- {}\n- {}\n\n## Mots à explorer\n\n{}\n\n## Mon hypothèse\n\n", link(&x), link(&y), reasons.join(", "));
            cx.emit(MemoireEvent::Bridge { title: format!("{} et {}", title(&x), title(&y)), text });
        }
    }

    pub fn duo_from_match(&mut self, cx: &mut Context<Self>) {
        if let Some((x, y, reasons)) = self.pair() {
            let goal = format!(
                "Ces textes partagent les mots « {} ». Ont-ils vraiment un rapport ? Cite les passages correspondants et signale les fausses pistes",
                reasons.join(" », « ")
            );
            cx.emit(MemoireEvent::AskDuo { paths: vec![x, y], goal });
        }
    }

    pub fn bridge_from_route(&mut self, cx: &mut Context<Self>) {
        let (Some(x), Some(y)) = (self.a.clone(), self.b.clone()) else { return };
        let chain = self.chain();
        let steps = if chain.len() > 2 {
            format!("\n\n## Chemin actuel\n\n{}", chain.iter().map(|p| format!("- {}", link(p))).collect::<Vec<_>>().join("\n"))
        } else {
            String::new()
        };
        let text = format!("## Deux points de départ\n\n- {}\n- {}{steps}\n\n## Ce qui les relie\n\n", link(&x), link(&y));
        cx.emit(MemoireEvent::Bridge { title: format!("{} et {}", title(&x), title(&y)), text });
    }

    pub fn duo_from_route(&mut self, cx: &mut Context<Self>) {
        let (Some(x), Some(y)) = (self.a.clone(), self.b.clone()) else { return };
        let mut paths = self.chain();
        if paths.len() < 2 {
            paths = vec![x, y];
        }
        if paths.len() > 6 {
            // Six sources au plus : les deux extrémités et les étapes du milieu les plus proches.
            let last = paths.len() - 1;
            let mut kept: Vec<String> = paths[..3].to_vec();
            kept.extend_from_slice(&paths[last - 2..]);
            paths = kept;
        }
        cx.emit(MemoireEvent::AskDuo { paths, goal: "Comment passer d’une de ces idées à l’autre ? Explique chaque étape et propose ce qui manque pour les relier".into() });
    }
}

/// Mot partagé tel qu’il est écrit dans la note (accents compris) ; le calcul, lui, compare sans accents.
fn written(token: &str, text: &str) -> String {
    text.split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .find(|w| {
            let s = strip(w);
            s == token || s.strip_suffix('s') == Some(token)
        })
        .map(|w| w.to_lowercase())
        .unwrap_or_else(|| token.to_owned())
}

fn row_detail(r: &Row) -> String {
    format!("{} · {}", if r.group.is_empty() { "Racine" } else { &r.group }, count(r.degree, "lien"))
}

impl Memoire {
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let tabs = [(Tab::Vue, "Vue d’ensemble"), (Tab::Relier, "Relier deux idées"), (Tab::Correspondances, "Correspondances")];
        let selected = tabs.iter().position(|(k, _)| *k == self.tab).unwrap_or(0);
        div()
            .flex_none()
            .h(px(64.))
            .px(space::S6)
            .flex()
            .items_center()
            .gap(space::S3)
            .border_b_1()
            .border_color(t.hairline)
            .child(icon(Icon::Brain, 18., t.text_secondary))
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(tr("Ma mémoire", cx)))
            .child(div().flex_1())
            .child(segmented(
                "memoire-onglets",
                tabs.iter().map(|(tab, label)| {
                    let tab = *tab;
                    (
                        SharedString::from(*label),
                        div().id(SharedString::from(format!("memoire-onglet-{label}"))).on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx))),
                    )
                }),
                selected,
                cx,
            ))
            .child(icon_button("memoire-fermer", Icon::X, "Fermer", cx).on_click(cx.listener(|_, _, _, cx| cx.emit(MemoireEvent::Close))))
    }

    fn stat(value: String, label: &'static str, cx: &App) -> impl IntoElement {
        let t = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(div().font_family(font::DISPLAY).text_size(px(30.)).text_color(t.text).child(value))
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(label))
    }

    fn overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let m = self.memory.clone();
        let hubs = m.hubs.iter().take(32).enumerate().map(|(i, hub)| {
            let pivot = m.rows[hub.pivot].path().to_owned();
            let name = if hub.name.is_empty() { "Racine du coffre".to_owned() } else { hub.name.clone() };
            list_row(
                SharedString::from(format!("memoire-hub-{i}")),
                Icon::Folder,
                name,
                format!("{} · pivot {}", count(hub.count, "note"), m.rows[hub.pivot].title),
                false,
                cx,
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(MemoireEvent::OpenNote(pivot.clone()))))
        });
        let recent = m.recent.iter().take(6).map(|&i| {
            let r = &m.rows[i];
            let path = r.path().to_owned();
            list_row(SharedString::from(format!("memoire-recente-{i}")), Icon::File, r.title.clone(), row_detail(r), false, cx)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(MemoireEvent::OpenNote(path.clone()))))
        });
        let lonely = m.recent.iter().filter(|&&i| m.rows[i].degree == 0).count();
        div()
            .flex()
            .flex_col()
            .gap(space::S6)
            .child(
                div()
                    .flex()
                    .gap(space::S8)
                    .p(space::S5)
                    .rounded(radius::CARD)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.hairline)
                    .child(Self::stat(m.len().to_string(), if m.len() > 1 { "notes" } else { "note" }, cx))
                    .child(Self::stat(m.unique_links.to_string(), if m.unique_links > 1 { "liens" } else { "lien" }, cx))
                    .child(Self::stat(m.hubs.len().to_string(), if m.hubs.len() > 1 { "dossiers" } else { "dossier" }, cx))
                    .child(Self::stat(lonely.to_string(), if lonely > 1 { "notes isolées" } else { "note isolée" }, cx)),
            )
            .child(
                div()
                    .flex()
                    .gap(space::S6)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().pb(space::S2).text_size(px(13.)).text_color(t.text_secondary).child(tr("Constellations", cx)))
                            .children(hubs)
                            .when(m.hubs.is_empty(), |d| d.child(div().text_color(t.text_secondary).child(tr("Crée une note pour commencer la carte", cx)))),
                    )
                    .child(
                        div()
                            .w(px(300.))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().pb(space::S2).text_size(px(13.)).text_color(t.text_secondary).child(tr("À reprendre", cx)))
                            .children(recent),
                    ),
            )
            .into_any_element()
    }

    fn endpoint(&self, side: Side, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let (label, path) = match side {
            Side::Depart => ("Départ", &self.a),
            _ => ("Arrivée", &self.b),
        };
        let active = self.choosing == Some(side);
        let name = path.as_deref().map(title).unwrap_or_else(|| "Choisir une note".into());
        div()
            .id(SharedString::from(format!("memoire-{label}")))
            .role(gpui::Role::Button)
            .aria_label(SharedString::from(format!("{label} : {name}")))
            .tab_index(0)
            .flex_1()
            .min_w(px(0.))
            .px(space::S4)
            .py(space::S3)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(if active { t.accent } else { t.hairline_strong })
            .bg(t.raised)
            .cursor_pointer()
            .focus_visible(|s| s.border_color(t.accent))
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(meta(label, cx))
            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).overflow_hidden().text_ellipsis().whitespace_nowrap().child(name))
            .on_click(cx.listener(move |this, _, w, cx| this.choose(side, w, cx)))
    }

    fn chooser(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let q = self.query.read(cx).text().to_owned();
        let other = match self.choosing {
            Some(Side::Depart) => self.b.clone(),
            Some(Side::Arrivee) => self.a.clone(),
            _ => None,
        };
        let m = self.memory.clone();
        let rows: Vec<(String, String, String)> = search(&m, &q, 25)
            .into_iter()
            .filter(|r| Some(r.path()) != other.as_deref())
            .map(|r| (r.path().to_owned(), r.title.clone(), row_detail(r)))
            .collect();
        let empty = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(
                div()
                    .min_h(px(40.))
                    .px(space::S3)
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(t.hairline_strong)
                    .bg(t.raised)
                    .child(icon(Icon::Search, 16., t.text_muted))
                    .child(div().flex_1().child(self.query.clone())),
            )
            .children(rows.into_iter().enumerate().map(|(i, (path, name, detail))| {
                list_row(SharedString::from(format!("memoire-choix-{i}")), Icon::File, name, detail, false, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_point(path.clone(), cx)))
            }))
            .when(empty, |d| d.child(div().text_color(t.text_secondary).child(tr("Aucune note correspondante", cx))))
    }

    fn relier(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut body = div().flex().flex_col().gap(space::S5).child(
            div()
                .flex()
                .items_center()
                .gap(space::S3)
                .child(self.endpoint(Side::Depart, cx))
                .child(icon(Icon::Link, 18., t.text_muted))
                .child(self.endpoint(Side::Arrivee, cx)),
        );
        if self.choosing.is_some() {
            return body.child(self.chooser(cx)).into_any_element();
        }
        let (Some(_), Some(_)) = (&self.a, &self.b) else {
            return body.child(div().text_color(t.text_secondary).child(tr("Choisis deux notes pour voir le chemin qui les relie dans tes liens", cx))).into_any_element();
        };
        let chain = self.chain();
        let text = match chain.len() {
            0 => "Aucun chemin entre ces notes. Une note-pont peut les rapprocher".to_owned(),
            2 => "Ces notes sont directement reliées".to_owned(),
            n => format!("{} pour passer d’une idée à l’autre", count(n - 1, "lien")),
        };
        let paths = if chain.is_empty() { [self.a.clone(), self.b.clone()].into_iter().flatten().collect() } else { chain.clone() };
        let page = itinerary(paths.len(), self.offset as i64, 16);
        let m = self.memory.clone();
        let stops = (page.start..page.end).map(|i| {
            let path = paths[i].clone();
            let r = m.get(&path);
            let name = r.map(|r| r.title.clone()).unwrap_or_else(|| title(&path));
            let detail = r.map(row_detail).unwrap_or_default();
            div()
                .flex()
                .items_center()
                .gap(space::S3)
                .child(div().w(px(20.)).flex_none().child(meta(format!("{}", i + 1), cx)))
                .child(
                    div().flex_1().min_w(px(0.)).child(
                        list_row(SharedString::from(format!("memoire-etape-{i}")), Icon::File, name, detail, false, cx)
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(MemoireEvent::OpenNote(path.clone())))),
                    ),
                )
        });
        body = body
            .child(div().text_size(px(15.)).text_color(t.text).child(text))
            .child(div().flex().flex_col().gap(space::S1).children(stops));
        if page.before.is_some() || page.after.is_some() {
            let (before, after) = (page.before, page.after);
            body = body.child(
                div()
                    .flex()
                    .gap(space::S2)
                    .when_some(before, |d, b| {
                        d.child(button("memoire-precedentes", "Étapes précédentes", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| {
                            this.offset = b;
                            cx.notify();
                        })))
                    })
                    .when_some(after, |d, a| {
                        d.child(button("memoire-suivantes", "Étapes suivantes", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| {
                            this.offset = a;
                            cx.notify();
                        })))
                    }),
            );
        }
        body.into_any_element()
    }

    fn correspondances(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let m = self.memory.clone();
        let origin_name = self.origin.as_deref().map(title).unwrap_or_else(|| "Aucune note".into());
        let mut body = div()
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .child(icon(Icon::Network, 16., t.text_secondary))
                    .child(div().flex_1().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(origin_name))
                    .child(button("memoire-changer", "Changer de note", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.choose(Side::Origine, w, cx)))),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(t.text_secondary)
                    .child(tr("Ces notes partagent des mots avec celle du départ, sans lien direct dans l’Atlas. Calcul local, sans IA", cx)),
            );
        if self.choosing == Some(Side::Origine) {
            return body.child(self.chooser(cx)).into_any_element();
        }
        let Some(hits) = &self.hits else {
            return body
                .child(
                    div()
                        .h(px(160.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(space::S3)
                        .child(working_star("memoire-calcul", 20., t.accent, false))
                        .child(div().text_color(t.text_secondary).child(tr("Comparaison des textes du coffre", cx))),
                )
                .into_any_element();
        };
        if hits.is_empty() {
            return body
                .child(
                    div()
                        .p(space::S5)
                        .rounded(radius::CARD)
                        .bg(t.card)
                        .border_1()
                        .border_color(t.hairline)
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Pas de rapprochement évident", cx)))
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(t.text_secondary)
                                .child(tr("Le texte est trop court, les mots trop courants ou les notes déjà reliées. Essaie une autre note", cx)),
                        ),
                )
                .into_any_element();
        }
        let list = hits.iter().enumerate().map(|(i, h)| {
            let name = m.get(&h.path).map(|r| r.title.clone()).unwrap_or_else(|| title(&h.path));
            list_row(SharedString::from(format!("memoire-rapproche-{i}")), Icon::File, format!("{} · {name}", i + 1), "", i == self.chosen, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.pick(i, cx)))
        });
        let detail = hits.get(self.chosen).and_then(|h| m.get(&h.path).map(|r| (h, r))).map(|(h, r)| {
            div()
                .flex_1()
                .min_w(px(0.))
                .p(space::S5)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(meta(row_detail(r), cx))
                .child(div().font_family(font::DISPLAY).text_size(px(22.)).text_color(t.text).child(r.title.clone()))
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(nice(&r.note.text)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(space::S2)
                        .child(div().text_size(px(13.)).text_color(t.text).child(tr("En commun", cx)))
                        .children(h.reasons.iter().map(|w| {
                            let shown = written(w, &r.note.text);
                            div().px(space::S2).py(px(2.)).rounded(px(6.)).bg(t.raised).border_1().border_color(t.hairline).child(meta(shown, cx))
                        })),
                )
        });
        body = body.child(
            div()
                .flex()
                .gap(space::S5)
                .child(div().w(px(240.)).flex_none().flex().flex_col().gap(space::S1).children(list))
                .children(detail),
        );
        body.into_any_element()
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let mut left = div().flex_1().min_w(px(0.));
        let mut actions: Vec<AnyElement> = Vec::new();
        match self.tab {
            Tab::Vue => {
                left = left.child(meta("Calculé sur ton ordinateur, rien ne quitte le coffre", cx));
                actions.push(button("memoire-aller-relier", "Relier deux idées", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Relier, cx))).into_any_element());
                actions.push(
                    button("memoire-aller-correspondances", "Correspondances", ButtonKind::Primary, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Correspondances, cx)))
                        .into_any_element(),
                );
            }
            Tab::Relier if self.choosing.is_none() && self.a.is_some() && self.b.is_some() => {
                left = left.child(meta("Le Duo ne reçoit rien avant ta confirmation", cx));
                actions.push(button("memoire-pont", "Créer une note-pont", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.bridge_from_route(cx))).into_any_element());
                actions.push(button("memoire-duo", "Examiner avec le Duo", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.duo_from_route(cx))).into_any_element());
            }
            Tab::Correspondances if self.choosing.is_none() && self.pair().is_some() => {
                let path = self.pair().map(|p| p.1).unwrap_or_default();
                actions.push(
                    button("memoire-lire", "Lire la note", ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(MemoireEvent::OpenNote(path.clone()))))
                        .into_any_element(),
                );
                actions.push(button("memoire-duo", "Interroger le Duo", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.duo_from_match(cx))).into_any_element());
                actions.push(button("memoire-pont", "Créer une note-pont", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.bridge_from_match(cx))).into_any_element());
            }
            _ => {}
        }
        div()
            .flex_none()
            .h(px(72.))
            .px(space::S6)
            .flex()
            .items_center()
            .gap(space::S2)
            .border_t_1()
            .border_color(t.hairline)
            .child(left)
            .children(actions)
    }
}

impl Render for Memoire {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.tab {
            Tab::Vue => self.overview(cx),
            Tab::Relier => self.relier(cx),
            Tab::Correspondances => self.correspondances(cx),
        };
        div()
            .key_context("Feuille")
            .size_full()
            .flex()
            .flex_col()
            .font_family(font::UI)
            .child(self.header(cx))
            .child(div().id("memoire-contenu").flex_1().min_h(px(0.)).overflow_y_scroll().px(space::S6).py(space::S5).child(body))
            .child(self.footer(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asterelle_agents::memory::Note;
    use gpui::TestAppContext;

    fn note(path: &str, text: &str, modified: i64) -> Note {
        Note { path: path.into(), text: text.into(), modified, ..Default::default() }
    }

    fn memory() -> Arc<Memory> {
        let notes = vec![
            note("Cours/Optique.md", "# Optique\n\nLa lentille convergente forme une image réelle du télescope", 5),
            note("Cours/Lumière.md", "# Lumière\n\nRéfraction et dispersion", 4),
            note("Ciel/Télescope.md", "# Télescope\n\nUne lentille convergente et un miroir forment l’image", 3),
            note("Ciel/Étoiles.md", "# Étoiles\n\nMagnitude", 2),
        ];
        let edges = [("Cours/Optique.md", "Cours/Lumière.md"), ("Cours/Lumière.md", "Ciel/Étoiles.md")].map(|(a, b)| (a.to_owned(), b.to_owned()));
        Arc::new(Memory::new(notes, &edges))
    }

    #[gpui::test]
    fn route_and_matches_produce_bridges_and_duo_requests(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(asterelle_ui::theme::Theme::nuit()));
        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (m, cx) = cx.add_window_view(|_, cx| Memoire::new(memory(), Some("Cours/Optique.md".into()), cx));
        let log = events.clone();
        cx.update(|_, cx| cx.subscribe(&m, move |_, e: &MemoireEvent, _| log.borrow_mut().push(e.clone())).detach());
        m.update(cx, |m, cx| {
            m.b = Some("Ciel/Étoiles.md".into());
            assert_eq!(m.chain(), ["Cours/Optique.md", "Cours/Lumière.md", "Ciel/Étoiles.md"]);
            m.duo_from_route(cx);
            m.bridge_from_route(cx);
            m.set_tab(Tab::Correspondances, cx);
            assert!(m.hits.is_none(), "calcul en arrière-plan");
        });
        cx.run_until_parked();
        m.update(cx, |m, cx| {
            let hits = m.hits.clone().unwrap();
            assert_eq!(hits.first().map(|h| h.path.as_str()), Some("Ciel/Télescope.md"), "seule note non reliée qui partage des mots rares");
            m.duo_from_match(cx);
        });
        let events = events.borrow();
        assert!(matches!(&events[0], MemoireEvent::AskDuo { paths, .. } if paths.len() == 3));
        assert!(matches!(&events[1], MemoireEvent::Bridge { title, text } if title == "Optique et Étoiles" && text.contains("[[Cours/Lumière]]")));
        assert!(matches!(&events[2], MemoireEvent::AskDuo { paths, goal } if paths == &["Cours/Optique.md", "Ciel/Télescope.md"] && goal.contains("lentille")));
    }

    #[test]
    fn shared_words_are_shown_as_written() {
        assert_eq!(written("premiere", "La Première mesure"), "première");
        assert_eq!(written("lentille", "Deux lentilles"), "lentilles");
        assert_eq!(written("absent", "rien"), "absent");
    }

    #[gpui::test]
    fn a_new_comparison_replaces_the_previous_one(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(asterelle_ui::theme::Theme::nuit()));
        let (m, cx) = cx.add_window_view(|_, cx| Memoire::new(memory(), Some("Cours/Optique.md".into()), cx));
        m.update(cx, |m, cx| {
            m.set_tab(Tab::Correspondances, cx);
            m.choosing = Some(Side::Origine);
            m.set_point("Ciel/Étoiles.md".into(), cx);
        });
        cx.run_until_parked();
        m.update(cx, |m, _| {
            assert_eq!(m.origin.as_deref(), Some("Ciel/Étoiles.md"));
            assert!(m.hits.as_ref().is_some_and(|h| h.iter().all(|s| s.path != "Cours/Lumière.md")), "jamais une note déjà reliée");
        });
    }
}
