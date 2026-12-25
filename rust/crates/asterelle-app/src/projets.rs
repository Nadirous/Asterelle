//! Mon atelier : les projets du coffre (modèles de la 0.8.2), leur page et leurs tâches.
//! Tout reste dans les notes : une fiche par projet, des cases à cocher, une marque d’archive.

use asterelle_core::NoteId;
use asterelle_core::date::{civil_from_days, day_label_fr, days_from_civil};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

pub use asterelle_studios::projects::Card;
use asterelle_studios::projects::{self, FAMILIES, Family, Overview, Project, TEMPLATES, Task, Template};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, chip, icon, list_row, meta, segmented};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    relative,
};

use crate::actions::Op;
use crate::forms::Kind;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR, View};

/// Icône d’un modèle (pas de couleur : la couleur reste à la scène et à l’Atlas).
pub(crate) fn template_icon(t: Template) -> Icon {
    match t {
        Template::Game => Icon::Gamepad,
        Template::Roblox => Icon::Play,
        Template::Study => Icon::GraduationCap,
        Template::Art => Icon::Brush,
        Template::Video => Icon::Clapperboard,
        Template::Business => Icon::Briefcase,
        Template::Planning => Icon::Calendar,
        Template::Blank => Icon::File,
    }
}

/// Coffre lu et projets calculés pour lui.
type CardCache = (Arc<asterelle_core::Vault>, Rc<Vec<Card>>);

#[derive(Default)]
pub(crate) struct ProjetsState {
    /// Filtre de la liste (indice dans `FAMILIES`).
    pub family: usize,
    /// Fiche du projet ouvert.
    pub open: Option<String>,
    /// « Une tâche à la fois ».
    pub one_at_a_time: bool,
    pub focus: usize,
    pub show_done: bool,
    /// « Documents de référence », au-dessus de tout projet.
    pub library: Option<crate::bibliotheque::LibraryState>,
    /// « Outils des notes », au-dessus de tout projet lui aussi.
    pub tools: Option<crate::outils_notes::ToolsState>,
    pub manuscript: Option<crate::manuscrit::ManuscriptState>,
    pub sorting: Option<crate::tri::SortingState>,
    /// « Tables de données ».
    pub tables: Option<crate::donnees::TablesState>,
    /// Atelier 2D ouvert pour le projet de jeu.
    pub levels: Option<crate::atelier2d::LevelsState>,
    /// Cartes de révision ouvertes pour le projet de cours.
    pub study: Option<crate::revisions::StudyState>,
    /// Atelier de dessin ouvert pour le projet de dessin.
    pub drawing: Option<crate::dessin::DrawingState>,
    /// Carnet de montage ouvert pour le projet vidéo.
    pub montage: Option<crate::montage::MontageState>,
    /// Cahier de tests ouvert pour le projet Business.
    pub business: Option<crate::cahier::BusinessState>,
    /// Portefeuille ouvert pour le projet Organisation.
    pub portfolio: Option<crate::portefeuille::PortfolioState>,
    /// Carnet « Essais du jeu » ouvert pour un projet Jeu ou Roblox.
    pub essais: Option<crate::essais::EssaisState>,
    /// Carnet d’outil ouvert (« Autres outils du projet »).
    pub carnet: Option<crate::carnets::CarnetState>,
    /// « Versions du projet » ouvert pour un projet Jeu ou Roblox.
    pub versions: Option<crate::versions::VersionsState>,
    /// Atelier Roblox Studio ouvert pour le projet Roblox.
    pub studio: Option<crate::studio::StudioState>,
    /// « Tableau des tâches » ouvert pour le projet.
    pub board: Option<crate::tableau::BoardState>,
    /// Séance chronométrée en cours, quel que soit le projet affiché.
    pub session: Option<crate::tableau::Session>,
    /// « Prévisions du projet » ouvert.
    pub forecast: Option<crate::prevision::ForecastState>,
    /// « Ouvrir le budget ».
    pub budget: Option<crate::budget::BudgetState>,
    /// « Gérer les stocks » (projets d’entreprise).
    pub stocks: Option<crate::stocks::StockState>,
    /// « Suivre les devoirs » (projets d’études).
    pub homework: Option<crate::devoirs::HomeworkState>,
    /// « Mise en page » (projets Dessin).
    pub layout: Option<crate::mise_en_page::LayoutState>,
    /// « Travail d’équipe » (tous les projets).
    pub team: Option<crate::equipe::TeamState>,
    /// « Inviter dans ce projet ».
    pub share: Option<crate::partage::ShareState>,
    /// Partage ouvert depuis un fichier d’invitation.
    pub guest: Option<crate::partage::GuestState>,
    /// Invitations, serveurs et partages ouverts de la session.
    pub sharing: asterelle_core::share::Sharing,
    /// Coffre ouvert, vu par les invitations.
    pub live: crate::partage::Live,
    /// « Unity et Unreal » (projets Jeu).
    pub engine: Option<crate::moteur::EngineState>,
    /// « Scène 3D » (projets Jeu et Roblox).
    pub scene: Option<crate::scene3d::SceneState>,
    /// Liaison locale avec Roblox Studio (créée à la première ouverture).
    pub bridge: Option<asterelle_studios::bridge::Bridge>,
    cache: RefCell<Option<CardCache>>,
}

impl ProjetsState {
    /// Ferme les écrans du coffre entier ; les projets et ateliers ouverts restent.
    pub fn close_screens(&mut self) {
        (self.library, self.tools, self.tables, self.manuscript, self.sorting) = (None, None, None, None, None);
    }
}

/// « 20 déc. » pour une échéance `AAAA-MM-JJ` valide, sinon la date telle quelle.
pub(crate) fn due_label(due: &str) -> String {
    let parts: Vec<&str> = due.split('-').collect();
    match parts[..] {
        [y, m, d] => match (y.parse::<i64>(), m.parse::<u32>(), d.parse::<i64>()) {
            (Ok(y), Ok(m), Ok(d)) if (1..=12).contains(&m) => {
                let days = days_from_civil(y, m, d);
                let (yy, mm, dd) = civil_from_days(days);
                if (yy, mm, i64::from(dd)) == (y, m, d) { day_label_fr(days) } else { due.to_owned() }
            }
            _ => due.to_owned(),
        },
        _ => due.to_owned(),
    }
}

impl Shell {
    /// Projets du coffre, du plus récemment modifié au plus ancien.
    /// Recalculé seulement quand le coffre change : le cache garde le coffre lu, donc son adresse.
    pub fn project_cards(&self) -> Rc<Vec<Card>> {
        let mut cache = self.projets.cache.borrow_mut();
        if let Some((vault, cards)) = cache.as_ref()
            && Arc::ptr_eq(vault, &self.vault)
        {
            return cards.clone();
        }
        let notes: Vec<(&str, &str, i64)> = self.vault.notes().iter().map(|n| (n.path.as_str(), n.text.as_str(), n.modified)).collect();
        let cards = Rc::new(projects::collect(&notes));
        *cache = Some((self.vault.clone(), cards.clone()));
        cards
    }

    pub(crate) fn note_at(&self, path: &str) -> Option<NoteId> {
        self.vault.notes().iter().position(|n| n.path == path).map(NoteId)
    }

    pub fn open_project(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(path.to_owned());
        self.projets.focus = 0;
        self.projets.show_done = false;
        self.go(View::Projets, window, cx);
    }

    pub fn close_project(&mut self, cx: &mut Context<Self>) {
        self.projets.open = None;
        cx.notify();
    }

    /// Réécrit une note du coffre par une fonction de son texte, en vérifiant sa révision.
    pub(crate) fn rewrite_note(
        &mut self,
        path: &str,
        change: impl FnOnce(&str) -> Result<String, String>,
        done: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.note_at(path) else {
            self.notice = Some(Notice { text: "Cette note n’est plus disponible.".into(), problem: true });
            cx.notify();
            return;
        };
        match change(&self.vault.note(id).text) {
            Ok(text) if text == self.vault.note(id).text => {}
            Ok(text) => {
                let expected = Some(self.revs.get(id.0).cloned().unwrap_or_default());
                self.apply_op(Op::Write { path: path.to_owned(), text, expected }, None, done, window, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    pub fn create_project(&mut self, title: &str, template: Template, window: &mut Window, cx: &mut Context<Self>) {
        let taken = |p: &str| self.vault.notes().iter().any(|n| n.path.to_lowercase() == p.to_lowercase());
        match projects::create(title, template, taken) {
            Ok((path, text)) => {
                self.projets.open = Some(path.clone());
                self.projets.focus = 0;
                self.projets.family = 0;
                self.go(View::Projets, window, cx);
                self.apply_op(Op::Write { path, text, expected: None }, None, "Projet créé", window, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    pub fn toggle_project_task(&mut self, task: &Task, window: &mut Window, cx: &mut Context<Self>) {
        let line = task.line;
        self.rewrite_note(
            &task.path.clone(),
            |t| projects::toggle(t, line).ok_or_else(|| "Cette tâche a changé, recharge le projet.".to_owned()),
            "Tâche mise à jour",
            window,
            cx,
        );
    }

    pub fn add_project_task(&mut self, path: &str, title: &str, due: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.rewrite_note(path, |t| projects::add_task(t, title, due), "Tâche ajoutée", window, cx);
    }

    pub fn add_project_steps(&mut self, path: &str, steps: &[String], window: &mut Window, cx: &mut Context<Self>) {
        self.rewrite_note(path, |t| projects::add_steps(t, steps), projects::STEPS_ADDED, window, cx);
    }

    pub(crate) fn toggle_archive(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.note_at(path) else { return };
        let archive = !projects::is_archived(&self.vault.note(id).text);
        let done = if archive { projects::ARCHIVED_DONE } else { projects::ACTIVE_AGAIN };
        self.rewrite_note(path, |t| Ok(projects::set_archived(t, archive)), done, window, cx);
    }

    fn new_note_in(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_form(Kind::NewNote, window, cx);
        if let Some(form) = self.form.clone() {
            form.update(cx, |f, cx| f.set_field(1, &folder, cx));
        }
    }

    pub(crate) fn render_projets(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.library_is_current() {
            return self.render_library(window, cx);
        }
        if self.tables_are_current() {
            return self.render_tables(window, cx);
        }
        if self.note_tools_are_current() {
            return self.render_note_tools(window, cx);
        }
        if self.sorting_is_current() {
            return self.render_sorting(window, cx);
        }
        if self.manuscript_is_current() {
            return self.render_manuscript(window, cx);
        }
        if self.projets.levels.is_some() {
            return self.render_levels(window, cx);
        }
        if self.projets.study.is_some() {
            return self.render_study(window, cx);
        }
        if self.projets.drawing.is_some() {
            return self.render_drawing(window, cx);
        }
        if self.projets.montage.is_some() {
            return self.render_montage(window, cx);
        }
        if self.projets.business.is_some() {
            return self.render_business(window, cx);
        }
        if self.projets.carnet.is_some() {
            return self.render_carnet(window, cx);
        }
        if self.projets.essais.is_some() {
            return self.render_essais(window, cx);
        }
        if self.projets.versions.is_some() {
            return self.render_versions(window, cx);
        }
        if self.projets.board.is_some() {
            return self.render_task_board(window, cx);
        }
        if self.projets.forecast.is_some() {
            return self.render_forecast(window, cx);
        }
        if self.projets.budget.is_some() {
            return self.render_budget(window, cx);
        }
        if self.projets.stocks.is_some() {
            return self.render_stocks(window, cx);
        }
        if self.projets.homework.is_some() {
            return self.render_homework(window, cx);
        }
        if self.projets.layout.is_some() {
            return self.render_layout(window, cx);
        }
        if self.projets.engine.is_some() {
            return self.render_engine(window, cx);
        }
        if self.projets.scene.is_some() {
            return self.render_scene(window, cx);
        }
        if self.projets.team.is_some() {
            return self.render_team(window, cx);
        }
        if self.projets.guest.is_some() {
            return self.render_guest(window, cx);
        }
        if self.projets.share.is_some() {
            return self.render_share(window, cx);
        }
        if self.projets.studio.is_some() {
            return self.render_studio(window, cx);
        }
        if self.projets.portfolio.is_some() {
            return self.render_portfolio(window, cx);
        }
        match self.projets.open.clone() {
            Some(path) => self.render_project(&path, window, cx).into_any_element(),
            None => self.render_atelier(window, cx).into_any_element(),
        }
    }

    fn page(&self, id: &'static str) -> gpui::Stateful<gpui::Div> {
        div().id(id).size_full().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S5)
    }

    fn render_atelier(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = f32::from(window.viewport_size().width);
        let width = viewport - 48.;
        let narrow = viewport <= 950.;
        let col = (width - 16. * 11.) / 12.;
        let mut body = div().flex().flex_col().gap(space::S4).child(self.home_header(cx));
        if self.home.arranging {
            body = body.child(self.home_arrange(cx));
        }
        for row in crate::accueil::rows(&self.home_layout(), narrow) {
            let mut line = div().flex().gap(space::S4);
            for (id, span) in row {
                let w = span as f32 * col + (span as f32 - 1.) * 16.;
                let widget = match id.as_str() {
                    "welcome" => self.widget_welcome(cx),
                    "today" => self.widget_today(cx),
                    "start" => self.widget_start(cx),
                    "metrics" => self.widget_metrics(cx),
                    "projects" => self.widget_projects(w, cx),
                    "priorities" => self.widget_priorities(cx),
                    "recent" => self.widget_recent(cx),
                    "team" => self.widget_team(cx),
                    "music" => self.widget_music(cx),
                    _ => self.widget_shortcuts(cx),
                };
                line = line.child(div().w(px(w)).flex_none().flex().flex_col().child(widget));
            }
            body = body.child(line);
        }
        div()
            .id("projets")
            .size_full()
            .overflow_y_scroll()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .child(body)
    }

    /// Bloc d’accueil : titre, coffre, reprise du dernier projet, nouveau projet.
    fn widget_welcome(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let active = self.project_cards().iter().filter(|c| !c.overview.archived).count();
        let demo = self.store.as_ref().is_none_or(|s| s.is_demo());
        let resume = self.home_resume();
        let mut actions = div().flex().flex_wrap().gap(space::S2);
        if let Some(p) = resume.clone() {
            let path = p.path.clone();
            actions = actions.child(
                button("reprendre-projet", format!("Reprendre {}", p.title), ButtonKind::Primary, cx)
                    .on_click(cx.listener(move |this, _, w, cx| this.open_project(&path, w, cx))),
            );
        }
        actions = actions.child(
            button("nouveau-projet", "Nouveau projet", if resume.is_some() { ButtonKind::Secondary } else { ButtonKind::Primary }, cx)
                .child(icon(Icon::Plus, 16., t.text_secondary))
                .flex_row_reverse()
                .on_click(cx.listener(|this, _, w, cx| this.open_form(Kind::NewProject { template: None }, w, cx))),
        );
        let text = div()
            .flex_1()
            .min_w(px(260.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(space::S3)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(div().size(px(6.)).rounded_full().bg(if demo { t.text_muted } else { t.accent }))
                    .child(div().text_size(px(12.)).text_color(t.text_secondary).child(if demo { "Démonstration" } else { "Coffre local" })),
            )
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(space::S3)
                    .child(div().font_family(font::DISPLAY).text_size(px(36.)).line_height(px(42.)).text_color(t.text).child(tr("Mon atelier", cx)))
                    .child(meta(
                        match active {
                            0 => "Aucun projet actif".to_owned(),
                            1 => "1 projet actif".to_owned(),
                            n => format!("{n} projets actifs"),
                        },
                        cx,
                    )),
            )
            .child(div().text_size(px(14.)).text_color(t.text_secondary).child(if demo {
                "Explore des exemples ou lance ton propre projet"
            } else {
                "Retrouve tes projets, tes notes et la prochaine étape"
            }))
            .child(actions);
        div()
            .id("bloc-accueil")
            .size_full()
            .min_h(px(240.))
            .p(space::S3)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .gap(space::S5)
            .child(div().flex_1().flex().p(space::S2).child(text))
            .child(div().flex_1().min_w(px(200.)).child(asterelle_ui::scene::cover(&self.scene, radius::CONTROL, cx)))
            .into_any_element()
    }

    /// « Mes projets » : modèles, filtres et six projets (puis tous sur demande).
    fn widget_projects(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let cards = self.project_cards();
        let family = FAMILIES[self.projets.family.min(FAMILIES.len() - 1)];
        let shown: Vec<&Card> = cards.iter().filter(|c| family.shows(&c.project, c.overview.archived)).collect();

        let mut starters = div().flex().flex_wrap().gap(space::S2);
        for (i, template) in TEMPLATES.into_iter().enumerate() {
            starters = starters.child(
                chip(("modele-projet", i), template_icon(template), template.action(), cx)
                    .on_click(cx.listener(move |this, _, w, cx| this.open_form(Kind::NewProject { template: Some(template) }, w, cx))),
            );
        }
        let filters = segmented(
            "filtres-projets",
            FAMILIES.into_iter().enumerate().map(|(i, f)| {
                (
                    SharedString::from(f.label()),
                    div().id(("filtre-projet", i)).on_click(cx.listener(move |this, _, _, cx| {
                        this.projets.family = i;
                        cx.notify();
                    })),
                )
            }),
            self.projets.family,
            cx,
        );
        let inner = width - 40.;
        let columns = ((inner + 16.) / (280. + 16.)).floor().clamp(1., 3.) as usize;
        let card_w = (inner - 16. * (columns as f32 - 1.)) / columns as f32;
        let limit = if self.home.all_projects { usize::MAX } else { 6 };
        let mut grid = div().flex().flex_wrap().gap(space::S4);
        for (ci, card) in shown.iter().take(limit).enumerate() {
            grid = grid.child(self.project_card(ci, card, card_w, cx));
        }
        let more = (shown.len() > 6 && !self.home.all_projects).then(|| {
            button("tous-projets", format!("Afficher les {} projets", shown.len()), ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                this.home.all_projects = true;
                cx.notify();
            }))
        });
        let empty = shown.is_empty().then(|| {
            let (title, text) = match family {
                Family::Archive => ("Aucun projet archivé", "Un projet archivé garde ses notes. Tu peux le réactiver depuis sa page."),
                Family::All => ("Aucun projet pour l’instant", "Choisis un modèle au-dessus : Asterelle crée la fiche du projet et ses premières tâches."),
                _ => ("Aucun projet dans cette catégorie", "Choisis un modèle au-dessus pour en commencer un."),
            };
            div()
                .id("projets-vide")
                .p(space::S5)
                .rounded(radius::CARD)
                .border_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(title))
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(text))
        });
        let count = shown.len();
        div()
            .id("bloc-projets")
            .size_full()
            .p(space::S5)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(card_title(Icon::Hammer, "Mes projets", cx))
                    .when(count > 0, |d| d.child(meta(if count == 1 { "1 projet".to_owned() } else { format!("{count} projets") }, cx))),
            )
            .child(starters)
            .child(
                div().flex().flex_wrap().items_center().justify_between().gap(space::S2).child(filters).child(
                    button("importer-projet", "Importer un projet", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.pick_project_archive(w, cx))),
                ),
            )
            .child(div().id("projets-grille").child(grid).children(empty))
            .children(more.map(|b| div().flex().child(b)))
            .into_any_element()
    }

    fn project_card(&self, ci: usize, card: &Card, w: f32, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let o = &card.overview;
        let next = o.open.first().map(|task| task.label.clone());
        let ratio = if o.total() == 0 { 0. } else { o.done.len() as f32 / o.total() as f32 };
        let path = card.project.path.clone();
        let label = if o.archived { format!("{} · Archivé", card.project.template.name()) } else { card.project.template.name().to_owned() };
        let hover = t.raised;
        div()
            .id(("projet", ci))
            .role(Role::Link)
            .aria_label(SharedString::from(card.project.title.clone()))
            .tab_index(0)
            .w(px(w))
            .p(space::S5)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .focus_visible(|s| s.border_color(t.accent))
            .flex()
            .flex_col()
            .gap(space::S3)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S3)
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap(space::S2)
                            .child(icon(template_icon(card.project.template), 16., t.text_secondary))
                            .child(div().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().text_size(px(13.)).text_color(t.text_secondary).child(label)),
                    )
                    .child(div().flex_none().child(meta(asterelle_core::date::day_label_fr(card.modified), cx))),
            )
            .child(
                div()
                    .font_family(font::DISPLAY)
                    .text_size(px(22.))
                    .line_height(px(28.))
                    .text_color(t.text)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(card.project.title.clone()),
            )
            .child(div().text_size(px(13.)).text_color(t.text_secondary).whitespace_nowrap().overflow_hidden().text_ellipsis().child(
                match (&next, o.total()) {
                    (Some(n), _) => format!("Ensuite : {n}"),
                    (None, 0) => "Choisis la première action à faire".to_owned(),
                    (None, _) => "Toutes les tâches sont terminées".to_owned(),
                },
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .child(div().flex_1().h(px(4.)).rounded(px(2.)).bg(t.raised).child(div().h_full().w(relative(ratio)).rounded(px(2.)).bg(t.accent)))
                    .child(meta(o.progress(), cx)),
            )
            .on_click(cx.listener(move |this, _, w, cx| this.open_project(&path, w, cx)))
    }

    fn render_project(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let back = button("retour-atelier", "Mon atelier", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.close_project(cx)));
        let back = div().flex().child(back.child(icon(Icon::ChevronLeft, 16., t.text_secondary)).flex_row_reverse());
        let project = Project::from_path(path).filter(|p| self.note_at(&p.path).is_some());
        let Some(project) = project else {
            return self
                .page("projet")
                .child(back)
                .child(div().font_family(font::DISPLAY).text_size(px(28.)).text_color(t.text).child(tr("Projet indisponible", cx)))
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Le fichier principal est introuvable dans ce coffre", cx)));
        };
        let notes = self.vault.notes();
        let mut o = Overview::of(&project, notes.iter().filter(|n| project.contains(&n.path)).map(|n| (n.path.as_str(), n.text.as_str(), n.modified)));
        // Comme la 0.8.2 : les niveaux restent dans l’Atelier 2D, pas dans les notes du projet.
        // Comme la 0.8.2 : les carnets d’outils ne figurent pas parmi les notes du projet.
        let forecast = asterelle_studios::forecast::path(&project.folder);
        let budget = asterelle_studios::budget::path(&project.folder);
        let stocks = asterelle_studios::inventory::path(&project.folder);
        let scene = format!("{}/{}", project.folder, asterelle_studios::scene3d::FILE);
        o.notes.retain(|p| *p != forecast && *p != budget && *p != stocks && *p != scene);
        if project.template == Template::Study {
            let deck = asterelle_studios::study::deck_path(&project.folder);
            o.notes.retain(|p| *p != deck);
        }
        if project.template == Template::Art {
            // Comme `v_` de la 0.8.2 : « Mise en page.md » reste dans son atelier.
            let layout = format!("{}/{}", project.folder, asterelle_studios::layout::FILE);
            o.notes.retain(|p| *p != layout);
            o.notes.retain(|p| !notes.iter().any(|n| n.path == *p && asterelle_studios::drawing::is_drawing_note(&project.folder, &n.path, &n.text)));
        }
        if project.template == Template::Game {
            o.notes.retain(|p| !notes.iter().any(|n| n.path == *p && asterelle_studios::levels::is_level_note(&project.folder, &n.path, &n.text)));
        }
        let wide = f32::from(window.viewport_size().width) >= 1180.;
        let label = if o.archived { format!("{} · Archivé", project.template.name()) } else { project.template.name().to_owned() };

        let fiche = project.path.clone();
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
                    .min_w(px(0.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .child(icon(template_icon(project.template), 16., t.text_secondary))
                            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(label)),
                    )
                    .child(
                        div()
                            .font_family(font::DISPLAY)
                            .text_size(px(32.))
                            .line_height(px(38.))
                            .text_color(t.text)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(project.title.clone()),
                    ),
            )
            .child(
                div().flex().gap(space::S2).child(
                    button("fichiers-projet", "Fichiers", ButtonKind::Ghost, cx).child(icon(Icon::Folder, 16., t.text_secondary)).flex_row_reverse().on_click(cx.listener({
                        let project = project.clone();
                        move |this, _, w, cx| this.open_project_files(&project, w, cx)
                    })),
                ).child(
                    button("archiver-projet", if o.archived { "Réactiver le projet" } else { "Archiver le projet" }, ButtonKind::Ghost, cx)
                        .child(icon(if o.archived { Icon::ArchiveRestore } else { Icon::Archive }, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener({
                            let fiche = fiche.clone();
                            move |this, _, w, cx| this.toggle_archive(&fiche, w, cx)
                        })),
                ),
            );

        // Reprendre le projet.
        let last = o.notes.first().cloned();
        let mut resume_actions = div().flex().flex_wrap().gap(space::S2);
        if let Some(last) = last.clone() {
            let title = notes.iter().find(|n| n.path == last).map(|n| n.title.clone()).unwrap_or_default();
            resume_actions = resume_actions.child(
                button("reprendre-note", format!("Reprendre {title}"), ButtonKind::Primary, cx)
                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&last, w, cx))),
            );
        }
        resume_actions = resume_actions.child(
            button("ouvrir-fiche", "Ouvrir la fiche du projet", if last.is_some() { ButtonKind::Secondary } else { ButtonKind::Primary }, cx).on_click(
                cx.listener({
                    let fiche = fiche.clone();
                    move |this, _, w, cx| this.open_path(&fiche, w, cx)
                }),
            ),
        );
        if project.template == Template::Study {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("cartes-revision", "Cartes de révision", ButtonKind::Secondary, cx)
                    .child(icon(Icon::GraduationCap, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_study(&fiche, w, cx))),
            );
        }
        if project.template == Template::Video {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("ouvrir-montage", "Ouvrir le montage", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Play, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_montage(&fiche, w, cx))),
            );
        }
        if project.template == Template::Planning {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("portefeuille", "Portefeuille de projets", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Spaces, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_portfolio(&fiche, w, cx))),
            );
        }
        if project.template == Template::Business {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("tester-idee", "Tester mon idée", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Lightbulb, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_business(&fiche, w, cx))),
            );
        }
        if project.template == Template::Art {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("atelier-dessin", "Atelier de dessin", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Brush, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_drawing(&fiche, w, cx))),
            );
        }
        if project.template == Template::Roblox {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("atelier-roblox", "Atelier Roblox Studio", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Play, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_studio(&fiche, w, cx))),
            );
        }
        if project.template == Template::Game {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("atelier-2d", "Atelier 2D", ButtonKind::Secondary, cx)
                    .child(icon(Icon::Gamepad, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_levels(&fiche, w, cx))),
            );
        }
        if matches!(project.template, Template::Game | Template::Roblox) {
            let fiche = fiche.clone();
            resume_actions = resume_actions.child(
                button("essais-jeu", "Essais du jeu", ButtonKind::Secondary, cx)
                    .child(icon(Icon::ListChecks, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_essais(&fiche, w, cx))),
            );
        }
        let resume = section("reprendre", cx)
            .child(card_title(Icon::Play, "Reprendre le projet", cx))
            .child(match o.open.first() {
                Some(task) => div()
                    .text_size(px(15.))
                    .text_color(t.text_secondary)
                    .child(tr("À faire ensuite ", cx))
                    .child(div().text_color(t.text).font_weight(FontWeight::MEDIUM).child(task.label.clone()))
                    .flex()
                    .flex_wrap()
                    .gap(px(4.)),
                None => div().text_size(px(15.)).text_color(t.text_secondary).child(if o.total() > 0 {
                    "Toutes les tâches sont terminées"
                } else {
                    "Choisis la première action à faire"
                }),
            })
            .child(resume_actions);

        let tasks = self.tasks_section(&project, &o, cx);
        let notes_card = self.notes_section(&project, &o, cx);
        let tools = self.tools_section(&project, cx);

        let columns = if wide {
            div()
                .flex()
                .items_start()
                .gap(space::S4)
                .child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S4).child(resume).child(tasks).children(tools))
                .child(div().w(px(360.)).flex_none().child(notes_card))
        } else {
            div().flex().flex_col().gap(space::S4).child(resume).child(tasks).children(tools).child(notes_card)
        };
        self.page("projet").child(back).child(header).child(div().id("projet-contenu").flex_1().min_h(px(0.)).overflow_y_scroll().child(columns))
    }

    fn task_row(&self, id: (&'static str, usize), task: &Task, project: &Project, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let hover = t.raised;
        let other = (task.path != project.path).then(|| task.path.rsplit('/').next().unwrap_or("").trim_end_matches(".md").to_owned());
        let toggle = task.clone();
        let open = task.path.clone();
        div()
            .id(id)
            .min_h(px(36.))
            .px(space::S3)
            .py(space::S2)
            .flex()
            .items_center()
            .gap(space::S3)
            .rounded(radius::ROW)
            .hover(move |s| s.bg(hover))
            .child(
                div()
                    .id((if task.done { "decocher" } else { "cocher" }, id.1))
                    .role(Role::CheckBox)
                    .aria_label(SharedString::from(format!("{} {}", if task.done { "Décocher" } else { "Cocher" }, task.label)))
                    .tab_index(0)
                    .cursor_pointer()
                    .rounded(px(4.))
                    .focus_visible(|s| s.border_1().border_color(t.accent))
                    .child(icon(if task.done { Icon::SquareCheck } else { Icon::Square }, 16., if task.done { t.text_muted } else { t.text_secondary }))
                    .on_click(cx.listener(move |this, _, w, cx| this.toggle_project_task(&toggle, w, cx))),
            )
            .child(
                div()
                    .id((if task.done { "tache-faite" } else { "tache" }, id.1))
                    .flex_1()
                    .min_w(px(0.))
                    .cursor_pointer()
                    .text_size(px(14.))
                    .text_color(if task.done { t.text_muted } else { t.text })
                    .when(task.done, |d| d.line_through())
                    .child(task.label.clone())
                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&open, w, cx))),
            )
            .children(other.map(|o| meta(o, cx)))
            .children(task.real_due().map(|d| meta(due_label(d), cx)))
    }

    /// « Autres outils du projet » : carnets rangés par étape, comme la 0.8.2.
    fn tools_section(&self, project: &Project, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        use crate::carnets::Carnet;
        /// Outil de la section : carnet de projet ou écran dédié.
        #[derive(Clone, Copy)]
        enum Tool {
            Carnet(Carnet),
            Essais,
            Versions,
            Board,
            Agenda,
            Forecast,
            Budget,
            Stock,
            Homework,
            Layout,
            Engine,
            Scene,
            Conversation,
            Team,
            Share,
        }
        let t = cx.theme().clone();
        let mut groups: Vec<(&str, Vec<(&str, Tool)>)> = Vec::new();
        // Comme `Em` de la 0.8.2 : l’atelier propre au type de projet vient en premier.
        if project.template == Template::Business {
            groups.push(("Atelier", vec![("Gérer les stocks", Tool::Stock)]));
        }
        if project.template == Template::Study {
            groups.push(("Atelier", vec![("Suivre les devoirs", Tool::Homework)]));
        }
        if project.template == Template::Art {
            groups.push(("Atelier", vec![("Mise en page", Tool::Layout)]));
        }
        if project.template == Template::Game {
            groups.push(("Atelier", vec![("Unity et Unreal", Tool::Engine), ("Ouvrir la scène 3D", Tool::Scene)]));
        }
        if project.template == Template::Roblox {
            groups.push(("Atelier", vec![("Ouvrir la scène 3D", Tool::Scene)]));
        }
        if matches!(project.template, Template::Game | Template::Roblox) {
            groups.push((
                "Concevoir",
                vec![
                    ("Conception du jeu", Tool::Carnet(Carnet::Design)),
                    ("Récit du jeu", Tool::Carnet(Carnet::Story)),
                    ("Progression du jeu", Tool::Carnet(Carnet::Progression)),
                ],
            ));
            groups.push(("Construire", vec![("Ressources du jeu", Tool::Carnet(Carnet::Assets)), ("Interfaces du jeu", Tool::Carnet(Carnet::Screens))]));
            groups.push((
                "Tester et partager",
                vec![
                    ("Essais du jeu", Tool::Essais),
                    ("Guide du jeu", Tool::Carnet(Carnet::Guide)),
                    ("Versions du projet", Tool::Versions),
                    ("Sortie du jeu", Tool::Carnet(Carnet::Release)),
                ],
            ));
        }
        // Comme `Tm` de la 0.8.2 : les outils d’organisation valent pour tous les projets.
        groups.push((
            "Organiser",
            vec![
                ("Tableau des tâches", Tool::Board),
                ("Voir dans l’agenda", Tool::Agenda),
                ("Prévoir le projet", Tool::Forecast),
                ("Ouvrir le budget", Tool::Budget),
            ],
        ));
        groups.push(("Collaborer", vec![("Conversation du projet", Tool::Conversation), ("Travail d’équipe", Tool::Team), ("Inviter dans ce projet", Tool::Share)]));
        let mut out = section("autres-outils", cx).child(card_title(Icon::Panels, "Autres outils du projet", cx));
        let mut n = 0usize;
        for (group, tools) in groups {
            let mut line = div().flex().flex_wrap().gap(space::S2);
            for (label, tool) in tools {
                let fiche = project.path.clone();
                line = line.child(button(("outil-projet", n), label, ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, w, cx| match tool {
                    Tool::Carnet(c) => this.open_carnet(&fiche, c, w, cx),
                    Tool::Versions => this.open_versions(&fiche, w, cx),
                    Tool::Essais => this.open_essais(&fiche, w, cx),
                    Tool::Board => this.open_task_board(&fiche, w, cx),
                    Tool::Agenda => this.open_project_agenda(&fiche, w, cx),
                    Tool::Forecast => this.open_forecast(&fiche, w, cx),
                    Tool::Budget => this.open_budget(&fiche, w, cx),
                    Tool::Stock => this.open_stocks(&fiche, w, cx),
                    Tool::Homework => this.open_homework(&fiche, w, cx),
                    Tool::Layout => this.open_layout(&fiche, w, cx),
                    Tool::Engine => this.open_engine(&fiche, w, cx),
                    Tool::Scene => this.open_scene(&fiche, w, cx),
                    Tool::Conversation => this.open_project_conversation(&fiche, cx),
                    Tool::Team => this.open_team(&fiche, w, cx),
                    Tool::Share => this.open_share(&fiche, w, cx),
                })));
                n += 1;
            }
            out =
                out.child(div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).text_color(t.text_muted).child(group.to_owned())).child(line));
        }
        Some(out)
    }

    fn tasks_section(&self, project: &Project, o: &Overview, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = cx.theme().clone();
        let fiche = project.path.clone();
        let ratio = if o.total() == 0 { 0. } else { o.done.len() as f32 / o.total() as f32 };
        let mut toolbar =
            div().flex().flex_wrap().gap(space::S2).child(button("ajouter-tache", "Ajouter une tâche", ButtonKind::Secondary, cx).on_click(cx.listener({
                let fiche = fiche.clone();
                move |this, _, w, cx| this.open_form(Kind::AddTask { path: fiche.clone() }, w, cx)
            })));
        toolbar = toolbar
            .child(button("decouper-consigne", "Découper une consigne", ButtonKind::Ghost, cx).on_click(cx.listener({
                let fiche = fiche.clone();
                move |this, _, w, cx| this.open_form(Kind::Steps { path: fiche.clone() }, w, cx)
            })))
            .when(o.open.len() > 1, |d| {
                d.child(
                    button("une-a-la-fois", if self.projets.one_at_a_time { "Voir toutes les tâches" } else { "Une tâche à la fois" }, ButtonKind::Ghost, cx)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.projets.one_at_a_time = !this.projets.one_at_a_time;
                            this.projets.focus = 0;
                            cx.notify();
                        })),
                )
            });

        let brief = self.brief_projects();
        toolbar = toolbar.child(
            button("presentation-projet", if brief { "Présentation détaillée" } else { "Présentation courte" }, ButtonKind::Ghost, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.set_preference("detail", serde_json::json!(if brief { "full" } else { "brief" }), cx))),
        );

        let mut list = div().flex().flex_col();
        if o.open.is_empty() {
            list = list.child(div().px(space::S3).py(space::S2).text_size(px(14.)).text_color(t.text_secondary).child(if o.done.is_empty() {
                "Ajoute la première action à faire"
            } else {
                "Toutes les tâches sont terminées"
            }));
        } else if self.projets.one_at_a_time && o.open.len() > 1 {
            let i = self.projets.focus.min(o.open.len() - 1);
            let n = o.open.len();
            list = list.child(self.task_row(("tache-ouverte", i), &o.open[i], project, cx)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .pt(space::S2)
                    .child(button("tache-precedente", "Tâche précédente", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| {
                        this.projets.focus = (i + n - 1) % n;
                        cx.notify();
                    })))
                    .child(meta(format!("{} sur {n} à faire", i + 1), cx))
                    .child(button("tache-suivante", "Tâche suivante", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| {
                        this.projets.focus = (i + 1) % n;
                        cx.notify();
                    }))),
            );
        } else {
            for (i, task) in o.open.iter().enumerate() {
                list = list.child(self.task_row(("tache-ouverte", i), task, project, cx));
            }
        }
        let done = (!o.done.is_empty() && !brief && !self.projets.one_at_a_time).then(|| {
            let mut block = div().flex().flex_col().child(
                div().flex().child(
                    button("voir-terminees", format!("Terminées ({})", o.done.len()), ButtonKind::Ghost, cx)
                        .debug_selector(|| "voir-terminees".into())
                        .child(icon(if self.projets.show_done { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.projets.show_done = !this.projets.show_done;
                            cx.notify();
                        })),
                ),
            );
            if self.projets.show_done {
                for (i, task) in o.done.iter().enumerate() {
                    block = block.child(self.task_row(("tache-terminee", i), task, project, cx));
                }
            }
            block
        });
        section("taches", cx)
            .child(div().flex().items_center().justify_between().child(card_title(Icon::ListChecks, "Tâches", cx)).child(meta(o.progress(), cx)))
            .child(div().h(px(4.)).rounded(px(2.)).bg(t.raised).child(div().h_full().w(relative(ratio)).rounded(px(2.)).bg(t.accent)))
            .child(toolbar)
            .child(list)
            .children(done)
    }

    /// « Présentation courte » : la fiche et les tâches ouvertes seulement.
    fn brief_projects(&self) -> bool {
        self.prefs.values["detail"] == serde_json::json!("brief")
    }

    fn notes_section(&self, project: &Project, o: &Overview, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let notes = self.vault.notes();
        let fiche = project.path.clone();
        let folder = project.folder.clone();
        let mut rows = div().flex().flex_col().child(
            list_row("note-fiche", Icon::File, "Fiche du projet", "Objectif et tâches", false, cx)
                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&fiche, w, cx))),
        );
        let shown = if self.brief_projects() { &[][..] } else { &o.notes[..] };
        for (i, path) in shown.iter().enumerate() {
            let Some(n) = notes.iter().find(|n| &n.path == path) else { continue };
            let path = path.clone();
            rows = rows.child(
                list_row(("note-projet", i), Icon::NotebookPen, n.title.clone(), day_label_fr(n.modified), false, cx)
                    .debug_selector(move || format!("note-projet-{i}"))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
            );
        }
        section("notes-projet", cx).child(card_title(Icon::NotebookPen, "Notes du projet", cx)).child(rows).child(
            div().flex().child(
                button("ajouter-note-projet", "Ajouter une note", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(move |this, _, w, cx| this.new_note_in(folder.clone(), w, cx))),
            ),
        )
    }
}

fn section(id: &'static str, cx: &Context<Shell>) -> gpui::Stateful<gpui::Div> {
    let t = cx.theme();
    div().id(id).role(Role::Group).p(space::S5).rounded(radius::CARD).bg(t.card).border_1().border_color(t.hairline).flex().flex_col().gap(space::S3)
}

#[cfg(test)]
mod tests {
    use super::due_label;

    #[test]
    fn dues_read_as_french_days() {
        assert_eq!(due_label("2026-12-20"), "Dimanche 20 décembre");
        assert_eq!(due_label("2026-02-30"), "2026-02-30");
    }
}
