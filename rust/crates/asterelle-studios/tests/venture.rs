//! Témoins de « Développer mon activité » : mêmes sorties que la 0.8.2
//! (`tools/venture-golden.mjs`).

use asterelle_studios::venture::{self, Field, GROUPS, SHEETS, STAGES};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/venture-0.8.2.json")).unwrap()
}

fn result(r: Result<Value, String>) -> Value {
    r.unwrap_or_else(|e| json!({ "error": e }))
}

#[test]
fn the_schema_matches_0_8_2() {
    let g = golden();
    let schema = g["schema"].as_object().unwrap();
    assert_eq!(schema.keys().collect::<Vec<_>>(), SHEETS.iter().map(|s| s.kind).collect::<Vec<_>>().iter().collect::<Vec<_>>());
    for sheet in &SHEETS {
        let s = &schema[sheet.kind];
        assert_eq!((s["group"].as_str(), s["title"].as_str(), s["add"].as_str()), (Some(sheet.group), Some(sheet.title), Some(sheet.add)), "{}", sheet.kind);
        let fields = s["fields"].as_object().unwrap();
        assert_eq!(fields.keys().map(String::as_str).collect::<Vec<_>>(), sheet.fields.iter().map(|f| f.0).collect::<Vec<_>>(), "{}", sheet.kind);
        for (key, label, field) in sheet.fields {
            let f = &fields[*key];
            assert_eq!(f["label"].as_str(), Some(*label), "{}.{key}", sheet.kind);
            let ok = match field {
                Field::Text(n, req) => f["max"] == json!(n) && f["required"] == json!(req) && f.get("multiline").is_none(),
                Field::Long(req) => f["max"] == json!(2000) && f["required"] == json!(req) && f["multiline"] == json!(true),
                Field::Date => f["date"] == json!(true),
                Field::Number(min, max, step) => f["min"].as_f64() == Some(*min) && f["max"].as_f64() == Some(*max) && f["step"].as_f64() == Some(*step),
                Field::Options(o) => f["options"].as_object().unwrap().iter().map(|(k, v)| (k.as_str(), v.as_str().unwrap())).eq(o.iter().copied()),
                Field::Link(target, req) => f["link"] == json!(target) && f["required"] == json!(req),
            };
            assert!(ok, "{}.{key} : {f}", sheet.kind);
        }
    }
    assert_eq!(g["groups"], json!(GROUPS.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>()));
    assert_eq!(g["defaultStages"], json!(STAGES.iter().map(|(id, label)| json!({"id": id, "label": label})).collect::<Vec<_>>()));
}

#[test]
fn cards_are_checked_like_0_8_2() {
    let g = golden();
    let mut n = 0;
    for case in g["cards"].as_array().unwrap() {
        n += 1;
        let got = result(venture::card(case[0].as_str().unwrap(), case[1].as_object().unwrap(), &format!("id{n}")));
        assert_eq!(got.to_string(), case[2].to_string(), "{}", case[0]);
    }
    let first = &g["cards"][0][1];
    assert_eq!(result(venture::card("problems", first.as_object().unwrap(), "pas un id")), g["badId"]);
}

#[test]
fn the_part_reads_and_stages_change_like_0_8_2() {
    let g = golden();
    let data = venture::normalize(Some(&g["raw"]));
    assert_eq!(data.to_string(), g["data"].to_string());
    assert_eq!(venture::normalize(None).to_string(), g["empty"].to_string());
    // Les identifiants continuent après les vingt-cinq fiches.
    let mut n = 25;
    let mut make = || {
        n += 1;
        format!("id{n}")
    };
    let texts = ["Découverte\nNégociation\nSignature", "Premier appel\nNégociation", "", &(0..13).map(|i| format!("É{i}")).collect::<Vec<_>>().join("\n"), "Découverte\nDécouverte\n  Accord  "];
    for (text, want) in texts.iter().zip(g["stages"].as_array().unwrap()) {
        let got = result(venture::set_stages(&data, text, &mut make));
        assert_eq!(got.to_string(), want.to_string(), "{text}");
    }
}

#[test]
fn quotes_funnels_and_money_match_0_8_2() {
    let g = golden();
    let data = venture::normalize(Some(&g["raw"]));
    let quote = &data["quotes"][0];
    let t = venture::totals(quote);
    assert_eq!(json!({"net": t.net, "tax": t.tax, "total": t.total}), g["totals"]);
    assert_eq!(venture::quote_markdown(quote), g["report"].as_str().unwrap());
    let funnels: Vec<Value> = venture::funnels(data["funnels"].as_array().unwrap())
        .into_iter()
        .map(|(label, visits, requests, sales)| json!({"label": label, "visits": visits as i64, "requests": requests as i64, "sales": sales as i64}))
        .collect();
    assert_eq!(Value::Array(funnels), g["funnels"]);
    let rates = [venture::rate(15., 20.), venture::rate(1., 3.), venture::rate(2., 3.), venture::rate(5., 0.)];
    assert_eq!(json!(rates.iter().map(|r| asterelle_studios::drawing::num(*r)).collect::<Vec<_>>()), g["rates"]);
    let money = [venture::money(1234.5, "EUR"), venture::money(0.1, "USD"), venture::money(-12., "CHF"), venture::money(1e6, "GBP"), venture::money(3.005, "CAD")];
    assert_eq!(json!(money), g["money"]);
}

#[test]
fn rows_lines_ticks_and_signups() {
    let g = golden();
    let data = venture::normalize(Some(&g["raw"]));
    // Ajout, remplacement, retrait, limite de 300.
    let card = venture::edit("contacts", None, &[("title".into(), "Mairie".into()), ("origin".into(), "Salon".into()), ("context".into(), "Achats".into())], "c1").unwrap();
    let with = venture::set(&data, "contacts", None, Some(card.clone())).unwrap();
    assert_eq!(with["contacts"][0]["title"], "Mairie");
    let edited = venture::edit("contacts", Some(&card), &[("title".into(), "Mairie de Melun".into())], "c1").unwrap();
    assert_eq!(edited["origin"], "Salon");
    let with = venture::set(&with, "contacts", Some("c1"), Some(edited)).unwrap();
    assert_eq!(with["contacts"][0]["title"], "Mairie de Melun");
    assert_eq!(venture::set(&with, "contacts", Some("c1"), None).unwrap()["contacts"], json!([]));
    let full = json!({"contacts": vec![card.clone(); 300]});
    assert_eq!(venture::set(&full, "contacts", None, Some(card)).unwrap_err(), "Cette rubrique contient déjà 300 fiches.");
    // Devis : une ligne de plus, puis un prix faux.
    let quote = &data["quotes"][0];
    let more = venture::add_line(quote, "Support", "3", "12,5".replace(',', ".").as_str(), "l3").unwrap();
    assert_eq!(more["lines"][2], json!({"id": "l3", "label": "Support", "quantity": 3, "unit": 12.5}));
    assert_eq!(venture::add_line(quote, "Support", "0", "1", "l3").unwrap_err(), "Vérifie le libellé et le prix.");
    assert_eq!(venture::totals(&more).net, 383.02);
    // Accueil : cocher et décocher.
    let onboarding = &g["cards"][18][2];
    let ticked = venture::tick(onboarding, 0).unwrap();
    assert_eq!(ticked["done"], json!(["Accès", "Contrat"]));
    assert_eq!(venture::tick(&ticked, 1).unwrap()["done"], json!(["Contrat"]));
    // Maquette : adresse en minuscules, doublon refusé, une vue de plus.
    let page = &g["cards"][6][2];
    let signed = venture::signup(page, " Lea@Mail.fr ", "2026-12-20").unwrap();
    assert_eq!(signed["signups"][1], json!({"contact": "lea@mail.fr", "day": "2026-12-20"}));
    assert_eq!(venture::signup(&signed, "lea@mail.fr", "2026-12-20").unwrap_err(), "Cette adresse a déjà laissé une demande.");
    assert_eq!(venture::viewed(page)["views"], 13);
    // Tri par date puis titre, recherche.
    let deals = venture::visible(&data, "deals", "boul");
    assert_eq!(deals.len(), 2);
    assert!(venture::visible(&data, "deals", "rien").is_empty());
}
