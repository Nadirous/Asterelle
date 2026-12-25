//! Guide de premier démarrage, sur le modèle de `update-guide.mjs` de la 0.8.3 : cinq étapes,
//! Précédent, Suivant, Passer le guide, et un bouton qui mène à l’endroit décrit.
//!
//! Il s’ouvre une fois par édition (clé `rust:guide`), puis reste disponible dans la palette
//! (« Premiers pas »).

use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, keycap};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role, StatefulInteractiveElement, Styled,
    Window, div, px,
};

use asterelle_ui::scene;

use crate::{Shell, View};

pub const SEEN_KEY: &str = "rust:guide";
/// À changer quand une version livre un nouveau guide.
pub const EDITION: &str = "apercu-1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideAction {
    Palette,
    Reglages,
    Atlas,
    Capture,
}

pub struct Step {
    pub icon: Icon,
    pub title: &'static str,
    pub copy: &'static str,
    pub tip: &'static str,
    /// Raccourci montré en touches à côté de l’astuce.
    pub keys: &'static [&'static str],
    pub action: Option<(GuideAction, &'static str)>,
}

pub const STEPS: [Step; 5] = [
    Step {
        icon: Icon::House,
        title: "Retrouve ton Bureau",
        copy: "Le Bureau reprend tes notes récentes, tes tâches et ta journée. Le dock, en bas, mène aux six vues : Bureau, Notes, Atlas, Agenda, Journal et Espaces.",
        tip: "Depuis n’importe quelle vue, cherche une note ou une action",
        keys: &["Ctrl", "K"],
        action: Some((GuideAction::Palette, "Essayer la recherche")),
    },
    Step {
        icon: Icon::FolderOpen,
        title: "Ouvre ton coffre",
        copy: "Tes notes restent des fichiers Markdown dans ton dossier. L’aperçu ouvre le coffre de la 0.8.3 tel qu’il est, sans le convertir.",
        tip: "Tu peux essayer la démonstration avant de choisir ton propre dossier",
        keys: &[],
        action: Some((GuideAction::Reglages, "Choisir mon dossier")),
    },
    Step {
        icon: Icon::Orbit,
        title: "Relie tes notes dans l’Atlas",
        copy: "Chaque note est une étoile et chaque lien [[Note]] un trait. Quatre projections montrent ton coffre autrement : Galaxie, Univers, Cerveau et Réseau.",
        tip: "Dans l’Atlas, 1 à 4 change de projection ; le filtre comprend #tag, dossier: ou liens:>3",
        keys: &[],
        action: Some((GuideAction::Atlas, "Ouvrir l’Atlas")),
    },
    Step {
        icon: Icon::Inbox,
        title: "Note une idée au vol",
        copy: "La capture rapide garde une idée en une ligne, dans la boîte de réception de ton coffre. Tu la classeras plus tard.",
        tip: "Pour une note complète, Ctrl+N",
        keys: &["Ctrl", "Alt", "N"],
        action: Some((GuideAction::Capture, "Capture rapide")),
    },
    Step {
        icon: Icon::ShieldCheck,
        title: "Protège ton travail",
        copy: "Chaque enregistrement remplace le fichier d’un seul coup. Si un autre programme change une note en même temps, les deux versions sont gardées. Une note retirée va dans la corbeille.",
        tip: "Les sauvegardes chiffrées se règlent dans Réglages. « Premiers pas » dans la palette rouvre ce guide",
        keys: &[],
        action: None,
    },
];

pub(crate) struct GuideState {
    pub page: Option<usize>,
    pub focus: FocusHandle,
    /// Focus à poser au prochain dessin (après un changement de page).
    pub focus_next: bool,
}

impl GuideState {
    pub fn new(cx: &mut Context<Shell>) -> Self {
        Self { page: None, focus: cx.focus_handle(), focus_next: false }
    }
}

impl Shell {
    /// Ouvre le guide à la première étape et le note comme vu.
    pub fn open_guide(&mut self, cx: &mut Context<Self>) {
        // Comme la 0.8.3 : si l’écriture échoue, le guide reste disponible depuis la palette.
        let _ = self.kv.lock().unwrap().write(SEEN_KEY, EDITION);
        self.guide.page = Some(0);
        self.guide.focus_next = true;
        cx.notify();
    }

    /// Premier lancement de cette édition : le guide s’ouvre une fois.
    pub(crate) fn guide_first_launch(&mut self, cx: &mut Context<Self>) {
        if self.kv.lock().unwrap().read::<String>(SEEN_KEY).as_deref() != Some(EDITION) {
            self.open_guide(cx);
        }
    }

    pub fn guide_page(&self) -> Option<usize> {
        self.guide.page
    }

    pub fn guide_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.guide.page {
            Some(i) if i + 1 < STEPS.len() => {
                self.guide.page = Some(i + 1);
                self.guide.focus_next = true;
                cx.notify();
            }
            Some(_) => self.close_guide(window, cx),
            None => {}
        }
    }

    pub fn guide_previous(&mut self, cx: &mut Context<Self>) {
        if let Some(i) = self.guide.page.filter(|i| *i > 0) {
            self.guide.page = Some(i - 1);
            self.guide.focus_next = true;
            cx.notify();
        }
    }

    pub fn close_guide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.guide.page.take().is_some() {
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    /// Tab et Maj+Tab : le guide ouvert garde le clavier, du dernier bouton on revient au premier.
    pub(crate) fn tab_within_guide(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        if self.guide.page.is_none() || self.guide.focus.contains_focused(window, cx) && !self.guide.focus.is_focused(window) {
            return;
        }
        // Sorti du guide : on repart de son conteneur, vers le premier ou le dernier bouton.
        window.focus(&self.guide.focus, cx);
        window.focus_next(cx);
        if !forward {
            let mut last = window.focused(cx);
            for _ in 0..16 {
                window.focus_next(cx);
                if !self.guide.focus.contains_focused(window, cx) || self.guide.focus.is_focused(window) {
                    break;
                }
                last = window.focused(cx);
            }
            if let Some(last) = last {
                window.focus(&last, cx);
            }
        }
    }

    /// Le bouton de l’étape : ferme le guide et mène à l’endroit décrit.
    pub fn guide_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((action, _)) = self.guide.page.and_then(|i| STEPS[i].action) else { return };
        self.close_guide(window, cx);
        match action {
            GuideAction::Palette => self.open_palette("", window, cx),
            GuideAction::Reglages => self.go(View::Reglages, window, cx),
            GuideAction::Atlas => self.go(View::Atlas, window, cx),
            GuideAction::Capture => self.open_capture(window, cx),
        }
    }

    pub(crate) fn render_guide(&mut self, index: usize, over_scene: bool, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.guide.focus_next) {
            window.focus(&self.guide.focus, cx);
        }
        let t = cx.theme().clone();
        let step = &STEPS[index];
        let last = index + 1 == STEPS.len();
        let viewport = self.probe.borrow().viewport;
        let width = px(560.).min(viewport.width - px(48.));

        // Avancement : un trait par étape, l’étape en cours à l’accent.
        let progress = div()
            .flex()
            .gap(space::S1)
            .children((0..STEPS.len()).map(|i| {
                div().flex_1().h(px(3.)).rounded(px(2.)).bg(if i == index {
                    t.accent
                } else if i < index {
                    t.text_muted
                } else {
                    t.hairline_strong
                })
            }));

        let tip = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::S2)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(t.text_muted)
            .child(div().min_w_0().child(step.tip))
            .when(!step.keys.is_empty(), |d| d.child(div().flex().gap(px(4.)).children(step.keys.iter().map(|k| keycap(*k, cx)))));

        let body = div()
            .flex()
            .gap(space::S4)
            .child(
                div()
                    .flex_none()
                    .size(px(40.))
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(step.icon, 18., t.text_secondary)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(div().font_family(font::DISPLAY).text_size(px(26.)).line_height(px(32.)).text_color(t.text).child(step.title))
                    .child(div().text_size(px(15.)).line_height(px(23.)).text_color(t.text_secondary).child(step.copy))
                    .child(tip)
                    .children(step.action.map(|(_, label)| {
                        div().pt(space::S1).flex().child(
                            button("guide-action", label, ButtonKind::Secondary, cx)
                                .on_click(cx.listener(|this, _, w, cx| this.guide_action(w, cx))),
                        )
                    })),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .pt(space::S4)
            .border_t_1()
            .border_color(t.hairline)
            .child(button("guide-passer", "Passer le guide", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.close_guide(w, cx))))
            .child(
                div()
                    .flex()
                    .gap(space::S2)
                    .when(index > 0, |d| {
                        d.child(button("guide-precedent", "Précédent", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.guide_previous(cx))))
                    })
                    .child(
                        button("guide-suivant", if last { "Terminer" } else { "Suivant" }, ButtonKind::Primary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.guide_next(w, cx))),
                    ),
            );

        div()
            .id("guide-voile")
            .absolute()
            .inset_0()
            .bg(t.scrim)
            .flex()
            .justify_center()
            .items_center()
            .on_click(cx.listener(|this, _, w, cx| this.close_guide(w, cx)))
            .child(
                div()
                    .id("guide")
                    .role(Role::Dialog)
                    .aria_label(tr("Premiers pas", cx))
                    .track_focus(&self.guide.focus)
                    .key_context("Feuille")
                    .relative()
                    .w(width)
                    .rounded(radius::PANEL)
                    .border_1()
                    .border_color(t.hairline_strong)
                    .overflow_hidden()
                    .shadow_lg()
                    .when(over_scene, |d| d.child(scene::frost_layer(&self.scene, radius::PANEL, t.glass_tint, cx)))
                    .when(!over_scene, |d| d.bg(t.card))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                        "right" => {
                            this.guide_next(w, cx);
                            cx.stop_propagation();
                        }
                        "left" => {
                            this.guide_previous(cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    }))
                    .child(
                        div()
                            .relative()
                            .p(space::S6)
                            .flex()
                            .flex_col()
                            .gap(space::S5)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(space::S2)
                                    .child(
                                        div()
                                            .flex()
                                            .justify_between()
                                            .child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Premiers pas", cx)))
                                            .child(
                                                div()
                                                    .font_family(font::MONO)
                                                    .text_size(px(12.))
                                                    .text_color(t.text_muted)
                                                    .child(format!("Étape {} sur {}", index + 1, STEPS.len())),
                                            ),
                                    )
                                    .child(progress),
                            )
                            .child(body)
                            .child(footer),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_have_short_labels_without_final_period() {
        for step in &STEPS {
            assert!(!step.title.ends_with('.') && !step.tip.ends_with('.'), "{}", step.title);
            assert!(!step.title.contains('!') && !step.copy.contains('!'));
            if let Some((_, label)) = step.action {
                assert!(!label.ends_with('.'));
            }
        }
    }
}
