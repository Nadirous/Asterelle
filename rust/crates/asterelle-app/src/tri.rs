//! Capture rapide et règles de tri des captures (`inbox-rules.mjs` de la 0.8.2).

use asterelle_studios::inbox::{self, Rule};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, icon_button};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Role, StatefulInteractiveElement, Styled, Subscription, Window, div, px};

use crate::{DOCK_ZONE, Shell, TOP_BAR, View};

pub(crate) struct SortingState {
    vault: String,
    from: View,
    terms: Entity<TextEditor>,
    folder: String,
    sample: Entity<TextEditor>,
    _changed: [Subscription; 2],
}

/// Où part une capture, écrit pour l’écran.
pub(crate) fn destination(rules: &[Rule], text: &str) -> String {
    format!("Destination : {}", inbox::folder(rules, text))
}

impl Shell {
    fn sorting_key(&self) -> String {
        format!("inbox-rules:{}", self.vault_key)
    }

    pub fn capture_rules(&self) -> Vec<Rule> {
        self.kv.lock().unwrap().raw(&self.sorting_key()).map(inbox::clean).unwrap_or_default()
    }

    /// Capture rapide, avec les règles du coffre ouvert.
    pub fn open_capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rules = self.capture_rules();
        self.open_form(crate::forms::Kind::Capture { rules }, window, cx);
    }

    pub fn open_sorting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let terms = cx.new(|cx| TextEditor::new("", cx).single_line("maths, contrôle"));
        let sample = cx.new(|cx| TextEditor::new("", cx).single_line("Écris une capture à tester"));
        let changed = [&terms, &sample].map(|e| cx.subscribe(e, |_, _, _: &Changed, cx| cx.notify()));
        let from = self.view;
        self.go(View::Projets, window, cx);
        self.projets.sorting = Some(SortingState { vault: self.vault_key.clone(), from, terms, folder: inbox::DEFAULT.into(), sample, _changed: changed });
        cx.notify();
    }

    pub fn close_sorting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.sorting.take() {
            self.go(st.from, window, cx);
        }
    }

    pub(crate) fn sorting_is_current(&mut self) -> bool {
        if self.projets.sorting.as_ref().is_some_and(|st| st.vault != self.vault_key) {
            self.projets.sorting = None;
        }
        self.projets.sorting.is_some()
    }

    fn sorting_folders(&self) -> Vec<String> {
        let mut folders: Vec<String> = self
            .vault
            .notes()
            .iter()
            .filter_map(|n| n.path.rsplit_once('/'))
            .map(|(folder, _)| folder.to_owned())
            .filter(|f| f != inbox::DEFAULT && inbox::safe_folder(f))
            .collect();
        folders.sort_unstable();
        folders.dedup();
        folders.insert(0, inbox::DEFAULT.into());
        folders
    }

    fn keep_sorting(&mut self, rules: &[Rule], cx: &mut Context<Self>) -> bool {
        let kept = self.kv.lock().unwrap().write(&self.sorting_key(), rules);
        if let Err(e) = &kept {
            self.tell(e.to_string(), true, cx);
        }
        cx.notify();
        kept.is_ok()
    }

    pub fn pick_sorting_folder(&mut self, folder: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.sorting.as_mut() {
            st.folder = folder.into();
            cx.notify();
        }
    }

    pub fn add_sorting_rule(&mut self, terms: &str, folder: &str, cx: &mut Context<Self>) {
        let mut rules = self.capture_rules();
        if let Err(e) = inbox::add(&mut rules, terms, folder) {
            return self.tell(e, true, cx);
        }
        if self.keep_sorting(&rules, cx)
            && let Some(st) = self.projets.sorting.as_ref()
        {
            st.terms.clone().update(cx, |e, cx| e.set_text("", cx));
        }
    }

    pub fn raise_sorting_rule(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut rules = self.capture_rules();
        if let Some(at) = rules.iter().position(|r| r.id == id).filter(|at| *at > 0) {
            rules.swap(at - 1, at);
            self.keep_sorting(&rules, cx);
        }
    }

    pub fn remove_sorting_rule(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut rules = self.capture_rules();
        rules.retain(|r| r.id != id);
        self.keep_sorting(&rules, cx);
    }

    /// Remplit l’exemple à essayer (captures et essais).
    pub fn type_sorting_sample(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.sorting.as_ref() {
            st.sample.clone().update(cx, |e, cx| e.set_text(text, cx));
        }
    }

    pub(crate) fn render_sorting(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let height = f32::from(window.viewport_size().height);
        let rules = self.capture_rules();
        let folders = self.sorting_folders();
        let Some(st) = self.projets.sorting.as_ref() else { return div().into_any_element() };
        let (terms, sample, chosen) = (st.terms.clone(), st.sample.clone(), st.folder.clone());
        let back = button("retour-tri", "Revenir", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, w, cx| this.close_sorting(w, cx)));
        let mut rows = vec![];
        for (i, r) in rules.iter().enumerate() {
            let (up, off) = (r.id.clone(), r.id.clone());
            let mut actions = vec![];
            if i > 0 {
                actions.push(
                    icon_button(("regle-monter", i), Icon::ChevronUp, format!("Monter la règle {}", r.terms), cx)
                        .on_click(cx.listener(move |this, _, _, cx| this.raise_sorting_rule(&up, cx))),
                );
            }
            actions.push(
                icon_button(("regle-retirer", i), Icon::Trash, format!("Retirer la règle {}", r.terms), cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_sorting_rule(&off, cx))),
            );
            rows.push(self.tool_row(("regle", i), r.terms.clone(), format!("Vers {}", r.folder), actions, cx));
        }
        let mut choices = vec![];
        for (i, folder) in folders.into_iter().enumerate() {
            let on = folder == chosen;
            choices.push(
                button(("regle-dossier", i), folder.clone(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_sorting_folder(&folder, cx))),
            );
        }
        let (typed, tried) = (terms.clone(), sample.read(cx).text().trim().to_owned());
        let page = div()
            .max_w(px(760.))
            .flex()
            .flex_col()
            .gap(space::S6)
            .child(if rows.is_empty() {
                self.quiet("Sans règle, chaque capture part dans la boîte de réception", cx)
            } else {
                div().child(div().id("regles").role(Role::List).aria_label(tr("Règles de tri", cx)).flex().flex_col().gap(space::S2).children(rows))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(self.tool_heading("Nouvelle règle", cx))
                    .child(field("Mots à repérer, séparés par des virgules", terms, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::S2)
                            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Dossier de destination", cx)))
                            .child(div().id("regle-dossiers").max_h(px(160.)).overflow_y_scroll().flex().flex_wrap().gap(space::S1).children(choices)),
                    )
                    .child(div().flex().child(button("regle-ajouter", "Ajouter la règle", ButtonKind::Primary, cx).on_click(cx.listener(move |this, _, _, cx| {
                        let terms = typed.read(cx).text().to_owned();
                        this.add_sorting_rule(&terms, &chosen, cx)
                    })))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(self.tool_heading("Essai", cx))
                    .child(field("Essayer avec un exemple", sample, cx))
                    .when(!tried.is_empty(), |d| d.child(self.quiet(destination(&rules, &tried), cx))),
            );
        let header = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Tri des captures", cx)))
            .child(div().text_size(px(14.)).line_height(px(20.)).text_color(t.text_secondary).child(tr("Une capture suit la première règle dont elle contient tous les mots", cx)));
        div()
            .id("tri-captures")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().flex_none().child(back))
            .child(header)
            .child(div().id("tri-contenu").h(px((height - TOP_BAR - DOCK_ZONE - 172.).max(240.))).overflow_y_scroll().child(page))
            .into_any_element()
    }
}
