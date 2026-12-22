//! Essais de niveaux comparés pas à pas au moteur livré avec la 0.8.2 (`fixtures/play-0.8.2.json`).

use std::sync::Arc;

use asterelle_studios::levels::{Facing, Layer, Level, Score, Stamp, tile_of};
use asterelle_studios::play::{Balance, Journey, Play, Stage, Stages, Trace, Way};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/play-0.8.2.json")).unwrap()
}

fn read(v: &Value) -> Option<Level> {
    Level::parse(&format!("```asterelle-level\n{v}\n```\n"))
}

fn stages(g: &Value) -> Stages {
    let level = |i: usize| read(&g["raw"][i]).unwrap();
    let stage = |path: &str, level| Stage { path: path.into(), title: path.into(), level };
    Stages(vec![stage("a.md", level(0)), stage("b.md", level(1)), stage("s.md", Level::starter(18, 12, "s").unwrap())])
}

/// Mêmes champs que `snap` du générateur.
fn snap(j: &mut Journey) -> Value {
    let stages = j.stages.clone();
    let level = &stages.0[j.at].level;
    let v = j.play.view(level);
    let p = &j.play;
    let plain = |m: &std::collections::BTreeMap<String, f64>| -> Value { m.iter().map(|(k, n)| (k.clone(), if n.fract() == 0. { json!(*n as i64) } else { json!(n) })).collect() };
    json!({ "level": level.id, "index": p.index, "facing": p.facing.key(), "checkpoint": p.checkpoint, "collected": p.collected, "checkpoints": p.checkpoints,
        "won": p.won, "expired": p.expired, "reason": p.reason, "hint": p.hint, "elapsed": p.elapsed,
        "variables": plain(&p.variables), "player": plain(&p.shared.player), "game": plain(&p.shared.game),
        "bag": p.shared.inventory.iter().map(|x| x.as_ref().map(|x| x.label.clone())).collect::<Vec<_>>(), "gates": p.open_gates, "picked": p.picked,
        "riding": p.riding, "near": p.near, "trail": p.trail.len(), "discovered": p.discovered.len(), "particles": p.particles.len(),
        "pose": p.pose.key(), "since": p.pose_since, "view": [v.0, v.1, v.2, v.3], "lift": (p.lift(level) * 1000.).round() / 1000.,
        "prompt": p.prompt(level).map(|t| format!("E · {t}")).unwrap_or_default() })
}

/// Le « ! » de « Sortie atteinte ! » a disparu, le reste doit être identique.
fn same(got: &Value, want: &Value, at: &str) {
    for (k, w) in want.as_object().unwrap() {
        let g = &got[k];
        let ok = match (g.as_f64(), w.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-9,
            _ => g == w || w == "Sortie atteinte !" && g == "Sortie atteinte",
        };
        assert!(ok, "{at} : {k} vaut {g} au lieu de {w}");
    }
}

#[test]
fn mechanics_are_read_and_written_byte_for_byte() {
    let g = golden();
    for i in 0..2 {
        assert_eq!(read(&g["raw"][i]).unwrap().to_json().to_string(), g["read"][i].as_str().unwrap());
    }
    // Un terrain retouché perd ses règles orphelines, comme à l’enregistrement en 0.8.2.
    let mut level = read(&g["raw"][0]).unwrap();
    let at = |x: usize, y: usize| y * 14 + x;
    level.generate_ground("forêt du nord");
    level.paint(Layer::Walls, at(6, 1), None);
    level.paint(Layer::Objects, at(5, 1), None);
    level.paint(Layer::Objects, at(6, 2), None);
    level.paint(Layer::Walls, at(9, 7), None);
    level.paint(Layer::Walls, at(5, 4), tile_of("wall"));
    assert_eq!(level.write_into(""), g["erased"].as_str().unwrap());
}

#[test]
fn broken_mechanics_make_the_level_unreadable_like_ru() {
    let g = golden();
    let check = |name: &str, edit: &dyn Fn(&mut Value)| {
        let mut v = g["raw"][0].clone();
        edit(&mut v);
        assert_eq!(json!(read(&v).is_none()), g["bad"][name], "{name}");
    };
    check("variables en double", &|l| {
        l["logic"]["variables"][1]["name"] = json!("pas");
        l["logic"]["variables"][1]["scope"] = json!("level");
    });
    check("zone sans nom", &|l| l["logic"]["zones"][0]["name"] = json!(" "));
    check("règle sans zone", &|l| l["logic"]["rules"][1]["zone"] = json!("x"));
    check("saut trop haut", &|l| l["jump"]["height"] = json!(90));
    check("saut par défaut", &|l| l["jump"] = json!({}));
    check("plateforme de travers", &|l| l["platforms"][0]["end"] = json!(77));
    check("caméra hors cadre", &|l| l["camera"]["width"] = json!(20));
    check("effet hors bornes", &|l| l["effects"]["intensity"] = json!(40));
    check("police inconnue", &|l| l["font"]["data"] = json!("BBEAAAAAAAAAAAAA"));
    check("police en trop grand", &|l| l["font"]["size"] = json!(40));
    check("trop de personnages", &|l| l["people"]["actors"] = Value::Array(vec![l["people"]["actors"][0].clone(); 13]));
    check("identifiants en double", &|l| {
        let a = l["people"]["actors"][0].clone();
        l["people"]["actors"].as_array_mut().unwrap().push(a);
    });
    check("feuille trop fine", &|l| {
        l["sprites"]["sheet"]["cellWidth"] = json!(1);
        l["sprites"]["sheet"]["cellHeight"] = json!(1);
    });
    check("sac de neuf places", &|l| l["logic"]["slots"] = json!(9));
    check("règles absentes", &|l| {
        l["logic"].as_object_mut().unwrap().remove("rules");
    });
    check("rien", &|_| {});
}

#[test]
fn every_step_of_six_games_matches_the_0_8_2_engine() {
    let g = golden();
    let all = Arc::new(stages(&g));
    let without = Arc::new(Stages(all.0[..2].to_vec()));
    for (n, run) in g["runs"].as_array().unwrap().iter().enumerate() {
        let all = if run["start"] == 2 { &all } else { &without };
        let (start, cell) = (run["start"].as_u64().unwrap() as usize, run["cell"].as_u64().unwrap() as usize);
        let mut j = Journey::begin(all.clone(), start, cell).unwrap();
        same(&snap(&mut j), &run["first"], &format!("partie {n}, départ"));
        let mut trace = Trace::new(j.level(), cell);
        let mut kept = None;
        for (i, step) in run["steps"].as_array().unwrap().iter().enumerate() {
            let (c, ms) = (step["c"].as_str().unwrap(), step["ms"].as_u64().unwrap());
            let before = j.at;
            j.tick(ms);
            let mut saved = false;
            match c {
                "return" => j.back(),
                "jump" => {
                    j.jump();
                }
                "interact" => {
                    j.interact();
                }
                c if c.starts_with("slots") => {
                    j.play.swap(c[6..7].parse().unwrap(), c[8..9].parse().unwrap());
                }
                c => saved = j.step(Facing::parse(c).unwrap()),
            }
            let at = format!("partie {n}, coup {i} ({c}, {ms} ms)");
            assert_eq!(json!(saved), step["ok"], "{at}");
            if saved {
                kept = j.save();
            }
            trace.push(&all.0[before].level, j.level(), c, ms);
            same(&snap(&mut j), &step["s"], &at);
        }
        assert_eq!(trace.to_json()["steps"], run["trace"]["steps"]);
        // Empreintes, reprise au repère et rejeu : interchangeables avec la 0.8.2.
        let old = Trace::read(&run["trace"]).unwrap();
        assert_eq!(old, trace);
        let mut r = old.replay(all.clone()).unwrap();
        while r.next() {}
        same(&snap(&mut r.journey), &run["replayed"], &format!("partie {n}, rejeu"));
        assert_eq!(kept.is_some(), !run["save"].is_null());
        for save in kept.iter().chain((!run["save"].is_null()).then_some(&run["save"])) {
            let mut back = Journey::resume(all.clone(), save).unwrap();
            same(&snap(&mut back), &run["resumed"], &format!("partie {n}, reprise"));
        }
        let level = &all.0[start].level;
        let b = trace.balance(all.clone(), level, &[level.score.clone(), Score { crystal: 1, checkpoint: 0, exit: 3 }]).unwrap();
        for (k, want) in run["balance"]["ok"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                (json!(b.elapsed), json!(b.won), json!(Balance::points(&b.rows[k]))),
                (want["elapsed"].clone(), want["won"].clone(), want["points"].clone()),
                "partie {n}, barème {k}"
            );
            let rows: Vec<Value> = b.rows[k].iter().map(|(l, c, p)| json!({ "label": l, "count": c, "points": p })).collect();
            assert_eq!(json!(rows), want["rows"]);
        }
    }
}

#[test]
fn a_changed_map_cannot_be_replayed_and_a_lost_level_cannot_be_resumed() {
    let g = golden();
    let mut all = stages(&g);
    let trace = Trace::read(&g["runs"][0]["trace"]).unwrap();
    assert!(trace.replay(Arc::new(all.clone())).is_some());
    all.0[0].level.paint(Layer::Ground, 30, tile_of("slate"));
    let touched = Arc::new(all.clone());
    assert!(trace.replay(touched.clone()).is_none());
    assert_eq!(trace.balance(touched, &all.0[0].level, &[]).unwrap_err(), "Teste ce niveau une fois pour comparer ses barèmes.");
    assert!(Trace::read(&json!({ "version": 1, "start": "a", "cell": 1, "levels": {}, "steps": [{ "command": "voler", "ms": 1 }] })).is_none());
    let save = &g["runs"][0]["save"];
    let gone = Stages(all.0.iter().filter(|s| Some(s.level.id.as_str()) != save["active"].as_str()).cloned().collect());
    assert!(Journey::resume(Arc::new(gone), save).is_none());
}

#[test]
fn warnings_links_segments_and_stamps_match() {
    let g = golden();
    let mut all = stages(&g);
    let clean = |v: &Value| -> Vec<String> { v.as_array().unwrap().iter().map(|w| w.as_str().unwrap().replace("2 départ(s)", "2 départs")).collect() };
    let walled = Level::parse(&format!("```asterelle-level\n{}\n```\n", g["walled"].as_str().unwrap())).unwrap();
    let list = [all.0[0].level.clone(), all.0[1].level.clone(), Level::starter(18, 12, "s").unwrap(), Level::empty(6, 6, "v").unwrap(), walled];
    for (i, l) in list.iter().enumerate() {
        assert_eq!(all.warnings(l), clean(&g["warn"][i]), "niveau {i}");
    }
    let double = Stage { path: "b2.md".into(), title: "Double".into(), level: all.0[1].level.clone() };
    all.0.push(double);
    assert_eq!(all.warnings(&list[0]), clean(&g["double"]));
    assert_eq!(all.way(&list[0], 124), Way::Broken("plusieurs niveaux portent le même identifiant"));
    assert_eq!(all.way(&list[2], 0), Way::End);
    for s in g["segments"].as_array().unwrap() {
        assert_eq!(json!(list[0].segment(s["a"].as_u64().unwrap() as usize, s["b"].as_u64().unwrap() as usize)), s["cells"]);
    }
    let route = &list[0].mechanics.platforms.as_ref().unwrap()[0].route;
    for r in g["routes"].as_array().unwrap() {
        assert_eq!(json!(route.at(&list[0], r[0].as_u64().unwrap()).2), r[1]);
    }
    let stamp = Stamp::cut(&list[0], Layer::Objects, Some(3 * 14 + 5), 14 + 2, " Motif ", "m1").unwrap();
    assert_eq!(stamp.to_json()["cells"].as_array().unwrap().len(), g["stamp"]["cells"].as_array().unwrap().len());
    assert_eq!(Stamp::read(&g["stamp"]).unwrap(), stamp);
    assert_eq!(Stamp::read(&stamp.to_json()).unwrap(), stamp);
    let mut placed = list[1].clone();
    assert!(placed.place(&stamp, 37));
    assert_eq!(placed.to_json().to_string(), g["placed"].as_str().unwrap());
    assert_eq!(Stamp::cut(&list[0], Layer::Objects, None, 3, "x", "m").unwrap_err(), "Choisis deux coins sur le même calque.");
    assert_eq!(Stamp::cut(&list[0], Layer::Objects, Some(0), 13, "x", "m").unwrap_err(), "Nomme le motif et sélectionne au maximum 12 × 12 cases.");
}

#[test]
fn a_blocked_start_and_a_pause() {
    let mut level = Level::empty(6, 6, "p").unwrap();
    level.paint(Layer::Walls, 7, tile_of("wall"));
    assert!(Play::start(&level).is_none());
    level.paint(Layer::Objects, 20, tile_of("spawn"));
    let mut play = Play::start(&level).unwrap();
    assert_eq!(play.index, 20, "le premier départ praticable");
    play.paused = true;
    play.tick(&level, 500);
    assert!(!play.step(&level, Facing::Down));
    assert_eq!((play.index, play.elapsed), (20, 0));
}

/// La page exportée doit être celle de la 0.8.2, octet pour octet (`export.cjs` du générateur).
#[test]
fn the_exported_page_is_the_one_of_the_0_8_2() {
    use asterelle_studios::level_export::{file_name, html, windows_zip};
    use sha2::Digest;
    let g = golden();
    let want: Value = serde_json::from_str(include_str!("fixtures/level-export-0.8.2.json")).unwrap();
    let (dawn, mist) = (read(&g["raw"][0]).unwrap(), read(&g["raw"][1]).unwrap());
    let title = "L'île & \"co\" <b>";
    let levels = [("Aube <1>".to_owned(), &dawn), ("Brume".to_owned(), &mist)];
    let page = html(title, &levels, Some("b"));
    assert!(!page.contains("@@"), "tous les repères sont remplis");
    let old = page.replace("Sortie atteinte", "Sortie atteinte !");
    assert_eq!(old.encode_utf16().count() as u64, want["length"].as_u64().unwrap());
    assert_eq!(format!("{:x}", sha2::Sha256::digest(&old)), want["sha256"].as_str().unwrap());
    // Le dossier Windows contient la même page.
    let zip = windows_zip(title, &levels, Some("b")).unwrap();
    assert!(zip.starts_with(b"PK") && zip.windows(page.len()).any(|w| w == page.as_bytes()));
    assert_eq!(file_name(title, true), "L'île & -co- -b- - Windows.zip");
    assert_eq!(file_name(title, false), "L'île & -co- -b-.html");
}
