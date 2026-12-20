use asterelle_studios::team;
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/team-0.8.2.json")).unwrap()
}

#[test]
fn cards_and_threads_are_checked_like_0_8_2() {
    let g = golden();
    for c in g["cards"].as_array().unwrap() {
        let kind = c["kind"].as_str().unwrap();
        let id = c["result"]["id"].as_str().map_or_else(|| "x".to_owned(), str::to_owned);
        let got = team::card(kind, c["input"].as_object().unwrap(), &id);
        match c["result"].get("error") {
            Some(e) => assert_eq!(got.unwrap_err(), e.as_str().unwrap(), "{kind}"),
            None => assert_eq!(got.unwrap().to_string(), c["result"].to_string(), "{kind}"),
        }
    }
    assert_eq!(team::card("faq", json!({"title": "a", "body": "b", "state": "draft"}).as_object().unwrap(), "a b").unwrap_err(), g["badId"]["error"].as_str().unwrap());
    let inputs = [
        json!({"path": "Projets/Jeux/Phare/Idées.md", "block": "phare", "author": " Lina ", "body": "Bien", "at": 5, "closed": true, "replies": [{"author": "Marc", "body": "Oui", "at": 6}, {"author": "", "body": "x"}]}),
        json!({"path": "Projets/Jeux/Phare/Idées.txt", "block": "phare", "author": "Lina", "body": "Bien"}),
        json!({"path": "Projets/Jeux/Phare/Idées.md", "block": "phare", "author": "Lina", "body": ""}),
    ];
    for (i, input) in inputs.iter().enumerate() {
        let want = &g["threads"][i];
        match (team::thread(input, &format!("t{i}"), 0.), want.get("error")) {
            (Err(e), Some(w)) => assert_eq!(e, w.as_str().unwrap()),
            (Ok(v), None) => assert_eq!(v, *want),
            (got, _) => panic!("{got:?} au lieu de {want}"),
        }
    }
}

#[test]
fn the_book_is_read_and_written_like_0_8_2() {
    let g = golden();
    let text = g["text"].as_str().unwrap();
    let book = team::read(text, 0.).unwrap();
    assert_eq!(book.to_string(), g["read"].to_string());
    assert_eq!(team::read("# Travail d’équipe\n", 0.).unwrap(), g["empty"]);
    assert_eq!(team::read("```asterelle-team\n{oops\n```\n", 0.).unwrap_err(), g["broken"]["error"].as_str().unwrap());
    assert_eq!(team::write(text, &book), g["written"].as_str().unwrap());
    assert_eq!(team::write("# Travail d’équipe\n\n\n", &book), g["appended"].as_str().unwrap());
    let blocks: Vec<Value> = team::blocks(g["note"].as_str().unwrap()).into_iter().map(|b| json!({"index": b.index, "id": b.id, "value": b.value})).collect();
    assert_eq!(Value::Array(blocks), g["blocks"]);
    for s in &team::SHEETS {
        let want = &g["labels"][s.kind];
        assert_eq!((s.label, s.add), (want["label"].as_str().unwrap(), want["add"].as_str().unwrap()));
        let keys: Vec<&str> = s.fields.iter().map(|f| f.0).collect();
        assert_eq!(keys, want["fields"].as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), "{}", s.kind);
        for (k, label, field) in s.fields {
            let w = &want["fields"][*k];
            assert_eq!(*label, w["label"].as_str().unwrap());
            assert_eq!(field.required(), w["required"] != json!(false) && w.get("date").is_none() || w.get("date").is_some() || w.get("options").is_some(), "{k}");
        }
    }
}

#[test]
fn votes_replies_steps_and_order() {
    let g = golden();
    let mut book = team::read(g["text"].as_str().unwrap(), 0.).unwrap();
    let topic = book["agenda"][0].clone();
    assert_eq!(team::vote(&topic, "  lina ").unwrap_err(), "Cette personne a déjà voté ou son nom est vide.");
    let voted = team::vote(&topic, "Zoé").unwrap();
    assert_eq!(voted["votes"], json!(["Lina", "Marc", "3", "Zoé"]));
    book = team::put(&book, "agenda", voted).unwrap();
    assert_eq!(book["agenda"].as_array().unwrap().len(), 1);
    let th = team::reply(&book["threads"][0], "Marc", " D’accord ", 9.).unwrap();
    assert_eq!(th["replies"][0], json!({"author": "Marc", "body": "D’accord", "at": 9}));
    let onboarding = g["cards"][7]["result"].clone();
    let toggled = team::toggle_step(&onboarding, 0).unwrap();
    assert_eq!(toggled["done"], json!(["Installer", "Lire le guide"]));
    assert_eq!(team::toggle_step(&toggled, 1).unwrap()["done"], json!(["Lire le guide"]));
    let mut many = book.clone();
    many["faq"] = Value::Array((0..200).map(|i| json!({"id": format!("f{i}")})).collect());
    assert_eq!(team::put(&many, "faq", json!({"id": "nouveau"})).unwrap_err(), team::FULL);
    let reqs = json!({"requests": [
        {"id": "a", "state": "done", "priority": "high", "day": "2027-01-01"},
        {"id": "b", "state": "open", "priority": "low", "day": "2027-01-01"},
        {"id": "c", "state": "open", "priority": "high", "day": "2027-01-09"},
        {"id": "d", "state": "going", "priority": "high", "day": "2027-01-02"},
    ]});
    let order: Vec<String> = team::ordered(&reqs, "requests").iter().map(|r| r["id"].as_str().unwrap().to_owned()).collect();
    assert_eq!(order, ["d", "c", "b", "a"]);
}
