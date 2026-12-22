//! Jeu exporté depuis l’Atelier 2D : une page HTML jouable seule (`gy`) et le dossier pour
//! Windows (`hy`). La page `assets/jeu.html` est celle de la 0.8.2, avec trois repères à remplir.

use serde_json::json;

use crate::game_guide::escape;
use crate::levels::Level;

const PAGE: &str = include_str!("../assets/jeu.html");

/// Page jouable ; `first` : identifiant du niveau ouvert au départ.
pub fn html(title: &str, levels: &[(String, &Level)], first: Option<&str>) -> String {
    let records: Vec<_> = levels.iter().map(|(t, l)| json!({ "title": t, "level": l.to_json() })).collect();
    let records = json!(records).to_string().replace('<', "\\u003c");
    let start = first.and_then(|id| levels.iter().position(|(_, l)| l.id == id)).unwrap_or(0);
    // Les niveaux en dernier : leur contenu ne doit pas être pris pour un repère.
    PAGE.replace("@@TITRE@@", &escape(title)).replace("@@DEPART@@", &start.to_string()).replacen("@@NIVEAUX@@", &records, 1)
}

/// Archive avec la page, un lanceur et un court guide.
pub fn windows_zip(title: &str, levels: &[(String, &Level)], first: Option<&str>) -> anyhow::Result<Vec<u8>> {
    let guide = [
        title,
        "",
        "1. Clique droit sur le ZIP et choisis Extraire tout.",
        "2. Dans le dossier extrait, double-clique sur Lancer le jeu.cmd. Tu peux aussi ouvrir Jeu.html.",
        "3. Le jeu s’ouvre dans le navigateur de Windows. Le fichier contient les niveaux, les commandes et les ressources du jeu.",
        "",
        "Pour partager le jeu, envoie le ZIP complet. Les points de retour et les réglages se conservent dans le navigateur lorsque celui-ci autorise le stockage des fichiers locaux.",
    ];
    asterelle_core::zip::stored(&[
        ("Jeu.html".into(), html(title, levels, first).into_bytes()),
        ("Lancer le jeu.cmd".into(), b"@echo off\r\nstart \"\" \"%~dp0Jeu.html\"\r\n".to_vec()),
        ("Guide de jeu.txt".into(), format!("\u{feff}{}", guide.join("\r\n")).into_bytes()),
    ])
}

/// Nom de fichier proposé : les signes refusés par Windows deviennent des tirets.
pub fn file_name(title: &str, windows: bool) -> String {
    let safe: String = title.chars().map(|c| if c.is_control() || "<>:\"|?*\\/".contains(c) { '-' } else { c }).collect();
    if windows { format!("{safe} - Windows.zip") } else { format!("{safe}.html") }
}
