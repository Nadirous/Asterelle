//! Liaison Studio : un faux plugin parle au vrai serveur local par HTTP, comme le plugin
//! `asterelle-studio.luau` (ping, take, result).

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use asterelle_studios::bridge::{Bridge, LIVE_FOR, Scope, compile_luau};
use serde_json::{Value, json};

const CLIENT: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

struct Plugin {
    port: u16,
    secret: String,
}

impl Plugin {
    fn from(code: &str) -> Self {
        let (port, secret) = code.split_once('.').unwrap();
        assert_eq!(secret.len(), 64);
        Plugin { port: port.parse().unwrap(), secret: secret.into() }
    }

    fn raw(&self, request: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut out = String::new();
        stream.read_to_string(&mut out).unwrap();
        let status = out[9..12].parse().unwrap();
        let body = out.split_once("\r\n\r\n").unwrap().1;
        (status, serde_json::from_str(body).unwrap())
    }

    fn send(&self, route: &str, mut body: Value) -> (u16, Value) {
        for (k, v) in [
            ("client", json!(CLIENT)),
            ("place", json!("0")),
            ("universe", json!("0")),
            ("name", json!("Obby\u{7}")),
            ("audit", json!(true)),
            ("scenario", json!(true)),
            ("replay", json!(true)),
        ] {
            if body.get(k).is_none() {
                body[k] = v;
            }
        }
        let text = body.to_string();
        self.raw(&format!(
            "POST /asterelle/v1/{route} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nX-Asterelle-Link: {}\r\nContent-Length: {}\r\n\r\n{text}",
            self.secret,
            text.len()
        ))
    }
}

struct Fixture {
    bridge: Bridge,
    clock: Arc<AtomicU64>,
    changes: Arc<Mutex<usize>>,
    scope: Scope,
    file: std::path::PathBuf,
    _dir: tempdir::Dir,
}

mod tempdir {
    pub struct Dir(pub std::path::PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn fixture(name: &str) -> Fixture {
    let dir = std::env::temp_dir().join(format!("asterelle-bridge-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("roblox-studio.json");
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let changes = Arc::new(Mutex::new(0));
    let (c, n) = (clock.clone(), changes.clone());
    let bridge = Bridge::with(&file, Arc::new(move |_| *n.lock().unwrap() += 1), Arc::new(move || c.load(Ordering::SeqCst)), Arc::new(compile_luau));
    let scope = Scope { root: "/coffre".into(), path: "Projets/Jeux Roblox/Obby/Obby.md".into(), place: "0".into() };
    Fixture { bridge, clock, changes, scope, file, _dir: tempdir::Dir(dir) }
}

#[test]
fn studio_takes_a_checked_version_and_reports_it_once() {
    let f = fixture("version");
    assert_eq!(f.bridge.snapshot(&f.scope).unwrap()["state"], "off");
    assert!(f.bridge.start(&Scope { place: "x".into(), ..f.scope.clone() }).is_err());
    let snap = f.bridge.start(&f.scope).unwrap();
    assert_eq!(snap["state"], "waiting");
    let plugin = Plugin::from(snap["code"].as_str().unwrap());

    // Refus : mauvais jeton, navigateur, autre place.
    let wrong = Plugin { port: plugin.port, secret: "0".repeat(64) };
    assert_eq!(wrong.send("ping", json!({})).0, 404);
    let browser = plugin.raw(&format!(
        "POST /asterelle/v1/ping HTTP/1.1\r\nOrigin: https://exemple.fr\r\nX-Asterelle-Link: {}\r\nContent-Length: 2\r\n\r\n{{}}",
        plugin.secret
    ));
    assert_eq!(browser.0, 404);
    assert_eq!(plugin.send("ping", json!({"place": "42"})).0, 409);
    let big = plugin.raw(&format!("POST /asterelle/v1/ping HTTP/1.1\r\nX-Asterelle-Link: {}\r\nContent-Length: 30000\r\n\r\n", plugin.secret));
    assert_eq!(big.0, 413);

    // Une version invalide en Luau reste dans l’atelier avec l’erreur.
    assert_eq!(f.bridge.prepare(&f.scope, "V1", "Prototype", "return 1").unwrap_err(), "Relie d’abord la place de test depuis Studio.");
    let (status, answer) = plugin.send("ping", json!({}));
    assert_eq!((status, &answer["pending"]), (200, &Value::Null));
    let snap = f.bridge.snapshot(&f.scope).unwrap();
    assert_eq!(snap["state"], "paired");
    assert_eq!(snap["studio"]["name"], "Obby");
    let broken = f.bridge.prepare(&f.scope, "V1", "Prototype", "local x = \nreturn").unwrap();
    assert!(broken["error"].as_str().unwrap().starts_with("Vérification Luau : Asterelle:2:"), "{broken}");
    assert!(broken["pending"].is_null());

    let ready = f.bridge.prepare(&f.scope, " Premier parcours ", "Prototype", "return {}").unwrap();
    assert_eq!(ready["pending"]["title"], "Premier parcours");
    assert!(ready["pending"].get("kind").is_none());
    assert_eq!(f.bridge.prepare(&f.scope, "V2", "Prototype", "return 2").unwrap_err(), "Applique ou retire la version déjà en attente dans Studio.");
    let id = ready["pending"]["id"].as_str().unwrap().to_owned();
    assert_eq!(plugin.send("ping", json!({})).1["pending"]["id"], id);

    // Studio prend la version : elle ne peut plus être retirée.
    let (status, job) = plugin.send("take", json!({"id": id}));
    assert_eq!(status, 200);
    assert_eq!(job, json!({"id": id, "title": "Premier parcours", "module": "Prototype", "source": "return {}"}));
    assert!(f.bridge.withdraw(&f.scope).is_err());
    f.clock.fetch_add(500, Ordering::SeqCst);
    assert_eq!(plugin.send("result", json!({"id": id, "ok": true})), (200, json!({"ok": true})));
    // Le même résultat rejoué est accepté, un résultat contraire est refusé.
    assert_eq!(plugin.send("result", json!({"id": id, "ok": true})).0, 200);
    assert_eq!(plugin.send("result", json!({"id": id, "ok": false})).0, 409);
    let snap = f.bridge.snapshot(&f.scope).unwrap();
    assert!(snap["pending"].is_null());
    assert_eq!(snap["last"], json!({"id": id, "title": "Premier parcours", "module": "Prototype", "at": 1_000_500}));
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&f.file).unwrap()).unwrap();
    assert_eq!(saved[f.scope.id()]["title"], "Premier parcours");

    // Une autre fenêtre de Studio ne peut pas reprendre le code ; la liaison expire.
    assert_eq!(plugin.send("ping", json!({"client": "1f8fad5b-d9cb-469f-a165-70867728950e"})).0, 409);
    f.clock.fetch_add(LIVE_FOR + 1, Ordering::SeqCst);
    assert_eq!(f.bridge.snapshot(&f.scope).unwrap()["state"], "waiting");
    assert!(*f.changes.lock().unwrap() >= 4);
    f.bridge.stop(&f.scope).unwrap();
    assert_eq!(plugin.send("ping", json!({})).0, 404);
    f.bridge.shutdown();
}

#[test]
fn studio_checks_the_map_and_replays_a_scenario() {
    let f = fixture("audit");
    let plugin = Plugin::from(f.bridge.start(&f.scope).unwrap()["code"].as_str().unwrap());
    assert_eq!(f.bridge.prepare_audit(&f.scope, "Zone").unwrap_err(), "Relie d’abord la place de test depuis Studio.");
    plugin.send("ping", json!({"audit": false}));
    assert_eq!(f.bridge.prepare_audit(&f.scope, "Zone").unwrap_err(), "Mets à jour le plugin Asterelle dans Studio pour vérifier la carte.");
    plugin.send("ping", json!({}));
    let audit = f.bridge.prepare_audit(&f.scope, "Zone de départ").unwrap();
    let id = audit["pending"]["id"].as_str().unwrap().to_owned();
    let job = plugin.send("take", json!({"id": id})).1;
    assert_eq!(job, json!({"id": id, "title": "Zone de départ", "module": "", "kind": "audit"}));
    assert_eq!(plugin.send("result", json!({"id": id, "ok": true, "report": {"placeVersion": 1.5, "findings": []}})).0, 400);
    let report = json!({"placeVersion": 12, "findings": [
        {"kind": "spawn", "object": "Départ\u{0}", "message": "Aucun départ actif", "position": [1, 2, 3]},
        {"kind": "magie", "object": "x", "message": "y"},
    ], "stats": {"objects": 40, "frameMs": 16.7, "calls": "x"}, "viewport": [0, 1], "partial": true});
    assert_eq!(plugin.send("result", json!({"id": id, "ok": true, "report": report})).0, 200);
    let got = f.bridge.snapshot(&f.scope).unwrap()["audit"].clone();
    assert_eq!(got["findings"], json!([{"kind": "spawn", "object": "Départ", "message": "Aucun départ actif", "position": [1, 2, 3]}]));
    assert_eq!(got["stats"], json!({"objects": 40, "spawns": null, "unanchored": null, "triangles": null, "calls": null, "frameMs": 16.7}));
    assert_eq!((got["viewport"].clone(), got["partial"].clone(), got["placeVersion"].clone()), (Value::Null, json!(true), json!(12)));

    // Scénario avec vérifications et commandes du joueur.
    assert!(f.bridge.prepare_scenario(&f.scope, Some(&json!({"id": "s", "name": "Vide", "studio": []}))).is_err());
    let scenario = json!({"id": "s1", "name": "Départ", "studio": [{"path": ["Décor", "Porte"], "absent": false}, {"path": ["Mur"], "absent": true}],
        "replay": {"platform": "mobile", "players": 1, "commands": [{"action": "jump", "player": 1, "seconds": 1}]}});
    let ready = f.bridge.prepare_scenario(&f.scope, Some(&scenario)).unwrap();
    let id = ready["pending"]["id"].as_str().unwrap().to_owned();
    let job = plugin.send("take", json!({"id": id})).1;
    assert_eq!(job["kind"], "scenario");
    assert_eq!(job["checks"], scenario["studio"]);
    assert!(job.get("module").is_none());
    let report = json!({"placeVersion": 13, "mode": "play", "checks": [{"found": true}, {"found": true}], "consoleReady": true,
        "console": [{"level": "info", "text": "ok"}, {"level": "error", "text": "Boom"}], "playerCount": 1, "platform": "mobile",
        "commands": [{"passed": true, "detail": "Saut réussi"}]});
    // Un scénario pris peut rendre son résultat même après l’expiration du signal.
    f.clock.fetch_add(LIVE_FOR + 1, Ordering::SeqCst);
    assert_eq!(plugin.send("result", json!({"id": id, "ok": true, "report": report})).0, 200);
    let snap = f.bridge.snapshot(&f.scope).unwrap();
    let run = &snap["scenario"];
    assert_eq!(run["passed"], false);
    assert_eq!(run["steps"][1], json!({"path": ["Mur"], "absent": true, "found": true, "passed": false}));
    assert_eq!(run["logs"], json!([{"level": "error", "text": "Boom"}]));
    assert_eq!(run["gameplay"]["steps"][0]["detail"], "Saut réussi");
    assert_eq!(snap["scenarioHistory"].as_array().unwrap().len(), 1);
    f.bridge.shutdown();
}

#[test]
fn a_broken_history_blocks_the_link() {
    let f = fixture("abime");
    std::fs::create_dir_all(f.file.parent().unwrap()).unwrap();
    std::fs::write(&f.file, "[]").unwrap();
    assert_eq!(f.bridge.start(&f.scope).unwrap_err(), "Le suivi des versions Studio est illisible.");
    assert_eq!(std::fs::read_to_string(&f.file).unwrap(), "[]");
}
