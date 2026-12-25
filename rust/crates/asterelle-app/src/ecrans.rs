//! Carnet « Interfaces du jeu » de la 0.8.2 : écrans du prototype, aperçu par appareil et par
//! langue, essai des enchaînements, zones tactiles, contrôles de taille et de position,
//! traductions.

use asterelle_studios::game_screens as gsc;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, meta};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    div, px, rgb, rgba,
};
use serde_json::Value;

use crate::carnets::{sheet, small};
use crate::forms::{Choice, Kind};
use crate::{Notice, Shell};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn screens(book: &Value) -> &[Value] {
    book["screens"].as_array().map_or(&[], Vec::as_slice)
}

/// Écran ouvert (le premier si l’écran retenu n’existe plus).
fn current<'a>(book: &'a Value, id: &str) -> Option<&'a Value> {
    screens(book).iter().find(|x| s(x, "id") == id).or_else(|| screens(book).first())
}

fn pick(title: &str, options: Vec<(String, String)>, current: &str) -> Choice {
    let selected = options.iter().position(|(k, _)| k == current).unwrap_or(0);
    Choice { title: title.to_owned(), options, selected }
}

fn statics(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect()
}

impl Shell {
    fn screens_problem(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.to_owned().into(), problem: true });
        cx.notify();
    }

    /// Ouvre « Nouvel écran », « Renommer l’écran », un contrôle de l’écran ouvert ou les traductions.
    pub fn edit_screens(&mut self, what: &'static str, id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((carnet, _, _, book, _)) = self.carnet_book() else { return };
        let book = match book {
            Ok(b) => b,
            Err(e) => return self.screens_problem(e, cx),
        };
        let open = self.projets.carnet.as_ref().map(|st| st.screen.clone()).unwrap_or_default();
        let Some(screen) = current(&book, &open).cloned() else { return };
        let mut values: Vec<(SharedString, String)> = Vec::new();
        let mut choices: Vec<(&'static str, Choice)> = Vec::new();
        let mut hidden: Vec<(&'static str, String)> = Vec::new();
        let mut labels: Vec<(SharedString, String)> = Vec::new();
        let (collection, title) = match what {
            "screens" => {
                let row = id.and_then(|id| screens(&book).iter().find(|x| s(x, "id") == id));
                values.push(("title".into(), row.map(|r| s(r, "title").to_owned()).unwrap_or_default()));
                hidden.push(("_fresh", asterelle_studios::carnet::fresh_id()));
                ("screens", if row.is_some() { "Renommer l’écran" } else { "Nouvel écran" })
            }
            "controls" => {
                let row = id.and_then(|id| screen["controls"].as_array().and_then(|a| a.iter().find(|c| s(c, "id") == id)));
                let n = |k: &str, d: i64| row.map_or(d.to_string(), |r| asterelle_studios::carnet::shown(&r[k]));
                values.push(("label".into(), row.map(|r| s(r, "label").to_owned()).unwrap_or_default()));
                for (k, d) in [("x", 0), ("y", 0), ("width", 180), ("height", 48), ("size", 18)] {
                    values.push((k.into(), n(k, d)));
                }
                let mut targets = vec![(String::new(), "Aucun".to_owned())];
                targets.extend(screens(&book).iter().map(|x| (s(x, "id").to_owned(), s(x, "title").to_owned())));
                let get = |k: &str, d: &str| row.map_or(d.to_owned(), |r| s(r, k).to_owned());
                choices.push(("kind", pick(gsc::CHOICE_LABELS[0].1, statics(&gsc::KINDS), &get("kind", "button"))));
                choices.push(("anchor", pick(gsc::CHOICE_LABELS[1].1, statics(&gsc::ANCHORS), &get("anchor", "mc"))));
                choices.push(("target", pick(gsc::CHOICE_LABELS[2].1, targets, &get("target", ""))));
                hidden.push(("_screen", s(&screen, "id").to_owned()));
                ("controls", if row.is_some() { "Modifier le contrôle" } else { "Nouveau contrôle" })
            }
            _ => {
                let langs: Vec<&str> = book["translations"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                for (k, name) in gsc::LANGUAGES {
                    let options = vec![(String::new(), "Pas encore".to_owned()), ("yes".to_owned(), "À livrer".to_owned())];
                    choices.push((k, pick(&format!("Livrer en {}", name.to_lowercase()), options, if langs.contains(&k) { "yes" } else { "" })));
                }
                for sc in screens(&book) {
                    for c in sc["controls"].as_array().into_iter().flatten() {
                        for (k, name) in gsc::LANGUAGES {
                            let key: SharedString = format!("{}/{k}", s(c, "id")).into();
                            values.push((key.clone(), c["translation"][k].as_str().unwrap_or("").to_owned()));
                            labels.push((key, format!("{} · {} · {name}", s(sc, "title"), s(c, "label"))));
                        }
                    }
                }
                ("matrix", "Traductions des écrans")
            }
        };
        let kind =
            Kind::Carnet { carnet, collection, id: id.map(str::to_owned), title: title.to_owned(), values, choices, hidden, labels, book: Box::new(book) };
        self.open_form(kind, window, cx);
    }

    pub fn set_screen(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            st.screen = id.to_owned();
        }
        cx.notify();
    }

    pub fn set_screen_view(&mut self, device: Option<usize>, lang: Option<&str>, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            if let Some(d) = device {
                st.device = d.min(gsc::DEVICES.len() - 1);
            }
            if let Some(l) = lang {
                st.lang = l.to_owned();
            }
        }
        cx.notify();
    }

    pub fn toggle_screen_play(&mut self, zones: bool, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.carnet.as_mut() {
            if zones {
                st.zones = !st.zones;
            } else {
                st.trying = !st.trying;
            }
        }
        cx.notify();
    }

    /// Clic sur un contrôle de l’aperçu : pendant l’essai, ouvre l’écran visé ; sinon, le modifie.
    pub fn press_preview(&mut self, control: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, _, _, Ok(book), _)) = self.carnet_book() else { return };
        let Some(st) = self.projets.carnet.as_ref() else { return };
        let Some(c) = current(&book, &st.screen).and_then(|x| x["controls"].as_array()).and_then(|a| a.iter().find(|c| s(c, "id") == control)).cloned() else {
            return;
        };
        if st.trying {
            if !s(&c, "target").is_empty() {
                self.set_screen(s(&c, "target"), cx);
            }
        } else {
            self.edit_screens("controls", Some(control), window, cx);
        }
    }

    pub(crate) fn render_screens(
        &mut self,
        title: Div,
        book: &Value,
        project: &Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Div, Stateful<Div>, AnyElement) {
        let t = cx.theme().clone();
        let Some(st) = self.projets.carnet.as_ref() else { return (div(), div().id("ecrans"), div().into_any_element()) };
        let (device, trying, zones) = (gsc::DEVICES[st.device.min(3)], st.trying, st.zones);
        let langs: Vec<String> = book["translations"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        let lang = if st.lang == "fr" || st.lang == "pseudo" || langs.contains(&st.lang) { st.lang.clone() } else { "fr".to_owned() };
        let Some(screen) = current(book, &st.screen).cloned() else { return (div(), div().id("ecrans"), div().into_any_element()) };
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(space::S3)
            .child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project.title.clone(), cx)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(
                        button("traductions", "Traductions", ButtonKind::Secondary, cx)
                            .child(icon(Icon::Globe, 16., t.text_secondary))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.edit_screens("matrix", None, w, cx))),
                    )
                    .child(
                        button("ajouter-ecran", "Ajouter un écran", ButtonKind::Primary, cx)
                            .child(icon(Icon::Plus, 16., t.on_accent))
                            .flex_row_reverse()
                            .on_click(cx.listener(|this, _, w, cx| this.edit_screens("screens", None, w, cx))),
                    ),
            );
        let mut nav = div().id("ecrans-du-jeu").flex().flex_wrap().gap(space::S2).aria_label(tr("Écrans du jeu", cx));
        for (i, sc) in screens(book).iter().enumerate() {
            let on = s(sc, "id") == s(&screen, "id");
            let id = s(sc, "id").to_owned();
            nav = nav.child(
                button(("ecran", i), s(sc, "title").to_owned(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_screen(&id, cx))),
            );
        }
        // Réglages de l’aperçu.
        let mut sizes = div().id("taille-apercu").flex().flex_wrap().gap(space::S1).aria_label(tr("Taille de l’aperçu", cx));
        for (i, d) in gsc::DEVICES.iter().enumerate() {
            let on = d.key == device.key;
            sizes = sizes.child(
                button(("appareil", i), d.label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_screen_view(Some(i), None, cx))),
            );
        }
        let mut texts = div().id("texte-apercu").flex().flex_wrap().gap(space::S1).aria_label(tr("Texte dans l’aperçu", cx));
        let mut options: Vec<(String, String)> = vec![("fr".into(), "Français".into()), ("pseudo".into(), "Pseudo-traduction".into())];
        options.extend(langs.iter().map(|l| (l.clone(), gsc::LANGUAGES.iter().find(|(k, _)| k == l).map_or("", |(_, n)| n).to_owned())));
        for (i, (key, label)) in options.into_iter().enumerate() {
            let on = key == lang;
            texts = texts.child(
                button(("langue", i), label, if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_screen_view(None, Some(&key), cx))),
            );
        }
        let actions = div()
            .flex()
            .flex_wrap()
            .gap(space::S2)
            .child(
                button("essayer-ecrans", if trying { "Quitter l’essai" } else { "Essayer les écrans" }, ButtonKind::Primary, cx)
                    .aria_selected(trying)
                    .child(icon(Icon::Play, 16., t.on_accent))
                    .flex_row_reverse()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_screen_play(false, cx))),
            )
            .child(
                button("zones-tactiles", "Zones tactiles", if zones { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(zones)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_screen_play(true, cx))),
            );
        // Largeur disponible : à côté du panneau de détails, ou seule sous 1 100 px.
        let vw = f32::from(window.viewport_size().width);
        let stacked = vw < 1100.;
        let column = if stacked { vw - 48. - 40. } else { vw - 48. - 360. - 16. - 40. };
        let limit: f32 = if device.width > 1000. {
            820.
        } else if device.width > 500. {
            420.
        } else {
            310.
        };
        let frame_w = limit.min(column).max(160.);
        let preview = self.screen_preview(&screen, &device, &lang, frame_w, trying, zones, cx);
        let left = sheet("apercu-ecran", s(&screen, "title"), cx)
            .flex_1()
            .min_w(px(0.))
            .child(small("Taille de l’aperçu", cx))
            .child(sizes)
            .child(small("Texte dans l’aperçu", cx))
            .child(texts)
            .child(actions)
            .child(preview)
            .when(trying, |d| d.child(small("Clique un bouton de l’aperçu pour ouvrir l’écran qu’il vise.", cx)));
        let details = self.screen_details(&screen, &device, &lang, cx);
        let body = div().flex().gap(space::S4).items_start().when(stacked, |d| d.flex_col()).child(left).child(if stacked {
            details.w_full()
        } else {
            details.w(px(360.)).flex_none()
        });
        (header, nav, body.into_any_element())
    }

    #[allow(clippy::too_many_arguments)]
    fn screen_preview(&mut self, screen: &Value, device: &gsc::Device, lang: &str, frame_w: f32, trying: bool, zones: bool, cx: &mut Context<Self>) -> Div {
        let scale = frame_w / device.width as f32;
        let frame_h = device.height as f32 * scale;
        let mut frame = div()
            .id("cadre-apercu")
            .aria_label(format!("Aperçu de {}", s(screen, "title")))
            .relative()
            .w(px(frame_w))
            .h(px(frame_h))
            .rounded(px(13.))
            .overflow_hidden()
            .bg(rgb(0x2e2746));
        if zones && device.width < 800. {
            frame = frame.child(div().absolute().top_0().left_0().w_full().h(px(frame_h * 0.32)).bg(rgba(0x6645328c)).border_b_2().border_color(rgb(0xfbc498)));
        }
        for (i, c) in screen["controls"].as_array().into_iter().flatten().enumerate() {
            let r = gsc::rect(c, device);
            let size = c["size"].as_f64().unwrap_or(18.) as f32 * scale;
            let text = gsc::shown(c, lang);
            let base = div()
                .absolute()
                .left(px(r.left as f32 * scale))
                .top(px(r.top as f32 * scale))
                .w(px(r.width as f32 * scale))
                .h(px(r.height as f32 * scale))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(size.max(4.)))
                .line_height(px(size.max(4.) * 1.2))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap();
            if c["kind"] == "text" {
                frame = frame.child(base.text_color(rgb(0xf9f2ff)).child(text));
            } else {
                let id = s(c, "id").to_owned();
                let control = div()
                    .id(("controle-apercu", i))
                    .aria_label(if trying { format!("{text} (ouvre l’écran visé)") } else { format!("Modifier {text}") })
                    .absolute()
                    .left(px(r.left as f32 * scale))
                    .top(px(r.top as f32 * scale))
                    .size_full()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, w, cx| this.press_preview(&id, w, cx)));
                frame = frame.child(
                    base.rounded(px(6.))
                        .px(px(4.))
                        .bg(rgb(0xe9ddff))
                        .border_1()
                        .border_color(rgba(0xffffff99))
                        .text_color(rgb(0x312345))
                        .child(text)
                        .child(control.left_0().top_0()),
                );
            }
        }
        div().child(frame)
    }

    fn screen_details(&mut self, screen: &Value, device: &gsc::Device, lang: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let sid = s(screen, "id").to_owned();
        let mut out = sheet("details-ecran", s(screen, "title"), cx).child(small(device.label, cx)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .child(
                    button("renommer-ecran", "Renommer", ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.edit_screens("screens", Some(&sid), w, cx))),
                )
                .child(
                    button("ajouter-controle", "Ajouter un contrôle", ButtonKind::Secondary, cx)
                        .child(icon(Icon::Plus, 16., t.text_secondary))
                        .flex_row_reverse()
                        .on_click(cx.listener(|this, _, w, cx| this.edit_screens("controls", None, w, cx))),
                ),
        );
        for (i, c) in screen["controls"].as_array().into_iter().flatten().enumerate() {
            let id = s(c, "id").to_owned();
            let anchor = gsc::ANCHORS.iter().find(|(k, _)| *k == s(c, "anchor")).map_or("", |(_, l)| l);
            out = out.child(
                div()
                    .pt(space::S2)
                    .border_t_1()
                    .border_color(t.hairline)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S2)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w(px(0.))
                            .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(s(c, "label").to_owned()))
                            .child(small(format!("{anchor} · {} × {} px", c["width"], c["height"]), cx)),
                    )
                    .child(
                        button(("modifier-controle", i), "Modifier", ButtonKind::Ghost, cx)
                            .aria_label(format!("Modifier {}", s(c, "label")))
                            .on_click(cx.listener(move |this, _, w, cx| this.edit_screens("controls", Some(&id), w, cx))),
                    ),
            );
        }
        out = out.child(div().pt(space::S2).text_size(px(15.)).text_color(t.text).child(tr("À vérifier dans cet aperçu", cx)));
        let issues = gsc::issues(screen, device, lang, gsc::estimate);
        if issues.is_empty() {
            out = out.child(small("Aucun problème détecté par les contrôles de taille et de position.", cx));
        }
        for (i, (id, label, kind)) in issues.into_iter().enumerate() {
            let what = gsc::ISSUES.iter().find(|(k, _)| *k == kind).map_or("", |(_, l)| l);
            out = out.child(
                div()
                    .id(("probleme-ecran", i))
                    .aria_label(format!("Modifier {label} : {what}"))
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .px(space::S2)
                    .py(space::S1)
                    .rounded(radius::CONTROL)
                    .cursor_pointer()
                    .hover(|d| d.bg(t.raised_hover))
                    .child(icon(Icon::Alert, 16., t.negative))
                    .child(div().flex_1().min_w(px(0.)).text_size(px(14.)).text_color(t.text_secondary).child(format!("{label} · {what}")))
                    .on_click(cx.listener(move |this, _, w, cx| this.edit_screens("controls", Some(&id), w, cx))),
            );
        }
        out
    }
}
