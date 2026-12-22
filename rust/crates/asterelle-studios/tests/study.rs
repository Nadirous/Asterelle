//! Cartes de révision comparées au vrai code de la 0.8.2 (fixtures/study-0.8.2.cjs).

use asterelle_studios::study::{self, Card, CardForm, Deck, Rating};
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/study-0.8.2.json")).unwrap()
}

fn g(key: &str) -> String {
    golden()[key].as_str().unwrap().to_owned()
}

fn json(cards: &[Card]) -> String {
    Value::Array(cards.iter().map(|c| Value::Object(c.0.clone())).collect()).to_string()
}

fn forms() -> (CardForm, CardForm) {
    let qa = CardForm {
        prompt: "Foyer d’une lentille ?".into(),
        answer: "Le point où convergent les rayons".into(),
        chapter: "Lentilles".into(),
        hints: "Pense au soleil\n".into(),
        choices: "Le centre | Non, c’est le centre optique.\nLe bord|".into(),
        ..Default::default()
    };
    let cloze = CardForm {
        cloze: true,
        prompt: "La vitesse de la lumière vaut {{300 000}} km/s dans le {{vide}}.".into(),
        answer: "ignoré".into(),
        context: "Exemple de cours".into(),
        ..Default::default()
    };
    (qa, cloze)
}

#[test]
fn a_new_deck_is_written_like_the_0_8_2() {
    assert_eq!(study::deck_path("Projets/Révisions/Optique"), g("path"));
    let (qa, cloze) = forms();
    let mut deck = Deck::default();
    deck.cards.push(study::make_card(&qa.validate().unwrap(), "2026-12-17", None, "carte-1"));
    deck.cards.push(study::make_card(&cloze.validate().unwrap(), "2026-12-17", None, "carte-2"));
    assert_eq!(deck.write_into(study::EMPTY_TEXT), g("created"));
    assert_eq!(Deck::parse(&g("created")).unwrap().to_json().to_string(), g("parsed"));
}

#[test]
fn ratings_edits_and_rewrites_match() {
    let deck = Deck::parse(&g("created")).unwrap();
    let iv = deck.intervals;
    let r1 = study::rate(&deck.cards[0], Rating::Known, &iv, "2026-12-17");
    let mut five = deck.cards[1].clone();
    five.0.insert("interval".into(), 5.into());
    let r2 = study::rate(&five, Rating::Easy, &iv, "2026-12-17");
    let r3 = study::rate(&five, Rating::Again, &iv, "2026-12-17");
    assert_eq!(json(&[r1.clone(), r2, r3]), g("rated"));

    let mut hist = deck.clone();
    hist.cards[0] = r1.clone();
    hist.record(&deck.cards[0], "2026-12-17", Rating::Known, Some("forgot"));
    assert_eq!(hist.write_into(&g("created").replace('\n', "\r\n")), g("rewritten"));

    let edit = |answer: &str, chapter: &str, today: &str| {
        let f = CardForm { prompt: "Foyer d’une lentille ?".into(), answer: answer.into(), chapter: chapter.into(), ..Default::default() };
        study::make_card(&f.validate().unwrap(), today, Some(&r1), r1.id())
    };
    assert_eq!(json(&[edit("Le point de convergence", "Lentilles", "2026-12-18"), edit("Le point où convergent les rayons", "Optique", "2026-12-18")]), g("edited"));
}

#[test]
fn faces_queues_and_answers_match() {
    let deck = Deck::parse(&g("created")).unwrap();
    let faces: Vec<Value> = [study::face(&deck.cards[0], false), study::face(&deck.cards[0], true), study::face(&deck.cards[1], false)]
        .iter()
        .map(|f| serde_json::json!({ "question": f.question, "solution": f.solution, "comparison": f.comparison }))
        .collect();
    assert_eq!(Value::Array(faces).to_string(), g("faces"));
    let r1 = study::rate(&deck.cards[0], Rating::Known, &deck.intervals, "2026-12-17");
    let mut late = deck.cards[0].clone();
    late.0.insert("id".into(), "x".into());
    late.0.insert("due".into(), "2026-12-10".into());
    let cards = [r1.clone(), deck.cards[1].clone(), late];
    let ids = |q: Vec<&Card>| Value::from(q.iter().map(|c| c.id().to_owned()).collect::<Vec<_>>());
    assert_eq!(ids(study::queue(&cards, "2026-12-17", "", false, false)), golden()["queue"]);
    assert_eq!(ids(study::queue(&cards[..2], "2026-12-17", "", true, false)), golden()["practice"]);
    assert!(study::same_answer(" Le  vide ; 300 000 ", "le vide;300 000"));
    assert!(!study::same_answer("Paris", "Lyon"));
}

#[test]
fn bad_cards_and_decks_are_refused_with_the_same_words() {
    let base = CardForm { answer: String::new(), ..Default::default() };
    let cases = [
        CardForm { prompt: String::new(), ..base.clone() },
        CardForm { prompt: "a".into(), ..base.clone() },
        CardForm { cloze: true, prompt: "pas de trou".into(), ..base.clone() },
        CardForm { prompt: "a".into(), answer: "b".into(), chapter: "c".repeat(81), ..base.clone() },
        CardForm { prompt: "a".into(), answer: "b".into(), choices: "b".into(), ..base.clone() },
    ];
    let errors: Vec<String> = cases.iter().map(|f| f.validate().unwrap_err().to_owned()).collect();
    assert_eq!(Value::from(errors), Value::from(golden()["errors"].as_array().unwrap()[1..].to_vec()));
    assert!(Deck::parse("```asterelle-study\n{\"version\":2,\"cards\":[]}\n```").is_none());
    assert!(Deck::parse("```asterelle-study\n{\"version\":1,\"intervals\":{\"again\":3,\"known\":2,\"easy\":7},\"cards\":[]}\n```").is_none());
}

#[test]
fn unknown_fields_are_dropped_and_odd_history_filtered_like_the_0_8_2() {
    let created = Deck::parse(&g("created")).unwrap();
    let card = Value::Object(created.cards[0].0.clone());
    let odd = serde_json::json!({ "version": 1, "intervals": { "again": 1, "known": 3, "easy": 7 }, "cards": [card],
        "history": [{ "id": "carte-1", "date": "2026-02-30", "chapter": "a", "rating": "known" }, { "id": "carte-1", "date": "2026-12-01", "chapter": "a", "rating": "easy", "mistake": "forgot" }],
        "exam": { "date": "2027-01-10", "daily": 500 }, "extra": 1 });
    let deck = Deck::parse(&format!("```asterelle-study\n{odd}\n```")).unwrap();
    assert_eq!(deck.to_json().to_string(), g("normalized"));
    let cards: Vec<Card> = ["a:2026-12-01:x", "b:2026-12-05:x", "c:2026-12-03:y", "d:2026-12-20:x"]
        .iter()
        .map(|s| {
            let p: Vec<&str> = s.split(':').collect();
            Card(serde_json::json!({ "id": p[0], "due": p[1], "chapter": p[2] }).as_object().unwrap().clone())
        })
        .collect();
    assert_eq!(json(&study::spread(&cards, "2026-12-17", 2, "")), g("spread"));
}

mod tools {
    use super::*;
    use asterelle_studios::study_tools::{self as tools, Coverage, Line, Oral};
    use serde_json::json;

    fn golden() -> Value {
        serde_json::from_str(include_str!("fixtures/study-tools-0.8.2.json")).unwrap()
    }

    fn deck() -> Deck {
        Deck::parse(&format!("```asterelle-study\n{}\n```", golden()["raw"])).unwrap()
    }

    fn ids(cards: &[&Card]) -> Value {
        cards.iter().map(|c| c.id()).collect::<Vec<_>>().into()
    }

    #[test]
    fn media_and_oral_preparation_are_read_like_the_0_8_2() {
        let g = golden();
        assert_eq!(deck().to_json().to_string(), g["parsed"].as_str().unwrap());
        let regions = [[1., 2., 3., 4.], [1.005, 2.5, 33.333, 4.], [0., 0., 1., 5.], [60., 0., 41., 5.]];
        for (r, want) in regions.into_iter().zip(g["regions"].as_array().unwrap()) {
            let want = want.as_array().map(|w| w.iter().map(|n| n.as_f64().unwrap()).collect::<Vec<_>>());
            assert_eq!(tools::region(r).map(|r| r.to_vec()), want);
        }
        let mut oral = Oral { limit: 90, ..Oral::read(&g["raw"]["oral"]) };
        assert_eq!(oral.budget_line(), "100 min réparties · 10 min au-delà de la durée");
        oral.limit = 0;
        assert_eq!((oral.budget_line().as_str(), tools::clock(95).as_str()), ("100 min réparties", "01:35"));
    }

    #[test]
    fn progress_exam_plan_shuffle_and_report_match() {
        let (g, d) = (golden(), deck());
        let (chapters, days) = tools::progress(&d);
        let cover = |c: &Coverage| json!({ "cards": c.cards, "recalled": c.recalled, "forgot": c.forgot, "confused": c.confused });
        let got = json!({
            "chapters": chapters.iter().map(|(k, c)| json!([k, cover(c)])).collect::<Vec<_>>(),
            "timeline": days.iter().map(|(k, ok, missed)| json!([k, { "ok": ok, "missed": missed }])).collect::<Vec<_>>(),
        });
        assert_eq!(got, g["progress"]);
        let plan = |history: &[Value], exam: &str, daily: usize| {
            let (days, rest) = tools::exam_plan(&d.cards, history, exam, daily, "2026-12-17");
            json!({ "days": days.iter().map(|(date, c)| json!({ "date": date, "cards": ids(c) })).collect::<Vec<_>>(), "unplanned": ids(&rest) })
        };
        assert_eq!(plan(d.history.as_deref().unwrap(), "2026-12-18", 2), g["plan"]);
        assert_eq!(plan(&[], "2027-01-02", 1), g["planOne"]);
        let mut seq = [0.9, 0.1, 0.5, 0.3].into_iter().cycle();
        let mixed = study::queue_with(&d.cards, "2026-12-17", "", true, Some(&mut || seq.next().unwrap()), true);
        assert_eq!(ids(&mixed), g["shuffled"]);
        let line = |question, chapter, rating, ms, confidence, due| Line { question, chapter, rating, ms, confidence, due };
        let two = [
            line(" Foyer\n d’une   lentille ", "Lentilles", Rating::Known, 4501, "high", Some("2026-12-20")),
            line("Indice", "Général", Rating::Again, 400, "", None),
        ];
        assert_eq!(tools::report("Optique", &two, "2026-12-17"), g["report"].as_str().unwrap());
        assert_eq!(tools::report("Optique", &[line("Indice", "Général", Rating::Easy, 0, "", None)], "2026-12-17"), g["reportOne"].as_str().unwrap());
    }

    #[test]
    fn card_tables_are_imported_like_the_0_8_2() {
        let d = deck();
        for t in golden()["tables"].as_array().unwrap() {
            let mut n = 0;
            let got = tools::import_table(t["text"].as_str().unwrap(), &d.cards, "", "2026-12-17", &mut || {
                n += 1;
                format!("n{n}")
            });
            match got {
                Ok((cards, twice)) => {
                    assert_eq!(json(&cards), t["cards"].as_str().unwrap_or_else(|| panic!("{t}")));
                    assert_eq!(twice as u64, t["duplicate"].as_u64().unwrap());
                }
                Err(e) => assert_eq!(e, t["error"].as_str().unwrap_or_else(|| panic!("{e} : {t}"))),
            }
        }
        assert_eq!(tools::import_line(1, 2), "1 carte importée · 2 doublons ignorés");
    }

    #[test]
    fn a_diagram_and_a_recording_become_cards() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(2200, 1000, image::Rgba([10, 60, 120, 0])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let url = tools::prepare_image(png.get_ref()).unwrap();
        let (mime, bytes) = tools::data_bytes(&url).unwrap();
        let img = image::load_from_memory(&bytes).unwrap().to_rgb8();
        assert_eq!((mime, img.dimensions(), img.get_pixel(5, 5).0), ("image/jpeg", (1100, 500), [255; 3]), "réduit et posé sur du blanc");
        let mut d = Deck::default();
        let zones = [("Cornée".to_owned(), Some([10., 20., 25., 20.])), ("Iris".to_owned(), Some([40., 20., 25., 20.]))];
        assert_eq!(tools::add_media_cards(&mut d, url, "Œil", "Que cache cette zone ?", &zones, "2026-12-17"), Ok(2));
        let sound = tools::prepare_audio("mot.WAV", b"RIFF").unwrap();
        assert_eq!(tools::add_media_cards(&mut d, sound, "Anglais", "Écoute, puis écris le mot.", &[("through".into(), None)], "2026-12-17"), Ok(1));
        // Tout se relit après l’écriture, fichiers compris.
        let back = Deck::parse(&d.write_into(study::EMPTY_TEXT)).unwrap();
        assert_eq!((back.media.len(), &back), (2, &d));
        assert!(tools::Media::read(&back.cards[1].0, &back.media).is_some());
        assert!(tools::prepare_audio("mot.txt", b"a").is_err() && tools::prepare_image(b"GIF89a").is_err());
        assert_eq!(tools::add_media_cards(&mut d, String::new(), "", "Q", &[], "2026-12-17"), Err("Garde au moins une zone du schéma.".into()));
    }
}
