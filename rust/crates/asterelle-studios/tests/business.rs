//! Cahier de tests comparé au vrai code de la 0.8.2 (fixtures/business-0.8.2.cjs).

use std::collections::HashMap;

use asterelle_studios::business::{self, Operation};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/business-0.8.2.json")).unwrap()
}

fn op(name: &str) -> Option<Operation> {
    Some(match name {
        "hypothesis" => Operation::Hypothesis,
        "proof" => Operation::Proof,
        "trial" => Operation::Trial,
        "measure" => Operation::Measure,
        "decision" => Operation::Decision,
        _ => return None,
    })
}

fn form(v: &Value) -> HashMap<&str, String> {
    v.as_object().unwrap().iter().map(|(k, v)| (k.as_str(), v.as_str().unwrap().to_owned())).collect()
}

fn steps() -> Vec<(&'static str, Value)> {
    vec![
        ("hypothesis", json!({ "title": " Les étudiants paieraient 5 € par réparation ", "missing": "Savoir combien reviennent", "state": "testing" })),
        ("hypothesis", json!({ "title": "Un stand au campus suffit", "missing": "Voir le passage", "state": "todo" })),
        (
            "proof",
            json!({ "hypothesis": "id1", "kind": "said", "detail": "12 étudiants intéressés", "source": "Sondage du hall", "on": "2026-11-03", "note": "" }),
        ),
        (
            "proof",
            json!({ "hypothesis": "id1", "kind": "committed", "detail": "3 préinscriptions", "source": "Formulaire", "on": "2026-11-10", "note": "Projets/Business/Atelier vélo/Formulaire.md" }),
        ),
        (
            "trial",
            json!({ "hypothesis": "id1", "title": "Stand du jeudi", "metric": "Réparations payées", "unit": "vélos", "direction": "higher", "stop": "2", "go": "8,5" }),
        ),
        ("measure", json!({ "id": "id5", "on": "2026-11-12", "value": "4", "comment": "Pluie" })),
        ("measure", json!({ "id": "id5", "on": "2026-11-19", "value": "9", "comment": "" })),
        (
            "trial",
            json!({ "hypothesis": "id2", "title": "Coût du stand", "metric": "Euros dépensés", "unit": "", "direction": "lower", "stop": "50", "go": "20" }),
        ),
        (
            "decision",
            json!({ "hypothesis": "id1", "title": "Garder le jeudi", "reason": "Le seuil est atteint", "next": "Tester le mardi", "on": "2026-11-20" }),
        ),
        ("decision", json!({ "hypothesis": "", "title": "Ouvrir un compte", "reason": "Encaisser plus simplement", "next": "", "on": "2026-11-20" })),
        ("hypothesis", json!({ "id": "id1", "title": "Les étudiants paieraient 5 €", "missing": "Savoir combien reviennent", "state": "supported" })),
    ]
}

fn built() -> Value {
    let mut n = 0;
    let mut book = business::parse("# Cahier de tests\n").unwrap();
    for (name, f) in steps() {
        book = business::apply(&book, op(name).unwrap(), &form(&f), || {
            n += 1;
            format!("id{n}")
        })
        .unwrap();
    }
    book
}

#[test]
fn every_step_matches_the_0_8_2() {
    let g = golden();
    assert_eq!(business::book_path("Projets/Business/Atelier vélo"), g["path"]);
    assert_eq!(business::parse("# Cahier de tests\n").unwrap(), g["empty"]);
    assert_eq!(business::parse("# C\n\n```asterelle-business\n{\"version\":1"), None);
    let mut n = 0;
    let mut book = business::parse("# Cahier de tests\n").unwrap();
    for ((name, f), expected) in steps().into_iter().zip(g["steps"].as_array().unwrap()) {
        book = business::apply(&book, op(name).unwrap(), &form(&f), || {
            n += 1;
            format!("id{n}")
        })
        .unwrap();
        assert_eq!(book, expected["ok"], "{name}");
    }
}

#[test]
fn refusals_signals_and_numbers_match_the_0_8_2() {
    let g = golden();
    let book = built();
    let errors = [
        ("trial", json!({ "hypothesis": "id1", "title": "Mal réglé", "metric": "x", "unit": "", "direction": "higher", "stop": "5", "go": "5" })),
        ("trial", json!({ "id": "id5", "title": "Changer", "metric": "x", "unit": "", "direction": "higher", "stop": "1", "go": "5" })),
        ("measure", json!({ "id": "id5", "on": "2026-11-20", "value": "beaucoup", "comment": "" })),
        ("measure", json!({ "id": "nope", "on": "2026-11-20", "value": "1", "comment": "" })),
        ("proof", json!({ "hypothesis": "id1", "kind": "said", "detail": "x", "source": "y", "on": "2026-02-30", "note": "" })),
        ("hypothesis", json!({ "id": "nope", "title": "x", "missing": "y", "state": "todo" })),
    ];
    for ((name, f), expected) in errors.into_iter().zip(g["errors"].as_array().unwrap()) {
        let got = business::apply(&book, op(name).unwrap(), &form(&f), || "z".into());
        assert_eq!(json!({ "err": got.unwrap_err() }), *expected, "{name}");
    }
    assert!(op("other").is_none(), "« Cette action n’existe plus » : aucune opération inconnue n’est représentable");
    let higher = json!({ "direction": "higher", "stop": 2, "go": 8.5 });
    let lower = json!({ "direction": "lower", "stop": 50, "go": 20 });
    let mut signals = vec![business::signal(&higher, None)];
    for v in [1., 2., 5., 8.5] {
        signals.push(business::signal(&higher, Some(&json!({ "value": v }))));
    }
    for v in [60, 30, 10] {
        signals.push(business::signal(&lower, Some(&json!({ "value": v }))));
    }
    assert_eq!(json!(signals), g["signals"]);
    let numbers: Vec<String> = [0., 8.5, -3.25, 1_234_567.5, 0.1 + 0.2, 1e9].iter().map(|v| business::amount(*v, "vélos")).collect();
    assert_eq!(json!(numbers), g["numbers"]);
}

#[test]
fn writing_and_the_report_match_the_0_8_2() {
    let g = golden();
    let book = built();
    let written = business::write_into("# Cahier de tests\r\n", &book).unwrap();
    assert_eq!(written, g["written"].as_str().unwrap());
    let mut cleared = book.clone();
    cleared["decisions"] = json!([]);
    assert_eq!(business::write_into(&written, &cleared).unwrap(), g["replaced"].as_str().unwrap());
    assert_eq!(business::parse(&written).unwrap().to_string(), g["parsedBack"].as_str().unwrap());
    assert_eq!(business::write_into("```asterelle-business\n{", &book), Err(business::UNFINISHED));
    assert_eq!(business::report("Atelier vélo", &book, "2026-11-21", "Peu de *données*", ""), g["report"].as_str().unwrap());
    for bad in g["invalid"].as_array().unwrap() {
        assert!(bad.is_null());
    }
    assert_eq!(
        business::parse(
            "```asterelle-business\n{\"version\":1,\"hypotheses\":[{\"id\":\"a b\",\"title\":\"x\",\"missing\":\"y\",\"state\":\"todo\"}],\"proofs\":[],\"trials\":[],\"decisions\":[]}\n```"
        ),
        None
    );
}
