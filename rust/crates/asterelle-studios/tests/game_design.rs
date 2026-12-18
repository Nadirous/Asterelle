//! « Conception du jeu » comparée à la 0.8.2 : témoin produit par le code du bundle
//! (`fC`, `pC`, `uC`, `mC`) sur le même carnet.

use asterelle_studios::game_design as gd;
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/game-design-golden.json")).expect("témoin")
}

#[test]
fn reading_writing_and_ranking_match_the_082_code() {
    let g = golden();
    let text = g["text"].as_str().unwrap();
    let book = gd::read(text).expect("carnet");
    assert_eq!(book, g["read"]);
    assert_eq!(serde_json::to_string(&book).unwrap(), serde_json::to_string(&g["read"]).unwrap(), "ordre des clés");
    assert_eq!(gd::write(text, &book), g["written"].as_str().unwrap());
    assert_eq!(gd::write("# Conception du jeu\n", &gd::fresh()), g["appended"].as_str().unwrap());
    let ranking: Vec<Value> = gd::ranking(&book)
        .into_iter()
        .map(|r| json!({"id": r.concept["id"], "over": r.over, "skills": r.skills, "equipment": r.equipment, "blockers": r.blockers}))
        .collect();
    assert_eq!(Value::Array(ranking), g["ranking"]);
    for name in ["dup", "missing", "http", "nullc"] {
        let raw = g["errors"][name].as_str().unwrap();
        let text = match name {
            "dup" => r#"```asterelle-game-design
{"version":1,"concepts":[{"id":"a","title":"t","promise":"p","audience":"a","mechanic":"m","limits":"l"},{"id":"a","title":"t","promise":"p","audience":"a","mechanic":"m","limits":"l"}],"loop":[],"motivations":[],"references":[],"hypotheses":[],"quotas":[],"decisions":[],"promises":[],"tutorial":[]}
```"#,
            "missing" => "```asterelle-game-design\n{\"version\":1,\"concepts\":[]}\n```",
            "http" => r#"```asterelle-game-design
{"version":1,"concepts":[],"loop":[],"motivations":[],"references":[{"id":"r","title":"t","author":"a","link":"http://x.fr","angle":"z"}],"hypotheses":[],"quotas":[],"decisions":[],"promises":[],"tutorial":[]}
```"#,
            _ => r#"```asterelle-game-design
{"version":1,"constraints":null,"concepts":[],"loop":[],"motivations":[],"references":[],"hypotheses":[],"quotas":[],"decisions":[],"promises":[],"tutorial":[]}
```"#,
        };
        assert_eq!(gd::read(text).unwrap_err(), raw, "{name}");
    }
    let row = |key: &str, v: Value| gd::row(key, &v).unwrap_err();
    assert_eq!(row("loop", json!({"id": "x", "concept": "a", "title": "", "gain": "g"})), g["errors"]["required"].as_str().unwrap());
    assert_eq!(
        row("hypotheses", json!({"id": "x", "concept": "a", "title": "t", "expected": "e", "protocol": "p", "status": "no", "observed": ""})),
        g["errors"]["conclude"].as_str().unwrap()
    );
    assert_eq!(row("motivations", json!({"id": "m2", "concept": "a", "motivation": "zzz", "system": "x", "payoff": "y"})), g["errors"]["motivation"].as_str().unwrap());
    assert_eq!(
        row("references", json!({"id": "x", "concept": "a", "title": "t", "author": "a", "link": "https://x.fr:8443/", "angle": "z"})),
        g["errors"]["port"].as_str().unwrap()
    );
}

fn fields(pairs: &[(&str, &str)]) -> gd::Fields {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned()))).collect()
}

#[test]
fn concepts_scope_the_other_sheets_and_sequences_move() {
    let book = gd::fresh();
    assert_eq!(gd::save(&book, "loop", &fields(&[("title", "Sauter"), ("gain", "Hauteur")]), || "x".into()).unwrap_err(), "Choisis le concept à travailler.");
    let concept = fields(&[("title", "Obby"), ("promise", "Grimper"), ("audience", "Tous"), ("mechanic", "Saut"), ("limits", "Petit")]);
    let book = gd::save(&book, "concepts", &concept, || "c1".into()).unwrap();
    assert_eq!(book["active"], "c1", "le premier concept devient actif");
    let book = gd::save(&book, "concepts", &fields(&[("title", "Île"), ("promise", "p"), ("audience", "a"), ("mechanic", "m"), ("limits", "l")]), || "c2".into()).unwrap();
    assert_eq!(book["active"], "c1");
    let mut b = book.clone();
    for (id, title) in [("l1", "Sauter"), ("l2", "Ramasser"), ("l3", "Ouvrir")] {
        b = gd::save(&b, "loop", &fields(&[("title", title), ("gain", "g")]), || id.into()).unwrap();
    }
    let b = gd::choose(&b, "c2").unwrap();
    assert!(gd::scoped(&b, "loop").is_empty(), "les fiches suivent le concept actif");
    let b = gd::save(&b, "loop", &fields(&[("title", "Nager"), ("gain", "g")]), || "l4".into()).unwrap();
    let b = gd::choose(&b, "c1").unwrap();
    let titles = |b: &Value| gd::scoped(b, "loop").iter().map(|r| r["title"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    assert_eq!(titles(&b), ["Sauter", "Ramasser", "Ouvrir"]);
    let b = gd::shift(&b, "loop", "l3", true).unwrap();
    assert_eq!(titles(&b), ["Sauter", "Ouvrir", "Ramasser"]);
    assert!(gd::shift(&b, "loop", "l1", true).is_none(), "la première ne monte pas");
    assert!(gd::shift(&b, "concepts", "c1", true).is_none(), "seules boucle et tutoriel s’ordonnent");
    // Modifier garde l’identifiant et le concept.
    let b = gd::save(&b, "loop", &fields(&[("id", "l1"), ("title", "Bondir"), ("gain", "g")]), || "neuf".into()).unwrap();
    assert_eq!(gd::scoped(&b, "loop")[0]["title"], "Bondir");
    assert_eq!(gd::scoped(&b, "loop")[0]["id"], "l1");
    // Relecture du texte écrit.
    let text = gd::write("# Conception du jeu\n", &b);
    assert_eq!(gd::read(&text).unwrap(), b);
    // Limite de version et décisions récentes d’abord.
    let b = gd::save(&b, "quotas", &fields(&[("title", "Niveaux"), ("maximum", "5"), ("planned", "8")]), || "q".into()).unwrap();
    assert_eq!(gd::overflow(gd::scoped(&b, "quotas")[0]), Some(3));
    let mut b = b;
    for (id, date) in [("d1", "2026-01-02"), ("d2", "2026-03-01")] {
        b = gd::save(&b, "decisions", &fields(&[("title", id), ("date", date), ("reason", "r")]), || id.into()).unwrap();
    }
    assert_eq!(gd::scoped(&b, "decisions")[0]["id"], "d2");
    let ranked = gd::ranking(&gd::save_constraints(&b, &fields(&[("days", "10"), ("skills", "lua")])));
    assert_eq!(gd::rank_line(&ranked[0]), "Durée à estimer · Aucun écart renseigné");
}
