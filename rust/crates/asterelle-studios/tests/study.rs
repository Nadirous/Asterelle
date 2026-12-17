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
