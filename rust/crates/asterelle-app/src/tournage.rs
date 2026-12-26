//! Onglet « Tournage » du montage : liste de plans, feuilles de service, matériel, repérages photo
//! et plan lumière, gardés dans `production` de `Montage.md` au format de la 0.8.2.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use asterelle_studios::montage::{self, Book, Shot};
use asterelle_studios::montage_shoot::{self as shoot, Part, text};
use asterelle_studios::{levels, projects::Project};
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::langue::tr;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{StyledImage, 
    AnyElement, AppContext, Bounds, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    PathPromptOptions, Pixels, Point, RenderImage, Role, StatefulInteractiveElement, Styled, Subscription, Window, canvas, div, img, px, relative,
};
use serde_json::{Value, json};

use crate::Shell;
use crate::forms::{Choice, Kind, Submit, Track};
use crate::montage::section;

const LOST_SHOT: &str = "Plan retiré";

/// Élément du plan lumière déplacé à la souris : identifiant, position et départ, en pour cent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moved {
    pub id: String,
    pub at: (i64, i64),
    pub from: (i64, i64),
}

pub(crate) struct ShootState {
    /// Plan dont l’éclairage est montré.
    pub shot: Option<String>,
    pub find: Entity<TextEditor>,
    pub moved: Option<Moved>,
    stage: Rc<Cell<Bounds<Pixels>>>,
    photos: HashMap<String, (usize, Option<Arc<RenderImage>>)>,
    _changed: Subscription,
}

impl ShootState {
    pub fn new(cx: &mut Context<Shell>) -> Self {
        let find = cx.new(|cx| TextEditor::new("", cx).single_line("Nom, lieu ou mot-clé"));
        let _changed = cx.subscribe(&find, |_, _, _: &Changed, cx| cx.notify());
        Self { shot: None, find, moved: None, stage: Rc::default(), photos: HashMap::new(), _changed }
    }
}

/// Image GPUI d’une image RVBA.
pub(crate) fn frame(image: image::RgbaImage) -> Option<Arc<RenderImage>> {
    let (w, h) = image.dimensions();
    let mut data = image.into_raw();
    for c in data.as_chunks_mut::<4>().0 {
        c.swap(0, 2);
    }
    crate::dessin_toile::frame(w as usize, h as usize, data)
}

fn shot_choice(shots: &[Shot], selected: &str) -> Choice {
    let mut options: Vec<(String, String)> = shots.iter().map(|s| (s.id.clone(), s.title.clone())).collect();
    if !selected.is_empty() && !options.iter().any(|o| o.0 == selected) {
        options.push((selected.to_owned(), LOST_SHOT.to_owned()));
    }
    let at = options.iter().position(|o| o.0 == selected).unwrap_or(0);
    Choice { title: "Plan lié".into(), options, selected: at }
}

fn list_choice(title: &str, list: &[(&'static str, &'static str)], selected: &str) -> Choice {
    Choice {
        title: title.into(),
        options: list.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect(),
        selected: list.iter().position(|(k, _)| *k == selected).unwrap_or(0),
    }
}

fn op(part: Part) -> &'static str {
    match part {
        Part::Days => "tournage-days",
        Part::Gear => "tournage-gear",
        Part::Locations => "tournage-locations",
        Part::Lights => "tournage-lights",
    }
}

/// Fiche d’un élément du tournage, neuve ou existante.
fn form(part: Part, row: Option<&Value>, production: &Value, shots: &[Shot], shown: Option<&str>) -> Kind {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let old = |key: &str| row.map(|r| text(r, key).to_owned()).unwrap_or_default();
    let mut values = vec![("name", "Nom", old("name"))];
    let mut choices = vec![];
    match part {
        Part::Days => {
            let last = shoot::rows(production, Part::Days).iter().map(|r| text(r, "date")).max().map(str::to_owned);
            let date = if row.is_some() { old("date") } else { last.unwrap_or_else(|| today.clone()) };
            let time = if row.is_some() { old("time") } else { "09:00".into() };
            values.extend([
                ("date", "Jour de tournage (AAAA-MM-JJ)", date),
                ("time", "Heure du rendez-vous (HH:MM)", time),
                ("place", "Lieu et point de rendez-vous", old("place")),
                ("contact", "Contact utile", old("contact")),
                ("notes", "Consignes", old("notes")),
            ]);
        }
        Part::Gear => {
            values.extend([("owner", "Apporté par", old("owner")), ("lender", "Prêt de", old("lender")), ("returner", "Rapporté par", old("returner"))]);
            choices.push(("state", list_choice("État du matériel", &shoot::GEAR_STATES, &old("state"))));
        }
        Part::Locations => {
            values.extend([("access", "Indications d’accès", old("access")), ("notes", "Notes de repérage", old("notes"))]);
        }
        Part::Lights => {
            let at = |key: &str| row.and_then(|r| r[key].as_i64()).unwrap_or(50).to_string();
            values.extend([("x", "Position horizontale (%)", at("x")), ("y", "Position verticale (%)", at("y")), ("notes", "Annotation", old("notes"))]);
            let kind = if row.is_some() { old("type") } else { "key".into() };
            choices.push(("type", list_choice("Type d’élément", &shoot::LIGHT_TYPES, &kind)));
        }
    }
    if matches!(part, Part::Locations | Part::Lights) {
        let linked = if row.is_some() { old("shot") } else { shown.unwrap_or_default().to_owned() };
        choices.insert(0, ("shot", shot_choice(shots, &linked)));
    }
    Kind::Venture {
        op: op(part),
        tool: "",
        id: old("id"),
        title: part.title().into(),
        values: values.into_iter().map(|(k, l, v)| (k.to_owned(), l.to_owned(), v, false)).collect(),
        choices: choices.into_iter().map(|(k, c)| (k.to_owned(), c)).collect(),
        notes: vec![],
        confirm: "Enregistrer".into(),
        removable: row.is_some(),
        base: Box::new(row.cloned().unwrap_or(Value::Null)),
        today,
    }
}

/// Fiche remplie : l’élément vérifié, ou son retrait.
pub(crate) fn build(op: &str, id: &str, base: &Value, fields: &[(String, String)], remove: bool) -> Result<Submit, String> {
    let part = Part::ALL.into_iter().find(|p| self::op(*p) == op).ok_or("Rouvre cette fiche depuis le carnet de montage actif.")?;
    let old = (!id.is_empty()).then(|| id.to_owned());
    if remove {
        return Ok(Submit::Shoot { part, id: old, sheet: None });
    }
    let mut sheet = json!({ "id": old.clone().unwrap_or_else(levels::fresh_id) });
    for (k, v) in fields {
        sheet[k] = v.clone().into();
    }
    if part == Part::Locations {
        sheet["image"] = base["image"].clone();
    }
    Ok(Submit::Shoot { part, id: old, sheet: Some(Box::new(shoot::entry(part, &sheet)?)) })
}

impl Shell {
    fn production(book: &Book) -> Value {
        shoot::book(book.production.as_ref()).unwrap_or_else(|_| json!({}))
    }

    /// Plan dont l’éclairage est montré : celui choisi, sinon le premier.
    fn lit_shot(&self, book: &Book) -> Option<String> {
        let chosen = self.projets.montage.as_ref().and_then(|s| s.shoot.shot.clone());
        chosen.filter(|id| book.shots.iter().any(|s| s.id == *id)).or_else(|| book.shots.first().map(|s| s.id.clone()))
    }

    pub fn show_lighting(&mut self, shot: &str, cx: &mut Context<Self>) {
        if let Some(s) = self.projets.montage.as_mut() {
            s.shoot.shot = Some(shot.to_owned());
            s.shoot.moved = None;
        }
        cx.notify();
    }

    /// Ouvre la fiche d’un élément du tournage, neuf ou existant.
    pub fn edit_shoot_item(&mut self, part: Part, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        let production = match shoot::book(book.production.as_ref()) {
            Ok(p) => p,
            Err(e) => return self.tell(e, true, cx),
        };
        let row = id.and_then(|id| shoot::rows(&production, part).iter().find(|r| r["id"] == id));
        if matches!(part, Part::Locations | Part::Lights) && book.shots.is_empty() && row.is_none() {
            return self.tell("Ajoute un plan dans la liste avant de placer les éclairages.", true, cx);
        }
        let shown = self.lit_shot(&book);
        self.open_form(form(part, row, &production, &book.shots, shown.as_deref()), window, cx);
    }

    /// Ajoute, remplace ou retire un élément du tournage.
    pub(crate) fn save_shoot_item(&mut self, part: Part, id: Option<String>, sheet: Option<Value>, window: &mut Window, cx: &mut Context<Self>) {
        if part == Part::Lights
            && let (Some(s), Some(sheet)) = (self.projets.montage.as_mut(), sheet.as_ref())
        {
            s.shoot.shot = Some(text(sheet, "shot").to_owned());
        }
        let done = if sheet.is_none() { "Élément retiré" } else { "Carnet de montage enregistré" };
        self.commit_montage(
            move |book| {
                book.production = Some(shoot::change(book.production.as_ref(), part, id.as_deref(), sheet.as_ref())?);
                Ok(())
            },
            done,
            window,
            cx,
        );
    }

    /// Photo d’un lieu repéré, gardée dans le carnet.
    pub fn set_location_photo(&mut self, id: &str, path: &std::path::Path, window: &mut Window, cx: &mut Context<Self>) {
        let size = std::fs::metadata(path).ok().filter(|m| m.is_file()).map_or(u64::MAX, |m| m.len());
        let photo = if size > shoot::PHOTO_BYTES as u64 { Err(shoot::BAD_PHOTO) } else { std::fs::read(path).map_err(|_| shoot::BAD_PHOTO).and_then(|b| shoot::photo(&b)) };
        let photo = match photo {
            Ok(p) => p,
            Err(e) => return self.tell(e, true, cx),
        };
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        let production = Self::production(&book);
        let Some(mut row) = shoot::rows(&production, Part::Locations).iter().find(|r| r["id"] == id).cloned() else { return };
        row["image"] = photo.into();
        self.save_shoot_item(Part::Locations, Some(id.to_owned()), Some(row), window, cx);
    }

    fn pick_location_photo(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = answer.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, w, cx| this.set_location_photo(&id, &path, w, cx));
        })
        .detach();
    }

    /// Feuille de service d’une journée : nom du fichier et texte.
    pub fn call_sheet(&self, date: &str) -> Result<(String, String), String> {
        let (_, _, book) = self.montage_book().ok_or("Rouvre le carnet de montage.")?;
        let title = self.projets.montage.as_ref().and_then(|s| Project::from_path(&s.project)).map(|p| p.title).unwrap_or_default();
        Ok((format!("Feuille de service {date}.md"), shoot::call_sheet(&title, date, &Self::production(&book?))?))
    }

    fn export_call_sheet(&mut self, date: &str, cx: &mut Context<Self>) {
        match self.call_sheet(date) {
            Ok((name, sheet)) => self.save_export(name, sheet.into_bytes(), "Feuille de service exportée.", cx),
            Err(e) => self.tell(e, true, cx),
        }
    }

    /// Demande un emplacement, puis écrit le fichier hors du fil de l’interface.
    pub(crate) fn save_export(&mut self, name: String, bytes: Vec<u8>, done: &'static str, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let result = cx.background_executor().spawn(async move { std::fs::write(&path, bytes) }).await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.tell(done, false, cx),
                Err(e) => this.tell(format!("Le fichier n’a pas pu être écrit : {e}"), true, cx),
            });
        })
        .detach();
    }

    /// Position dans le plateau, en pour cent, bornée comme dans la 0.8.2.
    fn stage_spot(&self, at: Point<Pixels>) -> Option<(i64, i64)> {
        let b = self.projets.montage.as_ref()?.shoot.stage.get();
        let percent = |offset: Pixels, length: Pixels| ((f32::from(offset) / f32::from(length).max(1.) * 100.).round() as i64).clamp(5, 95);
        Some((percent(at.x - b.origin.x, b.size.width), percent(at.y - b.origin.y, b.size.height)))
    }

    /// Prend un élément du plan lumière.
    pub fn light_down(&mut self, id: &str, at: (i64, i64), cx: &mut Context<Self>) {
        if let Some(s) = self.projets.montage.as_mut() {
            s.shoot.moved = Some(Moved { id: id.to_owned(), at, from: at });
        }
        cx.notify();
    }

    pub fn light_to(&mut self, at: (i64, i64), cx: &mut Context<Self>) {
        if let Some(m) = self.projets.montage.as_mut().and_then(|s| s.shoot.moved.as_mut())
            && m.at != at
        {
            m.at = at;
            cx.notify();
        }
    }

    /// Relâche l’élément : sa nouvelle place est écrite, un simple clic ouvre sa fiche.
    pub fn light_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.projets.montage.as_mut().and_then(|s| s.shoot.moved.take()) else { return };
        if m.at == m.from {
            return self.edit_shoot_item(Part::Lights, Some(&m.id), window, cx);
        }
        let Some((_, _, Ok(book))) = self.montage_book() else { return };
        let production = Self::production(&book);
        let Some(mut row) = shoot::rows(&production, Part::Lights).iter().find(|r| r["id"] == m.id).cloned() else { return };
        row["x"] = m.at.0.into();
        row["y"] = m.at.1.into();
        self.save_shoot_item(Part::Lights, Some(m.id), Some(row), window, cx);
    }

    fn location_photo(&mut self, row: &Value) -> Option<Arc<RenderImage>> {
        let (id, data) = (text(row, "id"), text(row, "image"));
        if data.is_empty() {
            return None;
        }
        let photos = &mut self.projets.montage.as_mut()?.shoot.photos;
        match photos.get(id) {
            Some((n, image)) if *n == data.len() => image.clone(),
            _ => {
                let image = shoot::picture(data, 640).and_then(frame);
                photos.insert(id.to_owned(), (data.len(), image.clone()));
                image
            }
        }
    }

    pub(crate) fn render_shoot(&mut self, book: &Book, wide: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let production = match shoot::book(book.production.as_ref()) {
            Ok(p) => p,
            Err(e) => return vec![self.shots_card(book, cx).into_any_element(), self.quiet(e, cx).into_any_element()],
        };
        let shots = self.shots_card(book, cx);
        let days = self.days_card(&production, cx);
        let gear = self.gear_card(&production, cx);
        let top = if wide {
            div()
                .flex()
                .items_start()
                .gap(space::S4)
                .child(div().flex_1().min_w(px(0.)).child(shots))
                .child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S4).child(days).child(gear))
        } else {
            div().flex().flex_col().gap(space::S4).child(shots).child(days).child(gear)
        };
        vec![top.into_any_element(), self.lighting_card(book, &production, wide, cx).into_any_element(), self.locations_card(book, &production, wide, cx).into_any_element()]
    }

    /// Plans trouvés par la recherche : nom, lieu et mots-clés, sans tenir compte des accents.
    pub fn found_shots<'a>(&self, book: &'a Book, cx: &gpui::App) -> Vec<&'a Shot> {
        let typed = self.projets.montage.as_ref().map(|s| s.shoot.find.read(cx).text().to_owned()).unwrap_or_default();
        let words: Vec<String> = typed.split_whitespace().map(asterelle_search::fold).collect();
        book.shots.iter().filter(|s| {
            let hay = asterelle_search::fold(&format!("{} {} {}", s.title, s.place, s.keywords));
            words.iter().all(|w| hay.contains(w.as_str()))
        }).collect()
    }

    fn shots_card(&mut self, book: &Book, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let add = button("ajouter-plan", "Ajouter un plan", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.edit_montage_item(Track::Shots, None, w, cx)));
        let mut card = section("liste-plans", "Liste de plans", Some(add.into_any_element()), cx);
        if book.shots.is_empty() {
            return card.child(self.quiet(tr("Note les plans à tourner et la durée prévue de chacun", cx), cx));
        }
        let total: i64 = book.shots.iter().map(|s| s.length).sum();
        card = card.child(
            div()
                .flex()
                .gap(space::S2)
                .text_size(px(14.))
                .text_color(t.text_secondary)
                .child(tr("Durée cible totale", cx))
                .child(div().font_family(font::MONO).text_color(t.text).child(montage::clock(total))),
        );
        if book.shots.len() > 5 {
            let find = self.projets.montage.as_ref().map(|s| s.shoot.find.clone());
            card = card.children(find.map(|f| field("Chercher un plan", f, cx)));
        }
        let found = self.found_shots(book, cx);
        if found.is_empty() {
            return card.child(self.quiet(tr("Aucun plan trouvé", cx), cx));
        }
        let mut places: Vec<(String, Vec<&Shot>)> = Vec::new();
        for s in found {
            let place = if s.place.is_empty() { "Lieu à préciser".to_owned() } else { s.place.clone() };
            match places.iter_mut().find(|p| p.0 == place) {
                Some(p) => p.1.push(s),
                None => places.push((place, vec![s])),
            }
        }
        let mut n = 0usize;
        for (place, list) in places {
            let mut group = div().flex().flex_col().gap(space::S2).child(div().pt(space::S1).text_size(px(13.)).text_color(t.text_muted).child(place));
            for s in list {
                let id = s.id.clone();
                let detail = [montage::clock(s.length), s.keywords.clone()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  ");
                let edit = button(("modifier-plan", n), "Modifier", ButtonKind::Ghost, cx)
                    .aria_label(format!("Modifier {}", s.title))
                    .on_click(cx.listener(move |this, _, w, cx| this.edit_montage_item(Track::Shots, Some(&id), w, cx)));
                group = group.child(self.tool_row(("plan", n), s.title.clone(), detail, vec![edit], cx));
                n += 1;
            }
            card = card.child(group);
        }
        card
    }

    fn part_row(&self, part: Part, n: usize, row: &Value, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let id = text(row, "id").to_owned();
        let name = text(row, "name").to_owned();
        let edit = button((op(part), n), "Modifier", ButtonKind::Ghost, cx)
            .aria_label(format!("Modifier {name}"))
            .on_click(cx.listener(move |this, _, w, cx| this.edit_shoot_item(part, Some(&id), w, cx)));
        self.tool_row((part.key(), n), name, shoot::summary(part, row), vec![edit], cx)
    }

    fn days_card(&mut self, production: &Value, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let add = button("ajouter-rendez-vous", "Ajouter un rendez-vous", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.edit_shoot_item(Part::Days, None, w, cx)));
        let mut card = section("feuilles-service", "Feuilles de service", Some(add.into_any_element()), cx);
        let days = shoot::days(production);
        if days.is_empty() {
            return card.child(self.quiet(tr("Ajoute les horaires et les contacts utiles", cx), cx));
        }
        let mut n = 0usize;
        for (i, (date, rows)) in days.into_iter().enumerate() {
            let label = crate::projets::due_label(&date);
            let export = button(("feuille", i), "Exporter la feuille", ButtonKind::Ghost, cx)
                .aria_label(format!("Exporter la feuille de service du {label}"))
                .on_click(cx.listener(move |this, _, _, cx| this.export_call_sheet(&date, cx)));
            card = card.child(
                div().flex().items_center().justify_between().child(div().text_size(px(14.)).text_color(t.text).child(label)).child(export),
            );
            for row in rows {
                card = card.child(self.part_row(Part::Days, n, row, cx));
                n += 1;
            }
        }
        card
    }

    fn gear_card(&mut self, production: &Value, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let add = button("ajouter-materiel", "Ajouter du matériel", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.edit_shoot_item(Part::Gear, None, w, cx)));
        let mut card = section("materiel", "Matériel", Some(add.into_any_element()), cx);
        let rows = shoot::rows(production, Part::Gear);
        if rows.is_empty() {
            return card.child(self.quiet(tr("Prépare les prêts et indique qui rapporte le matériel", cx), cx));
        }
        for (i, row) in rows.iter().enumerate() {
            card = card.child(self.part_row(Part::Gear, i, row, cx));
        }
        card
    }

    fn lighting_card(&mut self, book: &Book, production: &Value, wide: bool, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let Some(chosen) = self.lit_shot(book) else {
            return section("plan-lumiere", "Plan lumière", None, cx).child(self.quiet(tr("Ajoute un plan dans la liste avant de placer les éclairages", cx), cx));
        };
        let add = button("placer-lumiere", "Placer un élément", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.edit_shoot_item(Part::Lights, None, w, cx)));
        let mut card = section("plan-lumiere", "Plan lumière", Some(add.into_any_element()), cx);
        let mut picker = div().flex().flex_wrap().gap(space::S1);
        for (i, s) in book.shots.iter().enumerate() {
            let on = s.id == chosen;
            let id = s.id.clone();
            picker = picker.child(
                button(("lumiere-plan", i), s.title.clone(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.show_lighting(&id, cx))),
            );
        }
        card = card.child(picker);
        let lights: Vec<&Value> = shoot::rows(production, Part::Lights).iter().filter(|r| text(r, "shot") == chosen).collect();
        let (moved, cell) = self.projets.montage.as_ref().map(|s| (s.shoot.moved.clone(), s.shoot.stage.clone())).unwrap_or_default();
        let marks: Vec<_> = lights
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let id = text(r, "id").to_owned();
                let kept = (r["x"].as_i64().unwrap_or(50), r["y"].as_i64().unwrap_or(50));
                let held = moved.as_ref().filter(|m| m.id == id);
                let at = held.map_or(kept, |m| m.at);
                let kind = text(r, "type");
                let (fill, ink) = match kind {
                    "key" => (t.accent, t.on_accent),
                    "camera" => (t.text, t.card),
                    _ => (t.raised_hover, t.text),
                };
                let key = id.clone();
                div()
                    .id(("lumiere", i))
                    .role(Role::Button)
                    .aria_label(format!("{}, {}", text(r, "name"), shoot::label(&shoot::LIGHT_TYPES, kind)))
                    .tab_index(0)
                    .absolute()
                    .left(relative(at.0 as f32 / 100.))
                    .top(relative(at.1 as f32 / 100.))
                    .ml(px(-14.))
                    .mt(px(-14.))
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .cursor_grab()
                    .child(
                        div()
                            .size(px(28.))
                            .flex_none()
                            .rounded_full()
                            .bg(fill)
                            .border_1()
                            .border_color(if held.is_some() { t.text } else { t.hairline_strong })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(
                                match kind {
                                    "camera" => Icon::Clapperboard,
                                    "subject" => Icon::Users,
                                    "key" => Icon::Sun,
                                    "soft" => Icon::Square,
                                    _ => Icon::Lightbulb,
                                },
                                16.,
                                ink,
                            )),
                    )
                    .child(div().text_size(px(12.)).text_color(t.text).whitespace_nowrap().child(text(r, "name").to_owned()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, w, cx| {
                            w.prevent_default();
                            cx.stop_propagation();
                            this.light_down(&id, kept, cx);
                        }),
                    )
                    .on_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, w, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            this.edit_shoot_item(Part::Lights, Some(&key), w, cx);
                        }
                    }))
            })
            .collect();
        let empty = marks.is_empty();
        let stage = div()
            .id("plateau")
            .debug_selector(|| "plateau".into())
            .role(Role::Group)
            .aria_label("Disposition du plateau")
            .relative()
            .h(px(if wide { 360. } else { 300. }))
            .w_full()
            .rounded(radius::CONTROL)
            .bg(t.deep)
            .border_1()
            .border_color(t.hairline)
            .overflow_hidden()
            .child(canvas(move |b, _, _| cell.set(b), |_, _, _, _| {}).absolute().inset_0())
            // Axes discrets : le centre du plateau.
            .child(div().absolute().top_0().bottom_0().left(relative(0.5)).w(px(1.)).bg(t.hairline))
            .child(div().absolute().left_0().right_0().top(relative(0.5)).h(px(1.)).bg(t.hairline))
            .when(empty, |d| {
                d.child(div().absolute().left(space::S4).top(space::S3).text_size(px(13.)).text_color(t.text_secondary).child(tr("Place le sujet, la caméra et les sources", cx)))
            })
            .children(marks)
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left)
                    && let Some(at) = this.stage_spot(e.position)
                {
                    this.light_to(at, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, w, cx| this.light_up(w, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, w, cx| this.light_up(w, cx)));
        card = card.child(stage);
        for (i, row) in lights.into_iter().enumerate() {
            card = card.child(self.part_row(Part::Lights, i, row, cx));
        }
        card
    }

    fn locations_card(&mut self, book: &Book, production: &Value, wide: bool, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = cx.theme().clone();
        let rows = shoot::rows(production, Part::Locations);
        let add = (!book.shots.is_empty()).then(|| {
            button("ajouter-reperage", "Ajouter un repérage", ButtonKind::Secondary, cx)
                .on_click(cx.listener(|this, _, w, cx| this.edit_shoot_item(Part::Locations, None, w, cx)))
                .into_any_element()
        });
        let card = section("reperages", "Repérages photo", add, cx);
        if rows.is_empty() {
            return card.child(self.quiet(tr("Rattache une photo et les indications d’accès à un plan", cx), cx));
        }
        let mut grid = div().flex().flex_wrap().gap(space::S4);
        for (i, row) in rows.iter().enumerate() {
            let (id, name) = (text(row, "id").to_owned(), text(row, "name").to_owned());
            let shot = book.shots.iter().find(|s| s.id == text(row, "shot")).map_or(LOST_SHOT.to_owned(), |s| s.title.clone());
            let photo = self.location_photo(row);
            let has = photo.is_some();
            let picture = match photo {
                Some(p) => img(p).size_full().object_fit(gpui::ObjectFit::Cover).into_any_element(),
                None => div().size_full().flex().items_center().justify_center().child(icon(Icon::Clapperboard, 20., t.text_muted)).into_any_element(),
            };
            let (edit, pick) = (id.clone(), id);
            let line = |s: &str| div().text_size(px(13.)).line_height(px(20.)).text_color(t.text_secondary).child(s.to_owned());
            grid = grid.child(
                div()
                    .id(("reperage", i))
                    .w(if wide { px(300.) } else { px(280.) })
                    .flex()
                    .flex_col()
                    .gap(space::S1)
                    .child(div().h(px(168.)).w_full().rounded(radius::CONTROL).overflow_hidden().bg(t.raised).child(picture))
                    .child(div().pt(space::S2).text_size(px(14.)).text_color(t.text).child(name.clone()))
                    .child(line(&shot))
                    .children([text(row, "access"), text(row, "notes")].into_iter().filter(|s| !s.is_empty()).map(line))
                    .child(
                        div()
                            .flex()
                            .ml(px(-16.))
                            .child(
                                button(("modifier-reperage", i), "Modifier", ButtonKind::Ghost, cx)
                                    .aria_label(format!("Modifier {name}"))
                                    .on_click(cx.listener(move |this, _, w, cx| this.edit_shoot_item(Part::Locations, Some(&edit), w, cx))),
                            )
                            .child(
                                button(("photo-reperage", i), if has { "Changer la photo" } else { "Choisir une photo" }, ButtonKind::Ghost, cx)
                                    .on_click(cx.listener(move |this, _, w, cx| this.pick_location_photo(pick.clone(), w, cx))),
                            ),
                    ),
            );
        }
        card.child(grid)
    }
}
