//! Carnets d’outils d’un projet (« Autres outils du projet » de la 0.8.2) : chaque carnet vit
//! dans un bloc JSON d’une note du dossier du projet. Premier carnet : « Conception du jeu ».

use asterelle_studios::carnet::{self, Field, FieldKind, Fields};
use asterelle_studios::game_assets as ga;
use asterelle_studios::game_design as gd;
use asterelle_studios::game_guide as gg;
use asterelle_studios::game_progression as gp;
use asterelle_studios::game_release as gr;
use asterelle_studios::game_screens as gsc;
use asterelle_studios::game_story as gs;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
};
use serde_json::Value;

use crate::actions::{AfterOp, Op};
use crate::forms::{Choice, Kind};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

/// Carnet d’un projet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carnet {
    Design,
    Progression,
    Story,
    Assets,
    Screens,
    Guide,
    Release,
}

impl Carnet {
    pub fn title(self) -> &'static str {
        match self {
            Carnet::Design => "Conception du jeu",
            Carnet::Progression => "Progression du jeu",
            Carnet::Story => "Récit du jeu",
            Carnet::Assets => "Ressources du jeu",
            Carnet::Screens => "Interfaces du jeu",
            Carnet::Guide => "Guide du jeu",
            Carnet::Release => "Sortie du jeu",
        }
    }

    pub fn path(self, folder: &str) -> String {
        match self {
            Carnet::Design => gd::book_path(folder),
            Carnet::Progression => gp::book_path(folder),
            Carnet::Story => gs::book_path(folder),
            Carnet::Assets => ga::book_path(folder),
            Carnet::Screens => gsc::book_path(folder),
            Carnet::Guide => gg::book_path(folder),
            Carnet::Release => gr::book_path(folder),
        }
    }

    pub(crate) fn done(self) -> &'static str {
        match self {
            Carnet::Design => "Conception enregistrée",
            Carnet::Progression => "Progression enregistrée",
            Carnet::Story => "Récit enregistré",
            Carnet::Assets => "Bibliothèque enregistrée",
            Carnet::Screens => "Interfaces enregistrées",
            Carnet::Guide => "Guide enregistré dans le projet.",
            Carnet::Release => "Fiche de sortie enregistrée.",
        }
    }

    fn read(self, text: &str) -> Result<Value, &'static str> {
        match self {
            Carnet::Design => gd::read(text),
            Carnet::Progression => gp::read(text),
            Carnet::Story => gs::read(text),
            Carnet::Assets => ga::read(text),
            Carnet::Screens => gsc::read(text),
            // Le guide est une note libre : son texte est le carnet.
            Carnet::Guide => Ok(Value::String(text.to_owned())),
            Carnet::Release => gr::read(text),
        }
    }

    fn write(self, text: &str, book: &Value) -> String {
        match self {
            Carnet::Design => gd::write(text, book),
            Carnet::Progression => gp::write(text, book),
            Carnet::Story => gs::write(text, book),
            Carnet::Assets => ga::write(text, book),
            Carnet::Screens => gsc::write(text, book),
            Carnet::Guide => book.as_str().unwrap_or(text).to_owned(),
            Carnet::Release => gr::write(text, book),
        }
    }

    /// Champs d’une collection (`constraints` : ressources de l’équipe).
    pub fn fields(self, collection: &str) -> &'static [Field] {
        match (self, collection) {
            (Carnet::Design, "constraints") => &gd::CONSTRAINTS,
            (Carnet::Design, key) => gd::collection(key).map_or(&[], |c| c.fields),
            (Carnet::Progression, key) => gp::collection(key).map_or(&[], |c| c.fields),
            (Carnet::Story, key) => gs::fields(key),
            (Carnet::Assets, "convention") => &ga::CONVENTION,
            (Carnet::Assets, _) => &ga::FIELDS,
            (Carnet::Screens, "screens") => &gsc::SCREEN_FIELDS,
            (Carnet::Screens, "controls") => &gsc::CONTROL_FIELDS,
            (Carnet::Screens, _) => &[],
            (Carnet::Guide, _) => &gg::FIELDS,
            (Carnet::Release, "kit") => &gr::KIT_FIELDS,
            (Carnet::Release, "platforms") => &gr::PLATFORM_FIELDS,
            (Carnet::Release, "updates") => &gr::UPDATE_FIELDS,
            (Carnet::Release, _) => &gr::ACCESS_FIELDS,
        }
    }

    /// Vérifie une fiche sur le carnet ouvert avant de fermer le formulaire.
    pub fn check(self, book: &Value, collection: &str, fields: &Fields) -> Result<(), String> {
        self.save(book, collection, fields).map(|_| ())
    }

    /// Carnet suivant après l’enregistrement d’une fiche.
    fn save(self, book: &Value, collection: &str, fields: &Fields) -> Result<Value, String> {
        match (self, collection) {
            (Carnet::Design, "constraints") => Ok(gd::save_constraints(book, fields)),
            (Carnet::Design, key) => gd::save(book, key, fields, carnet::fresh_id),
            (Carnet::Progression, key) => gp::save(book, key, fields, carnet::fresh_id),
            (Carnet::Story, key) => {
                let mut fields = fields.clone();
                let scene = fields.remove("_scene").and_then(|v| v.as_str().map(str::to_owned));
                gs::save(book, key, &fields, scene.as_deref(), carnet::fresh_id)
            }
            (Carnet::Assets, "convention") => Ok(ga::save_convention(book, fields)),
            (Carnet::Assets, _) => ga::save(book, fields, carnet::fresh_id),
            (Carnet::Guide, _) => Ok(book.clone()),
            (Carnet::Release, "kit") => gr::save_kit(book, fields),
            (Carnet::Release, kind) => gr::save(book, kind, fields, carnet::fresh_id),
            (Carnet::Screens, key) => {
                let text = |k: &str| fields.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
                match key {
                    "screens" => {
                        let id = text("id");
                        gsc::save_screen(book, (!id.is_empty()).then_some(id.as_str()), &text("title"), || text("_fresh")).map(|(b, _)| b)
                    }
                    "controls" => {
                        let mut fields = fields.clone();
                        fields.remove("_screen");
                        gsc::save_control(book, &text("_screen"), &fields, carnet::fresh_id)
                    }
                    _ => {
                        let langs: Vec<&str> = gsc::LANGUAGES.iter().map(|(k, _)| *k).filter(|k| text(k) == "yes").collect();
                        Ok(gsc::save_matrix(book, &langs, fields))
                    }
                }
            }
        }
    }
}

/// Carnet ouvert : modèle, chemin, texte de la note, carnet lu, projet.
/// Fiche préremplie et valeurs fixes d’un formulaire de carnet.
pub type Preset = (Value, Vec<(&'static str, String)>);

pub type OpenBook = (Carnet, String, String, Result<Value, &'static str>, Project);

pub(crate) struct CarnetState {
    pub project: String,
    pub carnet: Carnet,
    pub tab: usize,
    pub busy: bool,
    /// Simulation de la progression : état du joueur (6 champs), essais, graine.
    pub sim: Vec<Entity<TextEditor>>,
    /// Zone simulée et déclencheur essayé (vides : toutes, aucun).
    pub zone: String,
    pub signal: String,
    /// Récit : rythme de lecture et partie d’essai en cours.
    pub wpm: u32,
    pub play: gs::Play,
    /// Ressources : fichiers médias trouvés dans le dossier du projet et type filtré
    /// (`sim` porte alors la recherche et la scène).
    pub files: Vec<Value>,
    pub kind: String,
    /// Interfaces : appareil d’aperçu, langue affichée, écran ouvert, essai et zones tactiles.
    pub device: usize,
    pub lang: String,
    pub screen: String,
    pub trying: bool,
    pub zones: bool,
    /// Guide : texte de la note au chargement du brouillon (`sim[0]`) et dernières rubriques
    /// et notes choisies dans « Composer le guide ».
    pub base: String,
    pub memo: Fields,
    /// Sortie : étapes Steam cochées et contrôle affiché (`audit`, `files`, `announce:<id>`).
    pub steam: Vec<String>,
    pub report: String,
    _subs: Vec<Subscription>,
}

impl CarnetState {
    /// État du joueur saisi (`max(0, Number(v) || 0)`).
    pub fn sample(&self, cx: &gpui::App) -> gp::Sample {
        let mut out = gp::SAMPLE;
        for (i, slot) in out.iter_mut().enumerate() {
            if let Some(e) = self.sim.get(i) {
                let n = e.read(cx).text().trim().parse::<f64>().unwrap_or(0.);
                *slot = if n.is_finite() { n.max(0.) } else { 0. };
            }
        }
        out
    }

    /// Nombre d’essais (1 à 999) et graine.
    pub fn draws(&self, cx: &gpui::App) -> (u32, String) {
        let attempts = self.sim.get(6).and_then(|e| e.read(cx).text().trim().parse::<f64>().ok()).filter(|n| *n != 0. && n.is_finite()).unwrap_or(1.);
        let seed = self.sim.get(7).map(|e| e.read(cx).text().to_owned()).unwrap_or_default();
        (attempts.clamp(1., 999.) as u32, if seed.is_empty() { "Jeu".to_owned() } else { seed })
    }
}

fn today_iso() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub(crate) fn sheet(id: impl Into<gpui::ElementId>, heading: &str, cx: &Context<Shell>) -> gpui::Stateful<Div> {
    let t = cx.theme();
    div()
        .id(id)
        .p(space::S5)
        .rounded(radius::CARD)
        .bg(t.card)
        .border_1()
        .border_color(t.hairline)
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(div().text_size(px(18.)).text_color(t.text).child(heading.to_owned()))
}

pub(crate) fn small(text: impl Into<String>, cx: &Context<Shell>) -> Div {
    div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(text.into())
}

impl Shell {
    pub fn open_carnet(&mut self, project: &str, carnet: Carnet, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.open = Some(project.to_owned());
        let mut sim = Vec::new();
        let mut subs = Vec::new();
        if carnet == Carnet::Progression {
            let start = gp::SAMPLE.iter().map(|n| n.to_string()).chain(["20".to_owned(), "Météore".to_owned()]);
            for (i, text) in start.enumerate() {
                let hint = if i == 7 { "Graine" } else { "0" };
                let e = cx.new(|cx| TextEditor::new(text, cx).single_line(hint));
                subs.push(cx.subscribe(&e, |_, _, _: &Changed, cx| cx.notify()));
                sim.push(e);
            }
        }
        let mut base = String::new();
        if carnet == Carnet::Guide
            && let Some(p) = Project::from_path(project)
        {
            let path = gg::book_path(&p.folder);
            base = self.vault.notes().iter().find(|n| n.path == path).map_or_else(|| gg::starter(&p.title), |n| n.text.clone());
            let e = cx.new(|cx| TextEditor::new(base.clone(), cx).placeholder("Écris le guide pour les joueurs"));
            subs.push(cx.subscribe(&e, |_, _, _: &Changed, cx| cx.notify()));
            sim.push(e);
        }
        let mut files = Vec::new();
        let mut steam = Vec::new();
        if carnet == Carnet::Release {
            let e = cx.new(|cx| TextEditor::new(String::new(), cx).placeholder("Message de l’annonce"));
            subs.push(cx.subscribe(&e, |_, _, _: &Changed, cx| cx.notify()));
            sim.push(e);
            steam = self.steam_steps(project);
            if let (Some(store), Some(p)) = (self.store.as_ref(), Project::from_path(project)) {
                files = ga::scan_builds(store.root(), &p.folder);
            }
        }
        if carnet == Carnet::Assets {
            for hint in ["Nom, créateur ou mot-clé", "Toutes les scènes"] {
                let e = cx.new(|cx| TextEditor::new(String::new(), cx).single_line(hint));
                subs.push(cx.subscribe(&e, |_, _, _: &Changed, cx| cx.notify()));
                sim.push(e);
            }
            if let (Some(store), Some(p)) = (self.store.as_ref(), Project::from_path(project)) {
                files = ga::scan(store.root(), &p.folder);
            }
        }
        self.projets.carnet = Some(CarnetState {
            project: project.to_owned(),
            carnet,
            tab: 0,
            busy: false,
            sim,
            zone: String::new(),
            signal: String::new(),
            wpm: 145,
            play: gs::Play::default(),
            files,
            kind: String::new(),
            device: 0,
            lang: "fr".into(),
            screen: "title".into(),
            trying: false,
            zones: false,
            base,
            memo: Fields::new(),
            steam,
            report: String::new(),
            _subs: subs,
        });
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_carnet(&mut self, cx: &mut Context<Self>) {
        self.projets.carnet = None;
        cx.notify();
    }

    pub fn set_carnet_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            st.tab = tab;
        }
        cx.notify();
    }

    /// Chemin, texte de la note (vide si absente), carnet lu, projet.
    pub fn carnet_book(&self) -> Option<OpenBook> {
        let st = self.projets.carnet.as_ref()?;
        let project = Project::from_path(&st.project)?;
        let path = st.carnet.path(&project.folder);
        let text = self.vault.notes().iter().find(|n| n.path == path).map(|n| n.text.clone()).unwrap_or_default();
        Some((st.carnet, path, text.clone(), st.carnet.read(&text), project))
    }

    fn carnet_problem(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.to_owned().into(), problem: true });
        cx.notify();
    }

    /// Ouvre une fiche (neuve si `id` est vide) ; `constraints` : ressources disponibles.
    pub fn edit_carnet(&mut self, collection: &'static str, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_carnet_preset(collection, id, None, window, cx);
    }

    /// Comme `edit_carnet`, avec une fiche neuve préremplie et des valeurs fixes.
    pub(crate) fn edit_carnet_preset(
        &mut self,
        collection: &'static str,
        id: Option<&str>,
        preset: Option<Preset>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((carnet, _, _, book, project)) = self.carnet_book() else { return };
        if carnet == Carnet::Story {
            return self.edit_story(collection, None, id, window, cx);
        }
        if carnet == Carnet::Screens {
            return self.edit_screens(collection, id, window, cx);
        }
        if carnet == Carnet::Guide {
            return self.compose_guide(window, cx);
        }
        let book = match book {
            Ok(b) => b,
            Err(e) => return self.carnet_problem(e, cx),
        };
        if carnet == Carnet::Design && !matches!(collection, "constraints" | "concepts") && gd::active(&book).is_none() {
            return self.carnet_problem("Choisis le concept à travailler.", cx);
        }
        let (preset, hidden) = preset.unwrap_or_default();
        let row = match (collection, id) {
            _ if !preset.is_null() => preset,
            ("constraints", _) => book["constraints"].clone(),
            ("convention", _) => book.clone(),
            ("kit", _) if carnet == Carnet::Release => {
                let mut kit = book["kit"].clone();
                if kit["title"] == "" {
                    kit["title"] = Value::String(project.title.clone());
                }
                kit
            }
            (_, Some(id)) => match book[collection].as_array().and_then(|a| a.iter().find(|r| r["id"] == id)) {
                Some(r) => r.clone(),
                None => return,
            },
            _ => Value::Null,
        };
        let fresh = row.is_null();
        let mut values = Vec::new();
        let mut choices = Vec::new();
        for field in carnet.fields(collection) {
            let current = row.get(field.key).map(carnet::shown).unwrap_or_default();
            match field.kind {
                FieldKind::Choice(list) | FieldKind::Status(list) => {
                    let options = list.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
                    let selected = list.iter().position(|(k, _)| *k == current).unwrap_or(0);
                    choices.push((field.key, Choice { title: field.label.to_owned(), options, selected }));
                }
                FieldKind::Date if fresh => values.push((field.key, today_iso())),
                _ => values.push((field.key, current)),
            }
        }
        let title = match (carnet, collection) {
            (Carnet::Design, "constraints") => "Ressources disponibles".to_owned(),
            (Carnet::Screens | Carnet::Guide, _) => String::new(),
            (Carnet::Assets, "convention") => "Convention de noms".to_owned(),
            (Carnet::Release, key) => gr::form_title(key).to_owned(),
            (Carnet::Assets, _) => if id.is_some() { "Modifier la ressource" } else { "Ajouter une ressource" }.to_owned(),
            (_, _) if !fresh => "Modifier la fiche".to_owned(),
            (Carnet::Design, key) => gd::collection(key).map_or("", |c| c.add).to_owned(),
            (Carnet::Progression, key) => gp::collection(key).map_or("", |c| c.add).to_owned(),
            (Carnet::Story, key) => gs::KINDS.iter().find(|(k, _)| *k == key).map_or("", |(_, t)| t).to_owned(),
        };
        if carnet == Carnet::Release && collection == "kit" {
            choices.extend(self.release_kit_choices(&row, &project));
        }
        let kind = Kind::Carnet {
            carnet,
            collection,
            id: id.map(str::to_owned),
            title,
            values: values.into_iter().map(|(k, v)| (k.into(), v)).collect(),
            choices,
            hidden,
            labels: Vec::new(),
            book: Box::new(book),
        };
        self.open_form(kind, window, cx);
    }

    /// Écrit le carnet suivant sans écraser une version plus récente de la note.
    pub(crate) fn persist_carnet(&mut self, next: impl FnOnce(&Value) -> Result<Value, String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.carnet.as_ref().is_none_or(|st| st.busy) {
            return self.carnet_problem("Attends l’enregistrement du carnet.", cx);
        }
        let Some((carnet, path, text, book, _)) = self.carnet_book() else { return };
        let next = match book.map_err(str::to_owned).and_then(|b| next(&b)) {
            Ok(n) => n,
            Err(e) => return self.carnet_problem(&e, cx),
        };
        let base = if text.is_empty() { format!("# {}\n", carnet.title()) } else { text };
        let expected = self.note_at(&path).map(|id| self.revs.get(id.0).cloned().unwrap_or_default());
        if let Some(st) = self.projets.carnet.as_mut() {
            st.busy = true;
        }
        let release: AfterOp = Box::new(|this: &mut Shell, _, _| {
            if let Some(st) = this.projets.carnet.as_mut() {
                st.busy = false;
            }
        });
        self.apply_op_then(Op::Write { path, text: carnet.write(&base, &next), expected }, None, carnet.done(), Some(release), window, cx);
    }

    pub(crate) fn save_carnet(&mut self, collection: &str, fields: Fields, window: &mut Window, cx: &mut Context<Self>) {
        let Some(carnet) = self.projets.carnet.as_ref().map(|st| st.carnet) else { return };
        if carnet == Carnet::Guide {
            return self.guide_composed(fields, cx);
        }
        if carnet == Carnet::Screens && collection == "screens" {
            let pick = [fields.get("id"), fields.get("_fresh")].into_iter().flatten().filter_map(Value::as_str).find(|x| !x.is_empty()).map(str::to_owned);
            if let (Some(st), Some(id)) = (self.projets.carnet.as_mut(), pick) {
                st.screen = id;
            }
        }
        let collection = collection.to_owned();
        self.persist_carnet(move |book| carnet.save(book, &collection, &fields), window, cx);
    }

    /// Rend un concept actif.
    pub fn choose_concept(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.persist_carnet(move |book| gd::choose(book, &id).ok_or_else(|| "Ce concept n’existe plus.".to_owned()), window, cx);
    }

    /// Monte ou descend une étape de la boucle ou du tutoriel.
    pub fn shift_design(&mut self, key: &'static str, id: &str, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.persist_carnet(move |book| gd::shift(book, key, &id, up).ok_or_else(|| "Cette fiche ne peut pas bouger.".to_owned()), window, cx);
    }

    pub(crate) fn render_carnet(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(tab) = self.projets.carnet.as_ref().map(|st| st.tab) else { return div().into_any_element() };
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_carnet(cx)));
        let page = div().id("carnet").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some((carnet, path, _, book, project)) = self.carnet_book() else { return page.child(div().flex().child(back)).into_any_element() };
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(carnet.title());
        let book = match book {
            Ok(b) => b,
            Err(e) => {
                return page
                    .child(div().flex().child(back))
                    .child(title)
                    .child(div().text_size(px(15.)).text_color(t.negative).child(e))
                    .child(
                        div().flex().child(
                            button("ouvrir-carnet", "Ouvrir la note", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.open_path(&path, w, cx))),
                        ),
                    )
                    .into_any_element();
            }
        };
        match carnet {
            Carnet::Release => {
                let (header, nav, content) = self.render_release(title, &book, &project, tab, cx);
                page.child(div().flex().child(back)).child(header).child(nav).child(content).into_any_element()
            }
            Carnet::Guide => {
                let (header, content) = self.render_game_guide(title, &path, &project, cx);
                page.child(div().flex().child(back)).child(header).child(content).into_any_element()
            }
            Carnet::Screens => {
                let (header, nav, content) = self.render_screens(title, &book, &project, window, cx);
                page.child(div().flex().child(back)).child(header).child(nav).child(content).into_any_element()
            }
            Carnet::Assets => {
                let (header, content) = self.render_assets(title, &book, &project, cx);
                page.child(div().flex().child(back)).child(header).child(content).into_any_element()
            }
            Carnet::Story => {
                let (header, nav, content) = self.render_story(title, &book, &project, tab, cx);
                page.child(div().flex().child(back)).child(header).child(nav).child(content).into_any_element()
            }
            Carnet::Progression => {
                let header = div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx));
                let mut nav = div().id("onglets-carnet").flex().flex_wrap().gap(space::S2).aria_label(carnet.title());
                for (i, (_, label, _)) in gp::TABS.iter().enumerate() {
                    let kind = if i == tab { ButtonKind::Secondary } else { ButtonKind::Ghost };
                    nav = nav.child(
                        button(("onglet-carnet", i), *label, kind, cx)
                            .aria_selected(i == tab)
                            .on_click(cx.listener(move |this, _, _, cx| this.set_carnet_tab(i, cx))),
                    );
                }
                let content = self.progression_tab(&book, tab.min(gp::TABS.len() - 1), cx);
                page.child(div().flex().child(back)).child(header).child(nav).child(content).into_any_element()
            }
            Carnet::Design => {
                let active = gd::active(&book).map(|c| c["title"].as_str().unwrap_or("").to_owned());
                let subtitle = match &active {
                    Some(a) => format!("{} · {a}", project.title),
                    None => project.title.clone(),
                };
                let header = div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .justify_between()
                    .gap(space::S3)
                    .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(subtitle, cx)))
                    .child(
                        button("ajouter-concept", "Ajouter un concept", ButtonKind::Primary, cx)
                            .child(icon(Icon::Plus, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.edit_carnet("concepts", None, w, cx))),
                    );
                let mut nav = div().id("onglets-carnet").flex().flex_wrap().gap(space::S2).aria_label(carnet.title());
                for (i, (_, label)) in gd::TABS.iter().enumerate() {
                    let kind = if i == tab { ButtonKind::Secondary } else { ButtonKind::Ghost };
                    nav = nav.child(
                        button(("onglet-carnet", i), *label, kind, cx)
                            .aria_selected(i == tab)
                            .on_click(cx.listener(move |this, _, _, cx| this.set_carnet_tab(i, cx))),
                    );
                }
                let content = self.design_tab(&book, gd::TABS[tab.min(gd::TABS.len() - 1)].0, cx);
                page.child(div().flex().child(back)).child(header).child(nav).child(content).into_any_element()
            }
        }
    }

    fn design_tab(&mut self, book: &Value, tab: &str, cx: &mut Context<Self>) -> AnyElement {
        let out = div().flex().flex_col().gap(space::S4);
        match tab {
            "concept" => {
                let mut current = sheet("concept-actif", "Concept actif", cx);
                current = match gd::active(book) {
                    Some(c) => current.child(self.design_row("concepts", c, 0, 1, cx)),
                    None => current.child(small("Renseigne la promesse, le public, la mécanique et les contraintes de ton premier concept.", cx)),
                };
                let t = cx.theme().clone();
                let mut ranked = sheet("concepts-classes", "Concepts et contraintes disponibles", cx).child(
                    div().flex().child(
                        button("ressources", "Régler les ressources disponibles", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Settings, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.edit_carnet("constraints", None, w, cx))),
                    ),
                );
                let ranking = gd::ranking(book);
                if ranking.is_empty() {
                    ranked = ranked.child(small("Les concepts seront classés selon les ressources manquantes et la durée.", cx));
                }
                let active = book["active"].as_str().unwrap_or("").to_owned();
                for (i, r) in ranking.iter().enumerate() {
                    let id = r.concept["id"].as_str().unwrap_or("").to_owned();
                    let name = r.concept["title"].as_str().unwrap_or("").to_owned();
                    let mut actions = div().flex().flex_wrap().items_center().gap(space::S2);
                    if id == active {
                        actions = actions.child(div().text_size(px(13.)).text_color(t.accent_ink).child(tr("Concept actif", cx)));
                    } else {
                        let pick = id.clone();
                        actions = actions.child(
                            button(("choisir-concept", i), "Choisir ce concept", ButtonKind::Secondary, cx)
                                .on_click(cx.listener(move |this, _, w, cx| this.choose_concept(&pick, w, cx))),
                        );
                    }
                    let edit = id.clone();
                    actions = actions.child(
                        button(("modifier-concept", i), format!("Modifier {name}"), ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet("concepts", Some(&edit), w, cx))),
                    );
                    ranked = ranked.child(
                        div()
                            .pt(space::S3)
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .justify_between()
                            .gap(space::S3)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(space::S1)
                                    .min_w(px(0.))
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex()
                                            .gap(space::S2)
                                            .child(div().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(format!("{}.", i + 1)))
                                            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(name)),
                                    )
                                    .child(small(gd::rank_line(r), cx)),
                            )
                            .child(actions),
                    );
                }
                out.child(current).child(ranked).child(self.design_collection(book, "promises", cx)).into_any_element()
            }
            "loop" => out.child(self.design_collection(book, "loop", cx)).child(self.design_collection(book, "motivations", cx)).into_any_element(),
            "development" => out.child(self.design_collection(book, "references", cx)).child(self.design_collection(book, "hypotheses", cx)).into_any_element(),
            _ => out
                .child(self.design_collection(book, "quotas", cx))
                .child(self.design_collection(book, "tutorial", cx))
                .child(self.design_collection(book, "decisions", cx))
                .into_any_element(),
        }
    }

    fn design_collection(&mut self, book: &Value, key: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(c) = gd::collection(key) else { return div().into_any_element() };
        let mut out = sheet(gpui::SharedString::from(format!("collection-{key}")), c.title, cx);
        if gd::active(book).is_none() {
            return out.child(small("Sélectionne un concept pour rassembler ses fiches.", cx)).into_any_element();
        }
        out = out.child(
            div().flex().child(
                button(gpui::SharedString::from(format!("ajouter-{key}")), c.add, ButtonKind::Secondary, cx)
                    .child(icon(Icon::Plus, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet(key, None, w, cx))),
            ),
        );
        let rows = gd::scoped(book, key);
        if rows.is_empty() {
            out = out.child(small("Aucune fiche pour ce concept.", cx));
        }
        for (i, r) in rows.iter().enumerate() {
            out = out.child(self.design_row(key, r, i, rows.len(), cx));
        }
        if key == "loop" && rows.len() > 1 {
            out = out.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(icon(Icon::Orbit, 16., t.text_muted))
                    .child(small(format!("Puis retour à {}", rows[0]["title"].as_str().unwrap_or("")), cx)),
            );
        }
        out.into_any_element()
    }

    fn design_row(&mut self, key: &'static str, row: &Value, at: usize, count: usize, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let heading = gd::heading(row);
        let id = row["id"].as_str().unwrap_or("").to_owned();
        let tag = format!("{key}-{id}");
        let mut details = div().flex().flex_col().gap(space::S1);
        for (n, (label, value, link)) in gd::details(key, row).into_iter().enumerate() {
            let line = div().flex().flex_wrap().gap(space::S2).child(div().w(px(220.)).flex_none().text_size(px(13.)).text_color(t.text_muted).child(label));
            details = details.child(if link {
                line.child(
                    button((gpui::SharedString::from(format!("source-{tag}")), n), "Ouvrir la source", ButtonKind::Ghost, cx)
                        .child(icon(Icon::Link, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&value))),
                )
            } else {
                line.child(div().flex_1().min_w(px(0.)).text_size(px(14.)).text_color(t.text).child(value))
            });
        }
        let mut actions = div().flex().flex_wrap().items_center().gap(space::S1);
        let edit = id.clone();
        actions = actions.child(
            button(gpui::SharedString::from(format!("modifier-{tag}")), format!("Modifier {heading}"), ButtonKind::Ghost, cx)
                .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet(key, Some(&edit), w, cx))),
        );
        if gd::ordered(key) {
            if at > 0 {
                let up = id.clone();
                actions = actions.child(
                    button(gpui::SharedString::from(format!("monter-{tag}")), "", ButtonKind::Ghost, cx)
                        .aria_label(format!("Monter {heading}"))
                        .child(icon(Icon::ChevronUp, 16., t.text_secondary))
                        .on_click(cx.listener(move |this, _, w, cx| this.shift_design(key, &up, true, w, cx))),
                );
            }
            if at + 1 < count {
                let down = id.clone();
                actions = actions.child(
                    button(gpui::SharedString::from(format!("descendre-{tag}")), "", ButtonKind::Ghost, cx)
                        .aria_label(format!("Descendre {heading}"))
                        .child(icon(Icon::ChevronDown, 16., t.text_secondary))
                        .on_click(cx.listener(move |this, _, w, cx| this.shift_design(key, &down, false, w, cx))),
                );
            }
        }
        let prefix = if gd::ordered(key) { format!("{}. ", at + 1) } else { String::new() };
        div()
            .pt(space::S3)
            .border_t_1()
            .border_color(t.hairline)
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap(space::S3)
            .child(
                div()
                    .flex_1()
                    .min_w(px(280.))
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(format!("{prefix}{heading}")))
                    .child(details)
                    .when_some(gd::overflow(row), |d, n| d.child(div().text_size(px(13.)).text_color(t.negative).child(format!("Dépassement de {n}")))),
            )
            .child(actions)
    }
}

impl Shell {
    /// Saisit des champs de la simulation (index : 0–5 état du joueur, 6 essais, 7 graine).
    pub fn set_progression_sample(&mut self, values: &[(usize, &str)], cx: &mut Context<Self>) {
        let Some(sim) = self.projets.carnet.as_ref().map(|st| st.sim.clone()) else { return };
        for (i, v) in values {
            if let Some(e) = sim.get(*i) {
                e.update(cx, |e, cx| e.set_text(*v, cx));
            }
        }
        cx.notify();
    }

    pub fn set_progression_pick(&mut self, zone: Option<&str>, signal: Option<&str>, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            if let Some(z) = zone {
                st.zone = z.to_owned();
            }
            if let Some(s) = signal {
                st.signal = s.to_owned();
            }
        }
        cx.notify();
    }

    fn progression_tab(&mut self, book: &Value, tab: usize, cx: &mut Context<Self>) -> AnyElement {
        let mut out = div().flex().flex_col().gap(space::S4);
        let (key, _, collections) = gp::TABS[tab];
        for c in collections.iter() {
            out = out.child(self.progression_list(book, c, cx));
        }
        let Some(st) = self.projets.carnet.as_ref() else { return out.into_any_element() };
        let (sample, (attempts, seed), zone, signal, sim) = (st.sample(cx), st.draws(cx), st.zone.clone(), st.signal.clone(), st.sim.clone());
        let t = cx.theme().clone();
        let input = |label: &str, editor: &Entity<TextEditor>| {
            div()
                .w(px(150.))
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(label.to_owned()))
                .child(div().px(space::S3).py(space::S2).rounded(px(8.)).bg(t.raised).border_1().border_color(t.hairline).child(editor.clone()))
        };
        let metrics = || {
            let mut line = div().flex().flex_wrap().gap(space::S3);
            for (i, (_, label)) in gp::METRICS.iter().enumerate() {
                line = line.child(input(label, &sim[i]));
            }
            line
        };
        let result = |text: String, cx: &Context<Shell>| div().text_size(px(14.)).text_color(cx.theme().text).child(text);
        let chips = |prefix: &'static str, options: Vec<(String, String)>, current: &str, is_zone: bool, cx: &mut Context<Self>| {
            let mut line = div().flex().flex_wrap().gap(space::S2);
            for (i, (value, label)) in options.into_iter().enumerate() {
                let chosen = value == current;
                line =
                    line.child(button((prefix, i), label, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx).aria_selected(chosen).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if is_zone {
                                this.set_progression_pick(Some(&value), None, cx);
                            } else {
                                this.set_progression_pick(None, Some(&value), cx);
                            }
                        }),
                    ));
            }
            line
        };
        match key {
            "resources" => {
                let zones = std::iter::once((String::new(), "Toutes les zones".to_owned()))
                    .chain(gp::distinct(book, "resources", "zone").into_iter().map(|z| (z.clone(), z)))
                    .collect();
                let picked: Vec<&Value> =
                    book["resources"].as_array().into_iter().flatten().filter(|r| zone.is_empty() || r["zone"] == zone.as_str()).collect();
                let mut panel = sheet("simulation", "Simulation des apparitions", cx)
                    .child(small("Zone à simuler", cx))
                    .child(chips("zone-simulee", zones, &zone, true, cx))
                    .child(div().flex().flex_wrap().gap(space::S3).child(input("Nombre d’essais", &sim[6])).child(input("Graine", &sim[7])));
                if picked.is_empty() {
                    panel = panel.child(small("Ajoute des ressources pour lancer la simulation.", cx));
                }
                for (item, expected, count) in gp::simulate(&picked, attempts, &seed) {
                    panel = panel.child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(space::S3)
                            .child(result(item["title"].as_str().unwrap_or("").to_owned(), cx))
                            .child(small(format!("Attendu {} · Obtenu {}", carnet::fr_number(expected), carnet::fr_number(count)), cx)),
                    );
                }
                out = out.child(panel);
            }
            "tests" => {
                let signals = std::iter::once((String::new(), "Aucun".to_owned()))
                    .chain(gp::distinct(book, "objectives", "signal").into_iter().map(|z| (z.clone(), z)))
                    .collect();
                let fired: Vec<&str> = book["objectives"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|o| o["signal"] == signal.as_str())
                    .filter_map(|o| o["title"].as_str())
                    .collect();
                let mut panel = sheet("essayer-cas", "Essayer un cas", cx)
                    .child(metrics())
                    .child(small("Déclencheur à essayer", cx))
                    .child(chips("declencheur", signals, &signal, false, cx))
                    .child(result(
                        if fired.is_empty() { "Aucun objectif déclenché.".to_owned() } else { format!("Objectifs déclenchés · {}", fired.join(", ")) },
                        cx,
                    ));
                for c in book["challenges"].as_array().into_iter().flatten() {
                    panel = panel.child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(space::S3)
                            .child(result(c["title"].as_str().unwrap_or("").to_owned(), cx))
                            .child(small(if gp::reached(c, &sample) { "Réussi" } else { "Non atteint" }, cx)),
                    );
                }
                out = out.child(panel);
            }
            "modes" => {
                let open: Vec<String> = book["unlocks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|u| gp::reached(u, &sample))
                    .map(|u| format!("{} ({})", u["title"].as_str().unwrap_or(""), u["variant"].as_str().unwrap_or("")))
                    .collect();
                let mut panel = sheet("comparer-modes", "Comparer avec les mêmes données", cx)
                    .child(metrics())
                    .child(result(if open.is_empty() { "Aucun bonus accessible.".to_owned() } else { format!("Bonus accessibles · {}", open.join(", ")) }, cx));
                for m in book["modes"].as_array().into_iter().flatten() {
                    let run = gp::run_mode(m, &sample, book);
                    let possible: Vec<&str> = run.possible.iter().filter_map(|c| c["title"].as_str()).collect();
                    panel = panel.child(
                        div()
                            .pt(space::S2)
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(result(m["title"].as_str().unwrap_or("").to_owned(), cx).font_weight(FontWeight::MEDIUM))
                            .child(small(
                                format!(
                                    "{} · {} · {} ressources · {} vie{}",
                                    m["scene"].as_str().unwrap_or(""),
                                    if run.within_time { "Dans le temps" } else { "Temps dépassé" },
                                    run.coins,
                                    run.lives,
                                    if run.lives == 1. { "" } else { "s" }
                                ),
                                cx,
                            ))
                            .child(small(format!("Défis accessibles · {}", if possible.is_empty() { "Aucun".to_owned() } else { possible.join(", ") }), cx)),
                    );
                }
                out = out.child(panel);
            }
            _ => {}
        }
        out.into_any_element()
    }

    fn progression_list(&mut self, book: &Value, key: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let Some(c) = gp::collection(key) else { return div().into_any_element() };
        let mut out = sheet(gpui::SharedString::from(format!("collection-{key}")), c.title, cx).child(
            div().flex().child(
                button(gpui::SharedString::from(format!("ajouter-{key}")), c.add, ButtonKind::Secondary, cx)
                    .child(icon(Icon::Plus, 16., t.text_secondary))
                    .flex_row_reverse()
                    .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet(key, None, w, cx))),
            ),
        );
        type Line<'a> = (&'a Value, Vec<String>, Option<(f32, bool)>);
        let lines: Vec<Line> = if key == "levels" {
            let curve = gp::curve(book);
            let top = curve.iter().map(|s| s.item["threshold"].as_f64().unwrap_or(0.)).fold(1., f64::max);
            curve
                .iter()
                .map(|s| {
                    let th = s.item["threshold"].as_f64().unwrap_or(0.);
                    let text = vec![
                        format!("{} XP cumulés · {} XP depuis le palier précédent", carnet::fr_number(th), carnet::fr_number(s.increment)),
                        format!("Récompense · {}", s.item["reward"].as_str().unwrap_or("")),
                    ];
                    (s.item, text, Some(((th / top) as f32, s.repeat)))
                })
                .collect()
        } else {
            gp::sorted(book, key).into_iter().map(|r| (r, gp::describe(key, r), None)).collect()
        };
        if lines.is_empty() {
            out = out.child(small("Aucune fiche pour le moment.", cx));
        }
        for (r, text, bar) in lines {
            let heading = gp::heading(r);
            let id = r["id"].as_str().unwrap_or("").to_owned();
            let mut body = div()
                .flex_1()
                .min_w(px(240.))
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(heading.clone()));
            if let Some((ratio, _)) = bar {
                body = body.child(
                    div()
                        .id(gpui::SharedString::from(format!("barre-{id}")))
                        .aria_label(format!("{heading} · {} XP", carnet::shown(&r["threshold"])))
                        .h(px(6.))
                        .w_full()
                        .rounded(px(3.))
                        .bg(t.raised)
                        .child(div().h_full().rounded(px(3.)).bg(t.accent).w(gpui::relative(ratio.clamp(0., 1.)))),
                );
            }
            for line in text {
                body = body.child(small(line, cx));
            }
            if bar.is_some_and(|(_, repeat)| repeat) {
                body = body.child(div().text_size(px(13.)).text_color(t.negative).child(tr("Même récompense que le palier précédent", cx)));
            }
            let edit = id.clone();
            out = out.child(
                div().pt(space::S3).border_t_1().border_color(t.hairline).flex().flex_wrap().items_start().justify_between().gap(space::S3).child(body).child(
                    button(gpui::SharedString::from(format!("modifier-{key}-{id}")), format!("Modifier {heading}"), ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.edit_carnet(key, Some(&edit), w, cx))),
                ),
            );
        }
        out.into_any_element()
    }
}
