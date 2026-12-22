//! Essai d’un niveau 2D : pas, chrono, règles, saut, plateformes, personnages, passages entre
//! niveaux, reprise au repère et rejeu (`Zc`, `Qc`, `el`, `xl`, `Sl`, `wl`, `ty` de la 0.8.2).
//!
//! Le comportement est comparé pas à pas au vrai moteur dans `tests/play.rs`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::levels::{Facing, HINTS, Layer, Level};
use crate::mechanics::{Act, Compare, Condition, Particle, Platform, Pose, Scope, Trigger, Zone};

type Values = BTreeMap<String, f64>;

/// Objet rangé dans le sac, avec sa case d’origine.
#[derive(Clone, Debug, PartialEq)]
pub struct Bagged {
    pub label: String,
    pub level: String,
    pub cell: usize,
}

/// Ce qui suit le personnage d’un niveau à l’autre (`Vc`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Shared {
    pub player: Values,
    pub game: Values,
    pub inventory: Vec<Option<Bagged>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Motion {
    start: u64,
    end: u64,
    queued: bool,
}

/// Partie en cours dans un niveau.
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
    pub paused: bool,
    pub reason: String,
    pub hint: String,
    seen_hints: BTreeSet<&'static str>,
    /// Millisecondes écoulées dans ce niveau.
    pub elapsed: u64,
    pub picked: BTreeSet<usize>,
    pub open_gates: BTreeSet<usize>,
    pub variables: Values,
    pub shared: Shared,
    /// Cases traversées et cases découvertes, pour la minicarte.
    pub trail: BTreeSet<usize>,
    pub discovered: BTreeSet<usize>,
    /// Arrivée depuis un autre niveau : une transition se joue.
    pub transition: bool,
    pub riding: Option<String>,
    pub near: BTreeSet<String>,
    /// Cases et instants des dernières particules.
    pub particles: Vec<(usize, u64)>,
    pub pose: Pose,
    pub pose_since: u64,
    pose_latest: u64,
    motion: Option<Motion>,
    view: Option<(i64, i64)>,
}

impl Play {
    /// Premier départ praticable, ou `None`.
    pub fn first_spawn(level: &Level) -> Option<usize> {
        (0..level.width * level.height).find(|i| level.cell(Layer::Objects, *i) == Some("spawn") && !level.blocked(*i, None))
    }

    /// Commence au premier départ praticable, ou `None` si le niveau n’en a pas.
    pub fn start(level: &Level) -> Option<Self> {
        Self::enter(level, Self::first_spawn(level)?, Shared::default(), None, false)
    }

    /// `Zc` : entre dans un niveau, en gardant portes, variables et objets d’une visite passée.
    fn enter(level: &Level, cell: usize, shared: Shared, before: Option<Play>, restored: bool) -> Option<Self> {
        if level.blocked(cell, before.as_ref()) {
            return None;
        }
        let facing = level.facings.get(&cell).copied().unwrap_or(Facing::Down);
        let (variables, open_gates, picked) = before.map(|b| (b.variables, b.open_gates, b.picked)).unwrap_or_default();
        let mut play = Self {
            index: cell,
            facing,
            checkpoint: cell,
            checkpoint_facing: facing,
            collected: BTreeSet::new(),
            checkpoints: BTreeSet::new(),
            won: false,
            expired: false,
            paused: false,
            reason: String::new(),
            hint: String::new(),
            seen_hints: BTreeSet::new(),
            elapsed: 0,
            picked,
            open_gates,
            variables,
            shared,
            trail: BTreeSet::new(),
            discovered: BTreeSet::new(),
            transition: false,
            riding: None,
            near: BTreeSet::new(),
            particles: Vec::new(),
            pose: Pose::Idle,
            pose_since: 0,
            pose_latest: 0,
            motion: None,
            view: None,
        };
        let logic = level.mechanics.logic.as_ref();
        if level.count("item") > 0 {
            let slots = logic.map_or(4, |l| l.slots);
            while play.shared.inventory.len() < slots {
                play.shared.inventory.push(None);
            }
        }
        for v in logic.iter().flat_map(|l| &l.variables) {
            play.values(v.scope).entry(v.name.clone()).or_insert(v.initial);
        }
        play.explore(level);
        if level.cell(Layer::Objects, cell) == Some("spawn") {
            play.show_hint(level, Some("spawn"));
        }
        if !restored {
            play.run_rules(level, Trigger::Begin, &[]);
        }
        Some(play)
    }

    fn values(&mut self, scope: Scope) -> &mut Values {
        match scope {
            Scope::Level => &mut self.variables,
            Scope::Player => &mut self.shared.player,
            Scope::Game => &mut self.shared.game,
        }
    }

    /// `Ic` : la minicarte retient le passage et découvre deux cases autour.
    fn explore(&mut self, level: &Level) {
        if !level.minimap.enabled {
            return;
        }
        self.trail.insert(self.index);
        let (x, y) = level.xy(self.index);
        for ny in (y - 2).max(0)..=(y + 2).min(level.height as i64 - 1) {
            for nx in (x - 2).max(0)..=(x + 2).min(level.width as i64 - 1) {
                self.discovered.insert(ny as usize * level.width + nx as usize);
            }
        }
    }

    fn show_hint(&mut self, level: &Level, key: Option<&str>) {
        if let Some((k, _)) = key.and_then(|k| HINTS.iter().find(|(h, _)| *h == k))
            && let Some(h) = level.hints.get(k)
            && self.seen_hints.insert(k)
        {
            self.hint = h.clone();
        }
    }

    /// `Uc`
    pub fn meets(&self, level: &Level, condition: Option<&Condition>) -> bool {
        match condition {
            None => true,
            Some(Condition::Item(item)) => self.shared.inventory.iter().flatten().any(|x| x.label.to_lowercase() == item.to_lowercase()),
            Some(Condition::Variable { variable, compare, value }) => {
                let Some(v) = level.mechanics.logic.as_ref().and_then(|l| l.variables.iter().find(|v| v.id == *variable)) else { return false };
                let values = match v.scope {
                    Scope::Level => &self.variables,
                    Scope::Player => &self.shared.player,
                    Scope::Game => &self.shared.game,
                };
                values.get(&v.name).is_some_and(|n| match compare {
                    Compare::Eq => n == value,
                    Compare::Gte => n >= value,
                    Compare::Lte => n <= value,
                })
            }
        }
    }

    /// `Gc`
    fn run_rules(&mut self, level: &Level, trigger: Trigger, zones: &[&str]) {
        let Some(logic) = level.mechanics.logic.as_ref() else { return };
        for rule in &logic.rules {
            if rule.trigger != trigger || rule.zone.as_deref().is_some_and(|z| !z.is_empty() && !zones.contains(&z)) || !self.meets(level, rule.condition.as_ref()) {
                continue;
            }
            match rule.action {
                Act::Message => self.hint = rule.message.clone().unwrap_or_default(),
                Act::Open => {
                    self.open_gates.extend(rule.gate);
                }
                Act::Close => {
                    if let Some(g) = rule.gate {
                        self.open_gates.remove(&g);
                    }
                }
                Act::Set | Act::Add => {
                    let Some(v) = rule.variable.as_ref().and_then(|id| logic.variables.iter().find(|v| v.id == *id)) else { continue };
                    let value = rule.value.unwrap_or_default();
                    let slot = self.values(v.scope).entry(v.name.clone()).or_insert(v.initial);
                    *slot = if rule.action == Act::Set { value } else { (*slot + value).clamp(-1e6, 1e6) };
                }
            }
        }
    }

    pub fn active(&self) -> bool {
        !self.won && !self.expired && !self.paused
    }

    pub fn crystals(&self, level: &Level) -> (usize, usize) {
        (self.collected.len(), level.count("crystal"))
    }

    fn set_pose(&mut self, pose: Pose) {
        if self.pose != pose || pose == Pose::Interact {
            self.pose = pose;
            self.pose_since = self.elapsed;
        }
        self.pose_latest = self.elapsed;
    }

    /// `Qc` : un pas. Rend vrai quand un point de retour vient d’être atteint.
    pub fn step(&mut self, level: &Level, facing: Facing) -> bool {
        if !self.active() {
            return false;
        }
        self.facing = facing;
        self.hint.clear();
        let from = self.index;
        let mut next = level.neighbour(from, facing);
        // Un obstacle se franchit pendant le saut, si l’arrivée est libre.
        if let Some(over) = next.filter(|n| level.cell(Layer::Walls, *n) == Some("hurdle") && self.lift(level) >= 9.)
            && let Some(landing) = level.neighbour(over, facing).filter(|n| !level.blocked(*n, Some(self)))
        {
            next = Some(landing);
        }
        let Some(next) = next.filter(|n| !level.blocked(*n, Some(self))) else {
            self.reason = "Passage bloqué.".into();
            return false;
        };
        self.index = next;
        self.riding = self.platform(level, next).map(|p| p.id.clone());
        if level.mechanics.effects.as_ref().is_some_and(|e| matches!(e.particle, Particle::Dust | Particle::Trail)) {
            self.particles.push((from, self.elapsed));
            if self.particles.len() > 6 {
                self.particles.remove(0);
            }
        }
        if self.motion.is_none() {
            self.set_pose(Pose::Walk);
        }
        self.explore(level);
        self.reason.clear();
        let object = level.cell(Layer::Objects, next);
        self.show_hint(level, object);
        let left: Vec<&str> = level.zones_at(from).map(|z| z.id.as_str()).collect();
        let entered: Vec<&str> = level.zones_at(next).map(|z| z.id.as_str()).filter(|z| !left.contains(z)).collect();
        self.run_rules(level, Trigger::Enter, &entered);
        let logic = level.mechanics.logic.as_ref();
        match object {
            Some("switch") => {
                if let Some(s) = logic.and_then(|l| l.switches.iter().find(|s| s.cell == next)) {
                    for g in &s.gates {
                        if !self.open_gates.insert(*g) && s.toggle {
                            self.open_gates.remove(g);
                        }
                    }
                    self.reason = "Interrupteur activé.".into();
                }
            }
            Some("item") => self.pick(level, next),
            Some("crystal") if !self.collected.contains(&next) => {
                let needs = logic.and_then(|l| l.collectibles.iter().find(|c| c.0 == next)).map(|c| &c.1);
                if self.meets(level, needs) {
                    self.collected.insert(next);
                    self.run_rules(level, Trigger::Collect, &[]);
                } else {
                    self.reason = "Ce cristal demande une condition ou un objet du sac.".into();
                }
            }
            Some("checkpoint") => {
                self.checkpoints.insert(next);
                self.checkpoint = next;
                self.checkpoint_facing = self.facing;
                self.reason = "Point de retour activé.".into();
                return true;
            }
            Some("exit") => {
                self.won = self.collected.len() == level.count("crystal");
                self.reason = if self.won { "Sortie atteinte" } else { "Ramasse tous les cristaux pour ouvrir la sortie." }.into();
            }
            _ => {}
        }
        false
    }

    /// `Xc`
    fn pick(&mut self, level: &Level, cell: usize) {
        if self.picked.contains(&cell) {
            return;
        }
        let Some(slot) = self.shared.inventory.iter().position(Option::is_none) else {
            self.reason = "Le sac est plein.".into();
            return;
        };
        let named = level.mechanics.logic.as_ref().and_then(|l| l.items.iter().find(|i| i.0 == cell)).map(|i| i.1.clone());
        let label = named.unwrap_or_else(|| format!("Objet {}", cell + 1));
        self.reason = format!("{label} placé dans le sac.");
        self.shared.inventory[slot] = Some(Bagged { label, level: level.id.clone(), cell });
        self.picked.insert(cell);
    }

    /// `Jc` : échange deux places du sac.
    pub fn swap(&mut self, a: usize, b: usize) -> bool {
        let ok = a < self.shared.inventory.len() && b < self.shared.inventory.len();
        if ok {
            self.shared.inventory.swap(a, b);
        }
        ok
    }

    /// `Kc` : invitation à interagir dans la zone où se trouve le personnage.
    pub fn prompt(&self, level: &Level) -> Option<String> {
        if !self.active() {
            return None;
        }
        let rules = &level.mechanics.logic.as_ref()?.rules;
        let zone = level.zones_at(self.index).find(|z| rules.iter().any(|r| r.trigger == Trigger::Interact && r.zone.as_ref() == Some(&z.id) && self.meets(level, r.condition.as_ref())))?;
        Some(if zone.prompt.is_empty() { zone.name.clone() } else { zone.prompt.clone() })
    }

    /// `qc` : agit dans la zone courante.
    pub fn interact(&mut self, level: &Level) -> bool {
        if !self.active() {
            return false;
        }
        let zones: Vec<&str> = level.zones_at(self.index).map(|z| z.id.as_str()).collect();
        if zones.is_empty() {
            return false;
        }
        if self.motion.is_none() {
            self.set_pose(Pose::Interact);
        }
        self.run_rules(level, Trigger::Interact, &zones);
        true
    }

    fn begin_jump(&mut self, level: &Level, at: u64) {
        let Some(j) = level.mechanics.jump else { return };
        self.motion = Some(Motion { start: at, end: at + u64::from(j.rise + j.fall), queued: false });
        self.set_pose(Pose::Jump);
        self.pose_since = at;
    }

    /// `al` : saute, ou retient un second saut demandé juste avant l’atterrissage.
    pub fn jump(&mut self, level: &Level) -> bool {
        let Some(j) = level.mechanics.jump.filter(|_| self.active()) else { return false };
        match self.motion.as_mut() {
            Some(m) if m.queued || m.end.saturating_sub(self.elapsed) > u64::from(j.buffer) => false,
            Some(m) => {
                m.queued = true;
                true
            }
            None => {
                self.begin_jump(level, self.elapsed);
                true
            }
        }
    }

    /// Hauteur du saut en pixels, pour une case de 20 pixels.
    pub fn lift(&self, level: &Level) -> f64 {
        match (level.mechanics.jump, self.motion) {
            (Some(j), Some(m)) => j.lift(self.elapsed as f64 - m.start as f64),
            _ => 0.,
        }
    }

    /// `nl` : plateforme arrêtée ou de passage sur cette case.
    fn platform<'a>(&self, level: &'a Level, cell: usize) -> Option<&'a Platform> {
        level.mechanics.platforms.iter().flatten().find(|p| p.route.at(level, self.elapsed).2 == cell)
    }

    pub(crate) fn carries(&self, level: &Level, cell: usize) -> bool {
        self.platform(level, cell).is_some()
    }

    /// `$c` : retour au dernier repère ; relance le chrono s’il était écoulé.
    pub fn back(&mut self, level: &Level) {
        self.index = self.checkpoint;
        self.facing = self.checkpoint_facing;
        self.won = false;
        if self.expired {
            self.elapsed = 0;
            self.expired = false;
        }
        self.motion = None;
        self.riding = None;
        self.particles.clear();
        self.near.clear();
        self.set_pose(Pose::Idle);
        self.explore(level);
        self.hint.clear();
        self.reason = "Retour au dernier repère.".into();
    }

    /// `cl` : animation du personnage à cet instant.
    pub fn clip<'a>(&self, level: &'a Level) -> Option<&'a crate::mechanics::Clip> {
        let s = level.mechanics.sprites.as_ref()?;
        [self.pose, Pose::Idle].into_iter().find_map(|p| {
            let clip = s.state(p)?;
            let condition = s.conditions.iter().find(|c| c.0 == p).map(|c| &c.1);
            self.meets(level, condition).then_some(clip)
        })
    }

    /// `el` : le temps passe.
    pub fn tick(&mut self, level: &Level, ms: u64) {
        if !self.active() {
            return;
        }
        self.elapsed += ms;
        if let Some(m) = self.motion.filter(|m| self.elapsed >= m.end) {
            self.motion = None;
            if m.queued {
                self.begin_jump(level, m.end);
            } else {
                self.set_pose(Pose::Idle);
            }
        }
        if level.mechanics.sprites.as_ref().is_some_and(|s| s.sheet.is_some()) && !matches!(self.pose, Pose::Idle | Pose::Jump) {
            let people = level.mechanics.people.as_ref();
            let speed = people.and_then(|p| p.variant(&p.player)).map_or(1., |v| f64::from(v.speed) / 100.);
            let long = match self.clip(level) {
                _ if self.pose == Pose::Walk => 235.,
                Some(c) => c.frames.len() as f64 * 1000. / (f64::from(c.fps) * speed) * f64::from(c.repeats.max(1)),
                None => 480.,
            };
            if (self.elapsed - self.pose_latest) as f64 >= long {
                self.set_pose(Pose::Idle);
            }
        }
        let limit = u64::from(level.timer) * 1000;
        if limit > 0 && self.elapsed >= limit {
            self.elapsed = limit;
            self.expired = true;
            self.reason = "Temps écoulé. Reviens au repère pour relancer le chrono.".into();
        }
        if let Some(p) = level.mechanics.platforms.iter().flatten().find(|p| Some(&p.id) == self.riding.as_ref()) {
            self.index = p.route.at(level, self.elapsed).2;
            self.explore(level);
        }
        if let Some(people) = level.mechanics.people.as_ref().filter(|p| !p.actors.is_empty()) {
            let (x, y) = level.xy(self.index);
            let mut near = BTreeSet::new();
            for a in &people.actors {
                let (ax, ay, _) = a.route.at(level, self.elapsed);
                if (x as f64 - ax).abs() + (y as f64 - ay).abs() > f64::from(a.radius) {
                    continue;
                }
                near.insert(a.id.clone());
                if !a.message.is_empty() && !self.near.contains(&a.id) {
                    self.hint = format!("{} · {}", a.name, a.message);
                }
            }
            self.near = near;
        }
    }

    /// `kl` : coin et taille du cadre affiché, en cases.
    pub fn view(&mut self, level: &Level) -> (usize, usize, usize, usize) {
        let Some(c) = level.mechanics.camera else { return (0, 0, level.width, level.height) };
        let at = c.follow(level.xy(self.index), self.view);
        self.view = Some(at);
        (at.0 as usize, at.1 as usize, c.width as usize, c.height as usize)
    }

    /// `dl` : libellé, nombre et points de chaque ligne du score.
    pub fn score(&self, level: &Level, score: &crate::levels::Score) -> Vec<(&'static str, usize, u32)> {
        let _ = level;
        [("Cristaux", self.collected.len(), score.crystal), ("Repères", self.checkpoints.len(), score.checkpoint), ("Sortie", usize::from(self.won), score.exit)]
            .into_iter()
            .filter(|r| r.2 > 0)
            .collect()
    }

    pub fn points(&self, level: &Level) -> u32 {
        self.score(level, &level.score).iter().map(|(_, n, p)| *n as u32 * p).sum()
    }

    /// `fl` : objectif, cristaux, temps et points, selon les réglages du niveau.
    pub fn hud(&self, level: &Level) -> Option<String> {
        let (hud, score) = (&level.hud, &level.score);
        if !hud.enabled && level.timer == 0 && score.crystal + score.checkpoint + score.exit == 0 {
            return None;
        }
        let mut out = Vec::new();
        if hud.enabled && !hud.objective.is_empty() {
            out.push(hud.objective.clone());
        }
        if hud.enabled && hud.crystals {
            let (got, all) = self.crystals(level);
            out.push(format!("{got}/{all} cristaux"));
        }
        if level.timer > 0 || (hud.enabled && hud.clock) {
            let (word, s) = if level.timer > 0 { ("Reste", (u64::from(level.timer) * 1000).saturating_sub(self.elapsed).div_ceil(1000)) } else { ("Temps", self.elapsed / 1000) };
            out.push(format!("{word} {}:{:02}{}", s / 60, s % 60, if self.paused { " · En pause" } else { "" }));
        }
        let rows = self.score(level, score);
        if !rows.is_empty() {
            out.push(format!("{} pts", rows.iter().map(|(_, n, p)| *n as u32 * p).sum::<u32>()));
        }
        (!out.is_empty()).then(|| out.join(" · "))
    }
}

impl Level {
    /// `Wc`
    pub fn zones_at(&self, cell: usize) -> impl Iterator<Item = &Zone> {
        let (x, y) = self.xy(cell);
        let (x, y) = (x as usize, y as usize);
        self.mechanics.logic.iter().flat_map(|l| &l.zones).filter(move |z| x >= z.min[0] && y >= z.min[1] && x <= z.max[0] && y <= z.max[1])
    }
}

/// Un niveau du projet, avec sa note.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub path: String,
    pub title: String,
    pub level: Level,
}

/// Niveaux d’un projet ; un identifiant partagé par deux niveaux ne mène nulle part (`vl`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stages(pub Vec<Stage>);

/// Où mène une sortie (`yl`).
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    End,
    To { stage: usize, entry: usize },
    Broken(&'static str),
}

impl Stages {
    fn ids(&self, id: &str) -> impl Iterator<Item = usize> {
        self.0.iter().enumerate().filter(move |(_, s)| s.level.id == id).map(|(i, _)| i)
    }

    pub fn by_id(&self, id: &str) -> Option<usize> {
        let mut all = self.ids(id);
        all.next().filter(|_| all.next().is_none())
    }

    pub fn way(&self, level: &Level, exit: usize) -> Way {
        let Some(link) = level.links.get(&exit) else { return Way::End };
        if self.ids(&link.level_id).next().is_none() {
            return Way::Broken("niveau de destination introuvable");
        }
        let Some(stage) = self.by_id(&link.level_id) else { return Way::Broken("plusieurs niveaux portent le même identifiant") };
        let (target, entry) = (&self.0[stage].level, link.entry as usize);
        if target.cell(Layer::Objects, entry) != Some("spawn") {
            Way::Broken("point d’arrivée introuvable")
        } else if target.blocked(entry, None) {
            Way::Broken("point d’arrivée bloqué")
        } else {
            Way::To { stage, entry }
        }
    }

    /// `Ku` : avertissements sur le parcours d’un niveau.
    pub fn warnings(&self, level: &Level) -> Vec<String> {
        let all = |key: &str| -> Vec<usize> { (0..level.width * level.height).filter(|i| level.cell(Layer::Objects, *i) == Some(key)).collect() };
        let (spawns, exits, crystals) = (all("spawn"), all("exit"), all("crystal"));
        let mut out = Vec::new();
        if spawns.is_empty() {
            out.push("Ajoute un point de départ.".to_owned());
        }
        if exits.is_empty() {
            out.push("Ajoute une sortie.".to_owned());
        }
        let free: Vec<usize> = spawns.iter().copied().filter(|s| !level.blocked(*s, None)).collect();
        if free.len() != spawns.len() {
            out.push("Un ou plusieurs départs sont bloqués.".to_owned());
        }
        let (mut stuck, mut lost) = (0, false);
        let mut done: BTreeSet<usize> = BTreeSet::new();
        for s in &free {
            if done.contains(s) {
                continue;
            }
            let mut seen = BTreeSet::from([*s]);
            let mut queue = vec![*s];
            while let Some(at) = queue.pop() {
                for f in [Facing::Down, Facing::Left, Facing::Right, Facing::Up] {
                    if let Some(n) = level.neighbour(at, f).filter(|n| !level.blocked(*n, None))
                        && seen.insert(n)
                    {
                        queue.push(n);
                    }
                }
            }
            let reached: Vec<usize> = free.iter().copied().filter(|f| seen.contains(f)).collect();
            if !exits.is_empty() && !exits.iter().any(|e| seen.contains(e)) {
                stuck += reached.len();
            }
            lost |= crystals.iter().any(|c| !seen.contains(c));
            done.extend(reached);
        }
        if stuck > 0 {
            out.push(if stuck == 1 { "1 départ sans sortie accessible.".to_owned() } else { format!("{stuck} départs sans sortie accessible.") });
        }
        if lost {
            out.push("Au moins un cristal est inaccessible depuis un départ.".to_owned());
        }
        if exits.iter().any(|e| level.blocked(*e, None)) {
            out.push("Une ou plusieurs sorties sont bloquées.".to_owned());
        }
        for e in exits {
            if let Way::Broken(why) = self.way(level, e) {
                out.push(format!("Sortie {} · {why}.", level.spot(e)));
            }
        }
        out
    }
}

/// Partie à travers plusieurs niveaux liés (`bl`, `xl`).
#[derive(Clone, Debug)]
pub struct Journey {
    pub stages: Arc<Stages>,
    pub at: usize,
    pub play: Play,
    visited: HashMap<usize, Play>,
}

impl Journey {
    pub fn begin(stages: Arc<Stages>, at: usize, cell: usize) -> Option<Self> {
        let play = Play::enter(&stages.0.get(at)?.level, cell, Shared::default(), None, false)?;
        Some(Self { stages, at, play, visited: HashMap::new() })
    }

    pub fn stage(&self) -> &Stage {
        &self.stages.0[self.at]
    }

    pub fn level(&self) -> &Level {
        &self.stage().level
    }

    /// Un pas, et le passage au niveau suivant si la sortie est liée. Vrai à un nouveau repère.
    pub fn step(&mut self, facing: Facing) -> bool {
        if self.play.won {
            return false;
        }
        let stages = self.stages.clone();
        let level = &stages.0[self.at].level;
        let saved = self.play.step(level, facing);
        if !self.play.won {
            return saved;
        }
        match stages.way(level, self.play.index) {
            Way::End => false,
            Way::Broken(why) => {
                self.play.won = false;
                self.play.reason = format!("Sortie indisponible · {why}.");
                false
            }
            Way::To { stage, entry } => {
                self.play.won = false;
                let mut leaving = self.play.clone();
                let shared = std::mem::take(&mut leaving.shared);
                let said = leaving.hint.clone();
                self.visited.insert(self.at, leaving);
                let target = &stages.0[stage].level;
                let before = self.visited.remove(&stage);
                let old = before.clone();
                // `way` a vérifié l’arrivée : elle est praticable.
                let Some(mut next) = Play::enter(target, entry, shared, before, false) else { return false };
                next.transition = true;
                if let Some(old) = old {
                    next.collected = old.collected;
                    next.checkpoints = old.checkpoints;
                    next.trail = old.trail;
                    next.discovered = old.discovered;
                    next.explore(target);
                    next.checkpoint = old.checkpoint;
                    next.checkpoint_facing = old.checkpoint_facing;
                    next.seen_hints = old.seen_hints;
                    next.hint.clear();
                }
                if !said.is_empty() {
                    next.hint = if next.hint.is_empty() { said } else { format!("{said} {}", next.hint) };
                }
                self.at = stage;
                self.play = next;
                false
            }
        }
    }

    pub fn tick(&mut self, ms: u64) {
        let stages = self.stages.clone();
        self.play.tick(&stages.0[self.at].level, ms);
    }

    pub fn back(&mut self) {
        let stages = self.stages.clone();
        self.play.back(&stages.0[self.at].level);
    }

    pub fn interact(&mut self) -> bool {
        let stages = self.stages.clone();
        self.play.interact(&stages.0[self.at].level)
    }

    pub fn jump(&mut self) -> bool {
        let stages = self.stages.clone();
        self.play.jump(&stages.0[self.at].level)
    }

    /// `Sl` : partie gardée au dernier repère, au format de la 0.8.2.
    pub fn save(&self) -> Option<Value> {
        if self.level().cell(Layer::Objects, self.play.checkpoint) != Some("checkpoint") {
            return None;
        }
        let mut visits = Vec::new();
        for (i, stage) in self.stages.0.iter().enumerate() {
            let Some(p) = (if i == self.at { Some(&self.play) } else { self.visited.get(&i) }) else { continue };
            if self.stages.by_id(&stage.level.id) != Some(i) {
                continue;
            }
            let mut o = Map::new();
            o.insert("levelId".into(), json!(stage.level.id));
            o.insert("cell".into(), json!(p.checkpoint));
            o.insert("facing".into(), json!(p.checkpoint_facing.key()));
            o.insert("crystals".into(), json!(p.collected));
            if !p.seen_hints.is_empty() {
                o.insert("seenHints".into(), json!(p.seen_hints));
            }
            if stage.level.minimap.enabled {
                o.insert("trail".into(), json!(p.trail));
                o.insert("discovered".into(), json!(p.discovered));
            }
            if !p.checkpoints.is_empty() && stage.level.score.checkpoint > 0 {
                o.insert("checkpoints".into(), json!(p.checkpoints));
            }
            if stage.level.mechanics.logic.is_some() || !p.picked.is_empty() {
                o.insert("variables".into(), json!(p.variables));
                o.insert("gates".into(), json!(p.open_gates));
                o.insert("items".into(), json!(p.picked));
            }
            visits.push(Value::Object(o));
        }
        let mut out = json!({ "version": 1, "active": self.level().id, "visits": visits });
        let s = &self.play.shared;
        if !s.inventory.is_empty() || !s.player.is_empty() || !s.game.is_empty() {
            let bag: Vec<Value> = s.inventory.iter().map(|x| x.as_ref().map_or(Value::Null, |x| json!({ "label": x.label, "level": x.level, "cell": x.cell }))).collect();
            out["logic"] = json!({ "inventory": bag, "player": s.player, "game": s.game });
        }
        Some(out)
    }

    /// `wl` : reprend une partie gardée, si ses niveaux existent encore.
    pub fn resume(stages: Arc<Stages>, saved: &Value) -> Option<Self> {
        let visits = saved.get("visits")?.as_array()?;
        if saved.get("version")?.as_u64()? != 1 || visits.len() > stages.0.len() {
            return None;
        }
        let at = stages.by_id(saved.get("active")?.as_str()?)?;
        let values = |v: Option<&Value>| -> Values {
            v.and_then(Value::as_object)
                .into_iter()
                .flatten()
                .take(200)
                .filter_map(|(k, v)| v.as_f64().filter(|n| n.abs() <= 1e6 && k.chars().count() <= 60).map(|n| (k.clone(), n)))
                .collect()
        };
        let logic = saved.get("logic");
        let mut shared = Shared { player: values(logic.and_then(|l| l.get("player"))), game: values(logic.and_then(|l| l.get("game"))), inventory: Vec::new() };
        for x in logic.and_then(|l| l.get("inventory")).and_then(Value::as_array).into_iter().flatten().take(8) {
            shared.inventory.push((|| {
                let label: String = x.get("label")?.as_str()?.chars().take(80).collect();
                let level = x.get("level")?.as_str()?.to_owned();
                let cell = x.get("cell")?.as_u64()? as usize;
                (stages.0[stages.by_id(&level)?].level.cell(Layer::Objects, cell) == Some("item")).then_some(Bagged { label, level, cell })
            })());
        }
        let mut all: HashMap<usize, Play> = HashMap::new();
        for v in visits {
            let Some(i) = v.get("levelId").and_then(Value::as_str).and_then(|id| stages.by_id(id)) else { continue };
            let level = &stages.0[i].level;
            let cells = |key: &str, layer: Layer, tile: &str| -> BTreeSet<usize> {
                let list = v.get(key).and_then(Value::as_array).into_iter().flatten();
                list.filter_map(Value::as_u64).map(|c| c as usize).filter(|c| level.cell(layer, *c) == Some(tile)).collect()
            };
            let (Some(cell), true) = (v.get("cell").and_then(Value::as_u64), v.get("crystals").is_some_and(Value::is_array)) else { continue };
            // Une visite vide porte les portes, objets et variables gardés.
            let Some(blank) = Play::first_spawn(level).or_else(|| (0..level.width * level.height).find(|c| !level.blocked(*c, None))) else { continue };
            let Some(mut before) = Play::enter(level, blank, Shared::default(), None, true) else { continue };
            before.variables = values(v.get("variables"));
            before.open_gates = cells("gates", Layer::Walls, "gate");
            before.picked = cells("items", Layer::Objects, "item");
            let Some(mut p) = Play::enter(level, cell as usize, std::mem::take(&mut shared), Some(before), true) else { continue };
            shared = std::mem::take(&mut p.shared);
            if let Some(f) = v.get("facing").and_then(Value::as_str).and_then(Facing::parse) {
                p.facing = f;
                p.checkpoint_facing = f;
            }
            p.collected = cells("crystals", Layer::Objects, "crystal");
            p.checkpoints = cells("checkpoints", Layer::Objects, "checkpoint");
            if level.minimap.enabled {
                let known = |key: &str| -> BTreeSet<usize> {
                    v.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|c| c as usize).filter(|c| *c < level.width * level.height).collect()
                };
                if v.get("trail").is_some_and(Value::is_array) {
                    p.trail = known("trail");
                }
                if v.get("discovered").is_some_and(Value::is_array) {
                    p.discovered = known("discovered");
                }
                p.explore(level);
            }
            if let Some(seen) = v.get("seenHints").and_then(Value::as_array) {
                p.seen_hints = HINTS.iter().map(|h| h.0).filter(|h| seen.iter().any(|s| s.as_str() == Some(h))).collect();
            }
            p.hint.clear();
            all.insert(i, p);
        }
        let mut play = all.remove(&at)?;
        if stages.0[at].level.cell(Layer::Objects, play.checkpoint) != Some("checkpoint") {
            return None;
        }
        play.reason = "Partie reprise au repère.".into();
        play.shared = shared;
        Some(Self { stages, at, play, visited: all })
    }

    /// Joue une commande enregistrée (`ny`).
    pub fn obey(&mut self, command: &str) {
        match command {
            "return" => self.back(),
            "interact" => {
                self.interact();
            }
            "jump" => {
                self.jump();
            }
            c => match (Facing::parse(c), slots(c)) {
                (Some(f), _) => {
                    self.step(f);
                }
                (None, Some((a, b))) => {
                    self.play.swap(a, b);
                }
                _ => {}
            },
        }
    }
}

fn slots(command: &str) -> Option<(usize, usize)> {
    let (a, b) = command.strip_prefix("slots:")?.split_once(':')?;
    let one = |s: &str| s.parse::<usize>().ok().filter(|n| *n < 8 && s.len() == 1);
    Some((one(a)?, one(b)?))
}

/// `Qv` : empreinte d’un niveau, pour ne rejouer que sur la même carte.
fn stamp(level: &Level) -> u32 {
    level.to_json().to_string().chars().fold(0x811c_9dc5, |h: u32, c| (h ^ c as u32).wrapping_mul(16_777_619))
}

/// Commandes enregistrées pendant un essai (`$v`, `ey`).
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub start: String,
    pub cell: usize,
    pub levels: BTreeMap<String, u32>,
    pub steps: Vec<(String, u64)>,
}

pub const MAX_STEPS: usize = 1200;

impl Trace {
    pub fn new(level: &Level, cell: usize) -> Self {
        Self { start: level.id.clone(), cell, levels: BTreeMap::from([(level.id.clone(), stamp(level))]), steps: Vec::new() }
    }

    pub fn push(&mut self, before: &Level, after: &Level, command: &str, ms: u64) {
        if self.steps.len() >= MAX_STEPS {
            return;
        }
        for l in [before, after] {
            self.levels.entry(l.id.clone()).or_insert_with(|| stamp(l));
        }
        self.steps.push((command.to_owned(), ms.min(3_600_000)));
    }

    pub fn to_json(&self) -> Value {
        let steps: Vec<Value> = self.steps.iter().map(|(c, ms)| json!({ "command": c, "ms": ms })).collect();
        json!({ "version": 1, "start": self.start, "cell": self.cell, "levels": self.levels, "steps": steps })
    }

    /// Relit un enregistrement ; `None` s’il est vide ou abîmé.
    pub fn read(v: &Value) -> Option<Self> {
        if v.get("version")?.as_u64()? != 1 {
            return None;
        }
        let steps = v.get("steps")?.as_array()?;
        if steps.is_empty() || steps.len() > MAX_STEPS {
            return None;
        }
        let steps = steps
            .iter()
            .map(|s| {
                let c = s.get("command")?.as_str()?;
                let ms = s.get("ms")?.as_u64().filter(|ms| *ms <= 3_600_000)?;
                (matches!(c, "return" | "interact" | "jump") || Facing::parse(c).is_some() || slots(c).is_some()).then(|| (c.to_owned(), ms))
            })
            .collect::<Option<Vec<_>>>()?;
        let levels = v.get("levels")?.as_object()?.iter().map(|(k, n)| Some((k.clone(), n.as_u64()? as u32))).collect::<Option<_>>()?;
        Some(Self { start: v.get("start")?.as_str()?.to_owned(), cell: v.get("cell")?.as_u64()? as usize, levels, steps })
    }

    /// `ty` : prépare le rejeu, si aucune carte n’a changé.
    pub fn replay(&self, stages: Arc<Stages>) -> Option<Replay> {
        let same = |id: &str, h: u32| stages.by_id(id).is_some_and(|i| stamp(&stages.0[i].level) == h);
        if self.steps.is_empty() || !self.levels.contains_key(&self.start) || !self.levels.iter().all(|(id, h)| same(id, *h)) {
            return None;
        }
        let at = stages.by_id(&self.start)?;
        Some(Replay { journey: Journey::begin(stages, at, self.cell)?, trace: self.clone(), index: 0 })
    }

    /// `ry` : points du même essai avec plusieurs barèmes.
    pub fn balance(&self, stages: Arc<Stages>, level: &Level, scores: &[crate::levels::Score]) -> Result<Balance, &'static str> {
        const NONE: &str = "Teste ce niveau une fois pour comparer ses barèmes.";
        let mut r = self.replay(stages).filter(|r| r.journey.level().id == level.id).ok_or(NONE)?;
        let first = r.journey.at;
        // Jusqu’à la sortie du premier niveau : le passage au suivant compte comme une réussite.
        let last = loop {
            let (mut before, more) = (r.journey.play.clone(), r.next());
            if r.journey.at != first || r.journey.play.transition && !before.transition {
                before.elapsed += r.trace.steps[r.index - 1].1;
                before.won = true;
                break before;
            }
            if !more {
                break r.journey.play.clone();
            }
        };
        let rows = scores.iter().map(|s| last.score(level, s)).collect();
        Ok(Balance { elapsed: last.elapsed, won: last.won, rows })
    }
}

/// Résultat de « Comparer deux barèmes » : une liste de lignes par barème.
#[derive(Clone, Debug, PartialEq)]
pub struct Balance {
    pub elapsed: u64,
    pub won: bool,
    pub rows: Vec<Vec<(&'static str, usize, u32)>>,
}

impl Balance {
    pub fn points(rows: &[(&'static str, usize, u32)]) -> u32 {
        rows.iter().map(|(_, n, p)| *n as u32 * p).sum()
    }
}

/// Rejeu en cours.
#[derive(Clone, Debug)]
pub struct Replay {
    pub journey: Journey,
    pub trace: Trace,
    pub index: usize,
}

impl Replay {
    /// Commande suivante et son délai, sans la jouer.
    pub fn upcoming(&self) -> Option<&(String, u64)> {
        self.trace.steps.get(self.index)
    }

    /// Joue une commande ; faux quand tout est joué.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> bool {
        let Some((command, ms)) = self.trace.steps.get(self.index).cloned() else { return false };
        self.journey.tick(ms);
        self.journey.obey(&command);
        self.index += 1;
        true
    }
}
