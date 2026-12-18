//! Liaison locale avec Roblox Studio (`roblox-bridge.mjs` de la 0.8.2).
//!
//! Un petit serveur HTTP écoute sur `127.0.0.1` (port libre). Le plugin Asterelle de Studio
//! s’y relie avec le code `port.jeton` affiché dans l’atelier, puis :
//! `ping` (présence), `take` (récupère la version, le contrôle ou le scénario en attente) et
//! `result` (rend le résultat, gardé dans `roblox-studio.json` du profil).
//!
//! Comme la 0.8.2 : jeton de 32 octets aléatoires par place, refus des requêtes venant d’un
//! navigateur (en-tête `Origin`), corps limité à 26 000 octets, 24 places reliées au plus,
//! liaison expirée après 14 s sans signal, résultats rejoués acceptés une seule fois.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::roblox;

/// Durée de vie d’une liaison sans signal (ms).
pub const LIVE_FOR: u64 = 14_000;
const MAX_LINKS: usize = 24;
const MAX_BODY: usize = 26_000;
const AUDIT_KINDS: [&str; 5] = ["terrain", "spawn", "objects", "legibility", "rendering"];
/// Libellés des catégories du contrôle de carte (`Zx`).
pub const AUDIT_LABELS: [(&str, &str); 5] =
    [("terrain", "Terrain"), ("spawn", "Départs"), ("objects", "Objets"), ("legibility", "Lisibilité"), ("rendering", "Fluidité")];

const NOT_LINKED: &str = "Relie d’abord la place de test depuis Studio.";
const BUSY: &str = "Termine ou retire le travail déjà en attente dans Studio.";

/// Place reliée : coffre, fiche du projet et identifiant de place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Scope {
    pub root: String,
    pub path: String,
    pub place: String,
}

impl Scope {
    /// `scopeId` : empreinte SHA-256 de `[root, path, place]`.
    pub fn id(&self) -> String {
        let key = json!([self.root, self.path, self.place]).to_string();
        Sha256::digest(key.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }
}

pub type Changed = Arc<dyn Fn(&Scope) + Send + Sync>;
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;
pub type Compile = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// Vérifie qu’un module Luau se compile, sans l’exécuter (`compileLuau`).
pub fn compile_luau(source: &str) -> Result<(), String> {
    let lua = mlua::Lua::new();
    match lua.load(source).set_name("=Asterelle").into_function() {
        Ok(_) => Ok(()),
        Err(mlua::Error::SyntaxError { message, .. }) => Err(message),
        Err(e) => Err(e.to_string()),
    }
}

fn wall_clock() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[derive(Clone, Debug)]
struct Pending {
    id: String,
    kind: Option<&'static str>,
    title: String,
    module: String,
    source: Option<String>,
    scenario: Option<String>,
    checks: Option<Value>,
    replay: Option<Value>,
    taken: bool,
    /// Résultat déjà reçu (`ok`).
    result: Option<bool>,
}

#[derive(Clone, Debug)]
struct Link {
    scope: Scope,
    token: String,
    error: String,
    seen: u64,
    client: Option<String>,
    place: String,
    universe: String,
    name: String,
    pending: Option<Pending>,
    checking: bool,
    expired: bool,
    audit_ready: bool,
    scenario_ready: bool,
    replay_ready: bool,
    receipt: Option<(String, bool)>,
}

struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    links: HashMap<String, Link>,
    by_token: HashMap<String, String>,
    history: Option<Result<Map<String, Value>, String>>,
    server: Option<Server>,
}

struct Inner {
    file: PathBuf,
    changed: Changed,
    now: Clock,
    compile: Compile,
    state: Mutex<State>,
}

/// Liaison Studio partagée entre l’atelier et le serveur local.
#[derive(Clone)]
pub struct Bridge(Arc<Inner>);

fn lock(inner: &Inner) -> MutexGuard<'_, State> {
    inner.state.lock().unwrap_or_else(|e| e.into_inner())
}

fn uuid_like(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
}

/// `safeText` : caractères de contrôle remplacés, texte nettoyé et coupé.
fn safe_text(v: Option<&Value>, limit: usize) -> String {
    let Some(s) = v.and_then(Value::as_str) else { return String::new() };
    let clean: String = s.chars().map(|c| if c.is_control() || is_format(c) { ' ' } else { c }).collect();
    crate::portfolio::cut(clean.trim(), limit)
}

fn is_format(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

/// `bounded` : nombre fini de moins de 10¹⁰ en valeur absolue.
fn bounded(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|n| n.is_finite() && n.abs() < 1e10)
}

fn number(v: Option<f64>) -> Value {
    v.map_or(Value::Null, crate::drawing::num)
}

fn origin(v: Option<&Value>) -> Value {
    match v.and_then(Value::as_array) {
        Some(a) if a.len() == 3 && a.iter().all(|x| bounded(Some(x)).is_some()) => Value::Array(a.clone()),
        _ => Value::Null,
    }
}

fn empty_table(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Object(o)) => o.is_empty(),
        Some(Value::Array(a)) => a.is_empty(),
        _ => false,
    }
}

/// `mapReport` : rapport du contrôle de carte.
fn map_report(payload: &Value, job: &Pending, now: u64) -> Result<Value, &'static str> {
    let place_version = bounded(payload.get("placeVersion"));
    let rows = payload.get("findings");
    let empty = empty_table(rows);
    if place_version.is_none_or(|v| v < 0. || v.fract() != 0.) || (!rows.is_some_and(Value::is_array) && !empty) {
        return Err("Résultat du contrôle de la carte illisible.");
    }
    let findings: Vec<Value> = if empty { Vec::new() } else { rows.and_then(Value::as_array).cloned().unwrap_or_default() }
        .iter()
        .take(18)
        .filter(|r| r.get("kind").and_then(Value::as_str).is_some_and(|k| AUDIT_KINDS.contains(&k)))
        .map(|r| {
            json!({"kind": r["kind"], "object": safe_text(r.get("object"), 120), "message": safe_text(r.get("message"), 175), "position": origin(r.get("position"))})
        })
        .collect();
    let mut stats = Map::new();
    for key in ["objects", "spawns", "unanchored", "triangles", "calls", "frameMs"] {
        stats.insert(key.into(), number(bounded(payload.get("stats").and_then(|s| s.get(key)))));
    }
    Ok(json!({
        "id": job.id, "title": job.title, "module": job.module, "at": now, "placeVersion": number(place_version),
        "findings": findings, "stats": stats, "viewport": origin(payload.get("viewport")), "partial": payload.get("partial") == Some(&Value::Bool(true)),
    }))
}

fn safe_integer(v: Option<&Value>) -> Option<i64> {
    let n = v?.as_f64()?;
    (n.is_finite() && n.fract() == 0. && n.abs() <= 9_007_199_254_740_991.).then_some(n as i64)
}

/// `scenarioReport` : résultat d’un scénario rejoué dans Studio.
fn scenario_report(payload: &Value, job: &Pending, at: u64) -> Result<Value, &'static str> {
    const BAD: &str = "Résultat du scénario Studio illisible.";
    let job_checks = job.checks.as_ref().and_then(Value::as_array).cloned().unwrap_or_default();
    let raw = payload.get("checks");
    let checks: Vec<Value> = if job_checks.is_empty() && matches!(raw, Some(Value::Object(o)) if o.is_empty()) {
        Vec::new()
    } else {
        raw.and_then(Value::as_array).cloned().ok_or(BAD)?
    };
    let place_version = safe_integer(payload.get("placeVersion")).filter(|v| *v >= 0).ok_or(BAD)?;
    let mode = payload.get("mode").and_then(Value::as_str).filter(|m| ["edit", "play"].contains(m)).ok_or(BAD)?;
    if checks.len() != job_checks.len() || checks.iter().any(|r| !r.get("found").is_some_and(Value::is_boolean)) {
        return Err(BAD);
    }
    let steps: Vec<Value> = job_checks
        .iter()
        .zip(&checks)
        .map(|(check, row)| {
            let found = row["found"].as_bool().unwrap_or(false);
            let mut step = check.clone();
            step["found"] = json!(found);
            step["passed"] = json!(found != check["absent"].as_bool().unwrap_or(false));
            step
        })
        .collect();
    let mut gameplay = None;
    if let Some(replay) = &job.replay {
        const BAD_REPLAY: &str = "Résultat des commandes du joueur illisible.";
        let wanted = replay["commands"].as_array().cloned().unwrap_or_default();
        let players = payload.get("playerCount").and_then(Value::as_f64).filter(|n| n.fract() == 0.);
        let commands = payload.get("commands").and_then(Value::as_array);
        let platform = payload.get("platform");
        let fine = mode == "play"
            && players.is_some_and(|n| n >= replay["players"].as_f64().unwrap_or(1.) && n <= 100.)
            && platform == Some(&replay["platform"])
            && commands.is_some_and(|c| c.len() == wanted.len() && c.iter().all(|r| r.get("passed").is_some_and(Value::is_boolean)));
        if !fine {
            return Err(BAD_REPLAY);
        }
        let commands = commands.cloned().unwrap_or_default();
        let steps: Vec<Value> = wanted
            .iter()
            .zip(&commands)
            .map(|(command, row)| {
                let mut step = command.clone();
                step["passed"] = row["passed"].clone();
                step["detail"] = json!(safe_text(row.get("detail"), 180));
                step
            })
            .collect();
        gameplay = Some(json!({"platform": platform, "playerCount": players.map_or(0, |n| n as i64), "steps": steps}));
    }
    let logs: Vec<Value> = payload
        .get("console")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(12).cloned().collect::<Vec<_>>())
        .unwrap_or_default()
        .iter()
        .filter(|r| r.get("level").and_then(Value::as_str).is_some_and(|l| l == "warning" || l == "error"))
        .map(|r| json!({"level": r["level"], "text": safe_text(r.get("text"), 260)}))
        .filter(|r| r["text"] != "")
        .collect();
    let passed = steps.iter().all(|s| s["passed"] == true)
        && gameplay.as_ref().is_none_or(|g| g["steps"].as_array().is_some_and(|s| s.iter().all(|x| x["passed"] == true)));
    let mut out = json!({
        "id": job.id, "scenario": job.scenario, "title": job.title, "at": at, "placeVersion": place_version, "mode": mode,
        "steps": steps, "passed": passed, "consoleReady": payload.get("consoleReady") == Some(&Value::Bool(true)), "logs": logs,
    });
    if let Some(g) = gameplay {
        out["gameplay"] = g;
    }
    Ok(out)
}

/// Réponse HTTP : statut et corps JSON.
type Reply = (u16, Value);

fn refuse(status: u16, error: &str) -> Reply {
    (status, json!({"error": error}))
}

impl Bridge {
    /// `historyFile` : suivi des versions (`roblox-studio.json` du profil) ; `changed` est appelé
    /// à chaque changement d’une liaison.
    pub fn new(file: &Path, changed: Changed) -> Self {
        Self::with(file, changed, Arc::new(wall_clock), Arc::new(compile_luau))
    }

    pub fn with(file: &Path, changed: Changed, now: Clock, compile: Compile) -> Self {
        Bridge(Arc::new(Inner { file: file.to_owned(), changed, now, compile, state: Mutex::default() }))
    }

    fn now(&self) -> u64 {
        (self.0.now)()
    }

    fn changed(&self, scope: &Scope) {
        (self.0.changed)(scope);
    }

    /// `history` : lu une fois ; un fichier absent vaut un suivi vide.
    fn history<'a>(&self, state: &'a mut State) -> Result<&'a mut Map<String, Value>, String> {
        if state.history.is_none() {
            let loaded = match std::fs::read_to_string(&self.0.file) {
                Ok(text) => match serde_json::from_str::<Value>(&text) {
                    Ok(Value::Object(map)) => Ok(map),
                    _ => Err("Le suivi des versions Studio est illisible.".to_owned()),
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
                Err(e) => Err(e.to_string()),
            };
            state.history = Some(loaded);
        }
        match state.history.as_mut() {
            Some(Ok(map)) => Ok(map),
            Some(Err(e)) => Err(e.clone()),
            None => Err("Le suivi des versions Studio est illisible.".to_owned()),
        }
    }

    fn view(&self, state: &mut State, scope: &Scope) -> Result<Value, String> {
        let id = scope.id();
        let port = state.server.as_ref().map_or(0, |s| s.port);
        let history = self.history(state)?.clone();
        let get = |key: &str| history.get(key).cloned().unwrap_or(Value::Null);
        let (last, audit, scenario) = (get(&id), get(&format!("{id}-audit")), get(&format!("{id}-scenario")));
        let runs = match history.get(&format!("{id}-scenario-runs")) {
            Some(Value::Array(a)) => Value::Array(a.clone()),
            _ if !scenario.is_null() => json!([scenario]),
            _ => json!([]),
        };
        let Some(link) = state.links.get(&id) else {
            return Ok(json!({"state": "off", "last": last, "audit": audit, "scenario": scenario, "scenarioHistory": runs}));
        };
        let live = link.client.is_some() && self.now().saturating_sub(link.seen) <= LIVE_FOR;
        let pending = link.pending.as_ref().map_or(Value::Null, |p| {
            let mut v = json!({"id": p.id, "title": p.title, "taken": p.taken});
            if let Some(kind) = p.kind {
                v["kind"] = json!(kind);
            }
            v
        });
        Ok(json!({
            "state": if live { "paired" } else { "waiting" },
            "code": format!("{port}.{}", link.token),
            "studio": if link.client.is_some() { json!({"place": link.place, "universe": link.universe, "name": link.name}) } else { Value::Null },
            "pending": pending,
            "auditReady": link.audit_ready, "scenarioReady": link.scenario_ready, "replayReady": link.replay_ready,
            "error": link.error, "last": last, "audit": audit, "scenario": scenario, "scenarioHistory": runs,
        }))
    }

    /// `snapshot` : état de la liaison d’une place.
    pub fn snapshot(&self, scope: &Scope) -> Result<Value, String> {
        let mut state = lock(&self.0);
        self.view(&mut state, scope)
    }

    fn server(&self, state: &mut State) -> Result<(), String> {
        if state.server.is_some() {
            return Ok(());
        }
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let open = Arc::new(AtomicUsize::new(0));
        let (me, halt) = (Arc::downgrade(&self.0), stop.clone());
        thread::Builder::new()
            .name("asterelle-studio".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if halt.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    if open.load(Ordering::SeqCst) >= MAX_LINKS {
                        let _ = stream.shutdown(Shutdown::Both);
                        continue;
                    }
                    let Some(inner) = me.upgrade() else { break };
                    let open = open.clone();
                    open.fetch_add(1, Ordering::SeqCst);
                    let _ = thread::Builder::new().name("asterelle-studio-requete".into()).spawn(move || {
                        Bridge(inner).serve(stream);
                        open.fetch_sub(1, Ordering::SeqCst);
                    });
                }
            })
            .map_err(|e| e.to_string())?;
        // Signale les liaisons expirées (toutes les 3 s).
        let (me, halt) = (Arc::downgrade(&self.0), stop.clone());
        let _ = thread::Builder::new().name("asterelle-studio-veille".into()).spawn(move || {
            while !halt.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(3000));
                let Some(inner) = me.upgrade() else { break };
                let bridge = Bridge(inner);
                let now = bridge.now();
                let expired: Vec<Scope> = {
                    let mut state = lock(&bridge.0);
                    state
                        .links
                        .values_mut()
                        .filter(|l| l.client.is_some() && now.saturating_sub(l.seen) > LIVE_FOR && !l.expired)
                        .map(|l| {
                            l.expired = true;
                            l.scope.clone()
                        })
                        .collect()
                };
                for scope in expired {
                    bridge.changed(&scope);
                }
            }
        });
        state.server = Some(Server { port, stop });
        Ok(())
    }

    /// `start` : ouvre (ou garde) la liaison d’une place.
    pub fn start(&self, scope: &Scope) -> Result<Value, String> {
        if roblox::place_id(&scope.place).as_deref() != Some(scope.place.as_str()) {
            return Err("L’identifiant de la place de test est invalide.".into());
        }
        let mut state = lock(&self.0);
        self.history(&mut state)?;
        self.server(&mut state)?;
        let id = scope.id();
        if !state.links.contains_key(&id) {
            if state.links.len() >= MAX_LINKS {
                return Err("Déconnecte une place de test avant d’en relier une autre.".into());
            }
            let mut bytes = [0u8; 32];
            getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
            let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            state.by_token.insert(token.clone(), id.clone());
            state.links.insert(
                id,
                Link {
                    scope: scope.clone(),
                    token,
                    error: String::new(),
                    seen: 0,
                    client: None,
                    place: String::new(),
                    universe: String::new(),
                    name: String::new(),
                    pending: None,
                    checking: false,
                    expired: false,
                    audit_ready: false,
                    scenario_ready: false,
                    replay_ready: false,
                    receipt: None,
                },
            );
        }
        self.view(&mut state, scope)
    }

    /// `stop` : ferme la liaison d’une place.
    pub fn stop(&self, scope: &Scope) -> Result<Value, String> {
        {
            let mut state = lock(&self.0);
            if let Some(link) = state.links.remove(&scope.id()) {
                state.by_token.remove(&link.token);
            }
        }
        self.changed(scope);
        self.snapshot(scope)
    }

    /// Scopes des liaisons ouvertes.
    pub fn scopes(&self) -> Vec<Scope> {
        lock(&self.0).links.values().map(|l| l.scope.clone()).collect()
    }

    /// `stopVault` : ferme les liaisons d’un coffre.
    pub fn stop_vault(&self, root: &str) {
        for scope in self.scopes().into_iter().filter(|s| s.root == root) {
            let _ = self.stop(&scope);
        }
    }

    /// `stopProject` : ferme les liaisons d’un projet.
    pub fn stop_project(&self, root: &str, path: &str) {
        for scope in self.scopes().into_iter().filter(|s| s.root == root && s.path == path) {
            let _ = self.stop(&scope);
        }
    }

    fn live_link<'a>(&self, state: &'a mut State, scope: &Scope) -> Result<&'a mut Link, String> {
        let now = self.now();
        match state.links.get_mut(&scope.id()) {
            Some(link) if link.client.is_some() && now.saturating_sub(link.seen) <= LIVE_FOR => Ok(link),
            _ => Err(NOT_LINKED.into()),
        }
    }

    /// `prepare` : vérifie le module Luau puis le met en attente pour Studio.
    pub fn prepare(&self, scope: &Scope, title: &str, module: &str, source: &str) -> Result<Value, String> {
        if !roblox::version_name(title) || !roblox::module_name(module) || source.trim().is_empty() || source.encode_utf16().count() > roblox::MAX_SOURCE {
            return Err("Vérifie le nom de version, le nom du module et le code Luau.".into());
        }
        let token = {
            let mut state = lock(&self.0);
            let link = self.live_link(&mut state, scope)?;
            if link.checking || link.pending.is_some() {
                return Err("Applique ou retire la version déjà en attente dans Studio.".into());
            }
            link.checking = true;
            link.token.clone()
        };
        let checked = (self.0.compile)(source);
        {
            let mut state = lock(&self.0);
            let Some(link) = state.links.get_mut(&scope.id()).filter(|l| l.token == token) else {
                return Err("La liaison a changé. Relie de nouveau la place de test.".into());
            };
            link.checking = false;
            match checked {
                Ok(()) => {
                    link.pending = Some(Pending {
                        id: uuid::Uuid::new_v4().to_string(),
                        kind: None,
                        title: title.trim().to_owned(),
                        module: module.to_owned(),
                        source: Some(source.to_owned()),
                        scenario: None,
                        checks: None,
                        replay: None,
                        taken: false,
                        result: None,
                    });
                    link.error.clear();
                }
                Err(e) => link.error = format!("Vérification Luau : {}", crate::portfolio::cut(&e, 500)),
            }
        }
        self.changed(scope);
        self.snapshot(scope)
    }

    /// `prepareAudit` : demande le contrôle de la carte ouverte dans Studio.
    pub fn prepare_audit(&self, scope: &Scope, title: &str) -> Result<Value, String> {
        if !roblox::version_name(title) {
            return Err("Donne un nom à la carte ou à la zone à vérifier.".into());
        }
        {
            let mut state = lock(&self.0);
            let id = scope.id();
            let module = self.history(&mut state)?.get(&id).and_then(|v| v.get("title")).and_then(Value::as_str).unwrap_or("").to_owned();
            let link = self.live_link(&mut state, scope)?;
            if !link.audit_ready {
                return Err("Mets à jour le plugin Asterelle dans Studio pour vérifier la carte.".into());
            }
            if link.checking || link.pending.is_some() {
                return Err(BUSY.into());
            }
            link.pending = Some(Pending {
                id: uuid::Uuid::new_v4().to_string(),
                kind: Some("audit"),
                title: title.trim().to_owned(),
                module,
                source: None,
                scenario: None,
                checks: None,
                replay: None,
                taken: false,
                result: None,
            });
            link.error.clear();
        }
        self.changed(scope);
        self.snapshot(scope)
    }

    /// `prepareScenario` : envoie un scénario du carnet d’essais à Studio.
    pub fn prepare_scenario(&self, scope: &Scope, scenario: Option<&Value>) -> Result<Value, String> {
        let studio = scenario.and_then(|s| s["studio"].as_array()).map_or(0, Vec::len);
        let commands = scenario.and_then(|s| s.get("replay")).and_then(|r| r["commands"].as_array()).map_or(0, Vec::len);
        let Some(scenario) = scenario.filter(|_| studio > 0 || commands > 0) else {
            return Err("Ajoute des vérifications ou des commandes dans le carnet de scénarios.".into());
        };
        {
            let mut state = lock(&self.0);
            let link = self.live_link(&mut state, scope)?;
            if !link.scenario_ready {
                return Err("Mets à jour le plugin Asterelle dans Studio pour lancer le scénario.".into());
            }
            let replay = scenario.get("replay").filter(|r| !r.is_null()).cloned();
            if replay.is_some() && !link.replay_ready {
                return Err("Mets à jour le plugin Asterelle pour rejouer les commandes du joueur.".into());
            }
            if link.checking || link.pending.is_some() {
                return Err(BUSY.into());
            }
            link.pending = Some(Pending {
                id: uuid::Uuid::new_v4().to_string(),
                kind: Some("scenario"),
                title: scenario["name"].as_str().unwrap_or("").to_owned(),
                module: String::new(),
                source: None,
                scenario: scenario["id"].as_str().map(str::to_owned),
                checks: Some(scenario.get("studio").cloned().unwrap_or(json!([]))),
                replay,
                taken: false,
                result: None,
            });
            link.error.clear();
        }
        self.changed(scope);
        self.snapshot(scope)
    }

    /// `withdraw` : retire le travail en attente tant que Studio ne l’a pas pris.
    pub fn withdraw(&self, scope: &Scope) -> Result<Value, String> {
        {
            let mut state = lock(&self.0);
            let Some(link) = state.links.get_mut(&scope.id()) else { return self.view(&mut state, scope) };
            match &link.pending {
                None => return self.view(&mut state, scope),
                Some(p) if p.taken => return Err("Studio a déjà commencé ce travail. Attends son résultat.".into()),
                Some(_) => link.pending = None,
            }
        }
        self.changed(scope);
        self.snapshot(scope)
    }

    /// `record` : garde un résultat dans le suivi (et l’historique des scénarios).
    fn record(&self, state: &mut State, key: &str, value: Value, keep: bool) -> Result<(), String> {
        let history = self.history(state)?;
        let mut next = history.clone();
        if keep {
            let runs_key = format!("{key}-runs");
            let older: Vec<Value> = match history.get(&runs_key) {
                Some(Value::Array(a)) => a.clone(),
                _ => history.get(key).filter(|v| !v.is_null()).cloned().into_iter().collect(),
            };
            let mut runs = vec![value.clone()];
            runs.extend(older.into_iter().filter(|r| r.get("id") != value.get("id")));
            runs.truncate(16);
            next.insert(runs_key, Value::Array(runs));
        }
        next.insert(key.to_owned(), value);
        let text = Value::Object(next.clone()).to_string();
        if let Some(dir) = self.0.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        asterelle_core::disk::atomic_write(&self.0.file, text.as_bytes(), || Ok(())).map_err(|e| e.to_string())?;
        *history = next;
        Ok(())
    }

    /// `receive` : traite une requête du plugin (route, jeton, origine, corps).
    pub fn receive(&self, route: &str, token: Option<&str>, origin: bool, body: Result<Value, Reply>) -> Reply {
        const ROUTES: [&str; 3] = ["/asterelle/v1/ping", "/asterelle/v1/take", "/asterelle/v1/result"];
        let mut state = lock(&self.0);
        let id = token.and_then(|t| state.by_token.get(t)).cloned();
        let Some(id) = id.filter(|_| !origin && ROUTES.contains(&route)) else {
            return refuse(404, "Liaison introuvable. Recopie le code de la place.");
        };
        let body = match body {
            Ok(b) => b,
            Err(reply) => return reply,
        };
        let now = self.now();
        let Some(link) = state.links.get_mut(&id) else { return refuse(409, "La liaison a été fermée.") };
        let universe = body.get("universe").and_then(Value::as_str);
        if body.get("place").and_then(Value::as_str) != Some(link.scope.place.as_str())
            || !uuid_like(body.get("client"))
            || universe.is_none_or(|u| roblox::place_id(u).as_deref() != Some(u))
        {
            return refuse(409, "Cette place ne correspond pas à la place de test configurée dans Asterelle.");
        }
        let client = body["client"].as_str().unwrap_or("").to_owned();
        if route.ends_with("/ping") {
            if link.client.as_ref().is_some_and(|c| *c != client) {
                return refuse(409, "Un autre Studio utilise ce code. Redémarre la liaison pour changer de fenêtre.");
            }
            let flag = |k: &str| body.get(k) == Some(&Value::Bool(true));
            let (audit, scenario, replay) = (flag("audit"), flag("scenario"), flag("replay"));
            let notify = link.client.is_none() || link.expired || link.audit_ready != audit || link.scenario_ready != scenario || link.replay_ready != replay;
            link.client = Some(client);
            link.place = link.scope.place.clone();
            link.universe = universe.unwrap_or("").to_owned();
            link.name = safe_text(body.get("name"), 90);
            link.seen = now;
            link.expired = false;
            (link.audit_ready, link.scenario_ready, link.replay_ready) = (audit, scenario, replay);
            let pending = link.pending.as_ref().map_or(Value::Null, |p| {
                let mut v = json!({"id": p.id, "title": p.title});
                if let Some(kind) = p.kind {
                    v["kind"] = json!(kind);
                }
                v
            });
            let scope = link.scope.clone();
            drop(state);
            if notify {
                self.changed(&scope);
            }
            return (200, json!({"pending": pending}));
        }
        let is_result = route.ends_with("/result");
        let active_scenario = is_result && link.pending.as_ref().is_some_and(|p| p.kind == Some("scenario") && p.taken);
        if link.client.as_deref() != Some(client.as_str()) || (!active_scenario && now.saturating_sub(link.seen) > LIVE_FOR) {
            return refuse(409, "Teste la liaison avec cette fenêtre de Studio avant de poursuivre.");
        }
        let body_id = body.get("id").and_then(Value::as_str).map(str::to_owned);
        let body_ok = body.get("ok").and_then(Value::as_bool);
        if is_result && link.receipt.as_ref().is_some_and(|(rid, ok)| Some(rid) == body_id.as_ref() && Some(*ok) == body_ok) {
            return (200, json!({"ok": true}));
        }
        let Some(prepared) = link.pending.clone().filter(|p| Some(&p.id) == body_id.as_ref()) else {
            return refuse(409, "Cette version a changé dans l’atelier. Actualise la liaison.");
        };
        if route.ends_with("/take") {
            if let Some(p) = link.pending.as_mut() {
                p.taken = true;
            }
            link.seen = now;
            let scope = link.scope.clone();
            let mut job = json!({"id": prepared.id, "title": prepared.title});
            if prepared.kind != Some("scenario") {
                job["module"] = json!(prepared.module);
            }
            if let Some(source) = &prepared.source {
                job["source"] = json!(source);
            }
            if let Some(kind) = prepared.kind {
                job["kind"] = json!(kind);
            }
            if let Some(checks) = &prepared.checks {
                job["checks"] = checks.clone();
            }
            if let Some(replay) = &prepared.replay {
                job["replay"] = replay.clone();
            }
            drop(state);
            self.changed(&scope);
            return (200, job);
        }
        let Some(ok) = body_ok.filter(|_| prepared.taken) else {
            return refuse(409, "Aucun envoi correspondant pour ce résultat.");
        };
        if prepared.result.is_some_and(|r| r != ok) {
            return refuse(409, "Un autre résultat a déjà été reçu pour cette version.");
        }
        let error = if ok {
            String::new()
        } else {
            Some(safe_text(body.get("error"), 500)).filter(|e| !e.is_empty()).unwrap_or_else(|| "Studio a refusé la version.".into())
        };
        let key = link.scope.id();
        let scope = link.scope.clone();
        if ok {
            let report = body.get("report").unwrap_or(&Value::Null);
            let value = match prepared.kind {
                Some("audit") => map_report(report, &prepared, now),
                Some("scenario") => scenario_report(report, &prepared, now),
                _ => Ok(json!({"id": prepared.id, "title": prepared.title, "module": prepared.module, "at": now})),
            };
            let value = match value {
                Ok(v) => v,
                Err(e) => return refuse(400, e),
            };
            let record_key = match prepared.kind {
                Some(kind) => format!("{key}-{kind}"),
                None => key,
            };
            if self.record(&mut state, &record_key, value, prepared.kind == Some("scenario")).is_err() {
                return refuse(500, "La liaison Asterelle n’a pas pu enregistrer ce résultat.");
            }
        }
        let Some(link) = state.links.get_mut(&id) else { return (200, json!({"ok": true})) };
        link.receipt = Some((prepared.id.clone(), ok));
        link.seen = now;
        link.expired = false;
        link.error = error;
        if link.pending.as_ref().is_some_and(|p| p.id == prepared.id) {
            link.pending = None;
        }
        drop(state);
        self.changed(&scope);
        (200, json!({"ok": true}))
    }

    /// Lit une requête HTTP du plugin et y répond.
    fn serve(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(4500)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(5000)));
        let reply = match read_request(&stream) {
            Ok((method, route, headers, body)) => {
                let token = headers.get("x-asterelle-link").map(String::as_str);
                let origin = headers.contains_key("origin") || method != "POST";
                let body = body.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).map_err(|_| refuse(400, "Signal Studio illisible.")));
                self.receive(&route, token, origin, body)
            }
            Err(Some(reply)) => reply,
            Err(None) => return,
        };
        let text = reply.1.to_string();
        let reason = match reply.0 {
            200 => "OK",
            400 => "Bad Request",
            404 => "Not Found",
            409 => "Conflict",
            413 => "Payload Too Large",
            431 => "Request Header Fields Too Large",
            _ => "Internal Server Error",
        };
        let head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            reply.0,
            text.len()
        );
        let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(text.as_bytes()));
        let _ = stream.flush();
        let _ = stream.shutdown(Shutdown::Both);
    }

    /// `shutdown` : ferme toutes les liaisons et le serveur.
    pub fn shutdown(&self) {
        let mut state = lock(&self.0);
        state.links.clear();
        state.by_token.clear();
        if let Some(server) = state.server.take() {
            server.stop.store(true, Ordering::SeqCst);
            let _ = TcpStream::connect(("127.0.0.1", server.port));
        }
    }
}

type Request = (String, String, HashMap<String, String>, Result<Vec<u8>, Reply>);

/// Requête HTTP/1.1 : en-têtes limités à 4 096 octets, corps à 26 000 octets.
fn read_request(stream: &TcpStream) -> Result<Request, Option<Reply>> {
    let mut reader = BufReader::new(stream);
    let mut head = 0usize;
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|_| None)?;
    head += line.len();
    let mut parts = line.split_whitespace();
    let (method, route) = (parts.next().unwrap_or("").to_owned(), parts.next().unwrap_or("").to_owned());
    if method.is_empty() || route.is_empty() {
        return Err(None);
    }
    let mut headers = HashMap::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|_| None)?;
        head += n;
        if n == 0 || head > 4096 {
            return Err((head > 4096).then(|| refuse(431, "En-têtes trop volumineux.")));
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let too_big = || refuse(413, "Signal Studio trop volumineux.");
    let body = if headers.get("transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked")) {
        let mut out = Vec::new();
        loop {
            line.clear();
            reader.read_line(&mut line).map_err(|_| None)?;
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or(""), 16).map_err(|_| Some(refuse(400, "Signal Studio illisible.")))?;
            if size == 0 {
                break Ok(out);
            }
            if out.len() + size > MAX_BODY {
                break Err(too_big());
            }
            let mut chunk = vec![0; size + 2];
            reader.read_exact(&mut chunk).map_err(|_| None)?;
            out.extend_from_slice(&chunk[..size]);
        }
    } else {
        let length: usize = headers.get("content-length").and_then(|l| l.parse().ok()).unwrap_or(0);
        if length > MAX_BODY {
            Err(too_big())
        } else {
            let mut out = vec![0; length];
            reader.read_exact(&mut out).map_err(|_| None)?;
            Ok(out)
        }
    };
    Ok((method, route, headers, body))
}
