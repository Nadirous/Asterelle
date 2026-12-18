//! Témoins de l’inventaire de projet : mêmes sorties que 0.8.2 (`tools/inventory-golden.mjs`).

use asterelle_studios::inventory::{self, Book};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/inventory-0.8.2.json")).unwrap()
}

fn err<T>(r: Result<T, String>, f: impl Fn(T) -> Value) -> Value {
    r.map_or_else(|e| json!({ "error": e }), f)
}

#[test]
fn the_inventory_normalises_replays_and_writes_like_0_8_2() {
    let g = golden();
    let book = inventory::validate(&g["raw"]).unwrap();
    assert_eq!(book.to_json(), g["book"]);
    let levels = inventory::levels(&book).unwrap();
    assert_eq!(json!(levels), g["levels"]);
    assert_eq!(inventory::stock(&levels, "cire", Some("stand")), (18, 33));
    let written = inventory::write("# Stocks\n\nNotes.\n", &book).unwrap();
    assert_eq!(written, g["written"].as_str().unwrap());
    let crlf = inventory::write(&written.replace('\n', "\r\n"), &Book { moves: book.moves[..2].to_vec(), ..book.clone() }).unwrap();
    assert_eq!(crlf, g["crlf"].as_str().unwrap());
    let reads = json!([
        err(inventory::read("# Stocks\n"), |b| b.to_json()),
        err(inventory::read("```asterelle-inventory\n{\"version\":2}\n```\n"), |b| b.to_json()),
        err(inventory::read("```asterelle-inventory\n{"), |b| b.to_json()),
    ]);
    assert_eq!(reads, g["reads"]);
    assert_eq!(book.moves[1].label(&book), "Réserve → Stand du marché");
    assert_eq!(book.moves[2].label(&book), "Sortie · Stand du marché");
    assert_eq!(inventory::search(&book, " MÈCH").len(), 1);
}

#[test]
fn errors_and_numbers_match_0_8_2() {
    let g = golden();
    let raw = &g["raw"];
    let bad = |patch: Value| {
        let mut v = raw.clone();
        for (k, x) in patch.as_object().unwrap() {
            v[k] = x.clone();
        }
        err(inventory::validate(&v), |b| b.to_json())
    };
    let (item, mv) = (&raw["items"][0], &raw["moves"][0]);
    let with = |base: &Value, k: &str, x: Value| {
        let mut b = base.clone();
        b[k] = x;
        b
    };
    let got = json!([
        bad(json!({"version": 2})),
        bad(json!({"places": []})),
        bad(json!({"items": [with(item, "name", json!("  "))]})),
        bad(json!({"items": [with(item, "minimum", json!(-1))]})),
        bad(json!({"items": [with(item, "minimum", json!("2.5"))]})),
        bad(json!({"items": [with(item, "minimum", json!(""))]})),
        bad(json!({"items": [with(item, "minimum", json!(10000001))]})),
        bad(json!({"places": [{"id": "main", "name": ""}]})),
        bad(json!({"items": [item, item]})),
        bad(json!({"items": [with(item, "id", json!("   "))]})),
        bad(json!({"moves": [with(&with(mv, "from", json!("main")), "to", json!("main"))]})),
        bad(json!({"moves": [with(mv, "to", json!(""))]})),
        bad(json!({"moves": [with(mv, "date", json!("2026-02-30"))]})),
        bad(json!({"moves": [with(mv, "quantity", json!(0))]})),
        bad(json!({"moves": [with(mv, "reason", json!(""))]})),
        bad(json!({"moves": [with(mv, "item", json!("zz"))]})),
        bad(json!({"moves": [raw["moves"][1]]})),
        bad(json!({"moves": [with(mv, "to", json!("ailleurs"))]})),
    ]);
    assert_eq!(got, g["errors"]);
    let numbers: Vec<Value> = ["3", " 3 ", "3.0", "1e3", "0x10", " ", "abc", "-0", "+5", ".5e1", "Infinity"]
        .iter()
        .map(|q| err(inventory::item(&json!({"id": "x", "name": "x", "minimum": q})), |i| json!(i.minimum)))
        .collect();
    assert_eq!(Value::from(numbers), g["numbers"]);
}
