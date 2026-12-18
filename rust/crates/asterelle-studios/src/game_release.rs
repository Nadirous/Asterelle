//! « Sortie du jeu » de la 0.8.2 (`PC`, `FC`, `IC`, `LC`, `zC`, `BC`, `VC`, `HC`, `qC`) :
//! bloc `asterelle-game-release` de la note `Sortie du jeu.md` avec la fiche de présentation,
//! les plateformes visées, le calendrier des mises à jour et le plan d’accessibilité, plus la
//! préparation Steam, la fiche de disponibilité et les annonces.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::carnet::{self, Field, FieldKind as K, f, text};

static FENCE: LazyLock<Regex> = LazyLock::new(|| carnet::fence(NAME));
const NAME: &str = "asterelle-game-release";

pub const UNREADABLE: &str = "Le bloc de sortie du jeu est illisible. Ouvre la note du projet pour le corriger.";
pub const BAD_URL: &str = "Choisis un lien HTTPS vers la version jouable.";
pub const FULL: &str = "Ce projet contient déjà 120 fiches de ce type.";
pub const MAX_ROWS: usize = 120;

/// Variantes de miniature (`DC`).
pub const MODES: [(&str, &str); 3] = [("full", "Plein cadre"), ("side", "Titre à gauche"), ("low", "Titre en bas")];
/// États de compatibilité et de contrôle (`OC`).
pub const STATES: [(&str, &str); 3] = [("todo", "À vérifier"), ("yes", "Compatible"), ("no", "À corriger")];
/// Domaines d’accessibilité (`kC`).
pub const AREAS: [(&str, &str); 6] = [
    ("controls", "Remappage des commandes"),
    ("subtitles", "Sous-titres"),
    ("contrast", "Lisibilité et contraste"),
    ("touch", "Commandes tactiles"),
    ("motion", "Mouvements et animations"),
    ("sound", "Alertes visuelles et sonores"),
];
/// Onglets (`$C`).
pub const TABS: [(&str, &str); 5] =
    [("kit", "Fiche de sortie"), ("steam", "Steam"), ("platforms", "Plateformes"), ("updates", "Mises à jour"), ("access", "Accessibilité")];
/// Guides Steamworks (`ew`).
pub const STEAM_LINKS: [(&str, &str, &str); 2] = [
    ("release", "Guide de sortie Steamworks", "https://partner.steamgames.com/doc/store/releasing?language=french"),
    ("upload", "Guide SteamPipe", "https://partner.steamgames.com/doc/sdk/uploading?language=french"),
];
/// Étapes de la sortie Steam (`tw`).
pub const STEAM: [(&str, &str, &str); 6] = [
    ("app", "Créer l’application dans Steamworks", "Termine Steam Direct et ouvre l’application de ton jeu."),
    ("store", "Préparer la page boutique", "Rassemble la description, les captures et les visuels demandés par Steamworks."),
    (
        "build",
        "Compiler une version du jeu",
        "Génère un exécutable avec Unity, Unreal ou le moteur du projet et lance-le localement. Un ZIP de l’Atelier 2D ouvre le jeu dans un navigateur.",
    ),
    ("depot", "Déposer le build sur SteamPipe", "Prépare les dépôts et associe le build à une branche de test."),
    ("test", "Tester depuis Steam", "Installe le build avec un compte de test et vérifie le lancement, les commandes et les sauvegardes."),
    ("review", "Faire valider la page et le build", "Soumets le contenu à Valve, puis termine la publication dans Steamworks après validation."),
];

/// Formulaire « Présentation du jeu » (miniature, icône et fichier jouable sont des listes).
pub const KIT_FIELDS: [Field; 9] = [
    f("title", "Titre du jeu", K::Text(80), true),
    f("summary", "Description courte", K::Long(340), false),
    f("version", "Nom de la version", K::Text(72), false),
    f("url", "Lien vers la version jouable", K::Text(500), false),
    f("instructions", "Instructions de prise en main", K::Long(2000), false),
    f("commands", "Commandes", K::Long(1200), false),
    f("notes", "Note de version", K::Long(2300), false),
    f("alternative", "Description de la miniature", K::Text(230), false),
    f("iconAlternative", "Description de l’icône", K::Text(230), false),
];
pub const PLATFORM_FIELDS: [Field; 5] = [
    f("name", "Plateforme", K::Text(80), true),
    f("input", "Commandes ou contrôleur", K::Text(100), true),
    f("resolution", "Résolution visée", K::Text(90), true),
    f("distribution", "Format de distribution", K::Text(140), true),
    f("state", "Compatibilité", K::Choice(&STATES), false),
];
pub const UPDATE_FIELDS: [Field; 4] = [
    f("version", "Version", K::Text(72), true),
    f("date", "Date prévue", K::Date, true),
    f("changes", "Changements et correctifs", K::Long(1500), true),
    f("announcement", "Brouillon d’annonce", K::Long(1200), false),
];
pub const ACCESS_FIELDS: [Field; 4] = [
    f("area", "Domaine", K::Choice(&AREAS), false),
    f("needs", "Besoin à couvrir", K::Long(450), true),
    f("test", "Essai à effectuer", K::Long(600), true),
    f("state", "Résultat du contrôle", K::Choice(&STATES), false),
];

/// Titre du formulaire d’une collection.
pub fn form_title(kind: &str) -> &'static str {
    match kind {
        "kit" => "Présentation du jeu",
        "platforms" => "Plateforme",
        "updates" => "Mise à jour",
        _ => "Contrôle d’accessibilité",
    }
}

pub fn book_path(folder: &str) -> String {
    format!("{folder}/Sortie du jeu.md")
}

fn id(v: Option<&Value>) -> String {
    text(v, 64)
}

fn pick(list: &[(&str, &str)], v: Option<&Value>, fallback: &str) -> String {
    v.and_then(Value::as_str).filter(|k| list.iter().any(|(x, _)| x == k)).unwrap_or(fallback).to_owned()
}

fn need(v: String, message: &str) -> Result<String, String> {
    if v.is_empty() { Err(message.to_owned()) } else { Ok(v) }
}

/// `NC` : lien HTTPS normalisé, ou vide.
fn url(v: Option<&Value>) -> Result<String, String> {
    carnet::link(v).map_err(|_| BAD_URL.to_owned())
}

/// `PC` : fiche de présentation.
pub fn kit(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    Ok(json!({
        "title": text(g("title"), 80),
        "summary": text(g("summary"), 340),
        "instructions": text(g("instructions"), 2000),
        "commands": text(g("commands"), 1200),
        "version": text(g("version"), 72),
        "notes": text(g("notes"), 2300),
        "url": url(g("url"))?,
        "build": text(g("build"), 500),
        "thumbnail": id(g("thumbnail")),
        "icon": id(g("icon")),
        "alternative": text(g("alternative"), 230),
        "iconAlternative": text(g("iconAlternative"), 230),
        "mode": pick(&MODES, g("mode"), "full"),
    }))
}

/// `FC` : plateforme visée.
pub fn platform(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    Ok(json!({
        "id": id(g("id")),
        "name": need(text(g("name"), 80), "Indique la plateforme.")?,
        "input": need(text(g("input"), 100), "Indique les commandes ou le contrôleur.")?,
        "resolution": need(text(g("resolution"), 90), "Indique la résolution cible.")?,
        "distribution": need(text(g("distribution"), 140), "Indique le format de distribution.")?,
        "state": pick(&STATES, g("state"), "todo"),
    }))
}

/// `IC` : mise à jour programmée.
pub fn update(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    let date = text(g("date"), 10);
    let shaped = date.len() == 10 && date.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return Err("Choisis une date de livraison.".into());
    }
    if chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_err() {
        return Err("Choisis une date de livraison valide.".into());
    }
    Ok(json!({
        "id": id(g("id")),
        "version": need(text(g("version"), 72), "Indique la version.")?,
        "date": date,
        "changes": need(text(g("changes"), 1500), "Indique les changements ou correctifs.")?,
        "announcement": text(g("announcement"), 1200),
    }))
}

/// `LC` : contrôle d’accessibilité.
pub fn access(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    Ok(json!({
        "id": id(g("id")),
        "area": pick(&AREAS, g("area"), "controls"),
        "needs": need(text(g("needs"), 450), "Indique le besoin à prendre en compte.")?,
        "test": need(text(g("test"), 600), "Indique comment vérifier ce besoin.")?,
        "state": pick(&STATES, g("state"), "todo"),
    }))
}

fn row(kind: &str, e: &Value) -> Result<Value, String> {
    match kind {
        "platforms" => platform(e),
        "updates" => update(e),
        _ => access(e),
    }
}

/// `RC` : fiche vide.
pub fn fresh() -> Value {
    json!({"version": 1, "kit": kit(&json!({})).expect("fiche vide"), "platforms": [], "updates": [], "access": []})
}

/// `zC` : carnet lu dans la note (vide si le bloc manque).
pub fn read(note: &str) -> Result<Value, &'static str> {
    let Some(m) = FENCE.captures(note) else { return Ok(fresh()) };
    let parsed: Value = serde_json::from_str(&m[1]).map_err(|_| UNREADABLE)?;
    if parsed["version"] != 1 || !truthy(&parsed["kit"]) {
        return Err(UNREADABLE);
    }
    let mut out = Map::new();
    out.insert("version".into(), json!(1));
    out.insert("kit".into(), kit(&parsed["kit"]).map_err(|_| UNREADABLE)?);
    for kind in ["platforms", "updates", "access"] {
        let list = parsed[kind].as_array().filter(|a| a.len() <= MAX_ROWS).ok_or(UNREADABLE)?;
        let rows: Vec<Value> = list.iter().map(|e| row(kind, e)).collect::<Result<_, _>>().map_err(|_| UNREADABLE)?;
        let ids: HashSet<&str> = rows.iter().filter_map(|r| r["id"].as_str()).collect();
        if rows.iter().any(|r| r["id"] == "") || ids.len() != rows.len() {
            return Err(UNREADABLE);
        }
        out.insert(kind.into(), Value::Array(rows));
    }
    Ok(Value::Object(out))
}

/// Valeur « vraie » au sens de JavaScript (pour `!e.kit`).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0. && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `BC` : remplace ou ajoute le bloc.
pub fn write(note: &str, book: &Value) -> String {
    carnet::write(&FENCE, NAME, note, book)
}

/// Enregistre la fiche de présentation (fusionnée avec l’existante).
pub fn save_kit(book: &Value, fields: &carnet::Fields) -> Result<Value, String> {
    let mut merged = book["kit"].clone();
    for (k, v) in fields {
        merged[k.as_str()] = v.clone();
    }
    let mut out = book.clone();
    out["kit"] = kit(&merged)?;
    Ok(out)
}

/// Enregistre une plateforme, une mise à jour ou un contrôle (`submit`).
pub fn save(book: &Value, kind: &str, fields: &carnet::Fields, fresh_id: impl FnOnce() -> String) -> Result<Value, String> {
    let list = book[kind].as_array().map_or(&[][..], Vec::as_slice);
    let current = fields.get("id").and_then(Value::as_str).filter(|x| !x.is_empty()).and_then(|x| list.iter().find(|r| r["id"] == x));
    if current.is_none() && list.len() >= MAX_ROWS {
        return Err(FULL.into());
    }
    let mut raw = Value::Object(fields.clone());
    raw["id"] = json!(current.map_or_else(fresh_id, |r| r["id"].as_str().unwrap_or("").to_owned()));
    let next = row(kind, &raw)?;
    let rows: Vec<Value> = match current {
        Some(c) => list.iter().map(|r| if r["id"] == c["id"] { next.clone() } else { r.clone() }).collect(),
        None => list.iter().cloned().chain(std::iter::once(next)).collect(),
    };
    let mut out = book.clone();
    out[kind] = Value::Array(rows);
    Ok(out)
}

/// Variante de miniature choisie.
pub fn choose_mode(book: &Value, mode: &str) -> Option<Value> {
    MODES.iter().any(|(k, _)| *k == mode).then(|| {
        let mut out = book.clone();
        out["kit"]["mode"] = json!(mode);
        out
    })
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// `VC` : fiche de disponibilité en Markdown.
pub fn availability(kit: &Value, platforms: &[Value]) -> String {
    let title = if s(kit, "title").is_empty() { "Fiche de disponibilité" } else { s(kit, "title") };
    let mut parts = vec![format!("# {title}"), s(kit, "summary").to_owned()];
    if !s(kit, "version").is_empty() {
        parts.push(format!("Version · {}", s(kit, "version")));
    }
    if !s(kit, "url").is_empty() {
        parts.push(format!("## Accéder au jeu\n\n{}", s(kit, "url")));
    }
    if !platforms.is_empty() {
        let lines: Vec<String> = platforms
            .iter()
            .map(|p| {
                format!(
                    "- {} · {} · {} · {} · {}",
                    s(p, "name"),
                    carnet::label(&STATES, s(p, "state")),
                    s(p, "input"),
                    s(p, "resolution"),
                    s(p, "distribution")
                )
            })
            .collect();
        parts.push(format!("## Plateformes\n\n{}", lines.join("\n")));
    }
    if !s(kit, "instructions").is_empty() {
        parts.push(format!("## Prise en main\n\n{}", s(kit, "instructions")));
    }
    if !s(kit, "commands").is_empty() {
        parts.push(format!("## Commandes\n\n{}", s(kit, "commands")));
    }
    parts.retain(|p| !p.is_empty());
    parts.join("\n\n") + "\n"
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `String.prototype.slice(0, n)` en unités UTF-16.
fn slice16(s: &str, n: isize) -> String {
    let n = n.max(0) as usize;
    let units: Vec<u16> = s.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

/// `HC` : annonce d’une mise à jour (2 000 caractères au plus, limite des messages Discord).
pub fn announcement(project: &str, kit: &Value, update: &Value) -> String {
    let title = if s(kit, "title").is_empty() { project } else { s(kit, "title") };
    let head = format!("**{title} · {}**", s(update, "version"));
    let body = if s(update, "announcement").is_empty() { s(update, "changes") } else { s(update, "announcement") };
    let play = if s(kit, "url").is_empty() { String::new() } else { format!("\n\nJouer · {}", s(kit, "url")) };
    let room = 2000 - utf16_len(&head) as isize - utf16_len(&play) as isize - 2;
    format!("{head}\n\n{}{play}", slice16(body, room))
}

/// `qC` : contraste du titre sur la miniature (aucun texte en plein cadre).
pub fn contrast(mode: &str) -> Option<f64> {
    if mode == "full" {
        return None;
    }
    let lum = |c: [f64; 3]| {
        c.iter()
            .map(|v| v / 255.)
            .map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) })
            .zip([0.2126, 0.7152, 0.0722])
            .fold(0., |acc, (v, w)| acc + v * w)
    };
    let text = [255., 251., 245.];
    let ground = if mode == "side" { [35., 29., 56.] } else { [26., 20., 36.].map(|v| v * 0.6533613445378151 + 88.39285714285714) };
    Some((lum(text) + 0.05) / (lum(ground) + 0.05))
}

/// Éléments à livrer (`showTab('kit')`) : version jouable, commandes, miniature, icône, note.
/// `images` : identifiants des images du projet dont les droits sont renseignés.
pub fn checklist(kit: &Value, images: &[String]) -> [(bool, &'static str); 5] {
    let has = |k: &str| images.iter().any(|i| i == s(kit, k));
    [
        (!s(kit, "build").is_empty() || !s(kit, "url").is_empty(), "Version jouable"),
        (!s(kit, "commands").is_empty(), "Commandes"),
        (has("thumbnail"), "Image pour la miniature"),
        (has("icon"), "Image pour l’icône"),
        (!s(kit, "notes").is_empty() && !s(kit, "version").is_empty(), "Note de version"),
    ]
}

/// Images utilisables pour la miniature et l’icône : images du dossier dont les droits sont
/// renseignés dans « Ressources du jeu ».
pub fn images(assets: &Value, folder: &str) -> Vec<Value> {
    let prefix = format!("{folder}/");
    assets["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["type"] == "image" && !s(x, "rights").is_empty() && s(x, "path").starts_with(&prefix))
        .cloned()
        .collect()
}

/// Titres du texte de présentation dans l’ordre : un titre principal puis des sections qui ne
/// sautent pas de niveau.
pub fn reading_order(markdown: &str) -> bool {
    use pulldown_cmark::{Event, Parser, Tag};
    let levels: Vec<usize> = Parser::new(markdown)
        .filter_map(|e| match e {
            Event::Start(Tag::Heading { level, .. }) => Some(level as usize),
            _ => None,
        })
        .collect();
    levels.first() == Some(&1) && levels.windows(2).all(|w| w[1] > 1 && w[1] <= w[0] + 1)
}

/// « Contrôle d’accessibilité de la fiche » : libellé et constat.
pub fn audit(kit: &Value, platforms: &[Value], images: &[String]) -> Vec<(&'static str, String)> {
    let has = |k: &str| images.iter().any(|i| i == s(kit, k));
    let ratio = contrast(s(kit, "mode"));
    vec![
        (
            "Description de la miniature",
            if has("thumbnail") && !s(kit, "alternative").is_empty() { "Renseignée" } else { "À renseigner pour la miniature choisie." }.to_owned(),
        ),
        (
            "Description de l’icône",
            if has("icon") && !s(kit, "iconAlternative").is_empty() { "Renseignée" } else { "À renseigner pour l’image choisie." }.to_owned(),
        ),
        (
            "Ordre de lecture",
            if reading_order(&availability(kit, platforms)) {
                "Un titre principal suivi de sections dans l’ordre."
            } else {
                "Vérifie la hiérarchie des titres dans le texte de présentation."
            }
            .to_owned(),
        ),
        (
            "Contraste du titre sur la miniature",
            match ratio {
                None => "Aucun texte ajouté dans cette variante.".to_owned(),
                Some(r) => {
                    format!("{} pour 1 · {}", fr_one(r), if r >= 4.5 { "Contraste suffisant" } else { "À renforcer" })
                }
            },
        ),
    ]
}

/// Nombre français à une décimale au plus (`maximumFractionDigits: 1`).
fn fr_one(n: f64) -> String {
    let r = (n * 10.).round() / 10.;
    if r.fract() == 0. { format!("{}", r as i64) } else { format!("{r:.1}").replace('.', ",") }
}

/// « Exporter la checklist » : préparation Steam en Markdown.
pub fn steam_checklist(done: &[String]) -> String {
    let lines: Vec<String> =
        STEAM.iter().map(|(k, title, detail)| format!("- [{}] {title}\n  {detail}", if done.iter().any(|d| d == k) { "x" } else { " " })).collect();
    format!("# Préparer la sortie Steam\n\n{}", lines.join("\n"))
}

/// Progression de la préparation Steam (`steamProgress`).
pub fn steam_progress(done: &[String]) -> String {
    match STEAM.iter().find(|(k, _, _)| !done.iter().any(|d| d == k)) {
        Some((_, title, _)) => format!("{} sur {} · {title}", done.len(), STEAM.len()),
        None => "Toutes les étapes sont cochées.".into(),
    }
}

/// Mises à jour par date.
pub fn updates_by_date(book: &Value) -> Vec<Value> {
    let mut list = book["updates"].as_array().cloned().unwrap_or_default();
    list.sort_by(|a, b| s(a, "date").cmp(s(b, "date")));
    list
}

/// Fichiers manquants et licences à joindre (`w7`) : voir `game_assets::audit`.
pub fn missing_kit(kit: &Value) -> Option<&'static str> {
    let empty = |k: &str| s(kit, k).is_empty();
    (empty("title") || empty("summary") || empty("version") || empty("notes") || empty("commands") || (empty("build") && empty("url")))
        .then_some("Renseigne le titre, la description, la version jouable, les commandes et la note de version.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_progress_and_checklist_follow_the_steps() {
        let done = vec!["app".to_owned(), "store".to_owned()];
        assert_eq!(steam_progress(&done), "2 sur 6 · Compiler une version du jeu");
        let all: Vec<String> = STEAM.iter().map(|(k, _, _)| (*k).to_owned()).collect();
        assert_eq!(steam_progress(&all), "Toutes les étapes sont cochées.");
        let md = steam_checklist(&done);
        assert!(md.starts_with("# Préparer la sortie Steam\n\n- [x] Créer l’application dans Steamworks\n  Termine Steam Direct"));
        assert!(md.contains("- [ ] Tester depuis Steam"));
    }

    #[test]
    fn audit_reads_contrast_and_heading_order() {
        let mut kit = kit(&json!({"title": "Phare", "mode": "low", "thumbnail": "a", "alternative": "Phare de nuit"})).unwrap();
        let rows = audit(&kit, &[], &["a".to_owned()]);
        assert_eq!(rows[0].1, "Renseignée");
        assert_eq!(rows[1].1, "À renseigner pour l’image choisie.");
        assert_eq!(rows[2].1, "Un titre principal suivi de sections dans l’ordre.");
        assert_eq!(rows[3].1, "5,5 pour 1 · Contraste suffisant");
        kit["mode"] = json!("full");
        assert_eq!(audit(&kit, &[], &[])[3].1, "Aucun texte ajouté dans cette variante.");
        assert!(!reading_order("## Sans titre\n"));
        assert!(!reading_order("# A\n\n### Saut\n"));
    }
}
