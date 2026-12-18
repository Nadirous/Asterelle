//! « Progression du jeu » comparée à la 0.8.2 : témoin produit par le code du bundle
//! (`Yw`, `Xw`, `Jw`, `Zw`, `Qw`, `eT`, `tT`) sur le même carnet.

use asterelle_studios::carnet::fr_number;
use asterelle_studios::game_progression as gp;
use serde_json::{Value, json};

#[test]
fn reading_simulations_and_checks_match_the_082_code() {
    let g: Value = serde_json::from_str(include_str!("fixtures/game-progression-golden.json")).unwrap();
    let text = g["text"].as_str().unwrap();
    let book = gp::read(text).unwrap();
    assert_eq!(serde_json::to_string(&book).unwrap(), serde_json::to_string(&g["read"]).unwrap());
    assert_eq!(gp::write(text, &book), g["written"].as_str().unwrap());
    let curve: Vec<Value> = gp::curve(&book).iter().map(|s| json!({"id": s.item["id"], "increment": s.increment as i64, "repeat": s.repeat})).collect();
    assert_eq!(Value::Array(curve), g["curve"]);
    let resources: Vec<&Value> = book["resources"].as_array().unwrap().iter().collect();
    for (seed, expected) in g["sim"].as_object().unwrap() {
        let seed = if seed.is_empty() { "Jeu" } else { seed };
        let got: Vec<Value> = gp::simulate(&resources, 37, seed)
            .into_iter()
            .map(|(item, e, n)| json!([item["id"], serde_json::Number::from_f64(e), n as i64, fr_number(e)]))
            .collect();
        let expected: Vec<Value> = expected
            .as_array()
            .unwrap()
            .iter()
            .map(|x| json!([x[0], serde_json::Number::from_f64(x[1].as_f64().unwrap()), x[2], x[3]]))
            .collect();
        assert_eq!(got, expected, "graine {seed}");
    }
    let s = &g["sample"];
    let sample = ["level", "xp", "coins", "seconds", "objectives", "lives"].map(|k| s[k].as_f64().unwrap());
    let checks: Vec<bool> = book["challenges"].as_array().unwrap().iter().map(|c| gp::reached(c, &sample)).collect();
    assert_eq!(json!(checks), g["challenges"]);
    let modes: Vec<Value> = book["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let r = gp::run_mode(m, &sample, &book);
            json!({"coins": r.coins as i64, "lives": r.lives as i64, "within": r.within_time, "possible": r.possible.iter().map(|c| c["id"].clone()).collect::<Vec<_>>()})
        })
        .collect();
    assert_eq!(Value::Array(modes), g["modes"]);
    for pair in g["formats"].as_array().unwrap() {
        assert_eq!(fr_number(pair[0].as_f64().unwrap()), pair[1].as_str().unwrap());
    }
    let rows = [
        ("amount0", "resources", json!({"id": "x", "zone": "z", "title": "t", "probability": 5, "amount": 0})),
        ("pct", "resources", json!({"id": "x", "zone": "z", "title": "t", "probability": 101, "amount": 1})),
        ("metric", "challenges", json!({"id": "x", "title": "t", "metric": "mana", "operation": "min", "goal": 1})),
        ("decimal", "upgrades", json!({"id": "x", "title": "t", "cost": 1, "rate": 0.5})),
        ("nullgoal", "challenges", json!({"id": "x", "title": "t", "metric": "xp", "operation": "min", "goal": null})),
    ];
    for (name, key, raw) in rows {
        assert_eq!(gp::row(key, &raw).unwrap_err(), g["errors"][name].as_str().unwrap(), "{name}");
    }
}

#[test]
fn levels_refuse_a_repeated_threshold_and_sort_routes() {
    let fields = |pairs: &[(&str, &str)]| -> gp::Fields { pairs.iter().map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned()))).collect() };
    let b = gp::save(&gp::fresh(), "levels", &fields(&[("title", "Niveau 1"), ("threshold", "0"), ("reward", "Bottes")]), || "a".into()).unwrap();
    assert_eq!(
        gp::save(&b, "levels", &fields(&[("title", "Bis"), ("threshold", "0"), ("reward", "x")]), || "b".into()).unwrap_err(),
        "Ce palier d’expérience existe déjà."
    );
    let b = gp::save(&b, "levels", &fields(&[("id", "a"), ("title", "Départ"), ("threshold", "0"), ("reward", "Bottes")]), || "z".into()).unwrap();
    assert_eq!(b["levels"][0]["title"], "Départ");
    assert_eq!(gp::read(&gp::write("# Progression du jeu\n", &b)).unwrap(), b);
    let mut b = b;
    for (id, cost, rate) in [("u1", "1500", "3,5"), ("u1", "1500", "3.5"), ("u2", "100", "7")] {
        match gp::save(&b, "upgrades", &fields(&[("title", id), ("cost", cost), ("rate", rate)]), || id.into()) {
            Ok(n) => b = n,
            Err(e) => assert_eq!(e, "Renseigne « Ressources gagnées par minute » avec une valeur valide."),
        }
    }
    let order: Vec<&str> = gp::sorted(&b, "upgrades").iter().map(|u| u["title"].as_str().unwrap()).collect();
    assert_eq!(order, ["u2", "u1"]);
    assert_eq!(gp::describe("upgrades", gp::sorted(&b, "upgrades")[1])[0], "1\u{202f}500 ressources · 3,5 par minute · 428,57 min estimées");
}
