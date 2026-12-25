//! Langue de l’interface (`language-packs.mjs` de la 0.8.2) : le français est la langue source,
//! un fichier JSON `{locale, name, strings}` traduit les libellés rencontrés à l’identique.
//! Le contenu du coffre (notes, titres, champs) ne passe jamais par ici.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use gpui::{App, Global, SharedString};
use serde_json::{Map, Value, json};

pub const SOURCE: &str = "fr";
/// Taille d’un fichier de langue.
pub const FILE_BYTES: usize = 2_000_000;
/// Langues importées gardées.
pub const KEPT: usize = 20;
const LABEL: usize = 1800;
const ENTRIES: usize = 10_000;

/// Une langue de l’interface.
#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub locale: String,
    pub name: String,
    pub strings: BTreeMap<String, String>,
}

impl Pack {
    /// `languagePack` : vérifie un fichier de langue.
    pub fn read(v: &Value) -> Result<Self, &'static str> {
        const SHAPE: &str = "Choisis un fichier JSON avec locale, name et strings.";
        const LABELS: &str = "Le fichier contient des libellés invalides.";
        let locale = v["locale"].as_str().filter(|l| is_locale(l)).ok_or(SHAPE)?;
        let name = v["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).ok_or(SHAPE)?;
        let rows = v["strings"].as_object().ok_or(SHAPE)?;
        if rows.len() > ENTRIES {
            return Err(LABELS);
        }
        let long = |s: &str| s.encode_utf16().count() > LABEL;
        let strings = rows
            .iter()
            .map(|(k, v)| v.as_str().filter(|v| !k.trim().is_empty() && !long(k) && !long(v)).map(|v| (k.clone(), v.to_owned())))
            .collect::<Option<_>>()
            .ok_or(LABELS)?;
        Ok(Self { locale: locale.into(), name: name.chars().take(100).collect(), strings })
    }

    /// Fichier choisi par la personne.
    pub fn import(text: &str) -> Result<Self, &'static str> {
        if text.is_empty() || text.len() > FILE_BYTES {
            return Err("Choisis un fichier JSON de moins de 2 Mo.");
        }
        let pack = Self::read(&serde_json::from_str(text).map_err(|_| "Ce fichier JSON est illisible.")?)?;
        if pack.locale == SOURCE { Err("Le français est la langue source. Choisis un autre code de langue.") } else { Ok(pack) }
    }

    pub fn to_json(&self) -> Value {
        json!({ "locale": self.locale, "name": self.name, "strings": self.strings })
    }

    /// Anglais fourni avec l’application, à compléter par un fichier.
    pub fn english() -> Self {
        Self { locale: "en".into(), name: "English".into(), strings: ENGLISH.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect() }
    }
}

/// `xx`, `xxx`, suivis de zéro à trois parties de 2 à 8 signes.
fn is_locale(s: &str) -> bool {
    let mut parts = s.split('-');
    let first = parts.next().is_some_and(|p| (2..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphabetic()));
    let rest: Vec<&str> = parts.collect();
    first && rest.len() <= 3 && rest.iter().all(|p| (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Langue montrée et libellés rencontrés depuis l’ouverture.
pub struct Language {
    pub locale: String,
    strings: HashMap<String, SharedString>,
    seen: Arc<Mutex<BTreeSet<SharedString>>>,
}

impl Global for Language {}

impl Language {
    /// Montre une langue ; `None` revient au français.
    pub fn show(pack: Option<&Pack>, cx: &mut App) {
        let seen = cx.try_global::<Self>().map(|l| l.seen.clone()).unwrap_or_default();
        let strings = pack.map(|p| p.strings.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.trim().to_owned(), v.clone().into())).collect()).unwrap_or_default();
        cx.set_global(Self { locale: pack.map_or(SOURCE, |p| &p.locale).to_owned(), strings, seen });
        cx.refresh_windows();
    }

    /// Libellés rencontrés, dans l’ordre, avec leur traduction.
    pub fn labels(cx: &App) -> Vec<(SharedString, Option<SharedString>)> {
        let Some(l) = cx.try_global::<Self>() else { return vec![] };
        let seen = l.seen.lock().unwrap();
        seen.iter().map(|s| (s.clone(), l.strings.get(s.as_ref()).cloned())).collect()
    }

    /// Fichier à traduire : chaque libellé rencontré, avec sa traduction si elle existe.
    pub fn template(cx: &App) -> String {
        let strings: Map<String, Value> = Self::labels(cx).into_iter().map(|(k, v)| (k.to_string(), v.map_or(String::new(), |v| v.to_string()).into())).collect();
        serde_json::to_string_pretty(&json!({ "name": "Langue à traduire", "locale": "xx", "strings": strings })).unwrap_or_default()
    }
}

/// Un libellé de l’interface dans la langue choisie.
pub fn tr(label: impl Into<SharedString>, cx: &App) -> SharedString {
    let label = label.into();
    let Some(l) = cx.try_global::<Language>() else { return label };
    let key = label.trim();
    if key.len() > LABEL || !key.chars().any(char::is_alphabetic) {
        return label;
    }
    if let Ok(mut seen) = l.seen.lock()
        && seen.len() < ENTRIES
        && !seen.contains(key)
    {
        seen.insert(key.to_owned().into());
    }
    match l.strings.get(key) {
        Some(text) if key.len() == label.len() => text.clone(),
        Some(text) => label.replacen(key, text, 1).into(),
        None => label,
    }
}

const ENGLISH: [(&str, &str); 60] = [
    ("Accueil", "Home"),
    ("Bureau", "Desk"),
    ("Notes", "Notes"),
    ("Atlas", "Atlas"),
    ("Agenda", "Calendar"),
    ("Journal", "Journal"),
    ("Coworking", "Coworking"),
    ("Assistant", "Assistant"),
    ("Espaces", "Spaces"),
    ("Projets", "Projects"),
    ("Mémoire", "Memory"),
    ("Rechercher", "Search"),
    ("Réglages", "Settings"),
    ("Exporter", "Export"),
    ("Fermer", "Close"),
    ("Annuler", "Cancel"),
    ("Modifier", "Edit"),
    ("Retirer", "Remove"),
    ("Revenir", "Back"),
    ("Créer un projet", "Create a project"),
    ("Nouveau projet", "New project"),
    ("Nouvelle note", "New note"),
    ("Mon atelier", "My workshop"),
    ("Mes projets", "My projects"),
    ("À portée de main", "Quick actions"),
    ("Notes récentes", "Recent notes"),
    ("Ouvrir les notes", "Open notes"),
    ("Ouvrir la note", "Open the note"),
    ("Coffre", "Vault"),
    ("Coffre local", "Local vault"),
    ("Revenir à l’atelier", "Back to the workshop"),
    ("Premiers pas", "Getting started"),
    ("Choisir un coffre", "Choose a vault"),
    ("Aperçu", "Preview"),
    ("Ouvrir un dossier Markdown", "Open a Markdown folder"),
    ("Capture rapide", "Quick capture"),
    ("Personnaliser Asterelle", "Customize Asterelle"),
    ("Fichiers", "Files"),
    ("Revenir au projet", "Back to the project"),
    ("Sauvegardes chiffrées", "Encrypted backups"),
    ("Récupérer le travail en cours", "Recover your work"),
    ("Enregistrer", "Save"),
    ("Supprimer", "Delete"),
    ("Créer mon projet", "Create my project"),
    ("Suivant", "Next"),
    ("Précédent", "Previous"),
    ("Terminer", "Finish"),
    ("Navigation au clavier", "Keyboard navigation"),
    ("Découvrir la mise à jour", "Explore the update"),
    ("Tables de données", "Data tables"),
    ("Outils des notes", "Note tools"),
    ("Revoir le guide pas à pas", "Open the step-by-step guide"),
    ("Vie quotidienne", "Everyday life"),
    ("Mon suivi", "My progress"),
    ("Atelier 2D", "2D workshop"),
    ("Ouvrir la scène 3D", "Open the 3D scene"),
    ("Travail d’équipe", "Team workspace"),
    ("Mise en page", "Page layout"),
    ("Langue de l’interface", "Interface language"),
    ("Langue affichée", "Displayed language"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_is_checked_before_it_is_used() {
        let ok = json!({ "locale": "pt-BR", "name": " Português ", "strings": { "Notes": "Notas" } });
        let pack = Pack::read(&ok).unwrap();
        assert_eq!((pack.name.as_str(), pack.strings["Notes"].as_str()), ("Português", "Notas"));
        assert_eq!(Pack::read(&pack.to_json()).unwrap(), pack);
        for bad in [
            json!({ "locale": "p", "name": "x", "strings": {} }),
            json!({ "locale": "pt-B", "name": "x", "strings": {} }),
            json!({ "locale": "pt", "name": " ", "strings": {} }),
            json!({ "locale": "pt", "name": "x", "strings": [] }),
            json!({ "locale": "pt", "name": "x", "strings": { "a": 1 } }),
            json!({ "locale": "pt", "name": "x", "strings": { " ": "a" } }),
            json!({ "locale": "pt", "name": "x", "strings": { "a": "é".repeat(1801) } }),
        ] {
            assert!(Pack::read(&bad).is_err(), "{bad}");
        }
        assert!(Pack::import(r#"{"locale":"fr","name":"x","strings":{}}"#).unwrap_err().contains("langue source"));
        assert!(Pack::import("{").is_err());
    }

    #[gpui::test]
    fn labels_change_language_and_are_collected(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(tr("Notes", cx), "Notes");
            Language::show(None, cx);
            assert_eq!(tr("Fermer", cx), "Fermer");
            Language::show(Some(&Pack::english()), cx);
            assert_eq!(tr("Fermer", cx), "Close");
            assert_eq!(tr("Fermer ", cx), "Close ");
            assert_eq!(tr("Une phrase absente", cx), "Une phrase absente");
            let labels = Language::labels(cx);
            assert_eq!(labels, vec![("Fermer".into(), Some("Close".into())), ("Une phrase absente".into(), None)]);
            let file: Value = serde_json::from_str(&Language::template(cx)).unwrap();
            assert_eq!((file["locale"].as_str(), file["strings"]["Fermer"].as_str(), file["strings"]["Une phrase absente"].as_str()), (Some("xx"), Some("Close"), Some("")));
        });
    }
}
