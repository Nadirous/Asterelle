//! Portefeuille de projets comparé au vrai code de la 0.8.2 (fixtures/portfolio-0.8.2.cjs).

use asterelle_studios::portfolio::{self, Book, Item, normalize};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/portfolio-0.8.2.json")).unwrap()
}

fn item_json(i: &Item) -> Value {
    json!({ "path": i.path, "goal": i.goal, "start": i.start, "end": i.end, "effort": asterelle_studios::drawing::num(i.effort), "state": i.state })
}

fn outcome<T>(r: Result<T, &str>, ok: impl Fn(T) -> Value) -> Value {
    match r {
        Ok(v) => json!({ "ok": ok(v) }),
        Err(e) => json!({ "err": e }),
    }
}

#[test]
fn the_portfolio_reads_and_writes_like_0_8_2() {
    let g = golden();
    assert_eq!(portfolio::book_path("Projets/Organisation/Année"), g["path"]);
    assert_eq!(Book::parse("# Portefeuille de projets\n").unwrap().to_json(), g["empty"]);
    assert_eq!(json!({ "err": Book::parse("# P\n\n```asterelle-portfolio\n{abîmé\n```\n").unwrap_err() }), g["broken"]);

    // La normalisation rejoue celle de la 0.8.2 sur le même portefeuille désordonné.
    let messy = json!({
      "items": [
        { "path": "Projets/Jeux/Lucioles/Lucioles.md", "goal": "  Finir le prototype  ", "start": "2026-03-02", "end": "2026-04-30", "effort": "7.25", "state": "active", "extra": 1 },
        { "path": "Notes/hors projet.md", "goal": "x", "start": "2026-03-02", "end": "2026-03-03", "effort": 3 },
        { "path": "Projets/Révisions/Bac/Bac.md", "goal": "Réussir le bac", "start": "2026-02-30", "end": "demain", "effort": 500, "state": "bizarre" },
        { "path": "Projets/Dessin/Croquis/Croquis.md", "goal": "x".repeat(200), "start": "2026-03-09", "end": "2026-03-20", "effort": -4, "state": "done" },
      ],
      "edges": [
        { "before": "Projets/Jeux/Lucioles/Lucioles.md", "after": "Projets/Révisions/Bac/Bac.md", "reason": " Réviser après la démo " },
        { "before": "Projets/Jeux/Lucioles/Lucioles.md", "after": "Projets/Jeux/Lucioles/Lucioles.md" },
        { "before": "Projets/a.md", "after": 3 },
      ],
      "roles": [
        { "id": "r1", "name": " Club vidéo ", "roles": [{ "role": "Cadrage", "person": "Lina", "detail": " Caméra A " }, { "role": "", "person": "Personne" }, { "role": "Son", "person": "Hugo" }] },
        { "id": 7, "name": "Sans identifiant" },
        { "id": "r3", "name": "   " },
      ],
      "capacity": 0,
    });
    let book = normalize(&messy);
    assert_eq!(book.to_json(), g["normalized"]);
    assert_eq!(normalize(&json!({ "capacity": null })).capacity, g["defaultCapacity"].as_f64().unwrap());
    assert_eq!(normalize(&json!({ "capacity": "12,5" })).capacity, g["stringCapacity"].as_f64().unwrap());

    let written = book.write_into("# Portefeuille de projets\n\n\n");
    assert_eq!(written, g["written"]);
    let mut changed = book.clone();
    changed.capacity = 20.;
    let rewritten = changed.write_into(&format!("{written}\nSuite de la note\n"));
    assert_eq!(rewritten, g["rewritten"]);
    assert_eq!(Book::parse(&rewritten).unwrap().to_json(), g["reread"]);
}

#[test]
fn the_portfolio_forms_refuse_like_0_8_2() {
    let g = golden();
    let items = [
        (" Projets/Jeux/Lucioles/Lucioles.md ", "Démo", "2026-03-02", "2026-03-30", "2.55", "planned"),
        ("Projets/Jeux/Lucioles/Lucioles.md", "Démo", "2026-03-30", "2026-03-02", "2", "planned"),
        ("Projets/Jeux/Lucioles/Lucioles.md", "Démo", "2026-03-02", "2026-03-30", "0", "planned"),
        ("Projets/Jeux/Lucioles/Lucioles.md", " ", "2026-03-02", "2026-03-30", "3", "planned"),
        ("Projets/Jeux/Lucioles/Lucioles.md", "Démo", "2026-03-02", "2026-03-30", "999", "done"),
    ];
    let got: Vec<Value> = items.iter().map(|(p, goal, s, e, h, st)| outcome(portfolio::item(p, goal, s, e, h, st), |i| item_json(&i))).collect();
    assert_eq!(Value::Array(got), g["items"]);

    let (a, b, c) = ("Projets/A/A.md", "Projets/B/B.md", "Projets/C/C.md");
    let mut book = Book::default();
    let steps = [(a, b, "B attend A"), (b, c, ""), (a, b, ""), (c, a, ""), (a, a, ""), (c, "Notes/x.md", ""), (a, c, " raccourci ")];
    let got: Vec<Value> = steps
        .iter()
        .map(|(x, y, r)| {
            let r = book.add_edge(x, y, r);
            outcome(r, |()| json!(book.edges.len()))
        })
        .collect();
    assert_eq!(Value::Array(got), g["edges"]);
    assert_eq!(book.to_json()["edges"], g["edgeBook"]);

    let got: Vec<Value> = [
        portfolio::template(" Club vidéo ", "Cadrage | Lina | Caméra A | B\n\n  Son|Hugo  \n", "t1"),
        portfolio::template("Club", "Cadrage | Lina\nSon", "t2"),
        portfolio::template(" ", "Cadrage | Lina", "t3"),
        portfolio::template("Club", "", "t4"),
    ]
    .into_iter()
    .map(|r| {
        outcome(r, |t| {
            let mut b = Book::default();
            b.roles.push(t);
            b.to_json()["roles"][0].clone()
        })
    })
    .collect();
    assert_eq!(Value::Array(got), g["templates"]);

    let sheet = portfolio::template("Club *vidéo*\n<b>", "Cadrage_ | Lina  `x` |\nSon | Hugo | Perche \\ micro", "s").map(|t| portfolio::sheet(&t));
    // `a_` coupe le nom sur une ligne : on rejoue `s_` sur le modèle tel que la 0.8.2 le reçoit.
    let raw = portfolio::Template {
        id: "s".into(),
        name: "Club *vidéo*\n<b>".into(),
        roles: vec![
            portfolio::Role { role: "Cadrage_".into(), person: "Lina  `x`".into(), detail: String::new() },
            portfolio::Role { role: "Son".into(), person: "Hugo".into(), detail: "Perche \\ micro".into() },
        ],
    };
    assert_eq!(portfolio::sheet(&raw), g["sheet"]);
    assert!(sheet.is_ok());
}

#[test]
fn the_portfolio_counts_weekly_load_like_0_8_2() {
    let g = golden();
    let mondays: Vec<String> = ["2026-03-04", "2026-03-02", "2026-03-08", "2026-01-01", "2024-02-29"].iter().map(|d| portfolio::monday(d)).collect();
    assert_eq!(json!(mondays), g["monday"]);
    let book = normalize(&json!({
      "capacity": 10,
      "items": [
        { "path": "Projets/A/A.md", "goal": "g", "start": "2026-03-02", "end": "2026-03-15", "effort": 6, "state": "active" },
        { "path": "Projets/B/B.md", "goal": "g", "start": "2026-03-10", "end": "2026-04-05", "effort": 5.5, "state": "planned" },
        { "path": "Projets/C/C.md", "goal": "g", "start": "2026-03-01", "end": "2026-05-01", "effort": 3, "state": "done" },
      ],
    }));
    let weeks: Vec<Value> = portfolio::weeks(&book, "2026-03-04", 6)
        .iter()
        .map(|w| {
            json!({ "day": w.day, "last": w.last, "active": w.active.iter().map(item_json).collect::<Vec<_>>(),
                    "sum": asterelle_studios::drawing::num(w.sum), "extra": asterelle_studios::drawing::num(w.extra) })
        })
        .collect();
    assert_eq!(Value::Array(weeks), g["weeks"]);
    // Valeurs relevées avec le nettoyage de la 0.8.2 (`apply`).
    assert_eq!(portfolio::sheet_path("Projets/Organisation/Année", " ..Club: vidéo/2.. "), "Projets/Organisation/Année/Rôles du projet -  ..Club- vidéo-2.md");
    assert_eq!(portfolio::sheet_path("P", "..Club\tx. "), "P/Rôles du projet - Club-x.md");
    assert_eq!(portfolio::sheet_path("P", "..."), "P/Rôles du projet - Modèle.md");
    assert_eq!((portfolio::day_month("2026-03-02"), portfolio::day_month("2026-01-15")), ("2 mars".to_owned(), "15 janv.".to_owned()));
}
