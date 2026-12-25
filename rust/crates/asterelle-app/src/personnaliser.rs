//! « Personnaliser Asterelle » (`D5` de la 0.8.2) : six onglets, valeurs
//! normalisées par `asterelle_core::preferences` et gardées sous
//! `personalisation-v1`, profils nommés, import et export JSON.

use std::path::PathBuf;

use asterelle_core::preferences::{self as prefs, NAV, VIEWS};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, icon_button, keycap, meta, segmented};
use asterelle_ui::theme::{ActiveTheme, Mark, Surface, font, radius, space};
use asterelle_ui::{Matter, Theme};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    rgb,
};
use serde_json::{Value, json};

use crate::{Notice, Shell, View, forms::Kind, reglages::MATTER_KEY};

/// Onglets de la fenêtre de personnalisation, dans l’ordre de la 0.8.2.
pub const TABS: [(&str, &str); 6] =
    [("style", "Apparence"), ("spaces", "Espaces"), ("layout", "Disposition"), ("read", "Lecture"), ("comfort", "Confort"), ("profiles", "Profils")];

/// Couleurs proposées à la place du sélecteur de couleur du système.
const SWATCHES: [&str; 7] = ["#6d4aa7", "#a4d9bc", "#acccf2", "#d5b6eb", "#f6bf8c", "#f09ab2", "#eed9ac"];

/// Phrase d’essai de l’onglet Lecture.
const SAMPLE: &str = "Les premières lucioles sortent à la tombée du jour. Le sentier longe une clairière où l’on peut s’arrêter et regarder les points lumineux.";

pub struct PrefState {
    pub values: Value,
    pub profiles: Vec<(String, Value)>,
    pub tab: &'static str,
    pub space: &'static str,
    /// Réglage « Réduire les animations » du système.
    pub system_reduced: bool,
    /// Défilement de la page des réglages.
    pub scroll: gpui::ScrollHandle,
    /// Espace dont la teinte est appliquée.
    applied: &'static str,
    /// Dernier problème signalé par un son.
    pub(crate) sounded: SharedString,
}

impl PrefState {
    pub fn new(system_reduced: bool) -> Self {
        Self { values: prefs::normalize(&json!({})), profiles: Vec::new(), tab: "style", space: "home", system_reduced, scroll: gpui::ScrollHandle::new(), applied: "home", sounded: SharedString::default() }
    }

    pub fn reduced(&self) -> bool {
        match self.values["motion"].as_str() {
            Some("reduced") => true,
            Some("system") => self.system_reduced,
            _ => false,
        }
    }
}

/// Nom d’un espace de la 0.8.2.
pub fn view_label(id: &str) -> &'static str {
    VIEWS.iter().find(|(k, _)| *k == id).map(|(_, l)| *l).unwrap_or("")
}

/// Espace de la 0.8.2 ouvert dans l’aperçu au démarrage.
pub fn start_view(id: &str) -> View {
    match id {
        "notes" => View::Notes,
        "atlas" => View::Atlas,
        "agenda" => View::Agenda,
        "journal" => View::Journal,
        _ => View::Bureau,
    }
}

fn hex(s: &str) -> Option<Hsla> {
    u32::from_str_radix(s.strip_prefix('#')?, 16).ok().filter(|_| s.len() == 7).map(|v| rgb(v).into())
}

fn mark(v: &Value, default: Mark) -> Mark {
    match v.as_str() {
        Some("circle") => Mark::Circle,
        Some("diamond") => Mark::Diamond,
        Some("square") => Mark::Square,
        Some("triangle") => Mark::Triangle,
        _ => default,
    }
}

/// Thème des préférences pour un espace : palette, couleur principale ou teinte de l’espace,
/// contraste, verre, mesures des commandes, lecture et perception simulée.
pub fn themed(matter: Matter, values: &Value, space: &str) -> Theme {
    let v = values;
    let on = |k: &str| v[k] == json!(true);
    let number = |k: &str, default: f64| v[k].as_f64().unwrap_or(default) as f32;
    let mut t = Theme::palette(v["palette"].as_str().unwrap_or("Signature"), matter);
    if let Some(c) = hex(v["tints"][space].as_str().unwrap_or("")).or_else(|| hex(v["accent"].as_str().unwrap_or(""))) {
        t.set_accent(c);
    }
    // « Transparence du verre » : 70 % garde le voile d’origine, 0 % donne une surface pleine.
    let glass = number("glass", 70.) / 70.;
    t.glass_tint.a = (1. - (1. - t.glass_tint.a) * glass).clamp(0., 1.);
    if on("contrast") || v["graphics"] == json!("economy") {
        t.glass_tint = t.card;
    }
    if on("contrast") {
        t.text_muted = t.text_secondary;
        t.text_secondary = t.text;
        t.hairline = Hsla { a: 0.28, ..t.text };
        t.hairline_strong = Hsla { a: 0.45, ..t.text };
    }
    let control = if on("touch") {
        48.
    } else if on("targets") {
        44.
    } else {
        match v["density"].as_str() {
            Some("compact") => 32.,
            Some("large") => 44.,
            _ => 36.,
        }
    };
    let large = on("touch") || on("targets");
    t.look.control = px(control);
    t.look.square = px(if large { control } else { 32. });
    t.look.row = px(if large { control } else { 36. });
    t.look.compact_dock = on("railNarrow");
    t.look.reflection = if on("contrast") { 0. } else { number("reflections", 65.) / 100. };
    t.look.lighting = number("lighting", 70.) / 100.;
    t.look.marks = [mark(&v["workMark"], Mark::Circle), mark(&v["waitMark"], Mark::Diamond), mark(&v["doneMark"], Mark::Square)];
    t.look.surface = match v["surface"].as_str() {
        Some("grid") => Surface::Grid,
        Some("dots") => Surface::Dots,
        _ => Surface::Solid,
    };
    t.look.reading.family = match v["font"].as_str() {
        Some("serif") => "Georgia",
        Some("human") => "Verdana",
        Some("mono") => font::MONO,
        _ => font::UI,
    };
    t.look.reading.leading = number("leading", 1.65);
    t.look.reading.width = number("width", 75.);
    t.look.reading.margin = number("margin", 24.);
    t.look.reading.size = 15. * v["scale"]["notes"].as_f64().unwrap_or(100.) as f32 / 100.;
    t.seen_as(v["vision"].as_str().unwrap_or("off"))
}

fn number_label(v: f64, step: f64) -> String {
    if step < 1. { format!("{}", (v * 100.).round() / 100.) } else { format!("{}", v.round() as i64) }
}

impl Shell {
    /// Lecture de `personalisation-v1` comme la 0.8.2, puis application.
    pub(crate) fn load_preferences(&mut self, cx: &mut Context<Self>) {
        let (values, profiles, chosen) = {
            let kv = self.kv.lock().unwrap();
            let values = prefs::load(kv.raw(prefs::KEY), kv.raw("appearance"), kv.raw("theme"), kv.raw("pinned-spaces"));
            let chosen = kv.raw(MATTER_KEY).and_then(Value::as_str).map(str::to_owned);
            let saved = kv.raw(prefs::KEY).is_some() || kv.raw("appearance").is_some();
            (values, prefs::profiles(kv.raw(prefs::PROFILES_KEY)), chosen.or(saved.then_some(String::new())))
        };
        self.prefs.values = values;
        self.prefs.profiles = profiles;
        // L’aperçu s’ouvre de nuit tant que rien n’a été choisi ; un choix de
        // l’aperçu (`rust:matiere`) passe avant celui de la 0.8.3.
        match chosen.as_deref() {
            Some("papier") => self.prefs.values["appearance"] = json!("day"),
            Some("nuit") => self.prefs.values["appearance"] = json!("night"),
            // Rien de choisi : l’apparence déjà en place (nuit au lancement).
            None => self.prefs.values["appearance"] = json!(if cx.theme().matter == Matter::Papier { "day" } else { "night" }),
            Some(_) => {}
        }
        self.view = start_view(self.prefs.values["start"].as_str().unwrap_or("home"));
        self.apply_preferences(cx);
    }

    pub(crate) fn matter_of_preferences(&self) -> Matter {
        if self.prefs.values["appearance"] == json!("day") { Matter::Papier } else { Matter::Nuit }
    }

    /// Espace de la 0.8.2 affiché : il porte sa teinte et ses raccourcis.
    pub fn space_key(&self) -> &'static str {
        match self.view {
            View::Notes => "notes",
            View::Atlas => "atlas",
            View::Agenda => "agenda",
            View::Journal => "journal",
            View::Projets if self.projets.open.is_some() => "project",
            View::Bureau | View::Projets | View::Espaces | View::Reglages => "home",
        }
    }

    /// Change de teinte avec l’espace ; appelé au début du dessin.
    pub(crate) fn follow_space(&mut self, cx: &mut Context<Self>) {
        let space = self.space_key();
        if space != std::mem::replace(&mut self.prefs.applied, space) {
            let theme = themed(self.matter_of_preferences(), &self.prefs.values, space);
            cx.set_global(theme);
        }
    }

    /// Raccourci propre à l’espace affiché (`v5`) ; vrai s’il a servi.
    pub(crate) fn space_shortcut(&mut self, k: &gpui::Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let m = &k.modifiers;
        if (m.control as u8) + (m.alt as u8) + (m.shift as u8) < 2 || k.key.len() != 1 {
            return false;
        }
        let mut typed = String::new();
        for (on, name) in [(m.control, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
            if on {
                typed.push_str(name);
            }
        }
        typed.push_str(&k.key.to_uppercase());
        let action = self.prefs.values["shortcuts"][self.space_key()].as_object().and_then(|m| m.iter().find(|(_, v)| v.as_str() == Some(typed.as_str())).map(|(k, _)| k.clone()));
        match action.as_deref() {
            Some("search") => self.open_palette("", window, cx),
            Some("capture") => self.open_capture(window, cx),
            Some("new") => self.open_form(Kind::NewNote, window, cx),
            Some("preferences") => {
                self.go(View::Reglages, window, cx);
                self.show_preferences_tab("style", cx);
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn quiet_now(&self) -> bool {
        prefs::quiet(&self.prefs.values, &self.clock.time)
    }

    /// Son bref pour un nouveau problème affiché, sauf pendant les horaires silencieux.
    /// Renvoie la note à jouer.
    pub(crate) fn alert_tone(&mut self) -> Option<u32> {
        let text = self.notice.as_ref().filter(|n| n.problem).map(|n| n.text.clone()).unwrap_or_default();
        let fresh = text != std::mem::replace(&mut self.prefs.sounded, text.clone()) && !text.is_empty();
        (fresh && self.prefs.values["sound"] == json!(true) && !self.quiet_now()).then(|| match self.prefs.values["soundTone"].as_str() {
            Some("clear") => 660,
            Some("low") => 330,
            _ => 440,
        })
    }

    /// Onglets du dock : ceux du menu de la 0.8.2, dans l’ordre choisi, sans les retirés.
    pub(crate) fn dock_spaces(&self) -> Vec<&'static str> {
        let list = |k: &str| self.prefs.values[k].as_array().cloned().unwrap_or_default();
        let pins = list("pins");
        list("order").iter().filter(|v| pins.contains(v)).filter_map(|v| NAV.iter().copied().find(|n| *v == **n)).collect()
    }

    /// Panneau « Coffre » des Notes, fermé seulement si l’utilisateur l’a fermé.
    pub fn library_open(&self) -> bool {
        self.prefs.values["panels"]["notes"]["library"] != json!(false)
    }

    pub fn show_library(&mut self, on: bool, cx: &mut Context<Self>) {
        self.prefs.values["panels"]["notes"]["library"] = json!(on);
        self.commit_preferences(cx);
    }

    /// Applique toutes les préférences que l’aperçu sait rendre.
    pub(crate) fn apply_preferences(&mut self, cx: &mut Context<Self>) {
        self.prefs.applied = self.space_key();
        let theme = themed(self.matter_of_preferences(), &self.prefs.values, self.prefs.applied);
        cx.set_global(theme);
        let reduced = self.prefs.reduced();
        if reduced != self.reduced_motion {
            self.reduced_motion = reduced;
            for g in std::iter::once(self.galaxy.clone()).chain(self.galaxy_large.clone()) {
                g.update(cx, |g, cx| {
                    g.reduced_motion = reduced;
                    cx.notify();
                });
            }
        }
        cx.refresh_windows();
    }

    fn save_preferences(&mut self) {
        let mut kv = self.kv.lock().unwrap();
        let v = &self.prefs.values;
        let _ = kv.write(prefs::KEY, v);
        let _ = kv.write("appearance", &v["appearance"]);
        let _ = kv.write("theme", &v["palette"]);
        let _ = kv.write(MATTER_KEY, if v["appearance"] == json!("day") { "papier" } else { "nuit" });
    }

    /// Change une préférence, la normalise, l’enregistre et l’applique.
    pub fn set_preference(&mut self, key: &str, value: Value, cx: &mut Context<Self>) {
        self.prefs.values[key] = value;
        self.commit_preferences(cx);
    }

    fn commit_preferences(&mut self, cx: &mut Context<Self>) {
        self.prefs.values = prefs::normalize(&self.prefs.values);
        self.save_preferences();
        self.apply_preferences(cx);
        cx.notify();
    }

    fn set_space_value(&mut self, group: &str, value: Value, cx: &mut Context<Self>) {
        let space = self.prefs.space;
        self.prefs.values[group][space] = value;
        self.commit_preferences(cx);
    }

    fn move_space(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        let Some(order) = self.prefs.values["order"].as_array_mut() else { return };
        let Some(i) = order.iter().position(|v| v == id) else { return };
        let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < order.len()) };
        if let Some(j) = j {
            order.swap(i, j);
            self.commit_preferences(cx);
        }
    }

    fn set_pin(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        let pins: Vec<Value> =
            NAV.iter().filter(|n| if **n == id { on } else { self.prefs.values["pins"].as_array().is_some_and(|p| p.iter().any(|v| v == *n)) }).map(|n| json!(n)).collect();
        self.set_preference("pins", Value::Array(pins), cx);
    }

    pub fn preference_title(&self, id: &str) -> String {
        match self.prefs.values["names"][id].as_str() {
            Some(n) if !n.is_empty() => n.into(),
            _ => view_label(id).into(),
        }
    }

    fn system_shortcut(&self) -> String {
        self.profile.as_ref().map(|(_, s)| s.lock().unwrap().shortcut()).unwrap_or_else(|| "CommandOrControl+Alt+N".into())
    }

    pub(crate) fn pref_text_form(&mut self, target: String, label: &'static str, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let kind = Kind::PrefText {
            target,
            label,
            value,
            values: Box::new(self.prefs.values.clone()),
            system: self.system_shortcut(),
            names: self.prefs.profiles.iter().map(|(n, _)| n.clone()).collect(),
        };
        self.open_form(kind, window, cx);
    }

    /// Texte saisi dans une feuille de personnalisation (déjà vérifié).
    pub(crate) fn submit_pref_text(&mut self, target: &str, text: String, cx: &mut Context<Self>) {
        let mut parts = target.splitn(3, ':');
        match (parts.next(), parts.next(), parts.next()) {
            (Some("profile"), ..) => {
                let name = prefs::short_name(Some(&json!(text)));
                self.prefs.profiles.retain(|(n, _)| *n != name);
                self.prefs.profiles.push((name, self.prefs.values.clone()));
                self.store_profiles();
                self.preference_notice(prefs::PROFILE_SAVED, cx);
            }
            (Some("name"), Some(space), _) => {
                self.prefs.values["names"][space] = json!(text);
                self.commit_preferences(cx);
            }
            (Some("shortcut"), Some(space), Some(id)) => {
                let shortcuts = &mut self.prefs.values["shortcuts"][space];
                match prefs::combo(&text) {
                    c if c.is_empty() => {
                        shortcuts.as_object_mut().map(|m| m.remove(id));
                        self.preference_notice("Raccourci retiré.", cx);
                    }
                    c => {
                        shortcuts[id] = json!(c);
                        self.preference_notice("Raccourci enregistré.", cx);
                    }
                }
                self.commit_preferences(cx);
            }
            (Some(which @ ("quietFrom" | "quietTo")), ..) => self.set_preference(which, json!(text), cx),
            _ => {}
        }
    }

    fn store_profiles(&mut self) {
        let map: serde_json::Map<String, Value> = self.prefs.profiles.iter().cloned().collect();
        let _ = self.kv.lock().unwrap().write(prefs::PROFILES_KEY, Value::Object(map));
    }

    pub fn use_profile(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some((_, v)) = self.prefs.profiles.iter().find(|(n, _)| n == name) else { return };
        self.prefs.values = v.clone();
        self.commit_preferences(cx);
        self.preference_notice(prefs::PROFILE_USED, cx);
    }

    fn remove_profile(&mut self, name: &str, cx: &mut Context<Self>) {
        self.prefs.profiles.retain(|(n, _)| n != name);
        self.store_profiles();
        cx.notify();
    }

    fn preference_notice(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem: false });
        cx.notify();
    }

    fn export_preferences(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(prefs::FILE_NAME));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                let _ = this.update(cx, |this, cx| this.export_preferences_to(path, cx));
            }
        })
        .detach();
    }

    pub fn export_preferences_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        match std::fs::write(&path, prefs::export(&self.prefs.values)) {
            Ok(()) => self.preference_notice(prefs::EXPORTED, cx),
            Err(e) => {
                self.notice = Some(Notice { text: format!("Export impossible : {e}").into(), problem: true });
                cx.notify();
            }
        }
    }

    fn import_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Importer les préférences".into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = answer.await
                && !paths.is_empty()
            {
                let path = paths.remove(0);
                let _ = this.update(cx, |this, cx| this.import_preferences_from(path, cx));
            }
        })
        .detach();
    }

    pub fn import_preferences_from(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let read = std::fs::metadata(&path).ok().filter(|m| m.len() <= 96_000).map(|_| std::fs::read(&path));
        let result = match read {
            None if path.exists() => Err(prefs::TOO_BIG),
            Some(Ok(bytes)) => prefs::import(&bytes),
            _ => Err(prefs::INCOMPATIBLE),
        };
        match result {
            Ok(values) => {
                self.prefs.values = values;
                self.commit_preferences(cx);
                self.preference_notice(prefs::IMPORTED, cx);
            }
            Err(e) => {
                self.notice = Some(Notice { text: e.into(), problem: true });
                cx.notify();
            }
        }
    }

    // Rendu ----------------------------------------------------------------------

    fn pref_label(&self, text: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        div().text_size(px(13.)).text_color(cx.theme().text_secondary).child(text.into())
    }

    /// Liste de choix (`S5`) : une pastille par valeur.
    fn pref_choice(&self, key: &'static str, label: &'static str, options: Vec<(&'static str, String)>, cx: &mut Context<Self>) -> AnyElement {
        let current = self.prefs.values[key].as_str().unwrap_or("").to_owned();
        let selected = options.iter().position(|(v, _)| *v == current).unwrap_or(usize::MAX);
        let items = options.into_iter().map(|(v, l)| {
            (
                SharedString::from(l),
                div().id(SharedString::from(format!("pref-{key}-{v}"))).on_click(cx.listener(move |this, _, _, cx| this.set_preference(key, json!(v), cx))),
            )
        })
        .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(self.pref_label(label, cx))
            .child(div().flex().child(segmented("pref", items, selected, cx).flex_wrap()))
            .into_any_element()
    }

    /// Curseur (`w5`) rendu en pas : moins, valeur, plus.
    #[allow(clippy::too_many_arguments)]
    fn pref_range(&self, id: &'static str, label: &'static str, value: f64, min: f64, max: f64, step: f64, suffix: &'static str, cx: &mut Context<Self>, set: fn(&mut Shell, f64, &mut Context<Shell>)) -> AnyElement {
        let t = cx.theme().clone();
        let stride = if (max - min) / step > 40. { ((max - min) / 20.).round() } else { step };
        let bump = |dir: f64| move |this: &mut Shell, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Shell>| {
            let v = ((value + dir * stride) / step).round() * step;
            set(this, v.clamp(min, max), cx)
        };
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(self.pref_label(label, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(button(SharedString::from(format!("{id}-moins")), "−", ButtonKind::Secondary, cx).on_click(cx.listener(bump(-1.))))
                    .child(
                        div()
                            .min_w(px(96.))
                            .text_center()
                            .font_family(font::MONO)
                            .text_size(px(14.))
                            .text_color(t.text)
                            .child(format!("{}{suffix}", number_label(value, step))),
                    )
                    .child(button(SharedString::from(format!("{id}-plus")), "+", ButtonKind::Secondary, cx).on_click(cx.listener(bump(1.)))),
            )
            .into_any_element()
    }

    /// Case à cocher (`C5`).
    fn pref_check(&self, key: &'static str, label: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let on = self.prefs.values[key] == json!(true);
        self.check_row(SharedString::from(format!("pref-{key}")), label.into(), on, cx, move |this, cx| this.set_preference(key, json!(!on), cx))
    }

    fn check_row(&self, id: SharedString, label: SharedString, on: bool, cx: &mut Context<Self>, toggle: impl Fn(&mut Shell, &mut Context<Shell>) + 'static) -> AnyElement {
        let t = cx.theme().clone();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(space::S2)
            .py(px(6.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx)))
            .child(asterelle_ui::components::icon(if on { Icon::SquareCheck } else { Icon::Square }, 18., if on { t.accent_ink } else { t.text_muted }))
            .child(div().text_size(px(14.)).text_color(t.text).child(label))
            .into_any_element()
    }

    /// Couleur (`E5`) : nuancier de la palette Signature et « Couleur du thème ».
    fn pref_color(&self, id: &'static str, label: &'static str, current: String, cx: &mut Context<Self>, set: fn(&mut Shell, String, &mut Context<Shell>)) -> AnyElement {
        let t = cx.theme().clone();
        let swatches = SWATCHES.iter().map(|s| {
            let chosen = current == *s;
            div()
                .id(SharedString::from(format!("{id}-{s}")))
                .size(px(28.))
                .flex_none()
                .rounded(px(14.))
                .bg(hex(s).unwrap_or(t.accent))
                .border_2()
                .border_color(if chosen { t.text } else { t.hairline })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| set(this, (*s).into(), cx)))
        })
        .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(self.pref_label(label, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .children(swatches)
                    .child(button(SharedString::from(format!("{id}-theme")), "Couleur du thème", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| set(this, String::new(), cx)))),
            )
            .into_any_element()
    }

    fn pref_grid(items: Vec<AnyElement>) -> Div {
        div().grid().grid_cols(2).gap(space::S5).children(items)
    }

    fn style_tab(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let v = &self.prefs.values;
        let (glass, refl, light) = (v["glass"].as_f64().unwrap_or(70.), v["reflections"].as_f64().unwrap_or(65.), v["lighting"].as_f64().unwrap_or(70.));
        let accent = v["accent"].as_str().unwrap_or("").to_owned();
        let own = |list: &[(&'static str, &'static str)]| list.iter().map(|(k, l)| (*k, (*l).to_string())).collect::<Vec<_>>();
        vec![
            Self::pref_grid(vec![
                self.pref_choice("appearance", "Mode clair ou nuit", vec![("day", "Atelier clair".into()), ("night", "Atelier de nuit".into())], cx),
                self.pref_choice("graphics", "Qualité graphique", own(&prefs::GRAPHICS), cx),
            ])
            .into_any_element(),
            self.pref_choice("palette", "Palette", prefs::PALETTES.iter().map(|p| (*p, (*p).to_string())).collect(), cx),
            self.pref_color("pref-accent", "Couleur principale", accent, cx, |this, c, cx| this.set_preference("accent", json!(c), cx)),
            Self::pref_grid(vec![
                self.pref_choice("surface", "Fond des espaces", own(&prefs::SURFACES), cx),
                self.pref_choice("density", "Espacement des commandes", vec![("standard", "Standard".into()), ("compact", "Compact".into()), ("large", "Aéré".into())], cx),
                self.pref_range("pref-glass", "Transparence du verre", glass, 0., 100., 5., " %", cx, |s, n, cx| s.set_preference("glass", prefs::number(n), cx)),
                self.pref_range("pref-reflets", "Reflets", refl, 0., 100., 5., " %", cx, |s, n, cx| s.set_preference("reflections", prefs::number(n), cx)),
                self.pref_range("pref-eclairage", "Éclairage ambiant", light, 0., 100., 5., " %", cx, |s, n, cx| s.set_preference("lighting", prefs::number(n), cx)),
            ])
            .into_any_element(),
            self.pref_choice("vision", "Simuler la perception des couleurs", own(&prefs::VISIONS), cx),
            div()
                .flex()
                .flex_col()
                .child(self.pref_check("railNarrow", "Dock sans libellés", cx))
                .child(self.pref_check("contrast", "Contraste renforcé", cx))
                .child(self.pref_check("targets", "Grandes zones de clic et de toucher", cx))
                .child(self.pref_check("touch", "Commandes tactiles, encore plus grandes", cx))
                .into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(div().text_size(px(14.)).text_color(cx.theme().text).child(tr("Repères d’état", cx)))
                .child(self.marks_sample(cx))
                .child(self.pref_choice("workMark", "En cours", own(&prefs::MARKS), cx))
                .child(self.pref_choice("waitMark", "En attente", own(&prefs::MARKS), cx))
                .child(self.pref_choice("doneMark", "Terminé", own(&prefs::MARKS), cx))
                .into_any_element(),
        ]
    }

    /// Les trois repères tels qu’ils apparaissent dans les listes.
    fn marks_sample(&self, cx: &mut Context<Self>) -> gpui::Div {
        use asterelle_ui::theme::State;
        let t = cx.theme().clone();
        let one = |state, color, label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(asterelle_ui::components::state_mark(state, color, cx))
                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(label))
        };
        div().flex().gap(space::S5).children([
            one(State::Work, t.accent, "En cours"),
            one(State::Wait, t.text_muted, "En attente"),
            one(State::Done, t.positive, "Terminé"),
        ])
    }

    fn spaces_tab(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.theme().clone();
        let v = &self.prefs.values;
        let space = self.prefs.space;
        let spaces = VIEWS.iter().map(|(k, l)| {
            let k: &'static str = k;
            (SharedString::from(*l), div().id(SharedString::from(format!("pref-espace-{k}"))).on_click(cx.listener(move |this, _, _, cx| {
                this.prefs.space = k;
                cx.notify();
            })))
        })
        .collect::<Vec<_>>();
        let selected = VIEWS.iter().position(|(k, _)| *k == space).unwrap_or(0);
        let scale = v["scale"][space].as_f64().unwrap_or(100.);
        let tint = v["tints"][space].as_str().unwrap_or("").to_owned();
        // Seule la lecture des notes se met à l’échelle : le réglage n’est montré que là où il agit.
        let mut sizes = vec![self.pref_color("pref-teinte", "Couleur de cet espace", tint, cx, |s, c, cx| s.set_space_value("tints", json!(c), cx))];
        if space == "notes" {
            sizes.insert(0, self.pref_range("pref-taille", "Taille du texte des notes", scale, 80., 150., 5., " %", cx, |s, n, cx| s.set_space_value("scale", prefs::number(n), cx)));
        }
        let mut out = vec![
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(self.pref_label("Espace à personnaliser", cx))
                .child(div().flex().child(segmented("pref-espace", spaces, selected, cx).flex_wrap()))
                .into_any_element(),
            Self::pref_grid(sizes).into_any_element(),
        ];
        if NAV.contains(&space) {
            let name = v["names"][space].as_str().unwrap_or("").to_owned();
            out.push(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .child(self.pref_label("Nom affiché dans le menu", cx))
                    .child(div().text_size(px(14.)).text_color(t.text).child(if name.is_empty() { view_label(space).to_string() } else { name.clone() }))
                    .child(button("pref-nom", "Renommer", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| {
                        this.pref_text_form(format!("name:{space}"), "Nom affiché dans le menu", name.clone(), w, cx)
                    })))
                    .into_any_element(),
            );
        }
        let mut keys = div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(div().text_size(px(14.)).text_color(t.text).child(tr("Raccourcis dans cet espace", cx)))
            .child(meta("Utilise deux modificateurs et une lettre, par exemple Alt+Shift+J. Vide le champ pour retirer le raccourci.", cx));
        for (id, label) in prefs::SHORTCUTS {
            let combo = v["shortcuts"][space][id].as_str().unwrap_or("").to_owned();
            keys = keys.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .child(div().w(px(220.)).text_size(px(14.)).text_color(t.text_secondary).child(label))
                    .child(div().flex().gap(px(4.)).children(combo.split('+').filter(|k| !k.is_empty()).map(|k| keycap(k.to_owned(), cx))))
                    .child(button(SharedString::from(format!("pref-raccourci-{id}")), "Modifier", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| {
                        this.pref_text_form(format!("shortcut:{space}:{id}"), label, combo.clone(), w, cx)
                    }))),
            );
        }
        out.push(keys.into_any_element());
        let mut start = vec![("home", self.preference_title("home"))];
        start.extend(NAV.iter().map(|n| (*n, self.preference_title(n))));
        out.push(self.pref_choice("start", "Espace à l’ouverture", start, cx));
        let order: Vec<String> = v["order"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        let mut list = div().flex().flex_col().gap(px(2.)).child(div().text_size(px(14.)).text_color(t.text).child(tr("Ordre et visibilité du menu", cx)));
        for (i, id) in order.iter().enumerate() {
            let Some(id): Option<&'static str> = NAV.iter().copied().find(|n| n == id) else { continue };
            let title = self.preference_title(id);
            let pinned = v["pins"].as_array().is_some_and(|p| p.iter().any(|x| x == id));
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(div().flex_1().child(self.check_row(SharedString::from(format!("pref-epingle-{id}")), title.clone().into(), pinned, cx, move |this, cx| this.set_pin(id, !pinned, cx))))
                    .when(i > 0, |d| d.child(icon_button(SharedString::from(format!("pref-monter-{id}")), Icon::ChevronUp, format!("Monter {title}"), cx).on_click(cx.listener(move |this, _, _, cx| this.move_space(id, true, cx)))))
                    .when(i + 1 < order.len(), |d| {
                        d.child(icon_button(SharedString::from(format!("pref-descendre-{id}")), Icon::ChevronDown, format!("Descendre {title}"), cx).on_click(cx.listener(move |this, _, _, cx| this.move_space(id, false, cx))))
                    }),
            );
        }
        out.push(list.into_any_element());
        out
    }

    fn layout_tab(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let v = &self.prefs.values;
        let sides = || vec![("left", "Gauche".to_string()), ("right", "Droite".to_string())];
        let (lib, ins) = (v["libraryWidth"].as_f64().unwrap_or(214.), v["inspectorWidth"].as_f64().unwrap_or(235.));
        vec![
            Self::pref_grid(vec![
                self.pref_choice("librarySide", "Côté du coffre Markdown", sides(), cx),
                self.pref_choice("inspectorSide", "Côté du panneau d’informations", sides(), cx),
                self.pref_range("pref-coffre", "Largeur du coffre", lib, 180., 342., 1., " px", cx, |s, n, cx| s.set_preference("libraryWidth", prefs::number(n), cx)),
                self.pref_range("pref-infos", "Largeur des informations", ins, 174., 320., 1., " px", cx, |s, n, cx| s.set_preference("inspectorWidth", prefs::number(n), cx)),
                self.pref_choice("detail", "Présentation des projets", vec![("full", "Détaillée".into()), ("brief", "Courte".into())], cx),
            ])
            .into_any_element(),
            meta("Asterelle retient les panneaux que tu ouvres et fermes dans chaque espace.", cx).into_any_element(),
            div()
                .flex()
                .child(button("pref-panneaux", "Rétablir l’ouverture automatique des panneaux", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| {
                    let space = this.prefs.space;
                    this.prefs.values["panels"][space] = json!({ "library": null, "inspector": null });
                    this.commit_preferences(cx);
                })))
                .into_any_element(),
        ]
    }

    fn read_tab(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.theme().clone();
        let v = &self.prefs.values;
        let (leading, width, margin) = (v["leading"].as_f64().unwrap_or(1.65), v["width"].as_f64().unwrap_or(75.), v["margin"].as_f64().unwrap_or(24.));
        let family = t.look.reading.family;
        vec![
            self.pref_choice("font", "Police de lecture", prefs::FONTS.iter().map(|(k, l)| (*k, (*l).to_string())).collect(), cx),
            Self::pref_grid(vec![
                self.pref_range("pref-interligne", "Interligne", leading, 1.25, 2.4, 0.05, "", cx, |s, n, cx| s.set_preference("leading", prefs::number((n * 100.).round() / 100.), cx)),
                self.pref_range("pref-largeur", "Largeur du texte", width, 38., 100., 1., " caractères", cx, |s, n, cx| s.set_preference("width", prefs::number(n), cx)),
                self.pref_range("pref-marge", "Marge intérieure", margin, 8., 66., 2., " px", cx, |s, n, cx| s.set_preference("margin", prefs::number(n), cx)),
                self.pref_choice("pages", "Lecture d’une note", vec![("continuous", "Défilement continu".into()), ("section", "Une section à la fois".into())], cx),
            ])
            .into_any_element(),
            div()
                .flex()
                .flex_col()
                .child(self.pref_check("guide", "Ajouter une ligne-guide mobile", cx))
                .child(self.pref_check("sections", "Afficher un aperçu de chaque section", cx))
                .child(self.pref_check("keepDraft", "Garder mes notes en brouillon jusqu’à enregistrement", cx))
                .into_any_element(),
            div()
                .id("pref-exemple")
                .p(px(margin as f32))
                .rounded(radius::CONTROL)
                .bg(t.raised)
                .child(
                    div()
                        .max_w(px((width * 8.) as f32))
                        .font_family(family)
                        .text_size(px(16.))
                        .line_height(px((16. * leading) as f32))
                        .text_color(t.text)
                        .child(SAMPLE),
                )
                .into_any_element(),
        ]
    }

    fn comfort_tab(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.theme().clone();
        let v = &self.prefs.values;
        let time = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).unwrap_or("--:--").to_owned();
        let (from, to) = (time("quietFrom"), time("quietTo"));
        let time_button = |id: &'static str, label: &'static str, key: &'static str, shown: String, cx: &mut Context<Self>| {
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(div().w(px(48.)).text_size(px(14.)).text_color(t.text_secondary).child(label))
                .child(keycap(shown.clone(), cx))
                .child(button(id, "Modifier", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| {
                    let value = this.prefs.values[key].as_str().unwrap_or("").to_owned();
                    this.pref_text_form(key.into(), label, value, w, cx)
                })))
        };
        vec![
            self.pref_choice("motion", "Animations et mouvements de caméra", vec![("system", "Suivre le système".into()), ("reduced", "Réduire".into()), ("full", "Standard".into())], cx),
            div()
                .flex()
                .flex_col()
                .child(self.pref_check("day", "Agenda simplifié", cx))
                .child(self.pref_check("feedback", "Confirmation visuelle après enregistrement", cx))
                .child(self.pref_check("sound", "Son bref pour les alertes", cx))
                .child(self.pref_check("confirmDelete", "Confirmer la suppression des rendez-vous", cx))
                .into_any_element(),
            self.pref_choice("soundTone", "Signal des alertes", prefs::TONES.iter().map(|(k, l)| (*k, (*l).to_string())).collect(), cx),
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(div().text_size(px(14.)).text_color(t.text).child(tr("Horaires silencieux chaque jour", cx)))
                .child(time_button("pref-silence-debut", "Début", "quietFrom", from, cx))
                .child(time_button("pref-silence-fin", "Fin", "quietTo", to, cx))
                .child(div().flex().child(button("pref-silence-effacer", "Effacer les horaires", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| {
                    this.prefs.values["quietFrom"] = json!("");
                    this.prefs.values["quietTo"] = json!("");
                    this.commit_preferences(cx);
                }))))
                .into_any_element(),
        ]
    }

    fn profiles_tab(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.theme().clone();
        let mut out = vec![
            div()
                .flex()
                .child(button("pref-profil-enregistrer", "Enregistrer la configuration", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| {
                    this.pref_text_form("profile".into(), "Nom de la configuration", String::new(), w, cx)
                })))
                .into_any_element(),
        ];
        for (name, _) in &self.prefs.profiles {
            let (a, b) = (name.clone(), name.clone());
            out.push(
                div()
                    .id(SharedString::from(format!("pref-profil-{name}")))
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .p(space::S3)
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .child(div().flex_1().text_size(px(14.)).text_color(t.text).child(name.clone()))
                    .child(button(SharedString::from(format!("pref-appliquer-{name}")), "Appliquer", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| this.use_profile(&a, cx))))
                    .child(button(SharedString::from(format!("pref-retirer-{name}")), "Retirer", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.remove_profile(&b, cx))))
                    .into_any_element(),
            );
        }
        out.push(
            div()
                .flex()
                .gap(space::S2)
                .child(button("pref-exporter", "Exporter les préférences", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.export_preferences(cx))))
                .child(button("pref-importer", "Importer les préférences", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.import_preferences(w, cx))))
                .into_any_element(),
        );
        out
    }

    /// Ouvre un onglet et amène la section à l’écran.
    pub fn show_preferences_tab(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        self.prefs.tab = tab;
        self.prefs.scroll.scroll_to_top_of_item(3);
        cx.notify();
    }

    /// Section « Personnaliser Asterelle » des réglages.
    pub(crate) fn render_personnaliser(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let selected = TABS.iter().position(|(k, _)| *k == self.prefs.tab).unwrap_or(0);
        let tabs = TABS.iter().map(|(k, l)| {
            let k: &'static str = k;
            (SharedString::from(*l), div().id(SharedString::from(format!("pref-onglet-{k}"))).on_click(cx.listener(move |this, _, _, cx| {
                this.prefs.tab = k;
                cx.notify();
            })))
        })
        .collect::<Vec<_>>();
        let body = match self.prefs.tab {
            "spaces" => self.spaces_tab(cx),
            "layout" => self.layout_tab(cx),
            "read" => self.read_tab(cx),
            "comfort" => self.comfort_tab(cx),
            "profiles" => self.profiles_tab(cx),
            _ => self.style_tab(cx),
        };
        div()
            .id("reglage-personnaliser")
            .w_full()
            .p(space::S6)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(card_title(Icon::SlidersHorizontal, "Personnaliser Asterelle", cx))
            .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Les changements s’appliquent au fur et à mesure", cx)))
            .child(div().flex().child(segmented("pref-onglets", tabs, selected, cx).flex_wrap()))
            .child(div().flex().flex_col().gap(space::S5).children(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_accent_keeps_readable_ink() {
        let t = themed(Matter::Nuit, &json!({ "accent": "#eed9ac", "contrast": true }), "home");
        assert!(asterelle_ui::theme::contrast(t.on_accent, t.accent) >= 7.);
        assert_eq!(t.text_secondary, Theme::for_matter(Matter::Nuit).text);
        let t = themed(Matter::Papier, &json!({ "accent": "#6d4aa7" }), "home");
        assert_eq!(t.on_accent, Hsla::from(rgb(0xffffff)));
        assert!(asterelle_ui::theme::contrast(t.accent_ink, t.page) >= 4.5);
        assert_eq!(start_view("journal"), View::Journal);
        assert_eq!(start_view("coworking"), View::Bureau);
    }

    #[test]
    fn stored_preferences_reach_the_tokens() {
        let base = themed(Matter::Nuit, &json!({}), "home");
        assert_eq!(base.look, Theme::nuit().look, "sans choix, les mesures d’origine");
        assert!((base.glass_tint.a - Theme::nuit().glass_tint.a).abs() < 1e-6);
        let v = json!({
            "palette": "Forest", "tints": { "atlas": "#acccf2" }, "density": "compact", "surface": "dots", "font": "serif", "leading": 2.0,
            "width": 60, "margin": 40, "scale": { "notes": 120 }, "glass": 0, "workMark": "triangle", "railNarrow": true, "graphics": "balanced"
        });
        let t = themed(Matter::Nuit, &v, "atlas");
        assert_eq!(t.page, Theme::palette("Forest", Matter::Nuit).page);
        assert_eq!(t.accent, Hsla::from(rgb(0xacccf2)), "teinte propre à l’Atlas");
        assert_eq!(themed(Matter::Nuit, &v, "notes").accent, Theme::palette("Forest", Matter::Nuit).accent);
        assert_eq!((t.look.control, t.look.surface, t.look.compact_dock, t.look.marks[0]), (px(32.), Surface::Dots, true, Mark::Triangle));
        assert_eq!((t.look.reading.family, t.look.reading.size, t.look.reading.measure()), ("Georgia", 18., px(648.)));
        assert_eq!(t.glass_tint.a, 1., "verre à 0 % : surface pleine");
        let t = themed(Matter::Papier, &json!({ "targets": true, "contrast": true, "vision": "mono" }), "home");
        assert_eq!((t.look.square, t.look.row), (px(44.), px(44.)));
        assert!(t.accent.s < 0.02 && t.hairline.a > 0.2);
    }
}
