//! Entraînement sur un devoir et cahier de suivi : mêmes sorties que 0.8.2.

use asterelle_studios::homework::{self, Fields};
use asterelle_studios::school;
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/school-0.8.2.json")).unwrap()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap()
}

#[test]
fn entries_and_summaries_match_0_8_2() {
    let g = golden();
    for f in list(&g["forms"]) {
        let got = school::entry(f["section"].as_str().unwrap(), |k| school::text(f["fields"].get(k)), "id-1");
        match f.get("ok") {
            Some(ok) => assert_eq!(got.as_ref(), Ok(ok), "{f}"),
            None => assert_eq!(got.unwrap_err(), f["error"].as_str().unwrap(), "{f}"),
        }
    }
    assert_eq!(school::clean(Some(&g["clean"]["raw"])), g["clean"]["out"]);
    let needs: Vec<Value> = school::needs(&g["concept"]["entry"]).into_iter().map(|(name, known)| json!({"name": name, "known": known})).collect();
    assert_eq!(Value::Array(needs), g["concept"]["out"]);
    let line = school::timeline(list(&g["timeline"]["entries"]));
    for (got, want) in line.iter().zip(list(&g["timeline"]["out"])) {
        assert_eq!(got.0["title"], want["title"]);
        assert!((got.1 - want["position"].as_f64().unwrap()).abs() < 1e-9 && (got.2 - want["width"].as_f64().unwrap()).abs() < 1e-9);
    }
    assert_eq!(line.len(), 4);
    let progress = school::progress(list(&g["scores"]["entries"]));
    assert_eq!(progress.len(), list(&g["scores"]["out"]).len());
    for (got, want) in progress.iter().zip(list(&g["scores"]["out"])) {
        assert_eq!(got.label, want["label"].as_str().unwrap());
        let points: Vec<(String, f64)> = list(&want["points"]).iter().map(|p| (p["title"].as_str().unwrap().to_owned(), p["percent"].as_f64().unwrap())).collect();
        assert_eq!(got.points.iter().map(|p| (p.1.clone(), p.2)).collect::<Vec<_>>(), points);
    }
    let worked: Vec<Value> = school::worked(list(&g["sessions"]["entries"]))
        .into_iter()
        .map(|w| json!({"subject": w.subject, "minutes": w.minutes, "easy": w.efforts[0], "medium": w.efforts[1], "hard": w.efforts[2]}))
        .collect();
    assert_eq!(Value::Array(worked), g["sessions"]["out"]);
    for t in list(&g["repeated"]) {
        let text = t["text"].as_str().unwrap();
        assert_eq!(homework::words(text).len() as u64, t["words"].as_u64().unwrap());
        assert_eq!(json!(homework::repeated(text)), t["list"]);
    }
    assert_eq!(school::span_label(&json!({"from": -52, "to": ""})), "52 av. J.-C.");
    assert_eq!(school::span_label(&json!({"from": 1789, "to": 1799})), "1789 – 1799");
}

#[test]
fn the_school_journal_and_practice_stay_in_the_homework_block() {
    let mut n = 0;
    let mut id = || {
        n += 1;
        format!("id{n}")
    };
    let f = |v: &[(&str, &str)]| Fields(v.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect());
    let (book, work) = homework::apply(
        &homework::empty(),
        "work",
        &f(&[
            ("title", "Exposé"),
            ("subject", "Histoire"),
            ("topic", "1789"),
            ("format", "Oral"),
            ("channel", "class"),
            ("due", "2026-12-18"),
            ("minutes", "60"),
            ("statement", "Dix minutes."),
            ("method", "blank"),
        ]),
        "2026-12-15",
        &mut id,
    )
    .unwrap();
    let hint = [("work", work.as_str()), ("kind", "hints"), ("title", "Indice"), ("body", "Relis la page 12")];
    let (book, _) = homework::apply(&book, "practice", &f(&hint), "2026-12-15", &mut id).unwrap();
    let hint_id = book["works"][0]["practice"]["hints"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(homework::apply(&book, "practice", &f(&[("work", &work), ("kind", "hints"), ("title", "Vide")]), "2026-12-15", &mut id).unwrap_err(), "Écris le texte de l’indice.");
    let (book, _) =
        homework::apply(&book, "practice", &f(&[("work", &work), ("kind", "rephrase"), ("points", "La cause\n\nLa suite"), ("answer", "la cause")]), "2026-12-15", &mut id)
            .unwrap();
    assert_eq!(book["works"][0]["practice"]["rephrase"]["points"], json!(["La cause", "La suite"]));
    // Fiche du cahier de suivi, puis aller-retour dans la note.
    let word = |k: &str| {
        match k {
            "subject" => "Physique",
            "title" => "Photon",
            _ => "Grain de lumière",
        }
        .to_owned()
    };
    let book = school::apply(&book, "glossary", "", word, false, "g1").unwrap();
    let text = homework::write("# Devoirs\n", &book).unwrap();
    let back = homework::read(&text).unwrap();
    assert_eq!(back["school"]["glossary"][0]["title"], "Photon");
    assert_eq!(back["works"][0]["practice"]["hints"][0]["body"], "Relis la page 12");
    let (back, _) = homework::apply(&back, "practice", &f(&[("work", &work), ("kind", "hints"), ("id", &hint_id), ("remove", "1")]), "2026-12-15", &mut id).unwrap();
    assert_eq!(back["works"][0]["practice"]["hints"], json!([]));
    let back = school::apply(&back, "glossary", "g1", |_| String::new(), true, "").unwrap();
    assert_eq!(back["school"]["glossary"], json!([]));
}
