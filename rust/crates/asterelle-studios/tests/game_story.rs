//! « Récit du jeu » comparé à la 0.8.2 : témoin produit par le code du bundle
//! (`yw`, `bw`, `xw`, `Sw`, `Cw`, `ww`, `Tw`, `Nw`) sur le même carnet.

use asterelle_studios::game_story as gs;
use serde_json::{Value, json};

fn ids(v: &[&Value]) -> Vec<String> {
    v.iter().map(|x| x["id"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn reading_checks_and_exports_match_the_082_code() {
    let g: Value = serde_json::from_str(include_str!("fixtures/game-story-golden.json")).unwrap();
    let text = g["text"].as_str().unwrap();
    let book = gs::read(text).unwrap();
    assert_eq!(serde_json::to_string(&book).unwrap(), serde_json::to_string(&g["read"]).unwrap());
    assert_eq!(gs::write(text, &book), g["written"].as_str().unwrap());
    let b = gs::branches(&book);
    let broken: Vec<Value> = b.broken.iter().map(|(s, c)| json!([s["id"], c["id"]])).collect();
    assert_eq!(json!({"unreachable": ids(&b.unreachable), "blocked": ids(&b.blocked), "broken": broken}), g["branches"]);
    let timing: Vec<Value> = book["scenes"].as_array().unwrap().iter().map(|s| gs::timing(s, 145)).map(|(w, s)| json!([w, s])).collect();
    assert_eq!(Value::Array(timing), g["timing"]);
    let warnings: Vec<Value> = gs::timeline_warnings(&book).into_iter().map(|(e, m)| json!([e["id"], m])).collect();
    assert_eq!(Value::Array(warnings), g["warnings"]);
    assert_eq!(gs::csv(&book), g["csv"].as_str().unwrap());
    let term = &book["terms"][0];
    let variants: Vec<Value> = book["scenes"].as_array().unwrap().iter().map(|s| json!(gs::variants_in(s, term))).collect();
    assert_eq!(Value::Array(variants), g["variants"]);
    let k3 = &book["scenes"][2]["choices"][0];
    let mut play = gs::Play::default();
    let before = play.open(k3);
    play.items.push(("cle rouillee".into(), "Clé rouillée".into()));
    play.choices.insert("k1".into());
    assert_eq!(json!([before, play.open(k3)]), g["open"]);
    for name in ["string_aliases", "dup_choice", "choices_obj"] {
        assert_eq!(g["errors"][name], gs::UNREADABLE, "{name}");
    }
    let bad: Vec<(&str, Value, &str)> = vec![
        ("scenes", json!({"id": "x", "title": "T", "line": ""}), "scene"),
        ("choices", json!({"id": "x", "label": "a", "target": ""}), "choice"),
        ("clues", json!({"id": "x", "title": "c", "found": "s", "reveal": "", "solved": "s"}), "clue"),
    ];
    for (kind, raw, name) in bad {
        assert_eq!(gs::row(kind, &raw).unwrap_err(), g["errors"][name].as_str().unwrap());
    }
    for (name, data) in [
        ("string_aliases", json!({"version": 1, "scenes": [], "characters": [], "terms": [{"id": "t", "title": "a", "meaning": "b", "aliases": "x"}], "clues": [], "events": []})),
        ("choices_obj", json!({"version": 1, "scenes": [{"id": "s", "title": "t", "line": "l", "choices": {"a": 1}}], "characters": [], "terms": [], "clues": [], "events": []})),
    ] {
        assert_eq!(gs::read(&format!("```asterelle-game-story\n{data}\n```")).unwrap_err(), gs::UNREADABLE, "{name}");
    }
}

#[test]
fn choices_live_in_their_scene_and_the_trial_follows_them() {
    let fields = |pairs: &[(&str, &str)]| -> gs::Fields { pairs.iter().map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned()))).collect() };
    let b = gs::fresh();
    assert_eq!(gs::save(&b, "events", &fields(&[("title", "Aube"), ("scene", "x")]), None, || "e".into()).unwrap_err(), "Ajoute au moins une scène dans Dialogues.");
    let b = gs::save(&b, "scenes", &fields(&[("title", "Phare"), ("chapter", "1"), ("line", "Monte."), ("pause", "0")]), None, || "s1".into()).unwrap();
    assert_eq!(b["start"], "s1");
    let b = gs::save(&b, "scenes", &fields(&[("title", "Lanterne"), ("chapter", "1"), ("line", "Fin."), ("pause", "0"), ("ending", "yes")]), None, || "s2".into()).unwrap();
    assert_eq!(gs::save(&b, "choices", &fields(&[("label", "Monter"), ("target", "s2")]), None, || "k".into()).unwrap_err(), "Choisis la scène qui contient le dialogue.");
    let b = gs::save(&b, "choices", &fields(&[("label", "Monter"), ("target", "s2"), ("gives", "Clé")]), Some("s1"), || "k1".into()).unwrap();
    // Modifier une scène garde ses choix.
    let b = gs::save(&b, "scenes", &fields(&[("id", "s1"), ("title", "Le phare"), ("chapter", "1"), ("line", "Monte."), ("pause", "1")]), None, || "z".into()).unwrap();
    assert_eq!(b["scenes"][0]["choices"][0]["id"], "k1");
    assert_eq!(gs::read(&gs::write("# Récit du jeu\n", &b)).unwrap(), b);
    let br = gs::branches(&b);
    assert!(br.unreachable.is_empty() && br.blocked.is_empty() && br.broken.is_empty());
    let mut play = gs::Play::default();
    assert_eq!(play.current(&b).unwrap()["id"], "s1");
    assert!(play.pick(&b, "k1"));
    assert_eq!(play.current(&b).unwrap()["id"], "s2");
    assert_eq!(play.items, [("cle".to_owned(), "Clé".to_owned())]);
    assert!(!play.pick(&b, "k1"), "une fin n’a plus de choix");
    assert!(gs::csv(&b).starts_with('\u{feff}'));
}
