//! Atelier Roblox Studio de la 0.8.2 (`roblox-project.mjs`) : note de configuration
//! `Studio Roblox.md` (une par place de test) avec un bloc `asterelle-roblox`, plugin Studio
//! et parcours prêt à importer.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-roblox[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static PLACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:0|[1-9][0-9]{0,19})$").expect("place"));
static MODULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9_]{0,47}$").expect("module"));
static SLOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Studio Roblox - ([1-9]\d{0,19})\.md$").expect("emplacement"));
static GAMES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/games/([1-9]\d{0,19})(?:/|$)").expect("jeux"));
static CREATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/dashboard/creations/experiences/\d+/places/([1-9]\d{0,19})(?:/|$)").expect("création"));

/// Longueur maximale du module Luau (unités UTF-16).
pub const MAX_SOURCE: usize = 60_000;
/// Nombre maximal de places de test par projet.
pub const MAX_PLACES: usize = 16;
pub const MAIN_LABEL: &str = "Place de test principale";

pub const BAD_PLACE: &str = "Choisis une place locale ou saisis l’identifiant ou le lien Roblox de la place de test.";
pub const BAD_LABEL: &str = "Donne un nom à la place de test, sur 72 caractères maximum.";
pub const BAD_MODULE: &str = "Le nom du module doit commencer par une lettre et ne contenir que des lettres, chiffres et traits de soulignement.";
pub const BAD_SOURCE: &str = "Écris un module Luau de 60 000 caractères maximum.";
pub const UNREADABLE: &str = "La configuration de cette place est illisible. Corrige le bloc Studio Roblox de la note avant de l’enregistrer.";
pub const TAKEN: &str = "Cette place existe déjà dans le projet.";

/// Code du plugin Studio (`asterelle-studio.luau`), identique à la 0.8.2.
pub const PLUGIN: &str = include_str!("../assets/asterelle-studio.luau");

fn utf16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Configuration d’une place de test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub place: String,
    pub label: String,
    pub module: String,
    pub source: String,
}

impl Default for Config {
    /// `defaultRoblox`.
    fn default() -> Self {
        Config {
            place: "0".into(),
            label: "Place de test".into(),
            module: "Prototype".into(),
            source: "local Prototype = {}\n\nfunction Prototype.message(): string\n\treturn \"Bonjour depuis Asterelle !\"\nend\n\nreturn Prototype\n".into(),
        }
    }
}

impl Config {
    pub fn to_json(&self) -> Value {
        json!({"version": 1, "place": self.place, "label": self.label, "module": self.module, "source": self.source})
    }
}

/// `robloxPath` : note de la place (`slot` vide pour la place principale).
pub fn path(folder: &str, slot: &str) -> String {
    if slot.is_empty() { format!("{folder}/Studio Roblox.md") } else { format!("{folder}/Studio Roblox - {slot}.md") }
}

/// `robloxSlot` : emplacement d’une note de place, `None` si la note n’en est pas une.
pub fn slot(folder: &str, note: &str) -> Option<String> {
    if note == path(folder, "") {
        return Some(String::new());
    }
    let rest = note.strip_prefix(folder)?.strip_prefix('/')?;
    SLOT.captures(rest).map(|c| c[1].to_owned())
}

/// `robloxVersionName`.
pub fn version_name(value: &str) -> bool {
    let n = utf16(value.trim());
    n > 0 && n <= 72
}

/// `robloxModuleName`.
pub fn module_name(value: &str) -> bool {
    MODULE.is_match(value)
}

/// `robloxPlaceId` : identifiant d’une place (`0` = place locale) depuis un identifiant ou un lien.
pub fn place_id(value: &str) -> Option<String> {
    let text = value.trim();
    if PLACE.is_match(text) {
        return Some(text.to_owned());
    }
    let url = url::Url::parse(text).ok()?;
    if url.scheme() != "https" || url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = url.host_str()?;
    let pattern = match host {
        "roblox.com" | "www.roblox.com" => &*GAMES,
        "create.roblox.com" => &*CREATE,
        _ => return None,
    };
    pattern.captures(url.path()).map(|c| c[1].to_owned())
}

/// Texte d’un champ JSON comme `String(value ?? '')`.
fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => crate::portfolio::plain(other),
    }
}

/// `validateRoblox` sur des champs saisis.
pub fn validate(place: &str, label: &str, module: &str, source: &str) -> Result<Config, &'static str> {
    let place = place_id(place).ok_or(BAD_PLACE)?;
    let label = label.trim();
    if label.is_empty() || utf16(label) > 72 || label.contains(['\r', '\n']) {
        return Err(BAD_LABEL);
    }
    if !module_name(module) {
        return Err(BAD_MODULE);
    }
    if source.trim().is_empty() || utf16(source) > MAX_SOURCE {
        return Err(BAD_SOURCE);
    }
    Ok(Config { place, label: label.to_owned(), module: module.to_owned(), source: source.to_owned() })
}

/// `validateRoblox` sur un bloc lu : le module et le code doivent être du texte.
fn validate_value(v: &Value) -> Result<Config, &'static str> {
    let label = v.get("label").and_then(Value::as_str).unwrap_or("");
    let module = v.get("module").and_then(Value::as_str).ok_or(BAD_MODULE)?;
    let source = v.get("source").and_then(Value::as_str).ok_or(BAD_SOURCE)?;
    validate(&text(v.get("place")), label, module, source)
}

/// `readRoblox` : configuration de la note, ou celle par défaut sans bloc.
pub fn read(text: &str) -> Result<Config, &'static str> {
    let Some(c) = BLOCK.captures(text) else { return Ok(Config::default()) };
    let data: Value = serde_json::from_str(&c[1]).map_err(|_| UNREADABLE)?;
    if data.get("version") != Some(&json!(1)) {
        return Err(UNREADABLE);
    }
    validate_value(&data).map_err(|_| UNREADABLE)
}

/// `writeRoblox` : remplace le bloc ou l’ajoute en gardant le style de fin de ligne.
pub fn write(text: &str, config: &Config) -> Result<String, &'static str> {
    let checked = validate(&config.place, &config.label, &config.module, &config.source)?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let data = ["```asterelle-roblox", &checked.to_json().to_string(), "```"].join(newline);
    if BLOCK.is_match(text) {
        return Ok(BLOCK.replace(text, regex::NoExpand(&data)).into_owned());
    }
    let sep = if text.ends_with(newline) { newline.to_owned() } else { format!("{newline}{newline}") };
    Ok(format!("{text}{sep}{data}{newline}"))
}

/// Une place de test du projet (`hj`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Emplacement de la note (vide pour la place principale).
    pub slot: String,
    /// Identifiant de la place, `None` si sa note est illisible.
    pub place: Option<String>,
    pub label: String,
}

/// `hj` : places du projet, la principale en tête, à partir des notes du coffre.
pub fn places<'a>(folder: &str, notes: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Place> {
    let notes: Vec<(&str, &str)> = notes.into_iter().collect();
    let mut slots: Vec<String> = notes.iter().filter_map(|(p, _)| slot(folder, p)).filter(|s| !s.is_empty()).collect();
    slots.push(String::new());
    slots.sort();
    slots.dedup();
    slots
        .into_iter()
        .map(|s| {
            let note = path(folder, &s);
            let text = notes.iter().find(|(p, _)| *p == note).map(|(_, t)| *t);
            match read(text.unwrap_or("")) {
                Ok(c) => Place {
                    place: Some(if s.is_empty() { c.place } else { s.clone() }),
                    label: if text.is_some() { c.label } else { MAIN_LABEL.into() },
                    slot: s,
                },
                Err(_) => Place { place: None, label: if s.is_empty() { MAIN_LABEL.into() } else { s.clone() }, slot: s },
            }
        })
        .collect()
}

/// Échappement HTML (`w`) utilisé pour placer le plugin dans un fichier `.rbxmx`.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// `Qx` : le plugin Studio à enregistrer (`Asterelle-Studio.rbxmx`).
pub fn plugin_rbxmx() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<roblox version=\"4\"><External>null</External><External>nil</External><Item class=\"Script\" referent=\"RBX0\"><Properties><string name=\"Name\">Asterelle Studio</string><bool name=\"Disabled\">false</bool><ProtectedString name=\"Source\">{}</ProtectedString></Properties></Item></roblox>\n",
        escape(PLUGIN)
    )
}

/// Nom du modèle du parcours prêt (`bS`).
pub const COURSE: &str = "Parcours_Asterelle";
const MARKS: [&str; 2] = ["Balise_1", "Balise_2"];
const FINISH: &str = "Arrivee";

/// Pièces du parcours : classe, nom, position, taille, couleur (`CS`).
type Piece = (&'static str, &'static str, [i32; 3], [i32; 3], u32);
const PIECES: [Piece; 7] = [
    ("SpawnLocation", "Depart", [0, 0, 0], [12, 1, 14], 0xff8a66ce),
    ("Part", "Sentier_1", [9, 0, 0], [6, 1, 6], 0xff5d4b8a),
    ("Part", MARKS[0], [16, 0, 0], [8, 1, 8], 0xff86dcb0),
    ("Part", "Sentier_2", [23, 0, 0], [6, 1, 6], 0xff5d4b8a),
    ("Part", MARKS[1], [30, 0, 0], [8, 1, 8], 0xff86dcb0),
    ("Part", "Sentier_3", [37, 0, 0], [6, 1, 6], 0xff5d4b8a),
    ("Part", FINISH, [45, 0, 0], [10, 1, 10], 0xfffcc671),
];

/// Script `Regles` du parcours (`wS`).
fn rules() -> String {
    include_str!("../assets/parcours-regles.luau").to_owned()
}

/// `ES` : le modèle `Parcours Asterelle.rbxmx`.
pub fn starter_rbxmx() -> String {
    let mut parts = String::new();
    for (i, (class, name, [x, y, z], [w, h, d], color)) in PIECES.iter().enumerate() {
        parts.push_str(&format!(
            "<Item class=\"{class}\" referent=\"RBX{i}\"><Properties><string name=\"Name\">{name}</string><bool name=\"Anchored\">true</bool><bool name=\"CanCollide\">true</bool><bool name=\"CanTouch\">true</bool><Vector3 name=\"size\"><X>{w}</X><Y>{h}</Y><Z>{d}</Z></Vector3><CoordinateFrame name=\"CFrame\"><X>{x}</X><Y>{y}</Y><Z>{z}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame><Color3uint8 name=\"Color3uint8\">{color}</Color3uint8></Properties></Item>"
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<roblox version=\"4\"><External>null</External><External>nil</External><Item class=\"Model\" referent=\"RBXCOURSE\"><Properties><string name=\"Name\">{COURSE}</string></Properties>{parts}<Item class=\"Script\" referent=\"RBXSCRIPT\"><Properties><string name=\"Name\">Regles</string><bool name=\"Disabled\">false</bool><ProtectedString name=\"Source\"><![CDATA[{}]]></ProtectedString></Properties></Item></Item></roblox>\n",
        rules()
    )
}

/// `DS` : champs du scénario du parcours prêt, à passer à `game_tests::scenario`.
pub fn starter_scenario() -> Value {
    let studio = ["Depart", MARKS[0], MARKS[1], FINISH].iter().map(|n| format!("+ {COURSE}/{n}")).collect::<Vec<_>>().join("\n");
    json!({
        "id": "asterelle-parcours",
        "name": "Parcours Asterelle",
        "place": COURSE,
        "result": "pending",
        "steps": "Vérifier le départ dans Workspace.\nLancer Jouer.\nMarcher sur Balise_1, puis Balise_2.\nAtteindre Arrivee.",
        "expected": "Deux balises et une arrivée sont comptées dans le classement du joueur.",
        "studio": studio,
    })
}
