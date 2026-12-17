//! Atelier 2D : niveaux en cases de la 0.8.2 (bloc ```asterelle-level dans une note de
//! `<projet>/Niveaux/`) et essai jouable au clavier.
//!
//! Le format est celui de `Pu`, `Fu`, `Ru` et `Bu` du bundle 0.8.2, comparé octet pour octet
//! dans `tests/levels.rs`. Les champs avancés (logique, sprites, caméra, saut, plateformes,
//! effets, police, personnages) sont gardés tels quels : rien n’est perdu à l’enregistrement.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

/// Calques dans l’ordre de `jc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    Ground,
    Decor,
    Objects,
    Walls,
}

pub const LAYERS: [Layer; 4] = [Layer::Ground, Layer::Decor, Layer::Objects, Layer::Walls];

impl Layer {
    pub fn key(self) -> &'static str {
        match self {
            Layer::Ground => "ground",
            Layer::Decor => "decor",
            Layer::Objects => "objects",
            Layer::Walls => "walls",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Layer::Ground => "Sol",
            Layer::Decor => "Décor",
            Layer::Objects => "Objets",
            Layer::Walls => "Collisions",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Une tuile du catalogue `Mc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    /// Couleur de la 0.8.2, `0xRRGGBB`.
    pub color: u32,
    pub layer: Layer,
    pub solid: bool,
}

const fn tile(key: &'static str, label: &'static str, group: &'static str, color: u32, layer: Layer, solid: bool) -> Tile {
    Tile { key, label, group, color, layer, solid }
}

pub const TILES: [Tile; 18] = [
    tile("grass", "Herbe", "Végétation", 0x556650, Layer::Ground, false),
    tile("moss", "Mousse", "Végétation", 0x687d53, Layer::Ground, false),
    tile("clay", "Terre", "Matériaux", 0x996954, Layer::Ground, false),
    tile("slate", "Dalles", "Matériaux", 0x646a85, Layer::Ground, false),
    tile("water", "Eau", "Eau", 0x437d8a, Layer::Ground, true),
    tile("pine", "Sapin", "Végétation", 0xa6c484, Layer::Decor, true),
    tile("stone", "Rocher", "Matériaux", 0xaca1ac, Layer::Decor, true),
    tile("flowers", "Fleurs", "Végétation", 0xedb1ae, Layer::Decor, false),
    tile("fence", "Palissade", "Matériaux", 0xe4ae78, Layer::Decor, true),
    tile("spawn", "Départ", "Parcours", 0xffe5a7, Layer::Objects, false),
    tile("crystal", "Cristal", "Objets à ramasser", 0xa1d9ff, Layer::Objects, false),
    tile("checkpoint", "Point de retour", "Parcours", 0xd8a8ee, Layer::Objects, false),
    tile("exit", "Sortie", "Parcours", 0xf8ac80, Layer::Objects, false),
    tile("switch", "Interrupteur", "Mécanismes", 0xffd886, Layer::Objects, false),
    tile("item", "Objet à ranger", "Mécanismes", 0xfaafd2, Layer::Objects, false),
    tile("gate", "Porte fermée", "Mécanismes", 0xd89dc2, Layer::Walls, true),
    tile("hurdle", "Obstacle à sauter", "Mécanismes", 0xb9896d, Layer::Walls, true),
    tile("wall", "Blocage invisible", "Collisions", 0xf09692, Layer::Walls, true),
];

pub fn tile_of(key: &str) -> Option<&'static Tile> {
    TILES.iter().find(|t| t.key == key)
}

/// Orientations `Nc` dans leur ordre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Facing {
    Down,
    Left,
    Right,
    Up,
}

impl Facing {
    pub fn key(self) -> &'static str {
        match self {
            Facing::Down => "down",
            Facing::Left => "left",
            Facing::Right => "right",
            Facing::Up => "up",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        [Facing::Down, Facing::Left, Facing::Right, Facing::Up].into_iter().find(|f| f.key() == key)
    }

    fn delta(self) -> (i64, i64) {
        match self {
            Facing::Down => (0, 1),
            Facing::Left => (-1, 0),
            Facing::Right => (1, 0),
            Facing::Up => (0, -1),
        }
    }
}

/// Bulles d’aide `Fc`, dans leur ordre.
pub const HINTS: [(&str, &str); 4] = [("spawn", "Au départ"), ("crystal", "Au premier cristal"), ("checkpoint", "Au premier repère"), ("exit", "À la première sortie")];

/// Champs avancés gardés tels quels, dans l’ordre où `Ru` les relit.
const EXTRAS: [&str; 8] = ["logic", "sprites", "camera", "jump", "platforms", "effects", "font", "people"];

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Minimap {
    pub enabled: bool,
    pub fog: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hud {
    pub enabled: bool,
    pub clock: bool,
    pub crystals: bool,
    pub objective: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Score {
    pub crystal: u32,
    pub checkpoint: u32,
    pub exit: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub level_id: String,
    pub entry: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub id: String,
    pub width: usize,
    pub height: usize,
    /// `layers[calque][case]`.
    pub layers: [Vec<Option<&'static str>>; 4],
    pub facings: BTreeMap<usize, Facing>,
    pub seed: String,
    pub links: BTreeMap<usize, Link>,
    pub hints: BTreeMap<&'static str, String>,
    pub minimap: Minimap,
    pub hud: Hud,
    pub timer: u32,
    pub score: Score,
    /// Champs avancés, tels qu’ils étaient dans la note.
    pub extras: Map<String, Value>,
}

pub const BAD_SIZE: &str = "Choisis une taille de 6 à 40 cases.";
pub const BAD_NAME: &str = "Choisis un nom sans barre oblique.";
pub const NAME_TAKEN: &str = "Ce nom est déjà utilisé dans les niveaux.";
pub const STARTER_TITLE: &str = "Parcours des cristaux";

fn valid_id(id: &str) -> bool {
    (1..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `Iu` : entier borné, 0 sinon.
fn bounded(value: Option<&Value>, max: u32) -> u32 {
    let n = match value {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if s.trim().is_empty() => Some(0.),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        Some(Value::Null) => Some(0.),
        _ => None,
    };
    match n {
        Some(n) if n.fract() == 0. && n.is_finite() => n.clamp(0., f64::from(max)) as u32,
        _ => 0,
    }
}

fn hud_from(value: Option<&Value>) -> Hud {
    let v = |k: &str| value.and_then(|h| h.get(k));
    Hud {
        enabled: v("enabled") == Some(&Value::Bool(true)),
        clock: v("clock") != Some(&Value::Bool(false)),
        crystals: v("crystals") != Some(&Value::Bool(false)),
        objective: v("objective").and_then(Value::as_str).map(|s| s.trim().chars().take(140).collect()).unwrap_or_default(),
    }
}

impl Level {
    /// `Pu` : terrain d’herbe avec un départ et une sortie.
    pub fn empty(width: usize, height: usize, id: &str) -> Result<Self, &'static str> {
        if !(6..=40).contains(&width) || !(6..=40).contains(&height) {
            return Err(BAD_SIZE);
        }
        let n = width * height;
        let mut layers: [Vec<Option<&'static str>>; 4] = std::array::from_fn(|_| vec![None; n]);
        layers[0] = vec![Some("grass"); n];
        layers[2][width + 1] = Some("spawn");
        layers[2][n - width - 2] = Some("exit");
        Ok(Self {
            id: id.into(),
            width,
            height,
            layers,
            facings: BTreeMap::from([(width + 1, Facing::Right)]),
            seed: String::new(),
            links: BTreeMap::new(),
            hints: BTreeMap::new(),
            minimap: Minimap::default(),
            hud: hud_from(None),
            timer: 0,
            score: Score::default(),
            extras: Map::new(),
        })
    }

    /// `Fu` : le « Parcours des cristaux », prêt à jouer.
    pub fn starter(width: usize, height: usize, id: &str) -> Result<Self, &'static str> {
        let mut level = Self::empty(width, height, id)?;
        let (w, h) = (width, height);
        let at = |x: usize, y: usize| y * w + x;
        let (c, l) = (w - 2, h - 2);
        for y in 0..h {
            for x in 0..w {
                let o = at(x, y);
                if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                    level.layers[1][o] = Some("pine");
                } else if y == 1 || x == c {
                    level.layers[0][o] = Some("clay");
                } else if (x + y) % 5 == 0 {
                    level.layers[1][o] = Some("flowers");
                } else if x == 2 && y > 2 && y < l {
                    level.layers[0][o] = Some("water");
                }
            }
        }
        level.layers[2][at(2, 1)] = Some("crystal");
        level.layers[2][at(c, 1)] = Some("checkpoint");
        level.layers[2][at(c, h / 2)] = Some("crystal");
        level.hints = BTreeMap::from([
            ("spawn", "Suis le chemin, ramasse les cristaux et rejoins la sortie.".to_owned()),
            ("checkpoint", "Ce repère te permet de reprendre ici.".to_owned()),
        ]);
        level.minimap.enabled = true;
        level.hud.enabled = true;
        level.hud.objective = "Rejoins la sortie".into();
        level.score = Score { crystal: 10, checkpoint: 0, exit: 25 };
        Ok(level)
    }

    /// `Ru` : relit le bloc d’une note, ou `None` s’il est absent ou invalide.
    pub fn parse(text: &str) -> Option<Self> {
        let raw = BLOCK.captures(text)?.get(1)?.as_str();
        let v: Value = serde_json::from_str(raw).ok()?;
        let o = v.as_object()?;
        if o.get("version")?.as_u64()? != 1 || o.get("version")?.as_f64()? != 1. {
            return None;
        }
        let id = o.get("id")?.as_str().filter(|i| valid_id(i))?.to_owned();
        let size = |k: &str| o.get(k).and_then(Value::as_u64).filter(|n| (6..=40).contains(n)).map(|n| n as usize);
        let (width, height) = (size("width")?, size("height")?);
        let n = width * height;
        let mut layers: [Vec<Option<&'static str>>; 4] = std::array::from_fn(|_| Vec::new());
        for layer in LAYERS {
            let cells = o.get("layers")?.get(layer.key())?.as_array()?;
            if cells.len() != n {
                return None;
            }
            layers[layer.index()] = cells
                .iter()
                .map(|c| match c {
                    Value::Null => Some(None),
                    Value::String(s) => tile_of(s).filter(|t| t.layer == layer).map(|t| Some(t.key)),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
        }
        let facings = layers[2]
            .iter()
            .enumerate()
            .filter(|(_, t)| **t == Some("spawn"))
            .map(|(i, _)| (i, o.get("facings").and_then(|f| f.get(i.to_string())).and_then(Value::as_str).and_then(Facing::parse).unwrap_or(Facing::Down)))
            .collect();
        let mut links = BTreeMap::new();
        match o.get("links") {
            None => {}
            Some(Value::Object(map)) => {
                for (k, l) in map {
                    let cell: usize = k.parse().ok().filter(|_| k == "0" || !k.starts_with('0'))?;
                    if layers[2].get(cell) != Some(&Some("exit")) {
                        return None;
                    }
                    let level_id = l.get("levelId")?.as_str().filter(|i| valid_id(i))?.to_owned();
                    let entry = l.get("entry")?.as_u64().filter(|e| *e < 1600)?;
                    links.insert(cell, Link { level_id, entry: entry as u32 });
                }
            }
            Some(_) => return None,
        }
        let hints = HINTS
            .iter()
            .filter_map(|(k, _)| {
                let h = o.get("hints")?.get(*k)?.as_str()?.trim();
                (!h.is_empty()).then(|| (*k, h.chars().take(140).collect()))
            })
            .collect();
        let minimap = o.get("minimap");
        let score = o.get("score");
        let mut extras = Map::new();
        for k in EXTRAS {
            if let Some(v) = o.get(k) {
                extras.insert(k.into(), v.clone());
            }
        }
        Some(Self {
            id,
            width,
            height,
            layers,
            facings,
            seed: o.get("seed").and_then(Value::as_str).map(|s| s.chars().take(120).collect()).unwrap_or_default(),
            links,
            hints,
            minimap: Minimap {
                enabled: minimap.and_then(|m| m.get("enabled")) == Some(&Value::Bool(true)),
                fog: minimap.and_then(|m| m.get("fog")) == Some(&Value::Bool(true)),
            },
            hud: hud_from(o.get("hud")),
            timer: bounded(o.get("timer"), 3600),
            score: Score {
                crystal: bounded(score.and_then(|s| s.get("crystal")), 9999),
                checkpoint: bounded(score.and_then(|s| s.get("checkpoint")), 9999),
                exit: bounded(score.and_then(|s| s.get("exit")), 9999),
            },
            extras,
        })
    }

    /// L’objet JSON, dans l’ordre des clés de la 0.8.2.
    pub fn to_json(&self) -> Value {
        let mut layers = Map::new();
        for layer in LAYERS {
            layers.insert(layer.key().into(), Value::Array(self.layers[layer.index()].iter().map(|t| t.map_or(Value::Null, Value::from)).collect()));
        }
        let facings: Map<String, Value> = self.facings.iter().map(|(i, f)| (i.to_string(), Value::from(f.key()))).collect();
        let links: Map<String, Value> = self.links.iter().map(|(i, l)| (i.to_string(), json!({ "levelId": l.level_id, "entry": l.entry }))).collect();
        let mut hints = Map::new();
        for (k, _) in HINTS {
            if let Some(h) = self.hints.get(k) {
                hints.insert(k.into(), Value::from(h.as_str()));
            }
        }
        let mut o = Map::new();
        o.insert("version".into(), json!(1));
        o.insert("id".into(), json!(self.id));
        o.insert("width".into(), json!(self.width));
        o.insert("height".into(), json!(self.height));
        o.insert("layers".into(), Value::Object(layers));
        o.insert("facings".into(), Value::Object(facings));
        o.insert("seed".into(), json!(self.seed));
        o.insert("links".into(), Value::Object(links));
        o.insert("hints".into(), Value::Object(hints));
        o.insert("minimap".into(), json!({ "enabled": self.minimap.enabled, "fog": self.minimap.fog }));
        o.insert(
            "hud".into(),
            json!({ "enabled": self.hud.enabled, "clock": self.hud.clock, "crystals": self.hud.crystals, "objective": self.hud.objective }),
        );
        o.insert("timer".into(), json!(self.timer));
        o.insert("score".into(), json!({ "crystal": self.score.crystal, "checkpoint": self.score.checkpoint, "exit": self.score.exit }));
        for k in EXTRAS {
            if let Some(v) = self.extras.get(k) {
                o.insert(k.into(), v.clone());
            }
        }
        Value::Object(o)
    }

    /// `Bu` : remplace le bloc de la note, ou l’ajoute à la fin.
    pub fn write_into(&self, text: &str) -> String {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let block = format!("```asterelle-level{eol}{}{eol}```", self.to_json());
        match BLOCK.find(text) {
            Some(m) => format!("{}{block}{}", &text[..m.start()], &text[m.end()..]),
            None => format!("{text}{}{block}{eol}", if text.ends_with(eol) { eol.to_owned() } else { format!("{eol}{eol}") }),
        }
    }

    pub fn cell(&self, layer: Layer, index: usize) -> Option<&'static str> {
        self.layers[layer.index()].get(index).copied().flatten()
    }

    /// Pose une tuile (ou l’efface avec `None`) sur son calque. Rien ne change hors du terrain.
    pub fn paint(&mut self, layer: Layer, index: usize, tile: Option<&'static Tile>) -> bool {
        if index >= self.width * self.height || tile.is_some_and(|t| t.layer != layer) {
            return false;
        }
        let key = tile.map(|t| t.key);
        let cells = &mut self.layers[layer.index()];
        if cells[index] == key {
            return false;
        }
        let was_spawn = cells[index] == Some("spawn");
        cells[index] = key;
        if key == Some("spawn") {
            self.facings.entry(index).or_insert(Facing::Down);
        } else if was_spawn {
            self.facings.remove(&index);
        }
        if layer == Layer::Objects && key != Some("exit") {
            self.links.remove(&index);
        }
        true
    }

    pub fn count(&self, key: &str) -> usize {
        self.layers.iter().flatten().filter(|t| **t == Some(key)).count()
    }

    /// Avertissements avant l’essai, comme la 0.8.2 les affiche.
    pub fn problems(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.count("spawn") == 0 {
            out.push("Ajoute un départ pour pouvoir essayer le niveau.");
        }
        if self.count("exit") == 0 {
            out.push("Ajoute une sortie pour terminer le niveau.");
        }
        out
    }

    fn xy(&self, index: usize) -> (i64, i64) {
        ((index % self.width) as i64, (index / self.width) as i64)
    }

    fn neighbour(&self, index: usize, facing: Facing) -> Option<usize> {
        let (x, y) = self.xy(index);
        let (dx, dy) = facing.delta();
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < self.width as i64 && ny < self.height as i64).then(|| ny as usize * self.width + nx as usize)
    }

    /// `zc` sans logique : une case est bloquée si une tuile solide l’occupe.
    fn blocked(&self, index: usize) -> bool {
        index >= self.width * self.height || self.layers.iter().any(|l| l[index].and_then(tile_of).is_some_and(|t| t.solid))
    }
}

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-level[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").unwrap());
static FENCE_ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-level[ \t]*$").unwrap());

/// `zu` : note de niveau, directement dans `<projet>/Niveaux/`.
pub fn is_level_note(project_folder: &str, path: &str, text: &str) -> bool {
    let prefix = format!("{project_folder}/Niveaux/");
    path.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('/')) && FENCE_ONLY.is_match(text)
}

/// Chemin et texte d’un nouveau niveau (action `level` de la 0.8.2).
pub fn new_level_note(project_folder: &str, title: &str, level: &Level, taken: impl Fn(&str) -> bool) -> Result<(String, String), String> {
    let title = title.trim();
    if title.is_empty() || title.contains(['/', '\\']) {
        return Err(BAD_NAME.into());
    }
    if title.starts_with('.') || title.ends_with([' ', '.']) || title.contains(['<', '>', ':', '"', '|', '?', '*']) || title.chars().any(char::is_control) {
        return Err("Nom ou chemin de note invalide.".into());
    }
    let path = format!("{project_folder}/Niveaux/{title}.md");
    if taken(&path) {
        return Err(NAME_TAKEN.into());
    }
    Ok((path, level.write_into(&format!("# {title}\n\n"))))
}

/// Identifiant au format d’un UUID v4, pour `crypto.randomUUID()`.
pub fn fresh_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    for (i, chunk) in bytes.chunks_mut(8).enumerate() {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_usize(i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

/// Partie en cours (`Zc`, `Qc`, `$c`, `el` sans logique ni plateformes).
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub index: usize,
    pub facing: Facing,
    pub checkpoint: usize,
    pub checkpoint_facing: Facing,
    pub collected: BTreeSet<usize>,
    pub checkpoints: BTreeSet<usize>,
    pub won: bool,
    pub expired: bool,
    pub reason: String,
    pub hint: String,
    seen_hints: BTreeSet<&'static str>,
    /// Millisecondes écoulées.
    pub elapsed: u64,
    /// Sac : `logic.slots` emplacements (4 par défaut) dès qu’un objet est posé.
    pub inventory: Vec<Option<String>>,
    pub picked: BTreeSet<usize>,
}

impl Play {
    /// Commence au premier départ, ou `None` si le niveau n’en a pas de libre.
    pub fn start(level: &Level) -> Option<Self> {
        let index = level.layers[2].iter().position(|t| *t == Some("spawn"))?;
        if level.blocked(index) {
            return None;
        }
        let facing = level.facings.get(&index).copied().unwrap_or(Facing::Down);
        let slots = level.extras.get("logic").and_then(|l| l.get("slots")).and_then(Value::as_u64).unwrap_or(4) as usize;
        let mut play = Self {
            index,
            facing,
            checkpoint: index,
            checkpoint_facing: facing,
            collected: BTreeSet::new(),
            checkpoints: BTreeSet::new(),
            won: false,
            expired: false,
            reason: String::new(),
            hint: String::new(),
            seen_hints: BTreeSet::new(),
            elapsed: 0,
            inventory: if level.layers[2].contains(&Some("item")) { vec![None; slots] } else { Vec::new() },
            picked: BTreeSet::new(),
        };
        play.show_hint(level, Some("spawn"));
        Some(play)
    }

    fn show_hint(&mut self, level: &Level, key: Option<&str>) {
        if let Some((k, _)) = key.and_then(|k| HINTS.iter().find(|(h, _)| *h == k))
            && let Some(h) = level.hints.get(k)
            && self.seen_hints.insert(k)
        {
            self.hint = h.clone();
        }
    }

    pub fn crystals(&self, level: &Level) -> (usize, usize) {
        (self.collected.len(), level.count("crystal"))
    }

    /// Un pas dans une direction.
    pub fn step(&mut self, level: &Level, facing: Facing) {
        if self.won || self.expired {
            return;
        }
        self.facing = facing;
        self.hint.clear();
        let Some(next) = level.neighbour(self.index, facing).filter(|n| !level.blocked(*n)) else {
            self.reason = "Passage bloqué.".into();
            return;
        };
        self.index = next;
        self.reason.clear();
        let object = level.cell(Layer::Objects, next);
        self.show_hint(level, object);
        match object {
            Some("item") if !self.picked.contains(&next) => match self.inventory.iter().position(Option::is_none) {
                Some(slot) => {
                    let label = format!("Objet {}", next + 1);
                    self.reason = format!("{label} placé dans le sac.");
                    self.inventory[slot] = Some(label);
                    self.picked.insert(next);
                }
                None => self.reason = "Le sac est plein.".into(),
            },
            Some("crystal") => {
                self.collected.insert(next);
            }
            Some("checkpoint") => {
                self.checkpoints.insert(next);
                self.checkpoint = next;
                self.checkpoint_facing = self.facing;
                self.reason = "Point de retour activé.".into();
            }
            Some("exit") => {
                self.won = self.collected.len() == level.count("crystal");
                self.reason = if self.won { "Sortie atteinte" } else { "Ramasse tous les cristaux pour ouvrir la sortie." }.into();
            }
            _ => {}
        }
    }

    /// Retour au dernier repère ; relance le chrono s’il était écoulé.
    pub fn back(&mut self) {
        self.index = self.checkpoint;
        self.facing = self.checkpoint_facing;
        self.won = false;
        if self.expired {
            self.elapsed = 0;
            self.expired = false;
        }
        self.hint.clear();
        self.reason = "Retour au dernier repère.".into();
    }

    /// Le temps passe ; un chrono écoulé arrête la partie.
    pub fn tick(&mut self, level: &Level, ms: u64) {
        if self.won || self.expired {
            return;
        }
        self.elapsed += ms;
        let limit = u64::from(level.timer) * 1000;
        if level.timer > 0 && self.elapsed >= limit {
            self.elapsed = limit;
            self.expired = true;
            self.reason = "Temps écoulé. Reviens au repère pour relancer le chrono.".into();
        }
    }

    /// Points gagnés : cristaux, repères et sortie, selon `score`.
    pub fn points(&self, level: &Level) -> u32 {
        self.collected.len() as u32 * level.score.crystal + self.checkpoints.len() as u32 * level.score.checkpoint + u32::from(self.won) * level.score.exit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starter_course_can_be_won_with_the_keyboard() {
        let level = Level::starter(18, 12, "p").unwrap();
        let mut play = Play::start(&level).unwrap();
        assert_eq!(play.hint, "Suis le chemin, ramasse les cristaux et rejoins la sortie.");
        assert_eq!(play.index, 19);
        // Le premier cristal est juste au-dessus, à gauche du départ.
        play.step(&level, Facing::Up);
        assert_eq!(play.reason, "Passage bloqué.", "un sapin borde le terrain");
        play.step(&level, Facing::Right);
        assert_eq!(play.collected.len(), 1, "cristal en (2,1)");
        for _ in 0..14 {
            play.step(&level, Facing::Right);
        }
        assert_eq!(play.reason, "Point de retour activé.");
        assert_eq!(play.hint, "Ce repère te permet de reprendre ici.");
        for _ in 0..9 {
            play.step(&level, Facing::Down);
        }
        assert_eq!(play.crystals(&level), (2, 2));
        assert!(play.won, "{}", play.reason);
        assert_eq!(play.points(&level), 45);
        play.back();
        assert_eq!((play.index, play.won), (level.width + 16, false));
    }

    #[test]
    fn walls_water_timer_and_bag() {
        let mut level = Level::empty(6, 6, "t").unwrap();
        level.timer = 2;
        level.paint(Layer::Walls, 8, tile_of("wall"));
        level.paint(Layer::Objects, 13, tile_of("item"));
        let mut play = Play::start(&level).unwrap();
        play.step(&level, Facing::Right);
        assert_eq!(play.reason, "Passage bloqué.");
        play.step(&level, Facing::Down);
        assert_eq!(play.reason, "Objet 14 placé dans le sac.");
        assert_eq!(play.inventory.iter().flatten().count(), 1);
        play.step(&level, Facing::Down);
        play.step(&level, Facing::Right);
        play.step(&level, Facing::Right);
        play.step(&level, Facing::Right);
        play.step(&level, Facing::Down);
        assert!(play.won, "sans cristal, la sortie s’ouvre : {}", play.reason);
        let mut late = Play::start(&level).unwrap();
        late.tick(&level, 2500);
        assert!(late.expired);
        late.step(&level, Facing::Down);
        assert_eq!(late.index, 7, "plus de pas après le chrono");
        late.back();
        assert_eq!((late.expired, late.elapsed), (false, 0));
    }

    #[test]
    fn painting_keeps_spawn_facings_and_exit_links_in_step() {
        let mut level = Level::empty(6, 6, "t").unwrap();
        let exit = level.layers[2].iter().position(|t| *t == Some("exit")).unwrap();
        level.links.insert(exit, Link { level_id: "suite".into(), entry: 0 });
        assert!(!level.paint(Layer::Ground, 0, tile_of("pine")), "un sapin ne va pas au sol");
        assert!(level.paint(Layer::Objects, 9, tile_of("spawn")));
        assert_eq!(level.facings.get(&9), Some(&Facing::Down));
        assert!(level.paint(Layer::Objects, 9, None));
        assert!(!level.facings.contains_key(&9));
        level.paint(Layer::Objects, exit, tile_of("crystal"));
        assert!(level.links.is_empty());
        level.paint(Layer::Objects, 7, None);
        assert_eq!(level.problems(), ["Ajoute un départ pour pouvoir essayer le niveau.", "Ajoute une sortie pour terminer le niveau."]);
        assert!(Play::start(&level).is_none());
    }

    #[test]
    fn level_notes_names_and_ids() {
        assert!(is_level_note("Projets/Jeux/L", "Projets/Jeux/L/Niveaux/Forêt.md", "# Forêt\n\n```asterelle-level\n{}\n```\n"));
        assert!(!is_level_note("Projets/Jeux/L", "Projets/Jeux/L/Niveaux/A/Forêt.md", "```asterelle-level\n"));
        assert!(!is_level_note("Projets/Jeux/L", "Projets/Jeux/L/Forêt.md", "```asterelle-level\n"));
        let level = Level::empty(6, 6, "i").unwrap();
        assert_eq!(new_level_note("P", "a/b", &level, |_| false).unwrap_err(), BAD_NAME);
        assert_eq!(new_level_note("P", "Forêt", &level, |p| p == "P/Niveaux/Forêt.md").unwrap_err(), NAME_TAKEN);
        assert_eq!(Level::empty(5, 6, "i").unwrap_err(), BAD_SIZE);
        let id = fresh_id();
        assert!(valid_id(&id) && id.len() == 36 && id.as_bytes()[14] == b'4', "{id}");
        assert_ne!(fresh_id(), id);
    }
}
