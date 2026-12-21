//! Mécaniques d’un niveau 2D : règles sans code, saut, plateformes, personnages, caméra,
//! effets, police et animations. Chaque bloc est relu et vérifié comme la 0.8.2
//! (`Zl`, `uu`, `gu`, `ju`, `su`, `yu`, `Cu`, `ou`), messages compris.

use base64::Engine as _;
use serde_json::{Map, Value, json};

use crate::levels::{Layer, Level, tile_of};

type Check<T> = Result<T, String>;

fn err<T>(text: impl Into<String>) -> Check<T> {
    Err(text.into())
}

/// `Number(x)` de JavaScript, pour les valeurs d’un JSON.
fn number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s.trim().is_empty() => 0.,
        Value::String(s) => s.trim().replace(',', ".").parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// Nombre écrit comme `JSON.stringify` : sans décimale inutile.
fn number_json(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

fn text(v: Option<&Value>, max: usize) -> String {
    v.and_then(Value::as_str).map(|s| s.trim().chars().take(max).collect()).unwrap_or_default()
}

fn id(v: &Value) -> String {
    text(v.get("id"), 72)
}

fn named(v: Option<&Value>, max: usize, message: &str) -> Check<String> {
    let s = text(v, max);
    if s.is_empty() { err(message) } else { Ok(s) }
}

/// `Vl` : nombre obligatoire entre −1 000 000 et 1 000 000.
fn amount(v: Option<&Value>, min: f64, max: f64) -> Check<f64> {
    let n = match v {
        None | Some(Value::Null) => f64::NAN,
        Some(Value::String(s)) if s.is_empty() => f64::NAN,
        Some(v) => number(v),
    };
    if n.is_finite() && n >= min && n <= max { Ok(n) } else { err("Choisis une valeur numérique valide.") }
}

const FAR: f64 = 1e6;

fn cell(v: Option<&Value>, level: &Level) -> Check<usize> {
    let n = amount(v, 0., (level.width * level.height - 1) as f64)?;
    if n.fract() == 0. { Ok(n as usize) } else { err("Choisis une case du niveau.") }
}

/// Entier borné ; `None` quand la valeur est absente.
fn whole(v: &Value, min: i64, max: i64) -> Option<i64> {
    let n = number(v);
    (n.fract() == 0. && n >= min as f64 && n <= max as f64).then_some(n as i64)
}

macro_rules! choices {
    ($(#[$doc:meta])* $name:ident, $($variant:ident = $key:literal => $label:literal),+ $(,)?) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            pub fn key(self) -> &'static str { match self { $($name::$variant => $key),+ } }
            pub fn label(self) -> &'static str { match self { $($name::$variant => $label),+ } }
            pub fn parse(key: &str) -> Option<Self> { Self::ALL.iter().copied().find(|x| x.key() == key) }
            #[allow(dead_code)]
            fn read(v: Option<&Value>) -> Option<Self> { v.and_then(Value::as_str).and_then(Self::parse) }
        }
    };
}

choices!(/// Périmètre d’une variable (`Pl`).
    Scope, Level = "level" => "Niveau", Player = "player" => "Personnage", Game = "game" => "Partie");
choices!(/// Déclencheurs (`Fl`).
    Trigger, Begin = "begin" => "Au départ", Enter = "enter" => "Entrée dans une zone",
    Interact = "interact" => "Interaction dans une zone", Collect = "collect" => "Cristal ramassé");
choices!(/// Actions (`Il`).
    Act, Message = "message" => "Afficher un message", Set = "set" => "Modifier une variable",
    Add = "add" => "Ajouter à une variable", Open = "open" => "Ouvrir une porte", Close = "close" => "Fermer une porte");
choices!(/// Comparaisons (`Ll`).
    Compare, Eq = "eq" => "Est égal à", Gte = "gte" => "Vaut au moins", Lte = "lte" => "Vaut au plus");
choices!(/// Particules (`_u`).
    Particle, Off = "off" => "Désactivé", Dust = "dust" => "Poussière au pas",
    Spark = "spark" => "Étincelles à un endroit", Trail = "trail" => "Traînée derrière le personnage");
choices!(/// Entrée dans un niveau lié (`vu`).
    Transition, Off = "off" => "Instantanée", Fade = "fade" => "Fondu", Wipe = "wipe" => "Volet horizontal");
choices!(/// États animés du personnage (`tu`).
    Pose, Idle = "idle" => "Attente", Walk = "walk" => "Marche", Jump = "jump" => "Saut", Interact = "interact" => "Interaction");

#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    Item(String),
    Variable { variable: String, compare: Compare, value: f64 },
}

impl Condition {
    /// `ql`
    fn read(v: Option<&Value>, logic: &Logic) -> Check<Option<Self>> {
        let get = |k: &str| v.and_then(|c| c.get(k));
        let item = text(get("item"), 80);
        if !item.is_empty() {
            return Ok(Some(Self::Item(item)));
        }
        let variable = text(get("variable"), 72);
        if variable.is_empty() {
            return Ok(None);
        }
        match Compare::read(get("compare")) {
            Some(compare) if logic.variables.iter().any(|x| x.id == variable) => Ok(Some(Self::Variable { variable, compare, value: amount(get("value"), -FAR, FAR)? })),
            _ => err("Choisis une variable et une comparaison valides."),
        }
    }

    fn to_json(&self) -> Value {
        match self {
            Self::Item(item) => json!({ "item": item }),
            Self::Variable { variable, compare, value } => json!({ "variable": variable, "compare": compare.key(), "value": number_json(*value) }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub id: String,
    pub name: String,
    pub scope: Scope,
    pub initial: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub id: String,
    pub name: String,
    pub min: [usize; 2],
    pub max: [usize; 2],
    pub prompt: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    pub cell: usize,
    pub gates: Vec<usize>,
    pub toggle: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub id: String,
    pub trigger: Trigger,
    pub action: Act,
    pub zone: Option<String>,
    pub variable: Option<String>,
    pub value: Option<f64>,
    pub gate: Option<usize>,
    pub message: Option<String>,
    pub condition: Option<Condition>,
}

/// Règles sans code d’un niveau (`Rl`).
#[derive(Clone, Debug, PartialEq)]
pub struct Logic {
    pub variables: Vec<Variable>,
    pub zones: Vec<Zone>,
    pub switches: Vec<Switch>,
    pub rules: Vec<Rule>,
    pub collectibles: Vec<(usize, Condition)>,
    pub items: Vec<(usize, String)>,
    pub slots: usize,
}

impl Default for Logic {
    fn default() -> Self {
        Self { variables: vec![], zones: vec![], switches: vec![], rules: vec![], collectibles: vec![], items: vec![], slots: 4 }
    }
}

/// Ce qu’on ajoute ou modifie depuis « Mécaniques sans code » (`Mv`, `Nv`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Variable,
    Zone,
    Rule,
    Switch,
    Item,
    Collectible,
}

impl Piece {
    pub fn label(self) -> &'static str {
        match self {
            Self::Variable => "Variable",
            Self::Zone => "Zone",
            Self::Rule => "Règle",
            Self::Switch => "Interrupteur",
            Self::Item => "Objet du sac",
            Self::Collectible => "Cristal conditionnel",
        }
    }

    fn list(self) -> &'static str {
        match self {
            Self::Variable => "variables",
            Self::Zone => "zones",
            Self::Rule => "rules",
            Self::Switch => "switches",
            Self::Item => "items",
            Self::Collectible => "collectibles",
        }
    }

    /// Les règles liées à une case sont repérées par cette case, les autres par leur identifiant.
    fn key(self) -> &'static str {
        if matches!(self, Self::Switch | Self::Item | Self::Collectible) { "cell" } else { "id" }
    }
}

fn read_variable(v: &Value) -> Check<Variable> {
    Ok(Variable {
        id: id(v),
        name: named(v.get("name"), 60, "Donne un nom à la variable.")?,
        scope: Scope::read(v.get("scope")).unwrap_or(Scope::Level),
        initial: match v.get("initial") {
            None | Some(Value::Null) => 0.,
            some => amount(some, -FAR, FAR)?,
        },
    })
}

/// `Wl` : une zone va de la case `first` à la case `last`.
fn read_zone(v: &Value, level: &Level) -> Check<Zone> {
    let (a, b) = (level.xy(cell(v.get("first"), level)?), level.xy(cell(v.get("last"), level)?));
    Ok(Zone {
        id: id(v),
        name: named(v.get("name"), 90, "Donne un nom à la zone.")?,
        min: [a.0.min(b.0) as usize, a.1.min(b.1) as usize],
        max: [a.0.max(b.0) as usize, a.1.max(b.1) as usize],
        prompt: text(v.get("prompt"), 110),
    })
}

fn read_switch(v: &Value, level: &Level) -> Check<Switch> {
    let at = cell(v.get("cell"), level)?;
    if level.cell(Layer::Objects, at) != Some("switch") {
        return err("Sélectionne la case d’un interrupteur dans le calque Objets.");
    }
    let Some(list) = v.get("gates").and_then(Value::as_array).filter(|g| (1..=12).contains(&g.len())) else {
        return err("Choisis au moins une porte à relier.");
    };
    let mut gates = Vec::new();
    for g in list {
        let g = cell(Some(g), level)?;
        if !gates.contains(&g) {
            gates.push(g);
        }
    }
    if gates.iter().any(|g| level.cell(Layer::Walls, *g) != Some("gate")) {
        return err("Sélectionne des portes du calque Collisions.");
    }
    Ok(Switch { cell: at, gates, toggle: v.get("mode").and_then(Value::as_str) == Some("toggle") })
}

fn read_rule(v: &Value, level: &Level, logic: &Logic) -> Check<Rule> {
    let (Some(trigger), Some(action)) = (Trigger::read(v.get("trigger")), Act::read(v.get("action"))) else {
        return err("Choisis un déclencheur et une action.");
    };
    let mut rule = Rule { id: id(v), trigger, action, zone: None, variable: None, value: None, gate: None, message: None, condition: None };
    if matches!(trigger, Trigger::Enter | Trigger::Interact) {
        let zone = text(v.get("zone"), 72);
        if !logic.zones.iter().any(|z| z.id == zone) {
            return err("Crée et sélectionne une zone du niveau.");
        }
        rule.zone = Some(zone);
    }
    match action {
        Act::Set | Act::Add => {
            let variable = text(v.get("variable"), 72);
            if !logic.variables.iter().any(|x| x.id == variable) {
                return err("Crée et sélectionne une variable à modifier.");
            }
            rule.variable = Some(variable);
            rule.value = Some(amount(v.get("value"), -FAR, FAR)?);
        }
        Act::Open | Act::Close => {
            let gate = cell(v.get("gate"), level)?;
            if level.cell(Layer::Walls, gate) != Some("gate") {
                return err("Sélectionne une porte du calque Collisions.");
            }
            rule.gate = Some(gate);
        }
        Act::Message => rule.message = Some(named(v.get("message"), 180, "Écris le message à afficher.")?),
    }
    rule.condition = Condition::read(v.get("condition"), logic)?;
    Ok(rule)
}

fn read_collectible(v: &Value, level: &Level, logic: &Logic) -> Check<(usize, Condition)> {
    let at = cell(v.get("cell"), level)?;
    if level.cell(Layer::Objects, at) != Some("crystal") {
        return err("Sélectionne un cristal du niveau.");
    }
    match Condition::read(v.get("condition"), logic)? {
        Some(c) => Ok((at, c)),
        None => err("Choisis ce que le joueur doit avoir pour ramasser le cristal."),
    }
}

fn read_item(v: &Value, level: &Level) -> Check<(usize, String)> {
    let at = cell(v.get("cell"), level)?;
    if level.cell(Layer::Objects, at) != Some("item") {
        return err("Sélectionne un objet à ramasser dans le calque Objets.");
    }
    Ok((at, named(v.get("label"), 80, "Donne un nom à l’objet.")?))
}

impl Variable {
    fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "scope": self.scope.key(), "initial": number_json(self.initial) })
    }
}

impl Zone {
    fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "min": self.min, "max": self.max, "prompt": self.prompt })
    }
}

impl Switch {
    fn to_json(&self) -> Value {
        json!({ "cell": self.cell, "gates": self.gates, "mode": if self.toggle { "toggle" } else { "open" } })
    }
}

impl Rule {
    fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("id".into(), json!(self.id));
        o.insert("trigger".into(), json!(self.trigger.key()));
        o.insert("action".into(), json!(self.action.key()));
        let mut put = |k: &str, v: Option<Value>| {
            if let Some(v) = v {
                o.insert(k.into(), v);
            }
        };
        put("zone", self.zone.as_ref().map(|z| json!(z)));
        put("variable", self.variable.as_ref().map(|z| json!(z)));
        put("value", self.value.map(number_json));
        put("gate", self.gate.map(|g| json!(g)));
        put("message", self.message.as_ref().map(|z| json!(z)));
        put("condition", self.condition.as_ref().map(Condition::to_json));
        Value::Object(o)
    }
}

impl Logic {
    /// `Zl` : relit les règles, retire celles dont la porte, le cristal ou l’objet a disparu.
    pub fn read(v: &Value, level: &Level) -> Check<Self> {
        let mut out = Self::default();
        if v.is_null() {
            return Ok(out);
        }
        let list = |k: &str| match v.get(k).and_then(Value::as_array) {
            Some(l) if l.len() <= 100 => Ok(l),
            _ => err("Les règles du niveau sont illisibles."),
        };
        let (variables, zones, switches, rules, collectibles, items) = (list("variables")?, list("zones")?, list("switches")?, list("rules")?, list("collectibles")?, list("items")?);
        out.slots = v.get("slots").filter(|s| s.is_number()).and_then(|s| whole(s, 1, 8)).unwrap_or(4) as usize;
        out.variables = variables.iter().map(read_variable).collect::<Check<_>>()?;
        if twice(out.variables.iter().map(|v| (v.scope.key(), v.name.clone()))) {
            return err("Donne un nom différent aux variables d’un même périmètre.");
        }
        let at = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64).map(|n| n as usize);
        let is = |layer, cell: Option<usize>, tile| cell.and_then(|c| level.cell(layer, c)) == Some(tile);
        for z in zones {
            let corner = |k: &str| {
                let c = z.get(k)?.as_array()?;
                Some(number_json(number(c.get(1)?) * level.width as f64 + number(c.first()?)))
            };
            let (Some(first), Some(last)) = (corner("min"), corner("max")) else { return err("Les règles du niveau sont illisibles.") };
            let mut z = z.clone();
            z["first"] = first;
            z["last"] = last;
            out.zones.push(read_zone(&z, level)?);
        }
        for s in switches.iter().filter(|s| is(Layer::Objects, at(s, "cell"), "switch")) {
            let Some(gates) = s.get("gates").and_then(Value::as_array) else { return err("Les règles du niveau sont illisibles.") };
            let gates: Vec<Value> = gates.iter().filter(|g| is(Layer::Walls, g.as_u64().map(|n| n as usize), "gate")).cloned().collect();
            if !gates.is_empty() {
                let mut s = s.clone();
                s["gates"] = Value::Array(gates);
                out.switches.push(read_switch(&s, level)?);
            }
        }
        for r in rules {
            let door = matches!(Act::read(r.get("action")), Some(Act::Open | Act::Close));
            if !door || is(Layer::Walls, at(r, "gate"), "gate") {
                out.rules.push(read_rule(r, level, &out)?);
            }
        }
        for c in collectibles.iter().filter(|c| is(Layer::Objects, at(c, "cell"), "crystal")) {
            out.collectibles.push(read_collectible(c, level, &out)?);
        }
        for i in items.iter().filter(|c| is(Layer::Objects, at(c, "cell"), "item")) {
            out.items.push(read_item(i, level)?);
        }
        let empty = out.variables.iter().map(|x| &x.id).chain(out.zones.iter().map(|x| &x.id)).chain(out.rules.iter().map(|x| &x.id)).any(String::is_empty);
        if empty
            || twice(out.variables.iter().map(|x| &x.id))
            || twice(out.zones.iter().map(|x| &x.id))
            || twice(out.rules.iter().map(|x| &x.id))
            || twice(out.switches.iter().map(|x| x.cell))
            || twice(out.collectibles.iter().map(|x| x.0))
            || twice(out.items.iter().map(|x| x.0))
        {
            return err("Une règle ou une case apparaît en double.");
        }
        Ok(out)
    }

    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("variables".into(), self.variables.iter().map(Variable::to_json).collect());
        o.insert("zones".into(), self.zones.iter().map(Zone::to_json).collect());
        o.insert("switches".into(), self.switches.iter().map(Switch::to_json).collect());
        o.insert("rules".into(), self.rules.iter().map(Rule::to_json).collect());
        o.insert("collectibles".into(), self.collectibles.iter().map(|(cell, c)| json!({ "cell": cell, "condition": c.to_json() })).collect());
        o.insert("items".into(), self.items.iter().map(|(cell, label)| json!({ "cell": cell, "label": label })).collect());
        o.insert("slots".into(), json!(self.slots));
        Value::Object(o)
    }

    /// Lignes de « Mécaniques sans code » : pièce, clé, texte affiché.
    pub fn rows(&self, level: &Level) -> Vec<(Piece, String, String)> {
        let at = |c: usize| level.spot(c);
        let corner = |c: [usize; 2]| format!("{}, {}", c[0] + 1, c[1] + 1);
        let mut out = Vec::new();
        out.extend(self.variables.iter().map(|v| (Piece::Variable, v.id.clone(), format!("{} · {} · départ {}", v.name, v.scope.label(), number_json(v.initial)))));
        out.extend(self.zones.iter().map(|z| (Piece::Zone, z.id.clone(), format!("{} · {} à {}", z.name, corner(z.min), corner(z.max)))));
        out.extend(self.rules.iter().map(|r| (Piece::Rule, r.id.clone(), format!("{} → {}", r.trigger.label(), r.action.label()))));
        out.extend(self.switches.iter().map(|s| {
            let gates: Vec<String> = s.gates.iter().map(|g| at(*g)).collect();
            (Piece::Switch, s.cell.to_string(), format!("Interrupteur {} → {}", at(s.cell), gates.join(" / ")))
        }));
        out.extend(self.items.iter().map(|(c, l)| (Piece::Item, c.to_string(), format!("{l} · case {}", at(*c)))));
        out.extend(self.collectibles.iter().map(|(c, _)| (Piece::Collectible, c.to_string(), format!("Cristal conditionnel · case {}", at(*c)))));
        out
    }

    /// Ajoute, remplace (`key`) ou retire (`row` vide) une pièce, puis revérifie l’ensemble.
    pub fn with(&self, level: &Level, piece: Piece, key: Option<&str>, row: Option<&Value>) -> Check<Self> {
        let checked = match row {
            None => None,
            Some(row) => Some(match piece {
                Piece::Variable => read_variable(row)?.to_json(),
                Piece::Zone => read_zone(row, level)?.to_json(),
                Piece::Switch => read_switch(row, level)?.to_json(),
                Piece::Rule => read_rule(row, level, self)?.to_json(),
                Piece::Item => read_item(row, level).map(|(cell, label)| json!({ "cell": cell, "label": label }))?,
                Piece::Collectible => read_collectible(row, level, self).map(|(cell, c)| json!({ "cell": cell, "condition": c.to_json() }))?,
            }),
        };
        let mut all = self.to_json();
        let list = all[piece.list()].as_array_mut().expect("liste de règles");
        let same = |v: &Value| match &v[piece.key()] {
            Value::String(s) => Some(s.as_str()) == key,
            n => Some(n.to_string().as_str()) == key,
        };
        let place = key.and_then(|_| list.iter().position(same));
        match (place, checked) {
            (Some(i), Some(row)) => list[i] = row,
            (Some(i), None) => {
                list.remove(i);
            }
            (None, Some(row)) => list.push(row),
            (None, None) => {}
        }
        Self::read(&all, level)
    }
}

fn twice<T: PartialEq>(rows: impl Iterator<Item = T>) -> bool {
    let mut seen: Vec<T> = Vec::new();
    for r in rows {
        if seen.contains(&r) {
            return true;
        }
        seen.push(r);
    }
    false
}

/// Saut du personnage (`lu`), en pixels et millisecondes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Jump {
    pub height: u32,
    pub rise: u32,
    pub fall: u32,
    pub buffer: u32,
}

/// Clé, libellé, minimum, maximum et valeur de départ de chaque réglage du saut.
pub const JUMP_FIELDS: [(&str, &str, i64, i64, i64); 4] = [
    ("height", "Hauteur du saut (px)", 4, 48, 24),
    ("rise", "Temps de montée (ms)", 80, 900, 265),
    ("fall", "Temps de descente (ms)", 80, 900, 230),
    ("buffer", "Marge d’anticipation (ms)", 0, 300, 120),
];

impl Default for Jump {
    fn default() -> Self {
        Self { height: 24, rise: 265, fall: 230, buffer: 120 }
    }
}

impl Jump {
    /// `uu`
    pub fn read(v: &Value) -> Check<Self> {
        let mut out = [0u32; 4];
        for (slot, (key, label, min, max, start)) in out.iter_mut().zip(JUMP_FIELDS) {
            let n = match v.get(key) {
                None => Some(start),
                Some(Value::String(s)) if s.is_empty() => None,
                Some(n) => whole(n, min, max),
            };
            *slot = n.ok_or_else(|| format!("{label} · entre {min} et {max}."))? as u32;
        }
        Ok(Self { height: out[0], rise: out[1], fall: out[2], buffer: out[3] })
    }

    pub fn to_json(self) -> Value {
        json!({ "height": self.height, "rise": self.rise, "fall": self.fall, "buffer": self.buffer })
    }

    /// `rl` : hauteur en pixels, `t` millisecondes après le départ du saut.
    pub fn lift(self, t: f64) -> f64 {
        let (h, rise, fall) = (f64::from(self.height), f64::from(self.rise), f64::from(self.fall));
        if !t.is_finite() || t < 0. || t >= rise + fall {
            0.
        } else if t < rise {
            h * (1. - (1. - t / rise).powi(2))
        } else {
            h * (1. - ((t - rise) / fall).powi(2))
        }
    }
}

/// Aller-retour d’une plateforme ou d’un personnage entre deux cases.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    pub start: usize,
    pub end: usize,
    pub travel: u32,
    pub pause_a: u32,
    pub pause_b: u32,
}

impl Route {
    /// `tl` : position en cases et case occupée après `ms`.
    pub fn at(&self, level: &Level, ms: u64) -> (f64, f64, usize) {
        let ((ax, ay), (bx, by)) = (level.xy(self.start), level.xy(self.end));
        let (travel, a, b) = (f64::from(self.travel), f64::from(self.pause_a), f64::from(self.pause_b));
        let t = ms as f64 % (a + travel * 2. + b);
        let p = if t < a {
            0.
        } else if t < a + travel {
            (t - a) / travel
        } else {
            (1. - (t - a - travel - b) / travel).min(1.)
        };
        let (x, y) = (ax as f64 + (bx - ax) as f64 * p, ay as f64 + (by - ay) as f64 * p);
        (x, y, (y + 0.5).floor() as usize * level.width + (x + 0.5).floor() as usize)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Platform {
    pub id: String,
    pub name: String,
    pub route: Route,
}

/// Clé, libellé, minimum et valeur de départ des durées d’une plateforme (`du`, `fu`).
pub const PLATFORM_FIELDS: [(&str, &str, i64, i64); 3] =
    [("travel", "Durée du trajet (ms)", 250, 2200), ("pauseA", "Arrêt au départ (ms)", 0, 700), ("pauseB", "Arrêt à l’arrivée (ms)", 0, 1000)];

/// Cases d’un trajet en ligne droite, ou `None` si les deux points ne sont pas alignés.
fn straight(level: &Level, a: usize, b: usize) -> Option<Vec<usize>> {
    let ((ax, ay), (bx, by)) = (level.xy(a), level.xy(b));
    if ax != bx && ay != by {
        return None;
    }
    let step = if ax != bx { (bx - ax).signum() } else { (by - ay).signum() * level.width as i64 };
    let mut out = vec![a];
    let mut at = a as i64;
    while at != b as i64 {
        at += step;
        out.push(at as usize);
    }
    Some(out)
}

fn solid(level: &Level, layer: Layer, at: usize) -> bool {
    level.cell(layer, at).and_then(tile_of).is_some_and(|t| t.solid)
}

impl Platform {
    /// `mu`
    pub fn read(v: &Value, level: &Level) -> Check<Self> {
        let n = level.width * level.height;
        let at = |k: &str| v.get(k).filter(|x| x.is_number()).and_then(|x| whole(x, 0, n as i64 - 1)).map(|x| x as usize);
        let (Some(start), Some(end)) = (at("start"), at("end")) else { return err("Choisis deux cases différentes sur la carte.") };
        if start == end {
            return err("Choisis deux cases différentes sur la carte.");
        }
        if straight(level, start, end).is_none() {
            return err("Place les deux arrêts sur la même ligne ou colonne.");
        }
        let id: String = v.get("id").and_then(Value::as_str).unwrap_or_default().chars().take(72).collect();
        let name = text(v.get("name"), 65);
        if id.is_empty() || name.is_empty() {
            return err("Donne un nom à la plateforme.");
        }
        let mut times = [0u32; 3];
        for (slot, (key, label, min, start)) in times.iter_mut().zip(PLATFORM_FIELDS) {
            let n = match v.get(key) {
                None | Some(Value::Null) => Some(start),
                Some(n) => whole(n, min, 15_000),
            };
            *slot = n.ok_or_else(|| format!("{label} · de {min} à 15 000 ms."))? as u32;
        }
        Ok(Self { id, name, route: Route { start, end, travel: times[0], pause_a: times[1], pause_b: times[2] } })
    }

    /// `hu` : ni décor ni mur solide sur le trajet.
    pub fn free(&self, level: &Level) -> bool {
        straight(level, self.route.start, self.route.end).is_some_and(|p| p.iter().all(|c| !solid(level, Layer::Decor, *c) && !solid(level, Layer::Walls, *c)))
    }

    /// `gu`
    pub fn read_all(v: &Value, level: &Level) -> Check<Vec<Self>> {
        let Some(list) = v.as_array().filter(|l| l.len() <= 12) else { return err("Ce niveau peut contenir jusqu’à douze plateformes.") };
        let all: Vec<Self> = list.iter().map(|p| Self::read(p, level)).collect::<Check<_>>()?;
        let all: Vec<Self> = all.into_iter().filter(|p| p.free(level)).collect();
        if twice(all.iter().map(|p| &p.id)) { err("Deux plateformes ont le même identifiant.") } else { Ok(all) }
    }

    pub fn to_json(&self) -> Value {
        let r = &self.route;
        json!({ "id": self.id, "name": self.name, "start": r.start, "end": r.end, "travel": r.travel, "pauseA": r.pause_a, "pauseB": r.pause_b })
    }
}

/// Cadre de la caméra, en cases comptées à partir de 1 (`su`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Camera {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub width: u32,
    pub height: u32,
    pub neutral_width: u32,
    pub neutral_height: u32,
}

/// Clé et libellé des réglages de la caméra, dans l’ordre affiché (`fy`).
pub const CAMERA_FIELDS: [(&str, &str); 8] = [
    ("width", "Largeur du cadre"),
    ("height", "Hauteur du cadre"),
    ("left", "Limite gauche"),
    ("right", "Limite droite"),
    ("top", "Limite haute"),
    ("bottom", "Limite basse"),
    ("neutralWidth", "Largeur de la zone neutre"),
    ("neutralHeight", "Hauteur de la zone neutre"),
];

impl Camera {
    pub fn read(v: &Value, level: &Level) -> Check<Self> {
        let n = |key: &str, start: u32, min: u32, max: u32| match v.get(key) {
            None => Ok(start),
            Some(n) => whole(n, i64::from(min), i64::from(max)).map(|n| n as u32).ok_or_else(|| "Choisis un cadre et une zone neutre compris dans les limites du niveau.".to_owned()),
        };
        let (w, h) = (level.width as u32, level.height as u32);
        let (left, top) = (n("left", 1, 1, w)?, n("top", 1, 1, h)?);
        let (right, bottom) = (n("right", w, left, w)?, n("bottom", h, top, h)?);
        let (width, height) = (n("width", right - left + 1, 1, right - left + 1)?, n("height", bottom - top + 1, 1, bottom - top + 1)?);
        Ok(Self { left, top, right, bottom, width, height, neutral_width: n("neutralWidth", 1, 1, width)?, neutral_height: n("neutralHeight", 1, 1, height)? })
    }

    pub fn to_json(self) -> Value {
        json!({ "left": self.left, "top": self.top, "right": self.right, "bottom": self.bottom, "width": self.width, "height": self.height,
            "neutralWidth": self.neutral_width, "neutralHeight": self.neutral_height })
    }

    /// `kl` : coin haut gauche du cadre, qui ne bouge que si le personnage sort de la zone neutre.
    pub fn follow(self, (x, y): (i64, i64), before: Option<(i64, i64)>) -> (i64, i64) {
        let axis = |at: i64, was: Option<i64>, size: u32, neutral: u32, min: u32, max: u32| {
            let (size, neutral) = (i64::from(size), i64::from(neutral));
            let near = (size - neutral).div_euclid(2);
            let far = near + neutral - 1;
            let wanted = was.map_or(at - size / 2, |was| (at - near).min((at - far).max(was)));
            (i64::from(min) - 1).max((i64::from(max) - size).min(wanted))
        };
        (
            axis(x, before.map(|b| b.0), self.width, self.neutral_width, self.left, self.right),
            axis(y, before.map(|b| b.1), self.height, self.neutral_height, self.top, self.bottom),
        )
    }
}

fn hex_color(v: Option<&Value>, fallback: &str) -> String {
    v.and_then(Value::as_str)
        .filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()))
        .unwrap_or(fallback)
        .to_owned()
}

/// Couleur `#rrggbb` en nombre, pour le dessin.
pub fn color_value(hex: &str) -> u32 {
    u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffffff)
}

/// Particules et transition (`yu`).
#[derive(Clone, Debug, PartialEq)]
pub struct Effects {
    pub particle: Particle,
    pub transition: Transition,
    pub color: String,
    pub cell: usize,
    pub intensity: u32,
    pub duration: u32,
}

impl Effects {
    pub fn read(v: &Value, level: &Level) -> Check<Self> {
        let n = |key: &str, start: i64, min: i64, max: i64| {
            let n = match v.get(key) {
                None => Some(start),
                Some(Value::String(s)) if s.is_empty() => None,
                Some(n) => whole(n, min, max),
            };
            n.ok_or_else(|| format!("Choisis une valeur entre {min} et {max}."))
        };
        Ok(Self {
            particle: Particle::read(v.get("particle")).unwrap_or(Particle::Off),
            transition: Transition::read(v.get("transition")).unwrap_or(Transition::Off),
            color: hex_color(v.get("color"), "#ffdc95"),
            cell: n("cell", 0, 0, (level.width * level.height) as i64 - 1)? as usize,
            intensity: n("intensity", 8, 2, 24)? as u32,
            duration: n("duration", 380, 80, 1500)? as u32,
        })
    }

    pub fn to_json(&self) -> Value {
        json!({ "particle": self.particle.key(), "transition": self.transition.key(), "color": self.color, "cell": self.cell, "intensity": self.intensity, "duration": self.duration })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Cadence de l’animation, en pour cent.
    pub speed: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub id: String,
    pub name: String,
    pub route: Route,
    pub variant: String,
    pub radius: u32,
    pub message: String,
}

/// Personnages et apparences d’un niveau (`ju`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct People {
    pub variants: Vec<Variant>,
    pub actors: Vec<Actor>,
    pub player: String,
}

/// `Eu` : entier borné, avec une valeur de départ quand il manque.
fn ranged(v: Option<&Value>, start: i64, min: i64, max: i64) -> Check<i64> {
    let n = match v {
        None | Some(Value::Null) => (start >= min && start <= max).then_some(start),
        Some(n) => whole(n, min, max),
    };
    n.ok_or_else(|| format!("Choisis une valeur entre {min} et {max}."))
}

impl Variant {
    /// `Ou`
    pub fn read(v: &Value) -> Check<Self> {
        let (id, name) = (id(v), text(v.get("name"), 65));
        if id.is_empty() || name.is_empty() {
            return err("Indique le nom de la variante.");
        }
        Ok(Self { id, name, color: hex_color(v.get("color"), "#f4b4d7"), speed: ranged(v.get("speed"), 100, 25, 250)? as u32 })
    }

    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "color": self.color, "speed": self.speed })
    }
}

impl Actor {
    /// `ku`
    pub fn read(v: &Value, level: &Level, variants: &[Variant]) -> Check<Self> {
        let (id, name) = (id(v), text(v.get("name"), 65));
        if id.is_empty() || name.is_empty() {
            return err("Indique le nom du personnage.");
        }
        let last = (level.width * level.height) as i64 - 1;
        let start = ranged(v.get("start"), -1, 0, last)?;
        let end = ranged(v.get("end"), start, 0, last)?;
        if straight(level, start as usize, end as usize).is_none() {
            return err("Les deux points du trajet doivent se trouver sur la même ligne ou colonne.");
        }
        let variant = v.get("variant").and_then(Value::as_str).filter(|x| variants.iter().any(|w| w.id == *x)).unwrap_or_default().to_owned();
        let travel = ranged(v.get("travel"), 1400, 300, 12_000)? as u32;
        Ok(Self {
            id,
            name,
            route: Route { start: start as usize, end: end as usize, travel, pause_a: 500, pause_b: 500 },
            variant,
            radius: ranged(v.get("radius"), 1, 1, 5)? as u32,
            message: text(v.get("message"), 160),
        })
    }

    /// `Au` : le trajet reste sur un sol praticable.
    pub fn free(&self, level: &Level) -> bool {
        straight(level, self.route.start, self.route.end).is_some_and(|p| p.iter().all(|c| ![Layer::Ground, Layer::Decor, Layer::Walls].iter().any(|l| solid(level, *l, *c))))
    }

    pub fn to_json(&self) -> Value {
        let r = &self.route;
        json!({ "id": self.id, "name": self.name, "start": r.start, "end": r.end, "variant": self.variant, "travel": r.travel, "pauseA": r.pause_a, "pauseB": r.pause_b,
            "radius": self.radius, "message": self.message })
    }
}

impl People {
    pub fn read(v: &Value, level: &Level) -> Check<Self> {
        if v.is_null() {
            return Ok(Self::default());
        }
        let list = |k: &str| match v.get(k).and_then(Value::as_array) {
            Some(l) if l.len() <= 12 => Ok(l),
            _ => err("Tu peux définir jusqu’à 12 personnages et 12 variantes par niveau."),
        };
        let (actors, variants) = (list("actors")?, list("variants")?);
        let variants: Vec<Variant> = variants.iter().map(Variant::read).collect::<Check<_>>()?;
        let actors: Vec<Actor> = actors.iter().map(|a| Actor::read(a, level, &variants)).collect::<Check<_>>()?;
        let actors: Vec<Actor> = actors.into_iter().filter(|a| a.free(level)).collect();
        if twice(actors.iter().map(|a| &a.id)) || twice(variants.iter().map(|a| &a.id)) {
            return err("Deux personnages ou variantes partagent le même identifiant.");
        }
        let player = v.get("player").and_then(Value::as_str).filter(|p| variants.iter().any(|w| w.id == *p)).unwrap_or_default().to_owned();
        Ok(Self { variants, actors, player })
    }

    pub fn to_json(&self) -> Value {
        json!({ "variants": self.variants.iter().map(Variant::to_json).collect::<Vec<_>>(), "actors": self.actors.iter().map(Actor::to_json).collect::<Vec<_>>(), "player": self.player })
    }

    pub fn variant(&self, id: &str) -> Option<&Variant> {
        self.variants.iter().find(|v| v.id == id)
    }
}

/// Police du jeu (`Cu`), gardée dans la note.
#[derive(Clone, Debug, PartialEq)]
pub struct GameFont {
    pub name: String,
    pub format: String,
    pub size: u32,
    pub spacing: f64,
    pub data: String,
}

pub const MAX_FONT: usize = 500_000;

impl GameFont {
    pub fn read(v: &Value) -> Check<Self> {
        const BAD: &str = "Choisis une police de 500 Ko maximum, une taille de 11 à 28 et un espacement de 0 à 5 pixels.";
        let name = text(v.get("name"), 90);
        let format = v.get("format").and_then(Value::as_str).unwrap_or_default().to_owned();
        let data = v.get("data").and_then(Value::as_str).unwrap_or_default().to_owned();
        let size = v.get("size").and_then(|n| whole(n, 11, 28));
        let spacing = v.get("spacing").map_or(f64::NAN, number);
        let heads: &[&[u8]] = match format.as_str() {
            "ttf" => &[&[0, 1, 0, 0], b"true"],
            "otf" => &[b"OTTO"],
            "woff" => &[b"wOFF"],
            "woff2" => &[b"wOF2"],
            _ => &[],
        };
        let clean = data.trim_end_matches('=');
        let shape = !clean.is_empty() && data.len() - clean.len() <= 2 && clean.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
        let (Some(size), true) = (size, !name.is_empty() && (0. ..=5.).contains(&spacing) && data.len() <= MAX_FONT.div_ceil(3) * 4 && data.len().is_multiple_of(4) && shape && !heads.is_empty()) else {
            return err(BAD);
        };
        let head = data.get(..8).and_then(|h| base64::engine::general_purpose::STANDARD.decode(h).ok()).unwrap_or_default();
        if !heads.iter().any(|h| head.starts_with(h)) {
            return err("Le fichier de police est illisible.");
        }
        Ok(Self { name, format, size: size as u32, spacing, data })
    }

    /// `wu` : prend un fichier choisi sur le disque.
    pub fn from_file(file_name: &str, bytes: &[u8], size: &str, spacing: &str) -> Check<Self> {
        if !(12..=MAX_FONT).contains(&bytes.len()) {
            return err("Choisis une police TTF, OTF, WOFF ou WOFF2 de moins de 500 Ko.");
        }
        let format = file_name.rsplit('.').next().unwrap_or_default().to_lowercase();
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        Self::read(&json!({ "name": file_name, "format": format, "size": size, "spacing": spacing, "data": data }))
    }

    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "format": self.format, "size": self.size, "spacing": number_json(self.spacing), "data": self.data })
    }

    pub fn bytes(&self) -> Option<Vec<u8>> {
        base64::engine::general_purpose::STANDARD.decode(&self.data).ok()
    }
}

/// Feuille de sprites (`iu`).
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub data: String,
    pub width: u32,
    pub height: u32,
    pub cell_width: u32,
    pub cell_height: u32,
    pub labels: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: String,
    pub name: String,
    pub frames: Vec<usize>,
    pub fps: u32,
    pub repeats: u32,
}

/// Personnage animé (`ou`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sprites {
    pub sheet: Option<Sheet>,
    pub clips: Vec<Clip>,
    pub states: Vec<(Pose, String)>,
    pub conditions: Vec<(Pose, Condition)>,
}

fn sized(v: Option<&Value>, min: i64, max: i64, what: &str) -> Check<u32> {
    v.and_then(|n| whole(n, min, max)).map(|n| n as u32).ok_or_else(|| format!("{what} doit être compris entre {min} et {max}."))
}

impl Sheet {
    pub fn cols(&self) -> u32 {
        self.width / self.cell_width
    }

    pub fn count(&self) -> usize {
        (self.cols() * (self.height / self.cell_height)) as usize
    }

    /// `ru` : nom affiché de chaque image.
    pub fn names(&self) -> Vec<String> {
        (0..self.count()).map(|i| self.labels.get(i).filter(|l| !l.is_empty()).cloned().unwrap_or_else(|| format!("Image {}", i + 1))).collect()
    }

    pub fn read(v: &Value) -> Check<Self> {
        let width = sized(v.get("width"), 1, 1536, "La largeur")?;
        let height = sized(v.get("height"), 1, 1536, "La hauteur")?;
        let cell_width = sized(v.get("cellWidth"), 1, i64::from(width), "La largeur d’une image")?;
        let cell_height = sized(v.get("cellHeight"), 1, i64::from(height), "La hauteur d’une image")?;
        let data = v.get("data").and_then(Value::as_str).unwrap_or_default();
        let body = data.strip_prefix("data:image/png;base64,iVBORw0KGgo").unwrap_or_default();
        let clean = body.trim_end_matches('=');
        let shape = !clean.is_empty() && body.len() - clean.len() <= 2 && clean.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
        let mut out = Self { data: data.to_owned(), width, height, cell_width, cell_height, labels: Vec::new() };
        if out.count() > 96 || data.len() > 1_400_000 || !shape {
            return err("Choisis une grille de 96 images au maximum sur une feuille PNG de moins de 1 Mo.");
        }
        out.labels = (0..out.count()).map(|i| text(v.get("labels").and_then(|l| l.get(i)), 45)).collect();
        Ok(out)
    }

    /// Prend une image PNG choisie sur le disque et la découpe en images de même taille.
    pub fn from_png(bytes: &[u8], cell_width: &str, cell_height: &str, labels: &[String]) -> Check<Self> {
        if bytes.len() < 24 || !bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
            return err("L’image est illisible.");
        }
        let side = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        if side(16) > 1536 || side(20) > 1536 {
            return err("La feuille doit tenir dans 1 536 × 1 536 pixels.");
        }
        let data = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes));
        Self::read(&json!({ "width": side(16), "height": side(20), "cellWidth": cell_width, "cellHeight": cell_height, "data": data, "labels": labels }))
    }

    pub fn png(&self) -> Option<Vec<u8>> {
        base64::engine::general_purpose::STANDARD.decode(self.data.strip_prefix("data:image/png;base64,")?).ok()
    }

    pub fn to_json(&self) -> Value {
        json!({ "data": self.data, "width": self.width, "height": self.height, "cellWidth": self.cell_width, "cellHeight": self.cell_height, "cols": self.cols(), "count": self.count(), "labels": self.labels })
    }
}

impl Clip {
    /// `au`
    pub fn read(v: &Value, sheet: &Sheet) -> Check<Self> {
        let name = text(v.get("name"), 65);
        let Some(frames) = v.get("frames").and_then(Value::as_array).filter(|f| !name.is_empty() && (1..=72).contains(&f.len())) else {
            return err("Nomme l’animation et ajoute de une à 72 images.");
        };
        let frames = frames.iter().map(|f| sized(Some(f), 0, sheet.count() as i64 - 1, "Le numéro de l’image").map(|n| n as usize)).collect::<Check<_>>()?;
        Ok(Self {
            id: id(v),
            name,
            frames,
            fps: sized(v.get("fps"), 1, 30, "Le nombre d’images par seconde")?,
            repeats: sized(v.get("repeats"), 0, 20, "Le nombre de lectures")?,
        })
    }

    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "frames": self.frames, "fps": self.fps, "repeats": self.repeats })
    }

    /// Image à montrer après `ms`, à la cadence donnée en pour cent.
    pub fn frame(&self, ms: u64, speed: u32) -> usize {
        let step = (ms as f64 * f64::from(speed) / 100. * f64::from(self.fps) / 1000.).floor() as usize;
        let all = self.repeats as usize * self.frames.len();
        if all > 0 && step >= all { *self.frames.last().unwrap_or(&0) } else { self.frames[step % self.frames.len()] }
    }
}

impl Sprites {
    pub fn read(v: &Value, logic: Option<&Logic>) -> Check<Self> {
        if v.is_null() {
            return Ok(Self::default());
        }
        let sheet = v.get("sheet").filter(|s| !s.is_null()).map(Sheet::read).transpose()?;
        let list = match v.get("clips").and_then(Value::as_array) {
            Some(l) if l.len() <= 24 && (sheet.is_some() || l.is_empty()) => l,
            _ => return err("Les animations du niveau sont illisibles."),
        };
        let clips: Vec<Clip> = match &sheet {
            Some(sheet) => list.iter().map(|c| Clip::read(c, sheet)).collect::<Check<_>>()?,
            None => Vec::new(),
        };
        if clips.iter().any(|c| c.id.is_empty()) || twice(clips.iter().map(|c| &c.id)) {
            return err("Deux animations ont le même identifiant.");
        }
        let mut out = Self { sheet, clips, ..Self::default() };
        for pose in Pose::ALL {
            let wanted = v.get("states").and_then(|s| s.get(pose.key())).and_then(Value::as_str);
            let Some(clip) = wanted.filter(|w| out.clips.iter().any(|c| c.id == *w)) else { continue };
            out.states.push((*pose, clip.to_owned()));
            let Some(c) = v.get("conditions").and_then(|c| c.get(pose.key())).filter(|c| c.is_object()) else { continue };
            let Some(variable) = c.get("variable").and_then(Value::as_str).filter(|x| logic.is_some_and(|l| l.variables.iter().any(|v| v.id == *x))) else { continue };
            let value = c.get("value").map_or(f64::NAN, number);
            let Some(compare) = Compare::read(c.get("compare")).filter(|_| value.is_finite() && value.abs() <= FAR) else {
                return err("Choisis une comparaison et le nombre que la variable doit atteindre.");
            };
            out.conditions.push((*pose, Condition::Variable { variable: variable.to_owned(), compare, value }));
        }
        Ok(out)
    }

    pub fn to_json(&self) -> Value {
        let states: Map<String, Value> = self.states.iter().map(|(p, c)| (p.key().into(), json!(c))).collect();
        let conditions: Map<String, Value> = self.conditions.iter().map(|(p, c)| (p.key().into(), c.to_json())).collect();
        json!({ "sheet": self.sheet.as_ref().map(Sheet::to_json), "clips": self.clips.iter().map(Clip::to_json).collect::<Vec<_>>(), "states": states, "conditions": conditions })
    }

    pub fn clip(&self, id: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    pub fn state(&self, pose: Pose) -> Option<&Clip> {
        self.states.iter().find(|(p, _)| *p == pose).and_then(|(_, id)| self.clip(id))
    }
}

/// Mécaniques facultatives d’un niveau, dans l’ordre où la 0.8.2 les écrit.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Mechanics {
    pub logic: Option<Logic>,
    pub sprites: Option<Sprites>,
    pub camera: Option<Camera>,
    pub jump: Option<Jump>,
    pub platforms: Option<Vec<Platform>>,
    pub effects: Option<Effects>,
    pub font: Option<GameFont>,
    pub people: Option<People>,
}

impl Mechanics {
    /// Relit les blocs présents dans `v`, contre le terrain de `level`.
    pub fn read(v: &Value, level: &Level) -> Check<Self> {
        let logic = v.get("logic").map(|l| Logic::read(l, level)).transpose()?;
        Ok(Self {
            sprites: v.get("sprites").map(|s| Sprites::read(s, logic.as_ref())).transpose()?,
            camera: v.get("camera").map(|c| Camera::read(c, level)).transpose()?,
            jump: v.get("jump").map(Jump::read).transpose()?,
            platforms: v.get("platforms").map(|p| Platform::read_all(p, level)).transpose()?,
            effects: v.get("effects").map(|e| Effects::read(e, level)).transpose()?,
            font: v.get("font").map(GameFont::read).transpose()?,
            people: v.get("people").map(|p| People::read(p, level)).transpose()?,
            logic,
        })
    }

    pub fn write(&self, o: &mut Map<String, Value>) {
        let mut put = |k: &str, v: Option<Value>| {
            if let Some(v) = v {
                o.insert(k.into(), v);
            }
        };
        put("logic", self.logic.as_ref().map(Logic::to_json));
        put("sprites", self.sprites.as_ref().map(Sprites::to_json));
        put("camera", self.camera.map(Camera::to_json));
        put("jump", self.jump.map(Jump::to_json));
        put("platforms", self.platforms.as_ref().map(|p| p.iter().map(Platform::to_json).collect()));
        put("effects", self.effects.as_ref().map(Effects::to_json));
        put("font", self.font.as_ref().map(GameFont::to_json));
        put("people", self.people.as_ref().map(People::to_json));
    }
}
