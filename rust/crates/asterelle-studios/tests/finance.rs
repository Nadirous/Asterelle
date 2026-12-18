//! Témoins de « Banque et administration » : mêmes sorties que la 0.8.2
//! (`tools/finance-golden.mjs`).

use asterelle_studios::budget::{self, Entry};
use asterelle_studios::finance::{self, Import};
use serde_json::{Map, Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/finance-0.8.2.json")).unwrap()
}

fn result<T: Into<Value>>(r: Result<T, String>) -> Value {
    match r {
        Ok(v) => v.into(),
        Err(e) => json!({ "error": e }),
    }
}

fn ids() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("id{n}")
    }
}

fn entries(g: &Value) -> Vec<Entry> {
    g["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| Entry {
            id: e["id"].as_str().unwrap().into(),
            title: e["title"].as_str().unwrap().into(),
            on: e["on"].as_str().unwrap().into(),
            kind: e["kind"].as_str().unwrap().into(),
            category: String::new(),
            amount: e["amount"].as_i64().unwrap(),
            state: e["state"].as_str().unwrap().into(),
            series: String::new(),
            due: String::new(),
        })
        .collect()
}

#[test]
fn amounts_dates_pieces_and_sheets_match_0_8_2() {
    let g = golden();
    for a in g["amounts"].as_array().unwrap() {
        let s = a[0].as_str().unwrap();
        assert_eq!(result(finance::amount(s, false)), a[1], "{s}");
        assert_eq!(result(finance::amount(s, true)), a[2], "{s} signé");
    }
    for d in g["dates"].as_array().unwrap() {
        assert_eq!(result(finance::date(d[0].as_str().unwrap())), d[1]);
    }
    assert_eq!(json!(finance::pieces("  Pièce d’identité \n\nRIB\n  \nAttestation  ")), g["pieces"]);
    // Les fiches reçoivent les identifiants dans le même ordre que la 0.8.2.
    let mut id = ids();
    for a in g["admins"].as_array().unwrap() {
        let fields = a[1].as_object().unwrap();
        assert_eq!(result(finance::card(a[0].as_str().unwrap(), fields, &id())), a[2], "{a}");
    }
    assert_eq!(result(finance::card("deadlines", g["admins"][0][1].as_object().unwrap(), "pas un id !")), g["badId"]);
    for s in &finance::SHEETS {
        let labels: Map<String, Value> = s.fields.iter().map(|(k, l)| ((*k).to_owned(), Value::from(*l))).collect();
        assert_eq!(Value::Object(labels), g["fields"][s.kind]["fields"]);
        assert_eq!(s.add, g["fields"][s.kind]["add"]);
        assert_eq!(finance::tab_title(s.kind), g["fields"][s.kind]["title"]);
    }
}

#[test]
fn the_finance_part_normalizes_like_0_8_2() {
    let g = golden();
    let data = finance::normalize(Some(&g["raw"]));
    assert_eq!(data, g["data"]);
    // Même ordre de clés, transaction comprise (`{...e, links, parts}`).
    assert_eq!(data.to_string(), g["data"].to_string());
    assert_eq!(finance::normalize(None), g["empty"]);
}

#[test]
fn bank_statements_import_like_0_8_2() {
    let g = golden();
    let data = finance::normalize(Some(&g["raw"]));
    let bank = data["bank"].as_array().unwrap();
    // 11 fiches tirées avant l’import dans le script : le compteur reprend à 12.
    let mut n = 11;
    let mut id = move || {
        n += 1;
        format!("id{n}")
    };
    let csv = g["csv"].as_str().unwrap();
    let cases: [(&str, Import, &[Value]); 9] = [
        (csv, Import { day: "1", title: "2", amount: "3", skip: true, delimiter: "auto" }, bank),
        ("2026-12-10,CB Marché,-45.50\n2026-12-11,Pain,-2", Import { day: "1", title: "2", amount: "3", skip: false, delimiter: "comma" }, bank),
        ("a\tb\tc\n2026-12-10\tX\t0", Import { day: "1", title: "2", amount: "3", skip: true, delimiter: "auto" }, &[]),
        ("a;b;c\n2026-13-10;X;3", Import { day: "1", title: "2", amount: "3", skip: true, delimiter: "semicolon" }, &[]),
        ("x", Import { day: "1", title: "1", amount: "3", skip: false, delimiter: "auto" }, &[]),
        ("", Import { day: "1", title: "2", amount: "3", skip: false, delimiter: "" }, &[]),
        ("a;b;c\n\"x\"y;1;2", Import { day: "1", title: "2", amount: "3", skip: true, delimiter: "" }, &[]),
        ("a;b;c\n\"x;1;2", Import { day: "1", title: "2", amount: "3", skip: true, delimiter: "" }, &[]),
        ("\u{feff}2026-12-10;X;3", Import { day: "1", title: "2", amount: "3", skip: false, delimiter: "tab" }, &[]),
    ];
    for (i, (text, opts, bank)) in cases.iter().enumerate() {
        let got = result(finance::import(text, opts, bank, &mut id).map(|(entries, duplicates)| json!({"entries": entries, "duplicates": duplicates})));
        assert_eq!(got, g["imports"][i], "import {i}");
        assert_eq!(got.to_string(), g["imports"][i].to_string(), "ordre des clés {i}");
    }
    let rows = finance::rows("a,\"b,c\"\r\n\"d\"\"e\",f\n\n,\n", ',').unwrap();
    let rows: Vec<Value> = rows.iter().map(|r| json!({"line": r.line, "cells": r.cells})).collect();
    assert_eq!(json!(rows), g["csvParse"][0]);
    for (i, s) in ["a;\"b,c\"\tx\n1,2", "a,b;c\n", "\"a\tb\",c"].iter().enumerate() {
        assert_eq!(finance::sniff(s).to_string(), g["csvParse"][i + 1]);
    }
}

#[test]
fn reserves_reconciliation_splits_and_currencies_match_0_8_2() {
    let g = golden();
    let data = finance::normalize(Some(&g["raw"]));
    let spreads = [
        g["raw"]["reserve"][0].clone(),
        json!({"amount": 1000, "saved": 0, "start": "2026-11", "end": "2027-02"}),
        json!({"amount": 10, "saved": 3, "start": "2026-01", "end": "2036-01"}),
        json!({"amount": 10, "saved": 3, "start": "2026-05", "end": "2026-01"}),
    ];
    for (i, s) in spreads.iter().enumerate() {
        let got = result(finance::spread(s).map(|m| m.into_iter().map(|(month, amount)| json!({"month": month, "amount": amount})).collect::<Vec<_>>()));
        assert_eq!(got, g["spreads"][i]);
    }
    let entries = entries(&g);
    let mut bank: Vec<Value> = data["bank"].as_array().unwrap().clone();
    bank.push(json!({"id": "b9", "title": "Autre", "day": "2026-12-01", "amount": -100, "links": ["e5"], "parts": []}));
    let cand = |tx: &Value| finance::candidates(&bank, tx, &entries).iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    assert_eq!(json!([cand(&bank[0]), cand(&bank[1])]), g["candidates"]);
    let picks: [(usize, &[&str]); 5] = [(0, &["e2", "e3"]), (0, &["e2"]), (0, &["e5", "e2"]), (0, &[]), (1, &["e1"])];
    for (i, (tx, chosen)) in picks.iter().enumerate() {
        let chosen: Vec<String> = chosen.iter().map(|s| (*s).to_owned()).collect();
        let got = result(finance::reconcile(&bank, &bank[*tx], &entries, &chosen));
        assert_eq!(got.to_string(), g["reconciles"][i].to_string(), "rapprochement {i}");
    }
    let splits: [(usize, &str); 6] = [
        (0, "Courses | | 40\nLoisirs | Club | 5,50"),
        (0, "Courses | | 40"),
        (0, "Courses | 40"),
        (0, "Courses | | 0\nLoisirs | | 45,50"),
        (0, ""),
        (1, "Ventes | Boutique | 2000"),
    ];
    for (i, (tx, text)) in splits.iter().enumerate() {
        assert_eq!(result(finance::split(&bank[*tx], text)).to_string(), g["splits"][i].to_string(), "répartition {i}");
    }
    let totals: Vec<Value> =
        finance::totals(data["fx"].as_array().unwrap()).into_iter().map(|(c, o, v)| json!({"currency": c, "original": o, "converted": v})).collect();
    assert_eq!(json!(totals), g["totals"]);
}

#[test]
fn the_budget_keeps_its_finance_part_and_key_order() {
    // Défaut trouvé : le budget Rust réécrivait le carnet sans la clé `finance`
    // de la 0.8.2, ce qui effaçait « Banque et administration ».
    let text = "# Budget\n\n```asterelle-budget\n{\"version\":1,\"currency\":\"EUR\",\"opening\":null,\"finance\":{\"reserve\":[]},\"envelopes\":[],\"entries\":[],\"recurring\":[],\"autre\":1}\n```\n";
    let book = budget::read(text).unwrap();
    assert_eq!(book.finance(), Some(&json!({"reserve": []})));
    let mut id = ids();
    let fields: budget::Fields = [("month", "2026-12"), ("category", "Courses"), ("amount", "30")].iter().map(|(k, v)| ((*k).into(), (*v).into())).collect();
    let next = budget::apply(&book, "envelope", &fields, "2026-12-02", &mut id).unwrap();
    let written = budget::write(text, &next).unwrap();
    assert!(written.contains("\"opening\":null,\"finance\":{\"reserve\":[]},\"envelopes\":[{"), "{written}");
    assert!(written.contains("\"recurring\":[],\"autre\":1}"), "{written}");
    // Une fiche enregistrée passe par la même porte.
    let data = finance::set(&finance::normalize(book.finance()), "reserve", None, Some(json!({"id": "r1"}))).unwrap();
    let mut with = next.clone();
    with.rest.insert("finance".into(), data);
    assert!(budget::write(text, &with).unwrap().contains("\"finance\":{\"reserve\":[{\"id\":\"r1\"}],\"fx\":[]"));
}

#[test]
fn finance_forms_keep_0_8_2_rules_and_messages() {
    let f = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect::<Vec<_>>();
    let ok = finance::reserve(&f(&[("title", "Assurance"), ("amount", "1200"), ("saved", "200"), ("start", "2026-12"), ("end", "2027-06")]), "r1").unwrap();
    assert_eq!(ok.to_string(), r#"{"id":"r1","title":"Assurance","amount":120000,"saved":20000,"start":"2026-12","end":"2027-06"}"#);
    assert_eq!(
        finance::reserve(&f(&[("title", "A"), ("amount", "10"), ("saved", "20"), ("start", "2026-12"), ("end", "2027-06")]), "r").unwrap_err(),
        "Vérifie le montant et la réserve déjà disponible."
    );
    assert_eq!(
        finance::reserve(&f(&[("title", "A"), ("amount", "10"), ("saved", "0"), ("start", "2027-12"), ("end", "2027-06")]), "r").unwrap_err(),
        "Répartis la réserve sur une période de 1 à 120 mois."
    );
    let fx = finance::foreign(&f(&[("title", "Hôtel"), ("amount", "-49,99"), ("currency", "USD"), ("rate", "1"), ("day", "03/11/2026")]), "f1").unwrap();
    assert_eq!(fx.to_string(), r#"{"id":"f1","title":"Hôtel","amount":-4999,"currency":"USD","rate":1,"day":"2026-11-03"}"#);
    assert_eq!(
        finance::foreign(&f(&[("title", "Hôtel"), ("amount", "4"), ("currency", "JPY"), ("rate", "1"), ("day", "2026-11-03")]), "f").unwrap_err(),
        "Vérifie la devise et son taux."
    );
    assert_eq!(
        finance::foreign(&f(&[("title", "Hôtel"), ("amount", "4"), ("currency", "USD"), ("rate", "0"), ("day", "2026-11-03")]), "f").unwrap_err(),
        "Vérifie la devise et son taux."
    );
    // Une fiche modifiée garde ses pièces prêtes encore attendues.
    let case = json!({"id": "c1", "title": "Banque", "day": "2027-01-02", "owner": "Léo", "pieces": "RIB\nKbis", "source": "x", "done": ["Kbis"]});
    let edited = finance::admin("cases", Some(&case), &f(&[("pieces", "Kbis\nStatuts")]), "c1").unwrap();
    assert_eq!(edited["done"], json!(["Kbis"]));
    let toggled = finance::toggle_piece(&edited, 1).unwrap();
    assert_eq!(toggled["done"], json!(["Kbis", "Statuts"]));
    assert_eq!(finance::toggle_piece(&toggled, 0).unwrap()["done"], json!(["Statuts"]));
    // 300 fiches au plus par rubrique, mais une fiche existante se modifie toujours.
    let full = json!({"profiles": (0..300).map(|i| json!({"id": format!("p{i}")})).collect::<Vec<_>>()});
    assert_eq!(finance::set(&full, "profiles", None, Some(json!({"id": "x"}))).unwrap_err(), "La rubrique contient déjà 300 fiches.");
    assert_eq!(finance::set(&full, "profiles", Some("p3"), None).unwrap()["profiles"].as_array().unwrap().len(), 299);
    let profile = json!({"title": "Atelier Nuit", "address": "1 rue des Étoiles", "email": "a@b.fr", "phone": "01", "registration": "SIRET 1"});
    assert_eq!(
        finance::profile_markdown(&profile),
        "# Atelier Nuit\n\nAdresse de facturation · 1 rue des Étoiles\n\nCourriel · a@b.fr\n\nTéléphone · 01\n\nIdentifiant d’activité · SIRET 1\n"
    );
    assert_eq!(finance::input(-4999), "-49.99");
}
