//! Fiches de l’Atelier 2D : mécaniques, plateformes, personnages, sprites, caméra, saut, effets,
//! police, aides, affichage du jeu et liaisons entre niveaux.

use std::sync::Arc;

use asterelle_studios::levels::{HINTS, Hud, Layer, Level, Link, Minimap, Score, Stamp};
use asterelle_studios::mechanics::{
    Act, Actor, CAMERA_FIELDS, Camera, Clip, Compare, Condition, Effects, GameFont, JUMP_FIELDS, Jump, Logic, PLATFORM_FIELDS, Particle, People, Piece, Platform, Pose, Scope,
    Sheet, Sprites, Transition, Trigger, Variant,
};
use asterelle_studios::play::{Stages, Way};
use serde_json::{Value, json};

use crate::forms::{Choice, Kind};

pub(crate) const REOPEN: &str = "Le niveau a changé. Rouvre la fiche.";
const LOST: &str = "Cette fiche n’existe plus. Rouvre-la.";

/// Fichier choisi sur le disque : nom et contenu.
pub type Picked = Option<(String, Arc<Vec<u8>>)>;

/// Ce qu’une fiche demande à l’atelier.
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Level(Box<Level>),
    Stamp(String),
    Balance(Score),
}

/// Départ marqué sur la carte et case choisie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spots {
    pub from: usize,
    pub to: usize,
}

fn text(key: &str, label: &str, value: impl ToString) -> (String, String, String, bool) {
    (key.into(), label.into(), value.to_string(), false)
}

fn pick(key: &str, title: &str, options: Vec<(String, String)>, now: &str) -> (String, Choice) {
    let selected = options.iter().position(|o| o.0 == now).unwrap_or(0);
    (key.into(), Choice { title: title.into(), options, selected })
}

fn plain(n: f64) -> String {
    n.to_string().replace('.', ",")
}

fn cells(level: &Level, layer: Layer, tile: &str) -> Vec<usize> {
    (0..level.width * level.height).filter(|c| level.cell(layer, *c) == Some(tile)).collect()
}

/// Choix et champ d’une condition, avec la condition déjà enregistrée.
fn condition(logic: &Logic, now: Option<&Condition>, optional: bool, choices: &mut Vec<(String, Choice)>, values: &mut Vec<(String, String, String, bool)>) {
    let (kind, item, variable, compare, value) = match now {
        None => ("", String::new(), "", Compare::Gte, 0.),
        Some(Condition::Item(i)) => ("item", i.clone(), "", Compare::Gte, 0.),
        Some(Condition::Variable { variable, compare, value }) => ("variable", String::new(), variable.as_str(), *compare, *value),
    };
    let mut kinds = Vec::new();
    if optional {
        kinds.push((String::new(), "Aucune".to_owned()));
    }
    kinds.push(("item".into(), "Objet dans le sac".into()));
    if !logic.variables.is_empty() {
        kinds.push(("variable".into(), "Valeur d’une variable".into()));
        choices.push(pick("if", "Condition", kinds, kind));
        choices.push(pick("ifVariable", "Variable à vérifier", logic.variables.iter().map(|v| (v.id.clone(), v.name.clone())).collect(), variable));
        choices.push(pick("compare", "Comparaison", Compare::ALL.iter().map(|c| (c.key().into(), c.label().into())).collect(), compare.key()));
    } else {
        choices.push(pick("if", "Condition", kinds, kind));
    }
    values.push(text("ifItem", "Nom de l’objet attendu", item));
    values.push(text("ifValue", "Valeur attendue", plain(value)));
}

/// Champs sans effet avec les choix en cours.
pub(crate) fn hidden(op: &str, choices: &[(String, Choice)], picks: &[usize]) -> Vec<&'static str> {
    let at = |key: &str| choices.iter().zip(picks).find(|(c, _)| c.0 == key).and_then(|((_, c), p)| c.options.get(*p)).map(|o| o.0.as_str());
    let mut out = Vec::new();
    match at("if") {
        Some("item") => out.extend(["ifVariable", "compare", "ifValue"]),
        Some("variable") => out.push("ifItem"),
        Some(_) => out.extend(["ifVariable", "compare", "ifValue", "ifItem"]),
        None => {}
    }
    if op == "rule" {
        if !matches!(at("trigger").and_then(Trigger::parse), Some(Trigger::Enter | Trigger::Interact)) {
            out.push("zone");
        }
        match at("action").and_then(Act::parse) {
            Some(Act::Set | Act::Add) => out.extend(["gate", "message"]),
            Some(Act::Open | Act::Close) => out.extend(["variable", "value", "message"]),
            _ => out.extend(["variable", "value", "gate"]),
        }
    }
    if op == "effects" {
        if at("particle") == Some("off") {
            out.extend(["color", "intensity"]);
        }
        if at("transition") == Some("off") {
            out.push("duration");
        }
    }
    if op == "pose" {
        if at("clip") == Some("") {
            out.extend(["ifVariable", "compare", "ifValue"]);
        } else if at("ifVariable") == Some("") {
            out.extend(["compare", "ifValue"]);
        }
    }
    out
}

/// Fiche `op` ; `id` : pièce à modifier (vide pour une nouvelle). `None` si elle n’a pas de sens ici.
pub(crate) fn form(level: &Level, stages: &Stages, op: &'static str, id: &str, at: Spots, file: Picked) -> Option<Kind> {
    let m = &level.mechanics;
    let blank = Logic { slots: 4, ..Logic::default() };
    let logic = m.logic.as_ref().unwrap_or(&blank);
    let people = m.people.clone().unwrap_or_default();
    let new = id.is_empty();
    let (mut values, mut choices, mut toggles, mut notes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut confirm = "Enregistrer";
    let mut removable = None;
    let cell: usize = id.parse().unwrap_or(at.to);
    let route =
        |start: usize, end: usize| if start == end { format!("Case {}", level.spot(start)) } else { format!("Départ {}, arrivée {}", level.spot(start), level.spot(end)) };
    let title = match op {
        "link" => {
            let mut options = vec![(String::new(), "Fin du jeu".to_owned())];
            for s in &stages.0 {
                options.extend(cells(&s.level, Layer::Objects, "spawn").into_iter().map(|c| (format!("{}|{c}", s.level.id), format!("{}, départ {}", s.title, s.level.spot(c)))));
            }
            let now = level.links.get(&cell).map(|l| format!("{}|{}", l.level_id, l.entry)).unwrap_or_default();
            choices.push(pick("target", "Niveau d’arrivée", options, &now));
            if let Way::Broken(why) = stages.way(level, cell) {
                notes.push(why.to_owned());
            }
            format!("Sortie {}", level.spot(cell))
        }
        "variable" => {
            let v = logic.variables.iter().find(|v| v.id == id);
            values.push(text("name", "Nom de la variable", v.map_or("", |v| &v.name)));
            values.push(text("initial", "Valeur de départ", plain(v.map_or(0., |v| v.initial))));
            choices.push(pick("scope", "Périmètre", Scope::ALL.iter().map(|s| (s.key().into(), s.label().into())).collect(), v.map_or("level", |v| v.scope.key())));
            removable = v.map(|_| "Retirer la variable");
            if new { "Nouvelle variable" } else { "Modifier la variable" }.into()
        }
        "zone" => {
            let z = logic.zones.iter().find(|z| z.id == id);
            values.push(text("name", "Nom de la zone", z.map_or("", |z| &z.name)));
            values.push(text("prompt", "Invitation à interagir (facultatif)", z.map_or("", |z| &z.prompt)));
            match z {
                Some(z) => notes.push(format!("De {}, {} à {}, {}", z.min[0] + 1, z.min[1] + 1, z.max[0] + 1, z.max[1] + 1)),
                None => notes.push(format!("De {} à {}", level.spot(at.from), level.spot(at.to))),
            }
            removable = z.map(|_| "Retirer la zone");
            if new { "Nouvelle zone" } else { "Modifier la zone" }.into()
        }
        "rule" => {
            let r = logic.rules.iter().find(|r| r.id == id);
            choices.push(pick("trigger", "Déclencheur", Trigger::ALL.iter().map(|x| (x.key().into(), x.label().into())).collect(), r.map_or("begin", |r| r.trigger.key())));
            if !logic.zones.is_empty() {
                choices.push(pick("zone", "Zone concernée", logic.zones.iter().map(|z| (z.id.clone(), z.name.clone())).collect(), r.and_then(|r| r.zone.as_deref()).unwrap_or("")));
            }
            choices.push(pick("action", "Action de la règle", Act::ALL.iter().map(|x| (x.key().into(), x.label().into())).collect(), r.map_or("message", |r| r.action.key())));
            if !logic.variables.is_empty() {
                choices.push(pick(
                    "variable",
                    "Variable à modifier",
                    logic.variables.iter().map(|v| (v.id.clone(), v.name.clone())).collect(),
                    r.and_then(|r| r.variable.as_deref()).unwrap_or(""),
                ));
            }
            let gates = cells(level, Layer::Walls, "gate");
            if !gates.is_empty() {
                let now = r.and_then(|r| r.gate).map(|g| g.to_string()).unwrap_or_default();
                choices.push(pick("gate", "Porte de la règle", gates.iter().map(|g| (g.to_string(), format!("Porte {}", level.spot(*g)))).collect(), &now));
            }
            values.push(text("message", "Message à afficher", r.and_then(|r| r.message.clone()).unwrap_or_default()));
            values.push(text("value", "Valeur", plain(r.and_then(|r| r.value).unwrap_or(1.))));
            condition(logic, r.and_then(|r| r.condition.as_ref()), true, &mut choices, &mut values);
            removable = r.map(|_| "Retirer la règle");
            if new { "Nouvelle règle" } else { "Modifier la règle" }.into()
        }
        "switch" => {
            let s = logic.switches.iter().find(|s| s.cell == cell);
            choices.push(pick(
                "mode",
                "Résultat à chaque passage",
                vec![("open".into(), "Ouvrir".into()), ("toggle".into(), "Alterner ouvert et fermé".into())],
                if s.is_some_and(|s| s.toggle) { "toggle" } else { "open" },
            ));
            for g in cells(level, Layer::Walls, "gate") {
                toggles.push((g.to_string(), format!("Porte {}", level.spot(g)), s.is_some_and(|s| s.gates.contains(&g))));
            }
            if toggles.is_empty() {
                notes.push("Dessine d’abord une porte dans le calque Collisions".into());
            }
            removable = s.map(|_| "Retirer la liaison");
            format!("Interrupteur {}", level.spot(cell))
        }
        "item" => {
            let i = logic.items.iter().find(|i| i.0 == cell);
            values.push(text("label", "Nom de l’objet", i.map_or("", |i| &i.1)));
            removable = i.map(|_| "Retirer le nom");
            format!("Objet du sac {}", level.spot(cell))
        }
        "collectible" => {
            let c = logic.collectibles.iter().find(|c| c.0 == cell);
            condition(logic, c.map(|c| &c.1), false, &mut choices, &mut values);
            removable = c.map(|_| "Retirer la condition");
            notes.push("Le joueur ramasse ce cristal seulement si la condition est remplie".into());
            format!("Cristal {}", level.spot(cell))
        }
        "slots" => {
            choices.push(pick("slots", "Nombre de places dans le sac", (1..=8).map(|n| (n.to_string(), n.to_string())).collect(), &logic.slots.to_string()));
            "Sac du personnage".into()
        }
        "platform" => {
            let p = m.platforms.iter().flatten().find(|p| p.id == id);
            if new && m.platforms.as_ref().is_some_and(|p| p.len() >= 12) {
                return None;
            }
            values.push(text("name", "Nom de la plateforme", p.map_or(String::new(), |p| p.name.clone())));
            for (i, (key, label, _, start)) in PLATFORM_FIELDS.into_iter().enumerate() {
                values.push(text(key, label, p.map_or(start, |p| i64::from([p.route.travel, p.route.pause_a, p.route.pause_b][i]))));
            }
            notes.push(p.map_or_else(|| route(at.from, at.to), |p| route(p.route.start, p.route.end)));
            removable = p.map(|_| "Retirer la plateforme");
            if new { "Nouvelle plateforme" } else { "Modifier la plateforme" }.into()
        }
        "actor" => {
            let a = people.actors.iter().find(|a| a.id == id);
            values.push(text("name", "Nom du personnage", a.map_or("Gardien", |a| &a.name)));
            values.push(text("message", "Message quand le joueur approche (facultatif)", a.map_or("", |a| &a.message)));
            values.push(text("travel", "Durée de la patrouille (ms)", a.map_or(1400, |a| a.route.travel)));
            values.push(text("radius", "Distance de réaction (cases)", a.map_or(1, |a| a.radius)));
            choices.push(looks("variant", "Apparence du personnage", &people, a.map_or("", |a| &a.variant)));
            notes.push(a.map_or_else(|| route(at.from, at.to), |a| route(a.route.start, a.route.end)));
            removable = a.map(|_| "Retirer le personnage");
            if new { "Nouveau personnage" } else { "Modifier le personnage" }.into()
        }
        "variant" => {
            let v = people.variants.iter().find(|v| v.id == id);
            values.push(text("name", "Nom de la variante", v.map_or_else(|| format!("Variante {}", people.variants.len() + 1), |v| v.name.clone())));
            values.push(text("color", "Couleur", v.map_or("#f4b4d7", |v| &v.color)));
            values.push(text("speed", "Cadence de l’animation (%)", v.map_or(100, |v| v.speed)));
            removable = v.map(|_| "Retirer la variante");
            if new { "Nouvelle variante" } else { "Modifier la variante" }.into()
        }
        "player" => {
            choices.push(looks("player", "Variante du joueur", &people, &people.player));
            "Apparence du joueur".into()
        }
        "sheet" => {
            let (name, bytes) = file.as_ref()?;
            let (w, h) = image::load_from_memory(bytes).map(|i| (i.width(), i.height())).ok()?;
            let side = if w.is_multiple_of(h) && w / h <= 96 { h } else { 32.min(w).min(h) };
            values.push(text("cellWidth", "Largeur d’une image (px)", side));
            values.push(text("cellHeight", "Hauteur d’une image (px)", side));
            notes.push(format!("{name}, {w} × {h} px"));
            if m.sprites.as_ref().is_some_and(|s| s.sheet.is_some()) {
                notes.push("La nouvelle feuille remplace les images et les animations de ce niveau".into());
            }
            "Feuille de sprites".into()
        }
        "labels" => {
            let sheet = m.sprites.as_ref()?.sheet.as_ref()?;
            values.push(("labels".into(), "Noms des images, un par ligne".into(), sheet.names().join("\n"), true));
            "Nommer les images".into()
        }
        "clip" => {
            let sprites = m.sprites.as_ref()?;
            let count = sprites.sheet.as_ref()?.count();
            let c = sprites.clip(id);
            values.push(text("name", "Nom de l’animation", c.map_or("", |c| &c.name)));
            values.push(text(
                "frames",
                "Images, dans l’ordre",
                c.map_or_else(
                    || if count > 1 { format!("1-{}", count.min(72)) } else { "1".into() },
                    |c| c.frames.iter().map(|f| (f + 1).to_string()).collect::<Vec<_>>().join(", "),
                ),
            ));
            values.push(text("fps", "Images par seconde", c.map_or(8, |c| c.fps)));
            values.push(text("repeats", "Lectures (0 pour une boucle)", c.map_or(0, |c| c.repeats)));
            notes.push(format!("Images de 1 à {count}. Écris 1-4 pour une suite, ou 1, 3, 2"));
            removable = c.map(|_| "Retirer l’animation");
            if new { "Nouvelle animation" } else { "Modifier l’animation" }.into()
        }
        "pose" => {
            let (sprites, pose) = (m.sprites.as_ref()?, Pose::parse(id)?);
            let mut clips = vec![(String::new(), "Personnage par défaut".to_owned())];
            clips.extend(sprites.clips.iter().map(|c| (c.id.clone(), c.name.clone())));
            choices.push(pick("clip", "Animation", clips, sprites.state(pose).map_or("", |c| &c.id)));
            if !logic.variables.is_empty() {
                let (variable, compare, value) = match sprites.conditions.iter().find(|c| c.0 == pose).map(|c| &c.1) {
                    Some(Condition::Variable { variable, compare, value }) => (variable.as_str(), *compare, *value),
                    _ => ("", Compare::Gte, 1.),
                };
                let mut list = vec![(String::new(), "Toujours".to_owned())];
                list.extend(logic.variables.iter().map(|v| (v.id.clone(), v.name.clone())));
                choices.push(pick("ifVariable", "Condition", list, variable));
                choices.push(pick("compare", "Comparaison", Compare::ALL.iter().map(|c| (c.key().into(), c.label().into())).collect(), compare.key()));
                values.push(text("ifValue", "Valeur attendue", plain(value)));
            }
            pose.label().into()
        }
        "camera" => {
            let c = m.camera.unwrap_or_else(|| {
                let start = json!({ "width": level.width.min(10), "height": level.height.min(8) });
                Camera::read(&start, level).expect("cadre valide")
            });
            let now = c.to_json();
            values.extend(CAMERA_FIELDS.iter().map(|(k, l)| text(k, l, &now[*k])));
            removable = m.camera.map(|_| "Afficher tout le niveau");
            notes.push("En cases, comptées à partir de 1. Le cadre reste immobile tant que le joueur est dans la zone neutre".into());
            "Caméra du niveau".into()
        }
        "jump" => {
            let now = m.jump.unwrap_or_default().to_json();
            values.extend(JUMP_FIELDS.iter().map(|(k, l, ..)| text(k, l, &now[*k])));
            removable = m.jump.map(|_| "Désactiver le saut");
            "Saut du personnage".into()
        }
        "effects" => {
            let e = m.effects.clone().unwrap_or_else(|| Effects::read(&json!({ "cell": at.to }), level).expect("effets valides"));
            choices.push(pick("particle", "Particules", Particle::ALL.iter().map(|p| (p.key().into(), p.label().into())).collect(), e.particle.key()));
            choices.push(pick("transition", "Entrée depuis un autre niveau", Transition::ALL.iter().map(|p| (p.key().into(), p.label().into())).collect(), e.transition.key()));
            values.push(text("color", "Couleur des particules", &e.color));
            values.push(text("intensity", "Quantité (2 à 24)", e.intensity));
            values.push(text("duration", "Durée de la transition (ms)", e.duration));
            toggles.push(("move".into(), format!("Placer l’émetteur sur la case {}", level.spot(at.to)), false));
            notes.push(format!("Émetteur : case {}", level.spot(e.cell)));
            removable = m.effects.as_ref().map(|_| "Retirer les effets");
            "Effets et transitions".into()
        }
        "font" => {
            let f = m.font.as_ref();
            if file.is_none() && f.is_none() {
                return None;
            }
            values.push(text("size", "Taille (11 à 28 px)", f.map_or(16, |f| f.size)));
            values.push(text("spacing", "Espacement (0 à 5 px)", plain(f.map_or(0., |f| f.spacing))));
            notes.push(file.as_ref().map(|f| f.0.clone()).or(f.map(|f| f.name.clone())).unwrap_or_default());
            removable = f.map(|_| "Utiliser la police d’origine");
            "Police du jeu".into()
        }
        "hints" => {
            values.extend(HINTS.iter().map(|(k, l)| text(k, &format!("{l} (facultatif)"), level.hints.get(k).cloned().unwrap_or_default())));
            notes.push("140 caractères au plus par message".into());
            "Aides du joueur".into()
        }
        "hud" => {
            toggles.extend([
                ("map".to_owned(), "Afficher la minicarte".to_owned(), level.minimap.enabled),
                ("fog".into(), "Masquer les zones inexplorées".into(), level.minimap.fog),
                ("hud".into(), "Afficher les informations de partie".into(), level.hud.enabled),
                ("clock".into(), "Voir le temps".into(), level.hud.clock),
                ("crystals".into(), "Voir les cristaux".into(), level.hud.crystals),
            ]);
            values.push(text("objective", "Objectif à afficher (facultatif)", &level.hud.objective));
            values.push(text("timer", "Temps maximum (secondes, 0 pour aucun)", level.timer));
            score_fields(&mut values, &level.score);
            "Minicarte, temps et score".into()
        }
        "balance" => {
            score_fields(&mut values, &level.score);
            notes.push("Le dernier essai enregistré est rejoué avec ce barème".into());
            confirm = "Comparer";
            "Comparer deux barèmes".into()
        }
        "ground" => {
            values.push(text("seed", "Graine", &level.seed));
            notes.push("La même graine donne toujours le même sol. Les autres calques ne changent pas".into());
            confirm = "Générer le sol";
            "Générer un sol".into()
        }
        "stamp" => {
            values.push(text("label", "Nom du motif", ""));
            notes.push(format!("De {} à {}", level.spot(at.from), level.spot(at.to)));
            "Enregistrer un motif".into()
        }
        _ => return None,
    };
    Some(Kind::Level { op, id: id.to_owned(), title, values, choices, toggles, notes, confirm, removable, at, file, base: Box::new(level.clone()) })
}

fn looks(key: &str, title: &str, people: &People, now: &str) -> (String, Choice) {
    let mut options = vec![(String::new(), "Apparence d’origine".to_owned())];
    options.extend(people.variants.iter().map(|v| (v.id.clone(), v.name.clone())));
    pick(key, title, options, now)
}

fn score_fields(values: &mut Vec<(String, String, String, bool)>, s: &Score) {
    values.push(text("crystal", "Points par cristal", s.crystal));
    values.push(text("checkpoint", "Points par repère", s.checkpoint));
    values.push(text("exit", "Points à la sortie", s.exit));
}

/// Numéros d’images écrits par la personne : « 1-4, 2 » donne 0, 1, 2, 3, 1.
fn frames(raw: &str) -> Result<Vec<usize>, String> {
    let bad = || "Écris des numéros d’images séparés par des virgules.".to_owned();
    let one = |s: &str| s.trim().parse::<usize>().ok().filter(|n| *n > 0).ok_or_else(bad);
    let mut out = Vec::new();
    for part in raw.split([',', ';', ' ']).map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (one(a)?, one(b)?);
                if a.abs_diff(b) >= 96 {
                    return Err(bad());
                }
                if a <= b { out.extend((a..=b).map(|n| n - 1)) } else { out.extend((b..=a).rev().map(|n| n - 1)) }
            }
            None => out.push(one(part)? - 1),
        }
    }
    Ok(out)
}

/// Feuille choisie en PNG, WebP ou JPEG : le niveau garde toujours un PNG.
fn as_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.starts_with(&[137, 80, 78, 71]) {
        return Ok(bytes.to_vec());
    }
    let img = image::load_from_memory(bytes).map_err(|_| "L’image est illisible.")?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|_| "L’image est illisible.")?;
    Ok(out.into_inner())
}

/// Résultat d’une fiche ; `remove` : bouton de retrait.
#[expect(clippy::too_many_arguments, reason = "contenu complet de la fiche")]
pub(crate) fn build(level: &Level, op: &str, id: &str, at: Spots, file: &Picked, fields: &[(String, String)], on: &[String], remove: bool) -> Result<Done, String> {
    let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.trim()).unwrap_or_default();
    // Nombre à virgule écrit à la française.
    let num = |k: &str| get(k).replace(',', ".");
    let whole = |k: &str, label: &str, max: u32| get(k).parse::<u32>().ok().filter(|n| *n <= max).ok_or_else(|| format!("{label} : choisis un nombre entre 0 et {max}."));
    let ticked = |k: &str| on.iter().any(|x| x == k);
    let key = if id.is_empty() { asterelle_studios::carnet::fresh_id() } else { id.to_owned() };
    let cell: usize = id.parse().unwrap_or(at.to);
    let mut next = level.clone();
    let m = &mut next.mechanics;
    let score = || -> Result<Score, String> {
        Ok(Score { crystal: whole("crystal", "Cristal", 9999)?, checkpoint: whole("checkpoint", "Repère", 9999)?, exit: whole("exit", "Sortie", 9999)? })
    };
    let when = || match get("if") {
        "item" => json!({ "item": get("ifItem") }),
        "variable" => json!({ "variable": get("ifVariable"), "compare": get("compare"), "value": num("ifValue") }),
        _ => Value::Null,
    };
    let piece = match op {
        "variable" => Some((Piece::Variable, json!({ "id": key, "name": get("name"), "scope": get("scope"), "initial": num("initial") }))),
        "zone" => {
            let (first, last) = match level.mechanics.logic.iter().flat_map(|l| &l.zones).find(|z| z.id == id) {
                Some(z) => (z.min[1] * level.width + z.min[0], z.max[1] * level.width + z.max[0]),
                None if id.is_empty() => (at.from, at.to),
                None => return Err(LOST.into()),
            };
            Some((Piece::Zone, json!({ "id": key, "name": get("name"), "prompt": get("prompt"), "first": first, "last": last })))
        }
        "rule" => Some((
            Piece::Rule,
            json!({ "id": key, "trigger": get("trigger"), "action": get("action"), "zone": get("zone"), "variable": get("variable"), "value": num("value"),
                "gate": get("gate").parse::<usize>().ok(), "message": get("message"), "condition": when() }),
        )),
        "switch" => Some((Piece::Switch, json!({ "cell": cell, "mode": get("mode"), "gates": on.iter().filter_map(|g| g.parse::<usize>().ok()).collect::<Vec<_>>() }))),
        "item" => Some((Piece::Item, json!({ "cell": cell, "label": get("label") }))),
        "collectible" => Some((Piece::Collectible, json!({ "cell": cell, "condition": when() }))),
        _ => None,
    };
    if let Some((piece, row)) = piece {
        let key = match piece {
            Piece::Switch | Piece::Item | Piece::Collectible => cell.to_string(),
            _ => key,
        };
        let logic = m.logic.clone().unwrap_or(Logic { slots: 4, ..Logic::default() });
        m.logic = Some(logic.with(level, piece, Some(&key), (!remove).then_some(&row))?);
        if let Some(sprites) = &m.sprites {
            // Une variable retirée ne doit plus conditionner une animation.
            m.sprites = Some(Sprites::read(&sprites.to_json(), m.logic.as_ref())?);
        }
        return Ok(Done::Level(Box::new(next)));
    }
    match op {
        "link" => {
            next.links.remove(&cell);
            if let Some((level_id, entry)) = get("target").split_once('|') {
                next.links.insert(cell, Link { level_id: level_id.into(), entry: entry.parse().unwrap_or(0) });
            }
        }
        "slots" => m.logic.get_or_insert_with(Logic::default).slots = get("slots").parse().map_err(|_| "Choisis de une à huit places.")?,
        "platform" => {
            let mut all = m.platforms.clone().unwrap_or_default();
            let old = all.iter().position(|p| p.id == id);
            if remove {
                all.retain(|p| p.id != id);
            } else {
                let (start, end) = old.map_or((at.from, at.to), |i| (all[i].route.start, all[i].route.end));
                let row = json!({ "id": key, "name": get("name"), "start": start, "end": end, "travel": get("travel"), "pauseA": get("pauseA"), "pauseB": get("pauseB") });
                let p = Platform::read(&row, level)?;
                if !p.free(level) {
                    return Err("Dégage les murs et les obstacles sur le trajet de la plateforme.".into());
                }
                match old {
                    Some(i) => all[i] = p,
                    None => all.push(p),
                }
            }
            m.platforms = Some(all);
        }
        "actor" => {
            let mut people = m.people.clone().unwrap_or_default();
            let old = people.actors.iter().position(|p| p.id == id);
            if remove {
                people.actors.retain(|a| a.id != id);
            } else {
                let (start, end) = old.map_or((at.from, at.to), |i| (people.actors[i].route.start, people.actors[i].route.end));
                let row = json!({ "id": key, "name": get("name"), "start": start, "end": end, "variant": get("variant"), "travel": get("travel"), "radius": get("radius"), "message": get("message") });
                let a = Actor::read(&row, level, &people.variants)?;
                if !a.free(level) {
                    return Err("Le trajet doit rester sur un sol praticable, sans mur ni obstacle.".into());
                }
                match old {
                    Some(i) => people.actors[i] = a,
                    None => people.actors.push(a),
                }
            }
            m.people = Some(People::read(&people.to_json(), level)?);
        }
        "variant" => {
            let mut people = m.people.clone().unwrap_or_default();
            if remove {
                people.variants.retain(|v| v.id != id);
            } else {
                hex(get("color"))?;
                let v = Variant::read(&json!({ "id": key, "name": get("name"), "color": get("color"), "speed": get("speed") }))?;
                match people.variants.iter_mut().find(|x| x.id == id) {
                    Some(x) => *x = v,
                    None => people.variants.push(v),
                }
            }
            m.people = Some(People::read(&people.to_json(), level)?);
        }
        "player" => m.people.get_or_insert_with(People::default).player = get("player").into(),
        "sheet" => {
            let bytes = &file.as_ref().ok_or("Choisis une feuille de sprites.")?.1;
            let sheet = Sheet::from_png(&as_png(bytes)?, get("cellWidth"), get("cellHeight"), &[])?;
            m.sprites = Some(Sprites { sheet: Some(sheet), ..Sprites::default() });
        }
        "labels" => {
            let sheet = m.sprites.as_mut().and_then(|s| s.sheet.as_mut()).ok_or(LOST)?;
            let mut names = fields.iter().find(|f| f.0 == "labels").map(|f| f.1.lines().map(str::to_owned).collect::<Vec<_>>()).unwrap_or_default();
            names.resize(sheet.count(), String::new());
            sheet.labels =
                names.into_iter().enumerate().map(|(i, n)| if n.trim() == format!("Image {}", i + 1) { String::new() } else { n.trim().chars().take(45).collect() }).collect();
        }
        "clip" => {
            let mut sprites = m.sprites.clone().ok_or(LOST)?;
            if remove {
                sprites.clips.retain(|c| c.id != id);
            } else {
                let sheet = sprites.sheet.as_ref().ok_or(LOST)?;
                let clip = Clip::read(&json!({ "id": key, "name": get("name"), "frames": frames(get("frames"))?, "fps": get("fps"), "repeats": get("repeats") }), sheet)?;
                match sprites.clips.iter_mut().find(|c| c.id == id) {
                    Some(c) => *c = clip,
                    None => sprites.clips.push(clip),
                }
            }
            m.sprites = Some(Sprites::read(&sprites.to_json(), m.logic.as_ref())?);
        }
        "pose" => {
            let mut sprites = m.sprites.clone().ok_or(LOST)?;
            let pose = Pose::parse(id).ok_or(LOST)?;
            sprites.states.retain(|s| s.0 != pose);
            sprites.conditions.retain(|c| c.0 != pose);
            let mut row = sprites.to_json();
            if !get("clip").is_empty() {
                row["states"][id] = json!(get("clip"));
                if !get("ifVariable").is_empty() {
                    row["conditions"][id] = json!({ "variable": get("ifVariable"), "compare": get("compare"), "value": num("ifValue") });
                }
            }
            m.sprites = Some(Sprites::read(&row, m.logic.as_ref())?);
        }
        "camera" | "jump" | "effects" | "font" if remove => match op {
            "camera" => m.camera = None,
            "jump" => m.jump = None,
            "effects" => m.effects = None,
            _ => m.font = None,
        },
        "camera" => m.camera = Some(Camera::read(&object(fields), level)?),
        "jump" => m.jump = Some(Jump::read(&object(fields))?),
        "effects" => {
            hex(get("color"))?;
            let mut row = object(fields);
            row["cell"] = json!(if ticked("move") { at.to } else { m.effects.as_ref().map_or(at.to, |e| e.cell) });
            m.effects = Some(Effects::read(&row, level)?);
        }
        "font" => {
            m.font = Some(match (file, &m.font) {
                (Some((name, bytes)), _) => GameFont::from_file(name, bytes, get("size"), &num("spacing"))?,
                (None, Some(old)) => {
                    let mut row = old.to_json();
                    row["size"] = json!(get("size"));
                    row["spacing"] = json!(num("spacing"));
                    GameFont::read(&row)?
                }
                _ => return Err(LOST.into()),
            });
        }
        "hints" => {
            next.hints = HINTS.iter().filter(|(k, _)| !get(k).is_empty()).map(|(k, _)| (*k, get(k).chars().take(140).collect())).collect();
        }
        "hud" => {
            next.minimap = Minimap { enabled: ticked("map"), fog: ticked("fog") };
            next.hud = Hud { enabled: ticked("hud"), clock: ticked("clock"), crystals: ticked("crystals"), objective: get("objective").chars().take(140).collect() };
            next.timer = whole("timer", "Temps maximum", 3600)?;
            next.score = score()?;
        }
        "balance" => return Ok(Done::Balance(score()?)),
        "ground" => {
            if get("seed").is_empty() {
                return Err("Écris une graine pour générer le décor.".into());
            }
            next.generate_ground(get("seed"));
        }
        "stamp" => {
            Stamp::cut(level, Layer::Ground, Some(at.from), at.to, get("label"), &key)?;
            return Ok(Done::Stamp(get("label").into()));
        }
        _ => return Err(LOST.into()),
    }
    Ok(Done::Level(Box::new(next)))
}

fn object(fields: &[(String, String)]) -> Value {
    Value::Object(fields.iter().map(|(k, v)| (k.clone(), json!(v.trim()))).collect())
}

fn hex(color: &str) -> Result<(), String> {
    let ok = color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if ok { Ok(()) } else { Err("Écris la couleur en hexadécimal, par exemple #f4b4d7.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_read_lists_and_ranges() {
        assert_eq!(frames("1-4, 2").unwrap(), [0, 1, 2, 3, 1]);
        assert_eq!(frames("3-1").unwrap(), [2, 1, 0]);
        assert!(frames("0").is_err() && frames("a").is_err() && frames("1-9999999").is_err());
    }
}
