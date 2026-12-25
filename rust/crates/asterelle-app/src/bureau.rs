//! Bureau : la scène planétaire, la salutation et trois cartes posées au-dessus du dock.
//! Tout tient dans la fenêtre de 1024×700 à 2560×1440 : rien ne défile, rien n’est coupé.

use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{card_title, chip, icon, meta};
use asterelle_ui::scene;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::{
    Context, FontStyle, FontWeight, HighlightStyle, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, StyledText, Window, div, px,
};

use crate::{DOCK_ZONE, Shell, TOP_BAR, View, probe};

/// Hauteur des cartes selon la place disponible.
pub(crate) fn card_height(viewport_h: f32) -> f32 {
    ((viewport_h - TOP_BAR - DOCK_ZONE) * 0.38).clamp(176., 248.)
}

impl Shell {
    pub(crate) fn render_bureau(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        // Le texte posé directement sur la scène nocturne garde l’encre de nuit.
        let ink = cx.theme().over_scene();
        let viewport = window.viewport_size();
        let (vw, vh) = (f32::from(viewport.width), f32::from(viewport.height));
        let card_h = card_height(vh);
        // Titre : de 40 à 60 px selon la fenêtre, toujours sur une ligne.
        let title_size = (vw / 30.).min(vh / 15.).clamp(40., 60.);
        let rows = (((card_h - 24. * 2. - 28.) / 32.).floor() as usize).clamp(2, 5);
        let compact = vh < 800.;

        let greeting = format!("{}, {}", self.clock.greeting(), self.first_name);
        let name_start = greeting.len() - self.first_name.len();
        let italic = HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() };
        let title = StyledText::new(greeting.clone()).with_highlights([(name_start..greeting.len(), italic)]);

        let ask_hover = t.raised_hover;
        let ask = div()
            .id("demande")
            .role(Role::Button)
            .aria_label(tr("Que veux-tu faire aujourd’hui ?", cx))
            .tab_index(0)
            .relative()
            .w_full()
            .h(px(52.))
            .px(space::S4)
            .flex()
            .items_center()
            .gap(space::S3)
            .rounded(px(14.))
            .border_1()
            .border_color(t.hairline_strong)
            .overflow_hidden()
            .cursor_pointer()
            .child(scene::frost_layer(&self.scene, px(14.), t.glass_tint, cx))
            .hover(move |s| s.border_color(ask_hover))
            .focus_visible(|s| s.border_color(t.accent))
            .on_click(cx.listener(|this, _, w, cx| this.open_palette("", w, cx)))
            .child(icon(Icon::Search, 18., t.text_muted))
            .child(div().flex_1().text_size(px(16.)).text_color(t.text_muted).child(tr("Que veux-tu faire aujourd’hui ?", cx)))
            .child(meta("Ctrl K", cx));

        let chips = div()
            .flex()
            .flex_wrap()
            .gap(space::S2)
            .child(chip("puce-journee", Icon::Calendar, "Ma journée", cx).on_click(cx.listener(|this, _, w, cx| this.open_note_titled("Notes du matin", w, cx))))
            .child(chip("puce-relier", Icon::Link, "Relier deux idées", cx).on_click(cx.listener(|this, _, w, cx| this.go(View::Atlas, w, cx))))
            .child(chip("puce-duo", Icon::Compare, "Mode Duo", cx).on_click(cx.listener(|this, _, _, cx| this.open_duo(None, cx))));

        let hero_content = div()
            .relative()
            .w(px(560.).min(viewport.width * 0.55))
            .flex()
            .flex_col()
            .child(probe(&self.probe, |p, b| p.hero_content = b))
            .child(div().text_size(px(14.)).text_color(ink.text_secondary).child(self.clock.day.clone()))
            .child(
                div()
                    .mt(space::S2)
                    .font_family(font::DISPLAY)
                    .text_size(px(title_size))
                    .line_height(px(title_size * 1.12))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(ink.text)
                    .whitespace_nowrap()
                    .child(title),
            )
            .child(div().mt(if compact { space::S5 } else { space::S8 }).child(ask))
            .child(div().mt(space::S3).child(chips));

        let hero = div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .justify_center()
            .child(probe(&self.probe, |p, b| p.hero = b))
            .child(hero_content);

        // Cartes en verre au-dessus des montagnes.
        let card = |id: &'static str| {
            div()
                .id(id)
                .relative()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .p(space::S6)
                .flex()
                .flex_col()
                .gap(space::S3)
                .rounded(radius::CARD)
                .border_1()
                .border_color(t.hairline_strong)
                .overflow_hidden()
                .child(scene::frost_layer(&self.scene, radius::CARD, t.glass_tint, cx))
        };

        let recent: Vec<_> = self.vault.recent().into_iter().take(rows).collect();
        let resume = card("carte-reprendre").child(card_title(Icon::Clock, "À reprendre", cx)).child(
            div().flex().flex_col().children(recent.into_iter().map(|id| {
                let n = self.vault.note(id);
                let hover = t.raised.opacity(0.6);
                div()
                    .id(("reprendre", id.0))
                    .role(Role::Link)
                    .aria_label(n.title.clone())
                    .tab_index(0)
                    .h(px(32.))
                    .px(space::S2)
                    .mx(-space::S2)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S3)
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .focus_visible(|s| s.border_1().border_color(t.accent))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_note(id, w, cx)))
                    .child(div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(14.)).text_color(t.text).child(n.title.clone()))
                    .child(div().text_size(px(12.)).text_color(t.text_muted).child(n.folder.clone()))
            })),
        );

        let tasks = self.vault.tasks();
        let done = tasks.iter().filter(|t| t.done).count();
        // Rang de chaque case dans sa note, pour la cocher dans le fichier.
        let open: Vec<_> = tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.done)
            .take(rows)
            .map(|(i, task)| (task.clone(), tasks[..i].iter().filter(|o| o.note == task.note).count()))
            .collect();
        let todo = card("carte-faire")
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(card_title(Icon::ListChecks, "À faire", cx))
                    .child(meta(format!("{done} sur {} faites", tasks.len()), cx)),
            )
            .child(div().flex().flex_col().children(open.into_iter().enumerate().map(|(i, (task, nth))| {
                let note = task.note;
                let hover = t.text_secondary;
                div()
                    .id(("tache", i))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, w, cx| this.open_note(note, w, cx)))
                    .child(
                        div()
                            .id(("cocher", i))
                            .role(Role::CheckBox)
                            .aria_label(SharedString::from(format!("Cocher {}", task.label)))
                            .tab_index(0)
                            .size(px(16.))
                            .flex_none()
                            .rounded(px(5.))
                            .border_1()
                            .border_color(t.text_muted)
                            .hover(move |s| s.border_color(hover))
                            .focus_visible(|s| s.border_color(t.accent))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                cx.stop_propagation();
                                this.toggle_task(note, nth, w, cx);
                            })),
                    )
                    .child(div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(14.)).text_color(t.text).child(task.label.clone()))
                    .child(div().flex_none().text_size(px(12.)).text_color(t.text_muted).child(self.vault.note(note).title.clone()))
            })));

        let edges = self.vault.edges().count();
        let folders = self.vault.folders().len();
        let figure = |value: String, label: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(div().font_family(font::MONO).text_size(px(28.)).line_height(px(32.)).text_color(t.text).child(value))
                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(label))
        };
        let memory = card("carte-memoire")
            .cursor_pointer()
            .on_click(cx.listener(|this, _, w, cx| this.go(View::Atlas, w, cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(card_title(Icon::Orbit, "Ma mémoire", cx))
                    .child(icon(Icon::ArrowUpRight, 16., t.text_muted)),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_end()
                    .gap(space::S8)
                    .child(figure(self.vault.len().to_string(), "notes"))
                    .child(figure(edges.to_string(), "liens"))
                    .child(figure(folders.to_string(), "familles")),
            );

        let cards = div()
            .relative()
            .flex_none()
            .h(px(card_h))
            .flex()
            .gap(space::S4)
            .child(probe(&self.probe, |p, b| p.cards = b))
            .child(resume)
            .child(todo)
            .child(memory);

        div()
            .id("bureau")
            .size_full()
            .pt(px(TOP_BAR))
            .pb(px(DOCK_ZONE))
            .flex()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(1360.))
                    .h_full()
                    .px(if vw < 1200. { space::S6 } else { space::S10 })
                    .pb(space::S2)
                    .flex()
                    .flex_col()
                    .gap(space::S4)
                    .child(hero)
                    .child(cards),
            )
    }
}
