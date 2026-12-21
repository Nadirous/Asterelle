//! Le format des niveaux comparé au vrai code de la 0.8.2 (`tests/fixtures/levels-0.8.2.cjs`).

use asterelle_studios::levels::{Layer, Level, tile_of};
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/levels-0.8.2.json")).unwrap()
}

fn g(key: &str) -> String {
    golden()[key].as_str().unwrap().to_owned()
}

#[test]
fn new_levels_are_written_byte_for_byte_like_the_0_8_2() {
    assert_eq!(Level::empty(8, 6, "vide-1").unwrap().write_into("# Vide\n\n"), g("empty"));
    assert_eq!(Level::starter(18, 12, "parcours-1").unwrap().write_into("# Parcours des cristaux\n"), g("starter"));
}

#[test]
fn reading_then_writing_keeps_crlf_and_the_rest_of_the_note() {
    let crlf = format!("# Niveau\r\n\r\nTexte\r\n\r\n```asterelle-level\r\n{}\r\n```\r\n", Level::empty(6, 6, "x").unwrap().to_json());
    let mut level = Level::parse(&crlf).unwrap();
    assert!(level.paint(Layer::Objects, 10, tile_of("crystal")));
    assert_eq!(level.write_into(&crlf), g("rewrite"));
}

#[test]
fn reading_normalizes_like_ru() {
    assert_eq!(Level::parse(&g("starter")).unwrap().to_json().to_string(), g("parsed"));
    assert_eq!(g("bad"), "null");
    assert!(Level::parse("```asterelle-level\n{\"version\":1,\"id\":\"a b\",\"width\":6,\"height\":6}\n```").is_none());
    let normalized: Value = serde_json::from_str(&g("normalized")).unwrap();
    let source = format!("```asterelle-level\n{normalized}\n```");
    assert_eq!(Level::parse(&source).unwrap().to_json().to_string(), g("normalized"));
}

#[test]
fn odd_values_are_bounded_the_same_way() {
    // Même entrée que le générateur : bornes, indices, orientations par départ.
    let mut odd: Value = serde_json::from_str(&Level::empty(6, 6, "o").unwrap().to_json().to_string()).unwrap();
    odd["facings"] = serde_json::json!({ "7": "up", "3": "left" });
    odd["layers"]["objects"][3] = "spawn".into();
    odd["hints"] = serde_json::json!({ "exit": " Va  ", "crystal": "", "spawn": "x".repeat(200) });
    odd["timer"] = 99999.into();
    odd["score"] = serde_json::json!({ "crystal": -4, "exit": "12" });
    odd["links"] = serde_json::json!({ "28": { "levelId": "suite", "entry": 3 } });
    odd["layers"]["objects"][28] = "exit".into();
    let level = Level::parse(&format!("```asterelle-level\n{odd}\n```")).unwrap();
    assert_eq!(level.to_json().to_string(), g("normalized"));
}

#[test]
fn advanced_fields_survive_an_edit() {
    let mut v = Level::empty(6, 6, "avance").unwrap().to_json();
    v["logic"] = serde_json::json!({ "variables": [], "zones": [], "switches": [], "collectibles": [], "items": [], "slots": 2,
        "rules": [{ "id": "r", "trigger": "begin", "action": "message", "message": "Bonjour" }] });
    v["people"] = serde_json::json!({ "player": "heros", "variants": [{ "id": "heros", "name": "Héros" }], "actors": [] });
    let text = format!("# A\n\n```asterelle-level\n{v}\n```\n");
    let mut level = Level::parse(&text).unwrap();
    level.paint(Layer::Ground, 0, tile_of("slate"));
    let again = Level::parse(&level.write_into(&text)).unwrap();
    assert_eq!(again.mechanics.logic.as_ref().unwrap().rules[0].message.as_deref(), Some("Bonjour"));
    assert_eq!(again.mechanics.people.as_ref().unwrap().player, "heros");
    assert_eq!(again.cell(Layer::Ground, 0), Some("slate"));
}
