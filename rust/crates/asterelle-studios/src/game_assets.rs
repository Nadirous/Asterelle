//! « Ressources du jeu » de la 0.8.2 (`x7`, `b7`, `S7`, `C7`, `w7`, `scanAssets`) :
//! bibliothèque des images, modèles, sons, voix et animations d’un projet de jeu, avec
//! auteur, droits et justificatif, convention de noms et fichiers trouvés dans le dossier.

use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::carnet::{self, text};

static FENCE: LazyLock<Regex> = LazyLock::new(|| carnet::fence(NAME));
static SNAKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:_[a-z0-9]+)*$").expect("snake"));
static KEBAB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)*$").expect("kebab"));
static EXTENSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.[a-z0-9]+$").expect("extension"));
const NAME: &str = "asterelle-game-assets";

pub const UNREADABLE: &str = "Le bloc des ressources est illisible. Ouvre la note du projet pour le corriger.";
pub const BAD_LINK: &str = "Utilise un lien HTTPS pour la source ou le justificatif.";
pub const INCOMPLETE: &str = "Indique le nom, le type et l’état de la ressource.";
pub const MAX_ITEMS: usize = 500;

/// Types de ressources (`f7`).
pub const TYPES: [(&str, &str); 5] = [("image", "Image"), ("model", "Modèle 3D"), ("sound", "Son"), ("voice", "Voix"), ("animation", "Animation")];
/// États (`p7`).
pub const STAGES: [(&str, &str); 5] =
    [("needed", "À créer"), ("making", "En création"), ("review", "À relire"), ("approved", "Validé"), ("integrated", "Intégré")];
/// Conventions de noms (`m7`).
pub const SCHEMES: [(&str, &str); 3] = [("none", "Libre"), ("snake", "nom_en_minuscules"), ("kebab", "nom-avec-tirets")];

/// Champs du formulaire « Ajouter une ressource » (type et état sont des listes).
pub const FIELDS: [carnet::Field; 10] = {
    use carnet::{FieldKind as K, f};
    [
        f("title", "Nom", K::Text(120), true),
        f("type", "Type de ressource", K::Choice(&TYPES), true),
        f("stage", "État", K::Choice(&STAGES), true),
        f("scene", "Scène ou zone", K::Text(100), false),
        f("author", "Créateur ou attribution", K::Text(100), false),
        f("source", "Lien vers la source", K::Url, false),
        f("rights", "Droits et conditions de réutilisation", K::Text(190), false),
        f("proof", "Lien vers la licence ou le justificatif", K::Url, false),
        f("cue", "Moment ou déclencheur du son", K::Text(125), false),
        f("details", "Notes", K::Long(500), false),
    ]
};

/// Champs de « Convention de noms ».
pub const CONVENTION: [carnet::Field; 2] = {
    use carnet::{FieldKind as K, f};
    [f("scheme", "Format des noms", K::Choice(&SCHEMES), true), f("prefix", "Préfixe facultatif", K::Text(24), false)]
};

/// Extensions reconnues dans le dossier du projet : type de ressource.
const MEDIA: [(&str, &str); 16] = [
    ("png", "image"),
    ("jpg", "image"),
    ("jpeg", "image"),
    ("webp", "image"),
    ("avif", "image"),
    ("wav", "sound"),
    ("mp3", "sound"),
    ("ogg", "sound"),
    ("m4a", "sound"),
    ("fbx", "model"),
    ("obj", "model"),
    ("glb", "model"),
    ("gltf", "model"),
    ("blend", "model"),
    ("rbxm", "model"),
    ("rbxmx", "model"),
];

pub fn book_path(folder: &str) -> String {
    format!("{folder}/Ressources du jeu.md")
}

/// `v7`.
pub fn fresh() -> Value {
    json!({"version": 1, "scheme": "none", "prefix": "", "items": []})
}

fn known(list: &[(&str, &str)], v: &Value) -> bool {
    v.as_str().is_some_and(|k| list.iter().any(|(x, _)| *x == k))
}

/// `y7` : lien HTTPS ou vide.
pub fn link(v: Option<&Value>) -> Result<String, String> {
    carnet::link(v).map_err(|_| BAD_LINK.to_owned())
}

/// `b7` : ressource normalisée.
pub fn item(e: &Value) -> Result<Value, String> {
    let g = |k: &str| e.get(k);
    let title = text(g("title"), 120);
    if title.is_empty() || !known(&TYPES, &e["type"]) || !known(&STAGES, &e["stage"]) {
        return Err(INCOMPLETE.into());
    }
    let mut out = Map::new();
    out.insert("id".into(), json!(text(g("id"), 64)));
    out.insert("title".into(), json!(title));
    out.insert("type".into(), e["type"].clone());
    out.insert("stage".into(), e["stage"].clone());
    out.insert("scene".into(), json!(text(g("scene"), 100)));
    out.insert("kind".into(), json!(text(g("kind"), 20)));
    out.insert("path".into(), json!(text(g("path"), 500)));
    out.insert("source".into(), json!(link(Some(&json!(text(g("source"), 500))))?));
    out.insert("author".into(), json!(text(g("author"), 100)));
    out.insert("rights".into(), json!(text(g("rights"), 190)));
    out.insert("proof".into(), json!(link(Some(&json!(text(g("proof"), 500))))?));
    out.insert("cue".into(), json!(text(g("cue"), 125)));
    out.insert("details".into(), json!(text(g("details"), 500)));
    Ok(Value::Object(out))
}

/// `x7` : bibliothèque lue dans la note (vide si le bloc manque).
pub fn read(note: &str) -> Result<Value, &'static str> {
    let Some(m) = FENCE.captures(note) else { return Ok(fresh()) };
    let parsed: Value = serde_json::from_str(&m[1]).map_err(|_| UNREADABLE)?;
    let items = parsed["items"].as_array().ok_or(UNREADABLE)?;
    if parsed["version"] != 1 || items.len() > MAX_ITEMS || !known(&SCHEMES, &parsed["scheme"]) {
        return Err(UNREADABLE);
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in items {
        let it = item(raw).map_err(|_| UNREADABLE)?;
        let id = it["id"].as_str().unwrap_or("").to_owned();
        if id.is_empty() || !seen.insert(id) {
            return Err(UNREADABLE);
        }
        out.push(it);
    }
    Ok(json!({"version": 1, "scheme": parsed["scheme"], "prefix": text(parsed.get("prefix"), 24), "items": out}))
}

/// `S7`.
pub fn write(note: &str, book: &Value) -> String {
    carnet::write(&FENCE, NAME, note, book)
}

/// Enregistre une ressource (fusionnée avec la fiche existante de même `id`).
pub fn save(book: &Value, fields: &carnet::Fields, fresh_id: impl FnOnce() -> String) -> Result<Value, String> {
    let items = book["items"].as_array().map_or(&[][..], Vec::as_slice);
    let id = fields.get("id").and_then(Value::as_str).unwrap_or("");
    let existing = (!id.is_empty()).then(|| items.iter().find(|x| x["id"] == id)).flatten();
    let mut merged = existing.cloned().unwrap_or_else(|| json!({}));
    for (k, v) in fields {
        merged[k.as_str()] = v.clone();
    }
    merged["id"] = Value::String(match existing {
        Some(_) => id.to_owned(),
        None => fresh_id(),
    });
    let it = item(&merged)?;
    if existing.is_none() && items.len() >= MAX_ITEMS {
        return Err("La bibliothèque contient déjà 500 ressources.".into());
    }
    let mut out = book.clone();
    out["items"] = Value::Array(match existing {
        Some(_) => items.iter().map(|x| if x["id"] == it["id"] { it.clone() } else { x.clone() }).collect(),
        None => items.iter().cloned().chain(std::iter::once(it)).collect(),
    });
    Ok(out)
}

/// Enregistre la convention de noms (un format inconnu ne change rien).
pub fn save_convention(book: &Value, fields: &carnet::Fields) -> Value {
    let scheme = fields.get("scheme").cloned().unwrap_or(Value::Null);
    if !known(&SCHEMES, &scheme) {
        return book.clone();
    }
    let mut out = book.clone();
    out["scheme"] = scheme;
    out["prefix"] = json!(text(fields.get("prefix"), 24));
    out
}

/// `C7` : le nom du fichier (ou de la ressource) suit-il la convention ?
pub fn conforms(it: &Value, book: &Value) -> bool {
    let path = it["path"].as_str().unwrap_or("");
    let last = path.rsplit('/').next().filter(|x| !x.is_empty()).unwrap_or_else(|| it["title"].as_str().unwrap_or(""));
    let name = EXTENSION.replace(last, "");
    let prefix = book["prefix"].as_str().unwrap_or("");
    if !prefix.is_empty() && !name.starts_with(prefix) {
        return false;
    }
    match book["scheme"].as_str() {
        Some("snake") => SNAKE.is_match(&name),
        Some("kebab") => KEBAB.is_match(&name),
        _ => true,
    }
}

/// `_7` : sans accents ni casse.
pub fn fold(v: &str) -> String {
    v.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// Filtres de la bibliothèque.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub query: String,
    pub kind: String,
    pub scene: String,
}

impl Filter {
    /// Une ressource (ou un fichier trouvé) passe-t-elle les filtres ?
    pub fn keeps(&self, it: &Value) -> bool {
        let words: Vec<String> = fold(self.query.trim()).split_whitespace().map(str::to_owned).collect();
        let kind = it["type"].as_str().unwrap_or("");
        let typed = self.kind.is_empty() || kind == self.kind || (kind == "sound" && self.kind == "voice");
        let scene = self.scene.is_empty() || fold(it["scene"].as_str().unwrap_or("")).contains(&fold(&self.scene));
        let hay = fold(
            &["title", "path", "author", "rights", "cue", "details"]
                .iter()
                .filter_map(|k| it[*k].as_str().filter(|x| !x.is_empty()))
                .collect::<Vec<_>>()
                .join(" "),
        );
        typed && scene && words.iter().all(|w| hay.contains(w.as_str()))
    }
}

/// Ressources filtrées rangées par scène (« Sans scène »), dans l’ordre d’apparition.
pub fn groups<'a>(book: &'a Value, filter: &Filter) -> Vec<(String, Vec<&'a Value>)> {
    let mut out: Vec<(String, Vec<&Value>)> = Vec::new();
    for it in book["items"].as_array().into_iter().flatten().filter(|x| filter.keeps(x)) {
        let scene = it["scene"].as_str().filter(|x| !x.is_empty()).unwrap_or("Sans scène").to_owned();
        match out.iter_mut().find(|(s, _)| *s == scene) {
            Some((_, list)) => list.push(it),
            None => out.push((scene, vec![it])),
        }
    }
    out
}

/// Fichiers trouvés qui ne sont pas encore dans la bibliothèque et passent les filtres.
pub fn loose<'a>(book: &Value, files: &'a [Value], filter: &Filter) -> Vec<&'a Value> {
    let known: HashSet<&str> = book["items"].as_array().into_iter().flatten().filter_map(|x| x["path"].as_str()).filter(|p| !p.is_empty()).collect();
    files.iter().filter(|f| !known.contains(f["path"].as_str().unwrap_or("")) && filter.keeps(f)).collect()
}

/// `w7` : fichiers manquants et crédits ; `files` absent quand le dossier n’a pas été lu.
pub fn audit(items: &[Value], build: &str, files: Option<&[String]>) -> (Vec<(String, String)>, bool) {
    let have: Option<HashSet<&str>> = files.map(|f| f.iter().map(String::as_str).collect());
    let mut missing = Vec::new();
    if let Some(h) = &have
        && !build.is_empty()
        && !h.contains(build)
    {
        missing.push(("Version jouable".to_owned(), build.to_owned()));
    }
    for it in items {
        let s = |k: &str| it[k].as_str().unwrap_or("");
        if !s("path").is_empty() && have.as_ref().is_some_and(|h| !h.contains(s("path"))) {
            missing.push((s("title").to_owned(), s("path").to_owned()));
        } else if s("path").is_empty() && s("source").is_empty() && s("stage") != "needed" {
            missing.push((s("title").to_owned(), "Fichier ou source à renseigner".to_owned()));
        }
    }
    (missing, have.is_some())
}

/// « Exporter les crédits » : `Crédits du jeu.md`.
pub fn credits(book: &Value, project: &str) -> String {
    let mut parts = vec![format!("# Crédits · {project}")];
    for it in book["items"].as_array().into_iter().flatten() {
        let s = |k: &str| it[k].as_str().unwrap_or("");
        let lines = [
            format!("## {}", s("title")),
            format!("Type et état · {} · {}", carnet::label(&TYPES, s("type")), carnet::label(&STAGES, s("stage"))),
            format!("Attribution · {}", if s("author").is_empty() { "À renseigner" } else { s("author") }),
            format!("Droits · {}", if s("rights").is_empty() { "À vérifier" } else { s("rights") }),
            if s("source").is_empty() { String::new() } else { format!("Source · {}", s("source")) },
            if s("proof").is_empty() { String::new() } else { format!("Justificatif · {}", s("proof")) },
            if s("scene").is_empty() { String::new() } else { format!("Scène · {}", s("scene")) },
        ];
        parts.push(lines.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n\n"));
    }
    format!("{}\n", parts.join("\n\n"))
}

/// Type de ressource d’une extension (`mediaTypes`).
pub fn media_type(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_str()?.to_lowercase();
    MEDIA.iter().find(|(e, _)| *e == ext).map(|(_, t)| *t)
}

/// Ordre `localeCompare(…, 'fr')` simplifié : sans accents ni casse, puis octets.
fn collate(a: &str, b: &str) -> std::cmp::Ordering {
    fold(a).cmp(&fold(b)).then_with(|| a.cmp(b))
}

/// `scanAssets` : médias du dossier du projet (800 fichiers, 150 dossiers au plus), chemins
/// relatifs au coffre ; les dossiers cachés, les liens et les chemins refusés sont ignorés.
pub fn scan(root: &Path, folder: &str) -> Vec<Value> {
    scan_with(root, folder, media_type)
}

/// Tous les fichiers du dossier (`scanProjectFiles`).
pub fn scan_files(root: &Path, folder: &str) -> Vec<Value> {
    scan_with(root, folder, |_| Some("file"))
}

/// Versions jouables du dossier (`scanAssets(…, true)` : `.rbxl`, `.rbxlx`, `.html`, `.zip`).
pub fn scan_builds(root: &Path, folder: &str) -> Vec<Value> {
    scan_with(root, folder, |p| {
        let ext = Path::new(p).extension()?.to_str()?.to_lowercase();
        ["rbxl", "rbxlx", "html", "zip"].contains(&ext.as_str()).then_some("build")
    })
}

fn scan_with(root: &Path, folder: &str, classify: impl Fn(&str) -> Option<&'static str>) -> Vec<Value> {
    let mut pending = vec![root.join(folder)];
    let mut files = Vec::new();
    let mut visited = 0;
    while !pending.is_empty() && files.len() < 800 && visited < 150 {
        let dir = pending.remove(0);
        if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        visited += 1;
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            let path = entry.path();
            let Ok(short) = path.strip_prefix(root) else { continue };
            let short = short.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
            if asterelle_core::disk::validate_path(&short, false).is_err() {
                continue;
            }
            if kind.is_dir() && short.split('/').count() < 8 && pending.len() < 200 {
                pending.push(path.clone());
            }
            let Some(t) = kind.is_file().then(|| classify(&short)).flatten() else { continue };
            files.push(json!({"path": short, "title": name, "type": t}));
            if files.len() == 800 {
                break;
            }
        }
    }
    files.sort_by(|a, b| collate(a["path"].as_str().unwrap_or(""), b["path"].as_str().unwrap_or("")));
    files
}
