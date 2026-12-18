//! Témoins de la 0.8.2 pour le Guide du jeu (`nS`, `aS`, `rS`).

use asterelle_studios::game_guide as gg;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/game-guide-golden.json")).expect("témoin")
}

#[test]
fn stripping_a_note_matches_0_8_2() {
    let g = golden();
    for pair in g["strip"].as_array().unwrap() {
        assert_eq!(gg::strip(pair[0].as_str().unwrap()), pair[1].as_str().unwrap(), "{}", pair[0]);
    }
    assert_eq!(gg::starter("Phare"), g["starter"].as_str().unwrap());
}

#[test]
fn composing_a_draft_matches_0_8_2() {
    for case in golden()["compose"].as_array().unwrap() {
        let fields = &case["fields"];
        let notes: Vec<(String, String)> = case["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| (n["title"].as_str().unwrap().to_owned(), n["text"].as_str().unwrap().to_owned()))
            .collect();
        let out = gg::compose(case["title"].as_str().unwrap(), |k| fields[k].as_str().unwrap_or("").to_owned(), &notes);
        assert_eq!(out, case["out"].as_str().unwrap());
    }
}
