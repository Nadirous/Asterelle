//! Brouillons des notes (`drafts:<coffre>` de la 0.8.2) : le texte tapé est gardé dès la
//! première pause, puis écrit dans le coffre tout seul. Avec « Garder mes notes en brouillon »,
//! il attend « Enregistrer dans le coffre ». Un fichier changé ailleurs n’est jamais écrasé.

use std::collections::BTreeMap;
use std::time::Duration;

use asterelle_core::NoteId;
use asterelle_core::disk::Saved;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription, Window, div, px};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{Notice, Shell, actions::Op};

/// Pause avant l’enregistrement automatique, comme la 0.8.2.
pub const PAUSE: Duration = Duration::from_millis(450);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub text: String,
    /// Révision du fichier au début de l’écriture ; `null` pour une note absente du disque.
    #[serde(default)]
    pub rev: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub conflict: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    /// Attend un enregistrement demandé.
    #[serde(default, skip_serializing_if = "is_false")]
    pub manual: bool,
    #[serde(skip)]
    in_flight: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Default)]
pub struct Drafts {
    map: BTreeMap<String, Draft>,
    /// Numéro de la dernière frappe : seule la dernière pause enregistre.
    tick: u64,
    writing: Option<Writing>,
}

/// Note en cours d’écriture dans l’éditeur.
struct Writing {
    path: String,
    rev: Option<String>,
    _changed: Subscription,
}

impl Drafts {
    pub fn get(&self, path: &str) -> Option<&Draft> {
        self.map.get(path)
    }
}

impl Shell {
    fn drafts_key(&self) -> String {
        format!("drafts:{}", self.vault_key)
    }

    /// Texte à montrer : celui du brouillon s’il existe, sinon celui du coffre.
    pub fn written_text(&self, note: NoteId) -> String {
        let n = self.vault.note(note);
        self.drafts.get(&n.path).map_or_else(|| n.text.clone(), |d| d.text.clone())
    }

    /// Brouillons laissés par la session précédente : montrés, et enregistrés s’ils sont automatiques.
    pub(crate) fn load_drafts(&mut self, cx: &mut Context<Self>) {
        let mut map: BTreeMap<String, Draft> = self.kv.lock().unwrap().read(&self.drafts_key()).unwrap_or_default();
        // Déjà écrit juste avant la fermeture : plus rien à garder.
        map.retain(|path, d| self.note_at(path).is_none_or(|n| self.vault.note(n).text != d.text));
        self.drafts = Drafts { map, ..Drafts::default() };
        let paths: Vec<String> = self.drafts.map.keys().cloned().collect();
        for path in paths {
            self.save_draft(&path, false, cx);
        }
    }

    fn store_drafts(&mut self) -> bool {
        let key = self.drafts_key();
        let mut kv = self.kv.lock().unwrap();
        if self.drafts.map.is_empty() && kv.raw(&key).is_none() {
            return true;
        }
        kv.write(&key, &self.drafts.map).is_ok()
    }

    /// Relie l’éditeur à la note ouverte ; appelé à l’ouverture de l’édition.
    pub(crate) fn begin_writing(&mut self, editor: &Entity<TextEditor>, cx: &mut Context<Self>) {
        let path = self.vault.note(self.note).path.clone();
        let rev = match self.drafts.get(&path) {
            Some(d) => d.rev.clone(),
            None => self.revs.get(self.note.0).cloned(),
        };
        let changed = cx.subscribe(editor, |this, _, _: &Changed, cx| this.on_typing(cx));
        self.drafts.writing = Some(Writing { path, rev, _changed: changed });
    }

    fn on_typing(&mut self, cx: &mut Context<Self>) {
        self.drafts.tick += 1;
        let tick = self.drafts.tick;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |this, cx| {
                if this.drafts.tick == tick {
                    this.keep_writing(false, cx);
                }
            });
        })
        .detach();
    }

    /// Range le texte de l’éditeur dans son brouillon.
    fn collect(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let editor = self.editor.clone()?;
        let writing = self.drafts.writing.as_ref()?;
        let (path, rev) = (writing.path.clone(), writing.rev.clone());
        let text = editor.read(cx).text().to_owned();
        let on_disk = self.note_at(&path).map(|n| self.vault.note(n).text.clone());
        let keep = self.prefs.values["keepDraft"] == json!(true);
        match self.drafts.map.get_mut(&path) {
            Some(d) if d.text == text => {}
            // Revenu au texte du coffre : plus rien à garder.
            Some(d) if !d.in_flight && !d.conflict && on_disk.as_deref() == Some(text.as_str()) => {
                self.drafts.map.remove(&path);
            }
            Some(d) => {
                d.text = text;
                d.manual |= keep;
            }
            None if on_disk.as_deref() == Some(text.as_str()) => return Some(path),
            None => {
                self.drafts.map.insert(path.clone(), Draft { text, rev, manual: keep, ..Draft::default() });
            }
        }
        if !self.store_drafts() {
            self.notice = Some(Notice { text: "Le brouillon n’a pas pu être gardé. Copie ton texte avant de fermer.".into(), problem: true });
        }
        Some(path)
    }

    /// Garde le texte tapé, puis l’enregistre s’il n’attend rien (`asked` : demande explicite).
    pub(crate) fn keep_writing(&mut self, asked: bool, cx: &mut Context<Self>) {
        if let Some(path) = self.collect(cx) {
            self.save_draft(&path, asked, cx);
        }
        cx.notify();
    }

    /// Quitte l’éditeur sans rien perdre.
    pub(crate) fn leave_editor(&mut self, cx: &mut Context<Self>) {
        if self.editor.is_some() {
            self.keep_writing(false, cx);
        }
        self.editor = None;
        self.drafts.writing = None;
    }

    pub(crate) fn save_draft(&mut self, path: &str, asked: bool, cx: &mut Context<Self>) {
        let Some(d) = self.drafts.map.get_mut(path) else { return };
        if d.in_flight || d.conflict || d.manual && !asked {
            return;
        }
        let (text, expected) = (d.text.clone(), d.rev.clone());
        let Some(store) = self.store.clone() else {
            self.drafts.map.remove(path);
            if let Some(n) = self.note_at(path) {
                self.replace_note_text(n, text);
            }
            self.store_drafts();
            return;
        };
        d.in_flight = true;
        let (key, path) = (self.vault_key.clone(), path.to_owned());
        let file = path.clone();
        let sent = text.clone();
        let task = cx.background_spawn(async move { store.save(&file, &sent, expected.as_deref()) });
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.vault_key == key {
                    this.draft_saved(path, text, outcome, cx);
                }
            });
        })
        .detach();
    }

    fn draft_saved(&mut self, path: String, text: String, outcome: anyhow::Result<Saved>, cx: &mut Context<Self>) {
        let Some(d) = self.drafts.map.get_mut(&path) else { return };
        d.in_flight = false;
        let mut again = false;
        match outcome {
            Ok(Saved::Written { rev }) => {
                d.rev = Some(rev.clone());
                if d.text == text {
                    self.drafts.map.remove(&path);
                } else {
                    again = true;
                }
                if let Some(w) = self.drafts.writing.as_mut().filter(|w| w.path == path) {
                    w.rev = Some(rev.clone());
                }
                if let Some(n) = self.note_at(&path) {
                    if self.vault.note(n).text != text {
                        self.replace_note_text(n, text);
                    }
                    if let Some(slot) = self.revs.get_mut(n.0) {
                        *slot = rev;
                    }
                    self.sync_agents(cx);
                }
                self.saved_notice(cx);
            }
            Ok(Saved::Conflict { backup }) => {
                d.conflict = true;
                d.backup = Some(backup.display().to_string());
                self.reload(cx);
                self.notice = Some(Notice { text: "Une note a changé sur le disque. Ton brouillon est gardé.".into(), problem: true });
            }
            Err(e) => self.notice = Some(Notice { text: format!("Note non enregistrée, ton brouillon est gardé : {e}").into(), problem: true }),
        }
        self.store_drafts();
        if again {
            self.save_draft(&path, false, cx);
        }
        cx.notify();
    }

    /// « Enregistré », pendant trois secondes, si la confirmation est demandée hors horaires silencieux.
    fn saved_notice(&mut self, cx: &mut Context<Self>) {
        if self.prefs.values["feedback"] == json!(false) || self.quiet_now() {
            if self.notice.as_ref().is_some_and(|n| !n.problem) {
                self.notice = None;
            }
            return;
        }
        self.notice = Some(Notice { text: "Enregistré".into(), problem: false });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update(cx, |this, cx| {
                if this.notice.as_ref().is_some_and(|n| n.text == "Enregistré") {
                    this.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Le coffre a été relu : un éditeur ouvert sans changement suit le fichier.
    pub(crate) fn follow_disk(&mut self, before: Option<String>, cx: &mut Context<Self>) {
        let (Some(editor), Some(w)) = (self.editor.clone(), self.drafts.writing.as_ref()) else { return };
        let path = w.path.clone();
        if self.drafts.map.contains_key(&path) || before.as_deref() != Some(editor.read(cx).text()) {
            return;
        }
        let Some(n) = self.note_at(&path) else { return };
        let (text, rev) = (self.vault.note(n).text.clone(), self.revs.get(n.0).cloned());
        if let Some(w) = self.drafts.writing.as_mut() {
            w.rev = rev;
        }
        if before.as_deref() != Some(text.as_str()) {
            editor.update(cx, |e, cx| e.set_text(text, cx));
        }
    }

    /// Texte du coffre pour la note en cours d’écriture, avant une relecture.
    pub(crate) fn writing_on_disk(&self) -> Option<String> {
        let w = self.drafts.writing.as_ref()?;
        self.note_at(&w.path).map(|n| self.vault.note(n).text.clone())
    }

    /// Fermeture : le texte part sur le disque, ou reste en brouillon pour la prochaine ouverture.
    pub(crate) fn flush_drafts(&mut self, cx: &mut Context<Self>) {
        self.collect(cx);
        let Some(store) = self.store.clone() else { return };
        self.drafts.map.retain(|path, d| d.in_flight || d.conflict || d.manual || !matches!(store.save(path, &d.text, d.rev.as_deref()), Ok(Saved::Written { .. })));
        self.store_drafts();
    }

    /// Déplacer ou supprimer une note attend que son brouillon soit réglé.
    pub(crate) fn draft_blocks(&mut self, cx: &mut Context<Self>) -> bool {
        let path = self.vault.note(self.note).path.clone();
        let blocked = self.drafts.map.contains_key(&path);
        if blocked {
            self.notice = Some(Notice { text: "Enregistre ou récupère le brouillon avant de gérer le fichier.".into(), problem: true });
            cx.notify();
        }
        blocked
    }

    fn use_disk_version(&mut self, cx: &mut Context<Self>) {
        let path = self.vault.note(self.note).path.clone();
        self.drafts.map.remove(&path);
        self.store_drafts();
        self.editor = None;
        self.drafts.writing = None;
        self.reload(cx);
        cx.notify();
    }

    fn save_draft_as_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.collect(cx);
        let note = self.vault.note(self.note);
        let (path, folder, title) = (note.path.clone(), note.path.rsplit_once('/').map_or("", |(f, _)| f).to_owned(), note.title.clone());
        let Some(d) = self.drafts.get(&path).cloned() else { return };
        let copy = asterelle_core::store::free_path(&self.vault, &folder, &format!("{title} – mon brouillon"));
        self.editor = None;
        self.drafts.writing = None;
        self.apply_op_then(
            Op::Write { path: copy.clone(), text: d.text, expected: None },
            Some(copy),
            "Brouillon enregistré dans une autre note",
            Some(Box::new(move |this, ok, _| {
                if ok {
                    this.drafts.map.remove(&path);
                    this.store_drafts();
                }
            })),
            window,
            cx,
        );
    }

    /// Bandeau de la note ouverte quand son texte n’est pas encore dans le coffre.
    pub(crate) fn draft_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.theme().clone();
        let path = self.vault.note(self.note).path.clone();
        let d = self.drafts.get(&path)?;
        if !d.conflict && !d.manual {
            return None;
        }
        let text = if d.conflict {
            match &d.backup {
                Some(b) => format!("Le fichier a changé sur le disque. Ton brouillon est gardé. Copie : {b}"),
                None => "Le fichier a changé sur le disque. Ton brouillon est gardé.".to_owned(),
            }
        } else {
            "Brouillon gardé dans Asterelle, pas encore dans le coffre".to_owned()
        };
        let conflict = d.conflict;
        Some(
            div()
                .id("note-brouillon")
                .mb(space::S5)
                .p(space::S3)
                .flex()
                .flex_wrap()
                .items_center()
                .gap(space::S3)
                .rounded(radius::CONTROL)
                .bg(t.raised)
                .child(icon(if conflict { Icon::Alert } else { Icon::History }, 16., if conflict { t.negative } else { t.text_secondary }))
                .child(div().flex_1().min_w(px(200.)).text_size(px(14.)).text_color(t.text).child(text))
                .when(conflict, |d| {
                    d.child(
                        button("brouillon-copie", "Enregistrer sous une autre note", ButtonKind::Primary, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.save_draft_as_copy(w, cx))),
                    )
                    .child(button("brouillon-disque", "Utiliser la version du disque", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.use_disk_version(cx))))
                })
                .when(!conflict, |d| {
                    d.child(button("brouillon-enregistrer", "Enregistrer dans le coffre", ButtonKind::Primary, cx).on_click(cx.listener(move |this, _, _, cx| {
                        this.collect(cx);
                        this.save_draft(&path, true, cx);
                    })))
                })
                .into_any_element(),
        )
    }
}
