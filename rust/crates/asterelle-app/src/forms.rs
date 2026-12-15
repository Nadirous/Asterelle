//! Feuilles de formulaire : nouvelle note, renommer, corbeille, rendez-vous,
//! capture rapide. Chacune a un pied toujours visible et valide au clavier
//! (Entrée dans un champ, Échap pour fermer).

use asterelle_core::NoteId;
use asterelle_core::agenda::{self, Event, Repeat};
use asterelle_ui::components::{ButtonKind, button, field, sheet_layout};
use asterelle_ui::editor::{Newline, TextEditor};
use asterelle_ui::theme::{ActiveTheme, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Submit {
    NewNote { folder: String, title: String },
    Rename { note: NoteId, to: String },
    Trash { note: NoteId },
    Event(Box<Event>),
    DeleteEvent(String),
    Capture { text: String },
    Backup { passphrase: String, hours: u32 },
    Restore { passphrase: String },
}

pub enum FormEvent {
    Close,
    Submit(Submit),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    NewNote,
    Rename { note: NoteId, path: String },
    Trash { note: NoteId, title: String },
    Event { existing: Option<Box<Event>>, day: String },
    Capture,
    /// Activer les sauvegardes chiffrées : phrase secrète, fréquence.
    Backup,
    Restore,
}

pub struct Form {
    pub kind: Kind,
    fields: Vec<(SharedString, Entity<TextEditor>)>,
    /// Répétition choisie pour un rendez-vous : aucune, chaque jour, semaine, mois.
    repeat: usize,
    pub error: Option<SharedString>,
    focus: FocusHandle,
    focused_once: bool,
}

impl EventEmitter<FormEvent> for Form {}

impl Focusable for Form {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Fréquences proposées par la 0.8.3, en heures.
const HOURS: [(u32, &str); 3] = [(1, "Toutes les heures"), (6, "Toutes les 6 heures"), (24, "Chaque jour")];

const REPEATS: [(&str, &str); 4] = [("", "Une fois"), ("daily", "Chaque jour"), ("weekly", "Chaque semaine"), ("monthly", "Chaque mois")];

impl Form {
    pub fn new(kind: Kind, cx: &mut Context<Self>) -> Self {
        let mut make = |label: &str, text: &str, placeholder: &str| -> (SharedString, Entity<TextEditor>) {
            let placeholder = placeholder.to_owned();
            (label.to_owned().into(), cx.new(|cx| TextEditor::new(text, cx).single_line(placeholder)))
        };
        let mut repeat = 0;
        let fields = match &kind {
            Kind::NewNote => vec![make("Titre", "", "Titre de la note"), make("Dossier", "", "Racine du coffre")],
            Kind::Rename { path, .. } => vec![make("Chemin", path.trim_end_matches(".md"), "Dossier/Titre")],
            Kind::Trash { .. } => Vec::new(),
            Kind::Event { existing, day } => {
                let e = existing.as_deref().cloned().unwrap_or_default();
                repeat = REPEATS.iter().position(|(k, _)| Some(*k) == e.repeat.as_ref().map(|r| r.frequency.as_str())).unwrap_or(0);
                let duration = if e.duration > 0 { e.duration.to_string() } else { String::new() };
                vec![
                    make("Titre", &e.title, "Cours, rendez-vous, rendu…"),
                    make("Jour", if e.day.is_empty() { day } else { &e.day }, "AAAA-MM-JJ"),
                    make("Heure", &e.time, "9h30, vide pour toute la journée"),
                    make("Durée en minutes", &duration, "60"),
                    make("Catégorie", &e.category, "Études, travail…"),
                ]
            }
            Kind::Backup => {
                repeat = 2;
                vec![
                    ("Phrase secrète".into(), cx.new(|cx| TextEditor::new("", cx).single_line("10 caractères au moins").secret())),
                    ("Confirmer la phrase".into(), cx.new(|cx| TextEditor::new("", cx).single_line("La même phrase").secret())),
                ]
            }
            Kind::Restore => vec![("Phrase secrète de la sauvegarde".into(), cx.new(|cx| TextEditor::new("", cx).single_line("Phrase choisie à l’activation").secret()))],
            Kind::Capture => vec![(
                "Idée".into(),
                cx.new(|cx| TextEditor::new("", cx).single_line("Note une idée, elle part dans Boîte de réception")),
            )],
        };
        Self { kind, fields, repeat, error: None, focus: cx.focus_handle(), focused_once: false }
    }

    fn text(&self, i: usize, cx: &App) -> String {
        self.fields.get(i).map(|(_, e)| e.read(cx).text().trim().to_owned()).unwrap_or_default()
    }

    /// Texte exact d’un champ (une phrase secrète garde ses espaces).
    fn raw(&self, i: usize, cx: &App) -> String {
        self.fields.get(i).map(|(_, e)| e.read(cx).text().to_owned()).unwrap_or_default()
    }

    /// Valide le formulaire et renvoie ce qu’il faut faire, ou un message d’erreur.
    pub fn build(&self, cx: &App) -> Result<Submit, String> {
        match &self.kind {
            Kind::NewNote => {
                let title = self.text(0, cx);
                if title.is_empty() {
                    return Err("Donne un titre à la note".into());
                }
                Ok(Submit::NewNote { folder: self.text(1, cx).trim_matches('/').to_owned(), title })
            }
            Kind::Rename { note, path } => {
                let mut to = self.text(0, cx).trim_matches('/').to_owned();
                if !to.to_lowercase().ends_with(".md") {
                    to.push_str(".md");
                }
                if to == *path {
                    return Err("Choisis un nouveau nom".into());
                }
                asterelle_core::disk::validate_path(&to, true).map_err(|_| "Ce nom contient un caractère refusé par Windows".to_owned())?;
                Ok(Submit::Rename { note: *note, to })
            }
            Kind::Trash { note, .. } => Ok(Submit::Trash { note: *note }),
            Kind::Event { existing, .. } => {
                let duration = match self.text(3, cx) {
                    d if d.is_empty() => 0,
                    d => d.parse::<u32>().map_err(|_| "La durée est un nombre de minutes".to_owned())?,
                };
                let base = existing.as_deref().cloned().unwrap_or_else(|| Event { id: uuid_like(), ..Default::default() });
                let frequency = REPEATS[self.repeat].0;
                let repeat = (!frequency.is_empty()).then(|| Repeat { frequency: frequency.into(), interval: 1.into(), ..base.repeat.clone().unwrap_or_default() });
                let time = match self.text(2, cx) {
                    t if t.is_empty() => t,
                    t => clock(&t).ok_or_else(|| "L’heure s’écrit 9h, 9h30 ou 09:30".to_owned())?,
                };
                let event = Event {
                    title: self.text(0, cx),
                    day: self.text(1, cx),
                    time,
                    duration,
                    category: self.text(4, cx),
                    repeat,
                    ..base
                };
                agenda::calendar_entry(event).map(|e| Submit::Event(Box::new(e))).map_err(|e| e.to_string())
            }
            Kind::Backup => {
                let (a, b) = (self.raw(0, cx), self.raw(1, cx));
                if a.chars().count() < 10 || a.chars().count() > 256 {
                    return Err("La phrase secrète doit faire entre 10 et 256 caractères".into());
                }
                if a != b {
                    return Err("Les deux phrases ne sont pas identiques".into());
                }
                Ok(Submit::Backup { passphrase: a, hours: HOURS[self.repeat.min(2)].0 })
            }
            Kind::Restore => {
                let passphrase = self.raw(0, cx);
                if passphrase.is_empty() {
                    return Err("Écris la phrase secrète de cette sauvegarde".into());
                }
                Ok(Submit::Restore { passphrase })
            }
            Kind::Capture => {
                let text = self.text(0, cx);
                if text.is_empty() {
                    return Err("Écris ton idée avant de l’envoyer".into());
                }
                Ok(Submit::Capture { text })
            }
        }
    }

    pub fn set_field(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        if let Some((_, e)) = self.fields.get(i) {
            e.update(cx, |e, cx| e.set_text(text, cx));
        }
    }

    pub fn submit(&mut self, cx: &mut Context<Self>) {
        match self.build(cx) {
            Ok(s) => cx.emit(FormEvent::Submit(s)),
            Err(e) => {
                self.error = Some(e.into());
                cx.notify();
            }
        }
    }

    fn title(&self) -> SharedString {
        match &self.kind {
            Kind::NewNote => "Nouvelle note".into(),
            Kind::Rename { .. } => "Renommer ou déplacer".into(),
            Kind::Trash { title, .. } => format!("Mettre « {title} » à la corbeille").into(),
            Kind::Event { existing: Some(_), .. } => "Modifier le rendez-vous".into(),
            Kind::Event { .. } => "Nouveau rendez-vous".into(),
            Kind::Capture => "Capture rapide".into(),
            Kind::Backup => "Activer les sauvegardes chiffrées".into(),
            Kind::Restore => "Restaurer une sauvegarde".into(),
        }
    }

    fn confirm_label(&self) -> &'static str {
        match self.kind {
            Kind::NewNote => "Créer",
            Kind::Rename { .. } => "Renommer",
            Kind::Trash { .. } => "Mettre à la corbeille",
            Kind::Event { .. } => "Enregistrer",
            Kind::Capture => "Garder l’idée",
            Kind::Backup => "Choisir le dossier",
            Kind::Restore => "Choisir la sauvegarde",
        }
    }
}

/// Heure saisie librement (« 9 », « 9h », « 9h30 », « 9:30 ») au format `HH:MM` de la 0.8.3.
pub fn clock(input: &str) -> Option<String> {
    let s = input.trim().to_lowercase().replace(['h', '.'], ":");
    let (h, m) = match s.split_once(':') {
        Some((h, m)) => (h.trim(), if m.trim().is_empty() { "0" } else { m.trim() }),
        None if s.len() == 4 => (&s[..2], &s[2..]),
        None => (s.as_str(), "0"),
    };
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("rv-{n:x}")
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        if !self.focused_once {
            self.focused_once = true;
            match self.fields.first() {
                Some((_, e)) => window.focus(&e.focus_handle(cx), cx),
                None => window.focus(&self.focus, cx),
            }
        }
        let mut body = div().flex().flex_col().gap(space::S4);
        match &self.kind {
            Kind::Trash { .. } => {
                body = body.child(
                    div()
                        .text_size(px(14.))
                        .text_color(t.text_secondary)
                        .child("Une copie est gardée dans le dossier Recupérations. Tu pourras aussi la retrouver dans la corbeille Windows."),
                );
            }
            Kind::Backup => {
                body = body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(
                    "Chaque copie est chiffrée avec cette phrase. Sans elle, personne ne peut la lire, toi compris : garde-la dans un endroit sûr.",
                ));
            }
            Kind::Restore => {
                body = body.child(div().text_size(px(14.)).text_color(t.text_secondary).child(
                    "La sauvegarde est déchiffrée dans un nouveau dossier Asterelle-Restauration. Ton coffre actuel n’est pas touché.",
                ));
            }
            Kind::Rename { .. } => {
                body = body.child(div().text_size(px(13.)).text_color(t.text_muted).child("Les liens [[…]] vers cette note gardent son titre : change le titre seulement si tu les mets à jour"));
            }
            _ => {}
        }
        for (label, editor) in &self.fields {
            body = body.child(field(label.clone(), editor.clone(), cx));
        }
        if matches!(self.kind, Kind::Event { .. }) {
            let mut row = div().flex().gap(space::S2);
            for (i, (_, label)) in REPEATS.iter().enumerate() {
                let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                row = row.child(button(("repetition", i), *label, kind, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.repeat = i;
                    cx.notify();
                })));
            }
            body = body.child(row);
        }
        if matches!(self.kind, Kind::Backup) {
            let mut row = div().flex().gap(space::S2);
            for (i, (_, label)) in HOURS.iter().enumerate() {
                let kind = if i == self.repeat { ButtonKind::Secondary } else { ButtonKind::Ghost };
                row = row.child(button(("frequence", i), *label, kind, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.repeat = i;
                    cx.notify();
                })));
            }
            body = body.child(row);
        }
        if let Some(error) = &self.error {
            body = body.child(div().text_size(px(13.)).text_color(t.negative).child(error.clone()));
        }
        let mut actions = vec![button("annuler", "Annuler", ButtonKind::Ghost, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(FormEvent::Close))).into_any_element()];
        if let Kind::Event { existing: Some(e), .. } = &self.kind {
            let id = e.id.clone();
            actions.insert(
                0,
                button("supprimer", "Supprimer", ButtonKind::Ghost, cx)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(FormEvent::Submit(Submit::DeleteEvent(id.clone())))))
                    .into_any_element(),
            );
        }
        actions.push(button("valider", self.confirm_label(), ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.submit(cx))).into_any_element());
        div()
            .id("formulaire")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &Newline, _, cx| this.submit(cx)))
            .when(matches!(self.kind, Kind::Trash { .. }), |d| d.on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "enter" {
                    this.submit(cx);
                }
            })))
            .child(sheet_layout(self.title(), body, actions, cx))
    }
}

/// Taille de la feuille d’un formulaire.
pub fn size(kind: &Kind) -> (f32, f32) {
    match kind {
        Kind::Trash { .. } => (520., 280.),
        Kind::Capture => (560., 260.),
        Kind::Rename { .. } => (560., 320.),
        Kind::NewNote => (560., 340.),
        Kind::Event { .. } => (600., 640.),
        Kind::Backup => (600., 460.),
        Kind::Restore => (560., 320.),
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn hours_are_read_the_way_people_type_them() {
        assert_eq!(clock("9").as_deref(), Some("09:00"));
        assert_eq!(clock("9h").as_deref(), Some("09:00"));
        assert_eq!(clock("9h30").as_deref(), Some("09:30"));
        assert_eq!(clock("14:05").as_deref(), Some("14:05"));
        assert_eq!(clock("0930").as_deref(), Some("09:30"));
        assert_eq!(clock("25h"), None);
        assert_eq!(clock("midi"), None);
    }
}
