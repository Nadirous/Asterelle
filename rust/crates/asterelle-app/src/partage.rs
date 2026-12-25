//! « Inviter dans ce projet » et « Ouvrir une invitation » (classe `I0` de la 0.8.2) :
//! invitations chiffrées sur le réseau privé (`asterelle_core::share`), fichier
//! `Invitation Asterelle.json` exporté, révocation ; côté invité, liste des notes
//! partagées, lecture et enregistrement selon les droits.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use asterelle_core::share::{self, Invite, Joined, Remote, Summary};
use asterelle_core::store::Store;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, meta};
use asterelle_ui::editor::TextEditor;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use chrono::TimeZone;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};
use serde_json::Value;

use crate::forms::{Choice, Kind, Submit};
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR};

pub const TITLE: &str = "Invitations de projet";
pub const INTRO: &str =
    "Partage les notes du dossier sur le réseau privé. L’invitation fonctionne jusqu’à l’heure choisie, tant qu’Asterelle est ouvert sur cet ordinateur.";
pub const EXPORTED: &str = "Fichier exporté. Transmets-le à la personne invitée.";
pub const READY: &str = "L’invitation est prête à être exportée.";
pub const SAVED: &str = "Note partagée enregistrée.";
pub const UNSAVED: &str = "Enregistre tes modifications avant d’ouvrir une autre note.";
pub const BAD_FILE: &str = "Choisis un fichier d’invitation JSON valide.";
pub const FILE_NAME: &str = "Invitation Asterelle.json";

/// Coffre ouvert, partagé avec les invitations : une invitation ne répond plus
/// quand l’application passe à un autre coffre (`vault===scope.target`).
pub type Live = Arc<Mutex<Option<Arc<Store>>>>;

/// Écran « Invitations de projet » d’un projet.
pub struct ShareState {
    pub project: String,
    pub interfaces: Vec<String>,
    pub invitations: Vec<Summary>,
    pub status: String,
    /// Dernier fichier créé, pour « Exporter à nouveau le fichier ».
    pub last: Option<Value>,
    pub busy: bool,
}

/// Partage ouvert depuis un fichier d’invitation.
pub struct GuestState {
    pub joined: Joined,
    pub note: Option<Remote>,
    pub editor: Option<Entity<TextEditor>>,
    pub status: String,
    pub busy: bool,
}

/// `F0` : demain à la même minute, au format `datetime-local`.
pub fn tomorrow() -> String {
    (chrono::Local::now() + chrono::Duration::days(1)).format("%Y-%m-%dT%H:%M").to_string()
}

/// `new Date("AAAA-MM-JJTHH:MM")` lu à l’heure locale.
pub fn parse_local(text: &str) -> Option<i64> {
    let text = text.trim();
    let naive = ["%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M"]
        .iter()
        .find_map(|f| chrono::NaiveDateTime::parse_from_str(text, f).ok())
        .or_else(|| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(0, 0, 0)))?;
    chrono::Local.from_local_datetime(&naive).earliest().map(|d| d.timestamp_millis())
}

/// `M0` : `Intl.DateTimeFormat("fr", {dateStyle: "medium", timeStyle: "short"})`.
pub fn stamp(ms: i64) -> String {
    const MONTHS: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    let Some(d) = chrono::Local.timestamp_millis_opt(ms).single() else { return String::new() };
    use chrono::{Datelike, Timelike};
    format!("{} {} {}, {:02}:{:02}", d.day(), MONTHS[d.month0() as usize], d.year(), d.hour(), d.minute())
}

/// Formulaire d’invitation : nom, droits, fin, adresse (`127.0.0.1` montré « Cet ordinateur »).
pub fn editor(interfaces: &[String]) -> Kind {
    let roles = share::ROLES.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
    let hosts: Vec<(String, String)> =
        interfaces.iter().map(|h| (h.clone(), if h == "127.0.0.1" { "Cet ordinateur".to_owned() } else { h.clone() })).collect();
    let selected = hosts.iter().position(|h| h.0 != "127.0.0.1").unwrap_or(0);
    Kind::Team {
        op: "share",
        tab: "share",
        id: String::new(),
        title: TITLE.into(),
        values: vec![
            ("title".into(), "Nom de l’invitation".into(), String::new(), false),
            ("expires".into(), "Valable jusqu’au".into(), tomorrow(), false),
        ],
        choices: vec![
            ("role".into(), Choice { title: "Droits".into(), options: roles, selected: 0 }),
            ("host".into(), Choice { title: "Adresse réseau".into(), options: hosts, selected }),
        ],
        notes: vec![INTRO.into()],
        confirm: "Créer le fichier d’invitation".into(),
        base: Box::new(Value::Null),
    }
}

pub fn build(fields: &[(String, String)]) -> Result<Submit, String> {
    let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
    Ok(Submit::Share { title: get("title"), role: get("role"), expires: get("expires"), host: get("host") })
}

impl Shell {
    fn share_scope(&self, project: &str) -> Option<(String, Arc<Store>)> {
        let folder = Project::from_path(project)?.folder;
        Some((folder, self.store.clone()?))
    }

    pub fn open_share(&mut self, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        if Project::from_path(project).is_none() {
            return;
        }
        self.projets.open = Some(project.to_owned());
        self.projets.share = Some(ShareState {
            project: project.to_owned(),
            interfaces: Vec::new(),
            invitations: Vec::new(),
            status: String::new(),
            last: None,
            busy: false,
        });
        self.refresh_share(cx);
        self.go(crate::View::Projets, window, cx);
    }

    pub fn close_share(&mut self, cx: &mut Context<Self>) {
        self.projets.share = None;
        cx.notify();
    }

    /// `team-share:local` : adresses de cet ordinateur et invitations du projet.
    pub fn refresh_share(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.projets.share.as_ref().map(|s| s.project.clone()) else { return };
        let invitations = self.share_scope(&project).map(|(f, s)| self.projets.sharing.list(&f, &s)).unwrap_or_default();
        if let Some(st) = self.projets.share.as_mut() {
            st.interfaces = share::addresses();
            st.invitations = invitations;
        }
        cx.notify();
    }

    pub fn ask_invitation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(st) = self.projets.share.as_ref().filter(|s| !s.busy) else { return };
        let kind = editor(&st.interfaces);
        self.open_form(kind, window, cx);
    }

    fn share_status(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.share.as_mut() {
            st.status = text.into();
            st.busy = false;
        }
        cx.notify();
    }

    /// `team-share:invite` puis export du fichier, comme la 0.8.2.
    pub(crate) fn create_invitation(&mut self, title: String, role: String, expires: String, host: String, cx: &mut Context<Self>) {
        let Some(project) = self.projets.share.as_ref().map(|s| s.project.clone()) else { return };
        let Some((folder, store)) = self.share_scope(&project) else {
            return self.share_status("Ouvre d’abord un coffre.", cx);
        };
        *self.projets.live.lock().unwrap() = Some(store.clone());
        let live = self.projets.live.clone();
        let target = store.clone();
        let accept: share::Accept = Arc::new(move || live.lock().unwrap().as_ref().is_some_and(|s| Arc::ptr_eq(s, &target)));
        let values = Invite { host, role, title, expires: parse_local(&expires) };
        match self.projets.sharing.invite(&folder, &store, &values, accept) {
            Ok((file, _)) => {
                if let Some(st) = self.projets.share.as_mut() {
                    st.last = Some(file);
                }
                self.refresh_share(cx);
                self.export_invitation(cx);
            }
            Err(e) => self.share_status(e, cx),
        }
    }

    pub fn export_invitation(&mut self, cx: &mut Context<Self>) {
        if self.projets.share.as_ref().and_then(|s| s.last.as_ref()).is_none() {
            return;
        }
        let answer = cx.prompt_for_new_path(&crate::montage::dirs_home(), Some(FILE_NAME));
        cx.spawn(async move |this, cx| {
            let path = match answer.await {
                Ok(Ok(Some(path))) => Some(path),
                _ => None,
            };
            let _ = this.update(cx, |this, cx| match path {
                Some(path) => this.export_invitation_to(path, cx),
                None => this.share_status(READY, cx),
            });
        })
        .detach();
    }

    pub fn export_invitation_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(file) = self.projets.share.as_ref().and_then(|s| s.last.clone()) else { return };
        let text = serde_json::to_string_pretty(&file).unwrap_or_default();
        match std::fs::write(&path, text) {
            Ok(()) => self.share_status(EXPORTED, cx),
            Err(_) => self.share_status(READY, cx),
        }
    }

    pub fn revoke_invitation(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(project) = self.projets.share.as_ref().map(|s| s.project.clone()) else { return };
        if let Some((folder, store)) = self.share_scope(&project) {
            self.projets.sharing.revoke(&folder, &store, id);
        }
        self.refresh_share(cx);
    }

    /// `team-share:join` : choisir le fichier d’invitation.
    pub fn open_invitation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Ouvrir une invitation Asterelle".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = answer.await
                && !paths.is_empty()
            {
                let path = paths.remove(0);
                let _ = this.update_in(cx, |this, window, cx| this.join_invitation_file(path, window, cx));
            }
        })
        .detach();
    }

    /// Lit le fichier (32 000 octets au plus) puis rejoint le partage hors du fil de l’interface.
    pub fn join_invitation_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let file = std::fs::symlink_metadata(&path)
            .ok()
            .filter(|m| m.is_file() && m.len() <= 32_000)
            .and_then(|_| std::fs::read_to_string(&path).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let Some(file) = file else { return self.share_notice(BAD_FILE, cx) };
        let sharing = self.projets.sharing.clone();
        let task = cx.background_spawn(async move { sharing.join(&file) });
        cx.spawn_in(window, async move |this, cx| {
            let joined = task.await;
            let _ = this.update_in(cx, |this, window, cx| match joined {
                Ok(joined) => {
                    this.projets.guest = Some(GuestState { joined, note: None, editor: None, status: String::new(), busy: false });
                    this.go(crate::View::Projets, window, cx);
                }
                Err(e) => this.share_notice(&e, cx),
            });
        })
        .detach();
    }

    fn share_notice(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.to_owned().into(), problem: true });
        cx.notify();
    }

    pub fn close_guest(&mut self, cx: &mut Context<Self>) {
        self.projets.guest = None;
        cx.notify();
    }

    fn guest_status(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(g) = self.projets.guest.as_mut() {
            g.status = text.into();
            g.busy = false;
        }
        cx.notify();
    }

    fn guest_changed(&self, cx: &Context<Self>) -> bool {
        let Some(g) = self.projets.guest.as_ref() else { return false };
        match (&g.note, &g.editor) {
            (Some(note), Some(editor)) => editor.read(cx).text() != note.text,
            _ => false,
        }
    }

    /// `read` : refusé tant que la note ouverte a des changements.
    pub fn read_shared(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.projets.guest.as_ref().is_none_or(|g| g.busy) {
            return;
        }
        if self.guest_changed(cx) {
            return self.guest_status(UNSAVED, cx);
        }
        let handle = self.projets.guest.as_ref().map(|g| g.joined.handle.clone()).unwrap_or_default();
        self.guest_call(cx.background_spawn({
            let (sharing, path) = (self.projets.sharing.clone(), path.to_owned());
            async move { sharing.read(&handle, &path) }
        }), false, window, cx);
    }

    /// `save` : texte de l’éditeur envoyé avec la révision lue.
    pub fn save_shared(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(g) = self.projets.guest.as_ref().filter(|g| !g.busy) else { return };
        let (Some(note), Some(editor)) = (g.note.clone(), g.editor.clone()) else { return };
        let edited = Remote { text: editor.read(cx).text().to_owned(), ..note };
        let (sharing, handle) = (self.projets.sharing.clone(), g.joined.handle.clone());
        self.guest_call(cx.background_spawn(async move { sharing.save(&handle, &edited) }), true, window, cx);
    }

    fn guest_call(&mut self, task: gpui::Task<Result<Remote, String>>, saving: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(g) = self.projets.guest.as_mut() {
            g.busy = true;
        }
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, _, cx| match result {
                Ok(note) => {
                    let text = note.text.clone();
                    let editor = cx.new(|cx| TextEditor::new(text, cx).placeholder(String::new()));
                    if let Some(g) = this.projets.guest.as_mut() {
                        g.note = Some(note);
                        g.editor = Some(editor);
                    }
                    this.guest_status(if saving { SAVED } else { "" }, cx);
                }
                Err(e) => this.guest_status(e, cx),
            });
        })
        .detach();
    }

    /// Invitations listées (captures).
    pub fn share_count(&self) -> usize {
        self.projets.share.as_ref().map_or(0, |s| s.invitations.len())
    }

    /// Note ouverte dans le partage (captures).
    pub fn shared_note(&self) -> Option<String> {
        self.projets.guest.as_ref()?.note.as_ref().map(|n| n.path.clone())
    }

    /// Ferme les serveurs de partage (fin de session).
    pub fn stop_sharing(&self) {
        self.projets.sharing.shutdown();
    }

    pub(crate) fn render_share(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-projet", "Revenir au projet", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_share(cx)));
        let page = div().id("partage").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(st) = self.projets.share.as_ref() else { return div().into_any_element() };
        let project = Project::from_path(&st.project).map(|p| p.title).unwrap_or_default();
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(TITLE);
        let page = page.child(div().flex().child(back)).child(div().flex().flex_col().gap(space::S1).child(title).child(meta(project, cx)));
        let small = |text: String| div().text_size(px(13.)).line_height(px(20.)).text_color(t.text_secondary).child(text);
        let mut actions = div().flex().flex_wrap().gap(space::S2).child(
            button("partage-creer", "Créer le fichier d’invitation", ButtonKind::Primary, cx)
                .when(st.busy, |b| b.opacity(0.5))
                .on_click(cx.listener(|this, _, w, cx| this.ask_invitation(w, cx))),
        );
        if st.last.is_some() {
            actions = actions
                .child(button("partage-exporter", "Exporter à nouveau le fichier", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.export_invitation(cx))))
                .child(button("partage-actualiser", "Actualiser les invitations", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.refresh_share(cx))));
        }
        let mut panel = div()
            .max_w(px(720.))
            .flex()
            .flex_col()
            .gap(space::S4)
            .p(space::S5)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .child(small(INTRO.into()))
            .child(actions)
            .when(!st.status.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.text).child(st.status.clone())));
        let mut list = div().flex().flex_col().gap(space::S2);
        for (i, inv) in st.invitations.iter().enumerate() {
            let id = inv.id.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::S3)
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.hairline)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(14.)).text_color(t.text).child(inv.title.clone()))
                            .child(div().text_size(px(12.)).text_color(t.text_muted).child(format!("{} · {}", share::role_label(&inv.role), stamp(inv.expires)))),
                    )
                    .child(button(("partage-revoquer", i), "Révoquer", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.revoke_invitation(&id, cx)))),
            );
        }
        if !st.invitations.is_empty() {
            panel = panel.child(list);
        }
        page.child(panel).into_any_element()
    }

    pub(crate) fn render_guest(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let back = button("retour-partage", "Fermer le partage", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, _, cx| this.close_guest(cx)));
        let page = div().id("partage-invite").size_full().overflow_y_scroll().pt(px(TOP_BAR + 16.)).pb(px(DOCK_ZONE)).px(space::S6).flex().flex_col().gap(space::S4);
        let Some(g) = self.projets.guest.as_ref() else { return div().into_any_element() };
        let editor_role = g.joined.role == "editor";
        let title = div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(g.joined.title.clone());
        let line = format!("{} · Accès valable jusqu’au {}", share::role_label(&g.joined.role), stamp(g.joined.expires));
        let page = page.child(div().flex().child(back)).child(div().flex().flex_col().gap(space::S1).child(title).child(meta(line, cx)));
        let mut notes = div().flex().flex_col().gap(space::S1).min_w(px(220.)).max_w(px(280.));
        for (i, (path, _)) in g.joined.notes.iter().enumerate() {
            let on = g.note.as_ref().is_some_and(|n| &n.path == path);
            let p = path.clone();
            notes = notes.child(
                button(("partage-note", i), path.clone(), if on { ButtonKind::Secondary } else { ButtonKind::Ghost }, cx)
                    .when(g.busy, |b| b.opacity(0.5))
                    .on_click(cx.listener(move |this, _, w, cx| this.read_shared(&p, w, cx))),
            );
        }
        if g.joined.notes.is_empty() {
            notes = notes.child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Aucune note dans ce dossier", cx)));
        }
        let mut body = div().flex_1().min_w(px(320.)).flex().flex_col().gap(space::S3);
        if let (Some(note), Some(editor)) = (&g.note, &g.editor) {
            if editor_role {
                body = body
                    .child(field(note.path.clone(), div().min_h(px(240.)).child(editor.clone()), cx))
                    .child(
                        div().flex().child(
                            button("partage-enregistrer", "Enregistrer dans le dossier partagé", ButtonKind::Primary, cx)
                                .when(g.busy, |b| b.opacity(0.5))
                                .on_click(cx.listener(|this, _, w, cx| this.save_shared(w, cx))),
                        ),
                    );
            } else {
                let text = div()
                    .p(space::S3)
                    .rounded(radius::CONTROL)
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.hairline)
                    .font_family(font::MONO)
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(t.text)
                    .child(note.text.clone());
                body = body.child(field(note.path.clone(), text, cx));
            }
        }
        if !g.status.is_empty() {
            body = body.child(div().text_size(px(13.)).text_color(t.text).child(g.status.clone()));
        }
        let panel = div()
            .flex()
            .flex_wrap()
            .gap(space::S5)
            .p(space::S5)
            .rounded(radius::CARD)
            .bg(t.card)
            .border_1()
            .border_color(t.hairline)
            .child(notes)
            .child(body);
        page.child(panel).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_and_shown_like_intl_fr() {
        let ms = parse_local("2026-12-21T14:30").unwrap();
        assert_eq!(stamp(ms), "21 déc. 2026, 14:30");
        assert_eq!(parse_local("demain"), None);
        assert!(parse_local(&tomorrow()).unwrap() > chrono::Utc::now().timestamp_millis());
    }
}
