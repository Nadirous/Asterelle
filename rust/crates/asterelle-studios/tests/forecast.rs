//! Prévisions du projet : témoins produits par le code de la 0.8.2 (`AE`, `ME`, `DE`, `OE`, `kE`).

use asterelle_studios::forecast::{self, Book};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/forecast-0.8.2.json")).unwrap()
}

fn close(a: f64, b: &Value) -> bool {
    (a - b.as_f64().unwrap()).abs() < 1e-9
}

#[test]
fn book_reads_and_writes_like_082() {
    let f = fixture();
    let book = forecast::validate(&f["raw"]).unwrap();
    assert_eq!(book.to_json(), f["book"]);
    let text = f["text"].as_str().unwrap();
    let written = forecast::write(text, &book).unwrap();
    assert_eq!(written, f["written"].as_str().unwrap());
    let crlf = written.replace('\n', "\r\n");
    let without = Book { risks: Vec::new(), ..book.clone() };
    assert_eq!(forecast::write(&crlf, &without).unwrap(), f["rewritten"].as_str().unwrap());
    assert_eq!(forecast::read(&written).unwrap().to_json(), f["read"]);
    assert_eq!(forecast::read("# Rien\n").unwrap().to_json(), f["empty"]);
}

#[test]
fn scenarios_ratings_and_schedule_match_082() {
    let f = fixture();
    let book = forecast::validate(&f["raw"]).unwrap();
    let got: Vec<Value> = forecast::scenarios(&book)
        .iter()
        .map(|o| json!({"id": o.id, "label": o.label, "quantity": o.quantity, "days": o.days, "revenue": o.revenue, "expense": o.expense, "margin": o.margin}))
        .collect();
    for (g, w) in got.iter().zip(f["scenarios"].as_array().unwrap()) {
        assert_eq!(g["id"], w["id"]);
        assert_eq!(g["label"], w["label"]);
        for k in ["quantity", "days", "revenue", "expense", "margin"] {
            assert!(close(g[k].as_f64().unwrap(), &w[k]), "{k}: {g} / {w}");
        }
    }
    let ratings: Vec<(String, Option<f64>)> = forecast::ratings(&book).into_iter().map(|(o, r)| (o.id.clone(), r)).collect();
    for (g, w) in ratings.iter().zip(f["ratings"].as_array().unwrap()) {
        assert_eq!(g.0, w[0].as_str().unwrap());
        assert_eq!(g.1.is_some(), !w[1].is_null());
        if let Some(r) = g.1 {
            assert!(close(r, &w[1]));
        }
    }
    for (key, delay) in [("schedule", None), ("delayed", Some(("a", 3.5)))] {
        let (end, rows) = forecast::schedule(&book.tasks, delay).unwrap();
        let w = &f[key];
        assert!(close(end, &w["end"]));
        let wr = w["rows"].as_array().unwrap();
        assert_eq!(rows.len(), wr.len());
        for (g, w) in rows.iter().zip(wr) {
            assert_eq!(g.task.id, w["id"].as_str().unwrap());
            assert!(close(g.length, &w["length"]) && close(g.start, &w["start"]) && close(g.end, &w["end"]));
            assert_eq!(g.critical, w["critical"].as_bool().unwrap(), "{key} {}", g.task.id);
        }
    }
}

#[test]
fn errors_match_082() {
    let f = fixture();
    let raw = &f["raw"];
    let book = forecast::validate(raw).unwrap();
    let with = |base: &Value, patch: Value| {
        let mut v = base.clone();
        for (k, x) in patch.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    let a0 = &raw["assumptions"][0];
    let t1 = &raw["tasks"][1];
    let got: Vec<(&str, String)> = vec![
        ("assumption-date", forecast::assumption(&with(a0, json!({"date": "2026-02-30"}))).unwrap_err()),
        ("assumption-name", forecast::assumption(&with(a0, json!({"name": "  "}))).unwrap_err()),
        ("assumption-value", forecast::assumption(&with(a0, json!({"values": {"optimistic": -1, "base": 1, "cautious": 1}}))).unwrap_err()),
        ("risk-probability", forecast::risk(&with(&raw["risks"][0], json!({"probability": 6}))).unwrap_err()),
        ("task-order", forecast::milestone(&with(t1, json!({"best": 6}))).unwrap_err()),
        ("task-empty", forecast::milestone(&with(t1, json!({"worst": ""}))).unwrap_err()),
        ("criterion-weight", forecast::criterion(&json!({"id": "z", "name": "Z", "weight": 0})).unwrap_err()),
        ("option-score", forecast::choice(&json!({"id": "z", "name": "Z", "scores": {"k1": 11}}), &book.criteria).unwrap_err()),
        (
            "loop",
            forecast::validate(&with(
                raw,
                json!({"tasks": [{"id": "x", "name": "X", "best": 1, "usual": 1, "worst": 1, "deps": ["y"]}, {"id": "y", "name": "Y", "best": 1, "usual": 1, "worst": 1, "deps": ["x"]}]}),
            ))
            .unwrap_err(),
        ),
        ("missing-dep", forecast::validate(&with(raw, json!({"tasks": [{"id": "x", "name": "X", "best": 1, "usual": 1, "worst": 1, "deps": ["nope"]}]}))).unwrap_err()),
        ("duplicate", forecast::validate(&with(raw, json!({"risks": [raw["risks"][0], raw["risks"][0]]}))).unwrap_err()),
        ("version", forecast::validate(&with(raw, json!({"version": 2}))).unwrap_err()),
        ("unreadable", forecast::read("```asterelle-forecast\n{nope\n```\n").unwrap_err()),
    ];
    for ((name, msg), w) in got.iter().zip(f["errors"].as_array().unwrap()) {
        assert_eq!(*name, w[0].as_str().unwrap());
        assert_eq!(msg, w[1]["error"].as_str().unwrap(), "{name}");
    }
}
