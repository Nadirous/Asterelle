//! Témoins de la 0.8.2 pour la Sortie du jeu (`PC`, `FC`, `IC`, `LC`, `RC`, `zC`, `BC`, `VC`,
//! `HC`, `qC`).

use asterelle_studios::game_release as gr;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/game-release-golden.json")).expect("témoin")
}

fn same(out: Result<Value, String>, expected: &Value, input: &Value) {
    match (out, expected.get("ok"), expected.get("err")) {
        (Ok(v), Some(ok), _) => assert_eq!(&v, ok, "{input}"),
        (Err(e), _, Some(err)) => assert_eq!(e, err.as_str().unwrap(), "{input}"),
        (got, _, _) => panic!("{input} : {got:?} au lieu de {expected}"),
    }
}

#[test]
fn rows_are_cleaned_like_0_8_2() {
    let g = golden();
    for (key, clean) in [("kit", gr::kit as fn(&Value) -> Result<Value, String>), ("platform", gr::platform), ("update", gr::update), ("access", gr::access)] {
        for pair in g[key].as_array().unwrap() {
            same(clean(&pair[0]), &pair[1], &pair[0]);
        }
    }
    assert_eq!(gr::fresh(), g["fresh"]);
}

#[test]
fn notes_are_read_and_written_like_0_8_2() {
    let g = golden();
    for pair in g["read"].as_array().unwrap() {
        same(gr::read(pair[0].as_str().unwrap()).map_err(str::to_owned), &pair[1], &pair[0]);
    }
    for (i, pair) in g["write"].as_array().unwrap().iter().enumerate() {
        let book = if i == 0 { g["read"][1][1]["ok"].clone() } else { gr::fresh() };
        assert_eq!(gr::write(pair[0].as_str().unwrap(), &book), pair[1].as_str().unwrap());
    }
}

#[test]
fn sheets_and_announcements_match_0_8_2() {
    let g = golden();
    for row in g["availability"].as_array().unwrap() {
        assert_eq!(gr::availability(&row[0], row[1].as_array().unwrap()), row[2].as_str().unwrap());
    }
    for row in g["announcement"].as_array().unwrap() {
        let project = if row[2].as_str().unwrap().starts_with("**P ·") { "P" } else { "Projet" };
        assert_eq!(gr::announcement(project, &row[0], &row[1]), row[2].as_str().unwrap());
    }
    for row in g["contrast"].as_array().unwrap() {
        let got = gr::contrast(row[0].as_str().unwrap());
        match row[1].as_f64() {
            None => assert!(got.is_none()),
            Some(x) => assert!((got.unwrap() - x).abs() < 1e-9, "{row}"),
        }
    }
}
