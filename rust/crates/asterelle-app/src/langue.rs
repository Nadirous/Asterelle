//! « Langue de l’interface » (`language-packs.mjs` de la 0.8.2) : langue affichée, fichiers importés
//! et export des libellés à traduire. Mêmes clés que la 0.8.2.

use std::path::{Path, PathBuf};

use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, meta};
use asterelle_ui::langue::{FILE_BYTES, KEPT, Language, Pack, SOURCE, tr};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, SharedString, StatefulInteractiveElement, Styled, div, px};
use serde_json::{Value, json};

use crate::{Notice, Shell};

const PACKS: &str = "language-packs";
const CURRENT: &str = "language-current";
/// Libellés restant à traduire montrés dans les réglages.
const SHOWN: usize = 80;

impl Shell {
    pub fn language_packs(&self) -> Vec<Pack> {
        let kv = self.kv.lock().unwrap();
        kv.raw(PACKS).and_then(Value::as_array).into_iter().flatten().filter_map(|p| Pack::read(p).ok()).filter(|p| p.locale != SOURCE).take(KEPT).collect()
    }

    /// Langue retenue ; un fichier importé passe avant l’anglais fourni.
    pub(crate) fn load_language(&mut self, cx: &mut Context<Self>) {
        let current = self.kv.lock().unwrap().read::<String>(CURRENT).unwrap_or_else(|| SOURCE.into());
        let pack = self.language_packs().into_iter().find(|p| p.locale == current).or_else(|| (current == "en").then(Pack::english));
        Language::show(pack.as_ref(), cx);
    }

    pub fn show_language(&mut self, locale: &str, cx: &mut Context<Self>) {
        let saved = self.kv.lock().unwrap().write(CURRENT, locale);
        if let Err(e) = saved {
            self.notice = Some(Notice { text: format!("La langue n’a pas pu être gardée : {e}").into(), problem: true });
        }
        self.load_language(cx);
        cx.notify();
    }

    /// Ajoute un fichier de langue et l’affiche ; le même code remplace le précédent.
    pub fn import_language(&mut self, path: &Path, cx: &mut Context<Self>) {
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let read = if size > FILE_BYTES as u64 { Ok(String::new()) } else { std::fs::read_to_string(path) };
        let result = read.map_err(|e| format!("Ce fichier ne s’ouvre pas : {e}")).and_then(|text| {
            let pack = Pack::import(text.trim_start_matches('\u{feff}'))?;
            let mut packs = self.language_packs();
            packs.retain(|p| p.locale != pack.locale);
            packs.push(pack.clone());
            let from = packs.len().saturating_sub(KEPT);
            let rows: Vec<Value> = packs[from..].iter().map(Pack::to_json).collect();
            self.kv.lock().unwrap().write(PACKS, json!(rows)).map_err(|e| e.to_string())?;
            Ok(pack)
        });
        match result {
            Ok(pack) => {
                self.show_language(&pack.locale, cx);
                self.notice = Some(Notice { text: format!("Langue ajoutée : {}", pack.name).into(), problem: false });
            }
            Err(e) => self.notice = Some(Notice { text: e.into(), problem: true }),
        }
        cx.notify();
    }

    pub fn export_language_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.notice = Some(match std::fs::write(&path, Language::template(cx)) {
            Ok(()) => Notice { text: "Libellés exportés".into(), problem: false },
            Err(e) => Notice { text: format!("Le fichier n’a pas pu être écrit : {e}").into(), problem: true },
        });
        cx.notify();
    }

    fn choose_language_file(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Importer un fichier de langue JSON".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = paths.await
                && let Some(path) = paths.pop()
            {
                let _ = this.update(cx, |this, cx| this.import_language(&path, cx));
            }
        })
        .detach();
    }

    fn choose_language_export(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some("Asterelle-langue.json"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = answer.await else { return };
            let _ = this.update(cx, |this, cx| this.export_language_to(path, cx));
        })
        .detach();
    }

    pub(crate) fn render_language(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let current = cx.try_global::<Language>().map_or_else(|| SOURCE.to_owned(), |l| l.locale.clone());
        let mut choices: Vec<(String, String)> = vec![(SOURCE.into(), "Français".into()), ("en".into(), "English".into())];
        for p in self.language_packs() {
            match choices.iter_mut().find(|c| c.0 == p.locale) {
                Some(c) => c.1 = p.name,
                None => choices.push((p.locale, p.name)),
            }
        }
        let choices = choices.into_iter().enumerate().map(|(i, (locale, name))| {
            let chosen = locale == current;
            button(("langue", i), name, if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                .aria_selected(chosen)
                .on_click(cx.listener(move |this, _, _, cx| this.show_language(&locale, cx)))
                .into_any_element()
        });
        let choices: Vec<AnyElement> = choices.collect();
        let labels = Language::labels(cx);
        let done = labels.iter().filter(|l| l.1.is_some()).count();
        let missing: Vec<SharedString> = labels.iter().filter(|l| l.1.is_none()).take(SHOWN).map(|l| l.0.clone()).collect();
        let soft = |text: SharedString| div().text_size(px(13.)).text_color(t.text_secondary).child(text);
        div()
            .id("reglage-langue")
            .w_full()
            .p(space::S6)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(card_title(Icon::BookOpen, "Langue de l’interface", cx))
            .child(soft(tr("Tes notes et les noms que tu choisis restent tels quels", cx)))
            .child(div().id("langue-affichee").aria_label(tr("Langue affichée", cx)).flex().flex_wrap().gap(space::S1).children(choices))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(
                        button("importer-langue", "Importer un fichier de langue JSON", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.choose_language_file(cx))),
                    )
                    .child(button("exporter-langue", "Exporter les libellés à traduire", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.choose_language_export(cx)))),
            )
            .when(current != SOURCE, |d| {
                d.child(meta(format!("{done} libellés traduits sur {} rencontrés dans les écrans ouverts", labels.len()), cx)).when(!missing.is_empty(), |d| {
                    d.child(
                        div()
                            .id("langue-reste")
                            .flex()
                            .flex_col()
                            .gap(space::S1)
                            .child(div().text_size(px(13.)).text_color(t.text).child(tr("Libellés restant à traduire", cx)))
                            .child(div().id("langue-liste").max_h(px(160.)).overflow_y_scroll().flex().flex_col().gap(px(2.)).children(missing.into_iter().map(soft))),
                    )
                })
            })
            .into_any_element()
    }
}
