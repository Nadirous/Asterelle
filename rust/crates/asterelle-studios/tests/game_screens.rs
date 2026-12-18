//! « Interfaces du jeu » comparé à la 0.8.2 : témoin produit par le code du bundle
//! (`IS`, `LS`, `RS`, `zS`, `BS`, `VS`, `HS`, `US` et l’enregistrement de l’écran).

use asterelle_studios::carnet::Fields;
use asterelle_studios::game_screens as gsc;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) {
    assert_eq!(serde_json::to_string(a).unwrap(), serde_json::to_string(b).unwrap());
}

fn issues(list: Vec<(String, String, &'static str)>) -> Value {
    json!(list.into_iter().map(|(id, title, kind)| json!({"id": id, "title": title, "kind": kind})).collect::<Vec<_>>())
}

fn fields(pairs: &[(&str, &str)]) -> Fields {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), json!(v))).collect()
}

#[test]
fn reading_boxes_and_checks_match_the_082_code() {
    let g: Value = serde_json::from_str(include_str!("fixtures/game-screens-golden.json")).unwrap();
    let text = g["text"].as_str().unwrap();
    let book = gsc::read(text).unwrap();
    same(&book, &g["read"]);
    assert_eq!(gsc::write(text, &book), g["written"].as_str().unwrap());
    same(&gsc::fresh(), &g["fresh"]);
    assert_eq!(gsc::write("# Interfaces\n", &gsc::fresh()), g["freshWritten"].as_str().unwrap());
    assert_eq!(gsc::read("# Interfaces\n").unwrap(), gsc::fresh());
    let title = &book["screens"][0];
    let controls = title["controls"].as_array().unwrap();
    for (d, want) in gsc::DEVICES.iter().zip(g["boxes"].as_array().unwrap()) {
        let boxes: Vec<[f64; 4]> = controls
            .iter()
            .map(|c| {
                let r = gsc::rect(c, d);
                [r.left, r.top, r.width, r.height]
            })
            .collect();
        let want: Vec<[f64; 4]> = want.as_array().unwrap().iter().map(|b| ["left", "top", "width", "height"].map(|k| b[k].as_f64().unwrap())).collect();
        assert_eq!(boxes, want, "{}", d.key);
    }
    let pseudo: Vec<String> = ["Jouer", "Menu principal", "Écran NAÏF"].iter().map(|l| gsc::pseudo(l)).collect();
    assert_eq!(json!(pseudo), g["pseudo"]);
    for (lang, want) in ["fr", "pseudo", "en", "es", "de"].iter().zip(g["shown"].as_array().unwrap()) {
        assert_eq!(json!(controls.iter().map(|c| gsc::shown(c, lang)).collect::<Vec<_>>()), *want, "{lang}");
    }
    let mut n = 0;
    for d in &gsc::DEVICES {
        for lang in ["fr", "pseudo", "de"] {
            let want = &g["issues"][n];
            assert_eq!((want[0].as_str(), want[1].as_str()), (Some(d.key), Some(lang)));
            assert_eq!(issues(gsc::issues(title, d, lang, gsc::estimate)), want[2], "{} {lang}", d.key);
            n += 1;
        }
    }
    let fresh = gsc::fresh();
    for (d, want) in gsc::DEVICES.iter().zip(g["freshIssues"].as_array().unwrap()) {
        let got: Vec<Value> = fresh["screens"].as_array().unwrap().iter().map(|s| issues(gsc::issues(s, d, "fr", gsc::estimate))).collect();
        assert_eq!(json!(got), *want, "{}", d.key);
    }
    let bad = |b: Value| gsc::read(&format!("```asterelle-game-screens\n{b}\n```")).map(|v| v.to_string()).unwrap_or_else(|e| e.to_owned());
    let raw: Value = serde_json::from_str(&text[text.find('{').unwrap()..text.rfind('}').unwrap() + 1]).unwrap();
    let with = |k: &str, v: Value| {
        let mut b = raw.clone();
        b[k] = v;
        b
    };
    assert_eq!(bad(with("screens", json!([]))), g["errors"]["no_screens"].as_str().unwrap());
    assert_eq!(
        bad(with("screens", json!([{"id": "options", "title": "O", "controls": [{"id": "b", "label": "x", "target": "nope"}]}]))),
        g["errors"]["bad_target"].as_str().unwrap()
    );
    assert_eq!(
        bad(with("screens", json!([raw["screens"][0], {"id": "options", "title": "O", "controls": [{"id": "play", "label": "x"}]}]))),
        g["errors"]["dup_control"].as_str().unwrap()
    );
    assert_eq!(bad(json!({"version": 1, "screens": raw["screens"]})), g["errors"]["no_translations"].as_str().unwrap());
    assert_eq!(
        bad(with("screens", json!([{"id": "s", "title": "t", "controls": [{"id": "c", "label": "  "}]}]))),
        g["errors"]["empty_label"].as_str().unwrap()
    );
}

#[test]
fn saving_screens_controls_and_translations_matches_the_082_code() {
    let g: Value = serde_json::from_str(include_str!("fixtures/game-screens-golden.json")).unwrap();
    let book = gsc::read(g["text"].as_str().unwrap()).unwrap();
    let s = &g["saves"];
    same(&gsc::save_screen(&book, Some("options"), " Réglages ", || unreachable!()).unwrap().0, &s["rename"]);
    assert_eq!(gsc::save_screen(&book, None, "ÉCRAN TITRE", || "n1".into()).unwrap_err(), s["taken"].as_str().unwrap());
    let (added, id) = gsc::save_screen(&book, None, "Boutique", || "n1".into()).unwrap();
    same(&added, &s["added"]);
    assert_eq!(id, "n1");
    let edit = fields(&[
        ("id", "hero"),
        ("label", "Titre"),
        ("kind", "text"),
        ("anchor", "tl"),
        ("x", "-5"),
        ("y", "8"),
        ("width", "300"),
        ("height", "64"),
        ("size", "30"),
        ("target", ""),
    ]);
    same(&gsc::save_control(&book, "title", &edit, || unreachable!()).unwrap(), &s["control"]);
    let new = fields(&[
        ("id", ""),
        ("label", "Son"),
        ("kind", "button"),
        ("anchor", "br"),
        ("x", "0"),
        ("y", "0"),
        ("width", "120"),
        ("height", "44"),
        ("size", "18"),
        ("target", "title"),
    ]);
    same(&gsc::save_control(&book, "options", &new, || "c9".into()).unwrap(), &s["newControl"]);
    let cells = fields(&[("hero/en", " The fireflies "), ("play/pt", "Jogar"), ("back/es", "")]);
    same(&gsc::save_matrix(&book, &["pt", "en"], &cells), &s["matrix"]);
}
