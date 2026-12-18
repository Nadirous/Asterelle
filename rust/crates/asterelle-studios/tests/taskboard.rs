//! Tableau des tâches : témoins produits par le code de la 0.8.2 (`pi`, `ui`, `bi`, `yi`, `xi`).

use asterelle_studios::taskboard::{self, Meta};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/taskboard-0.8.2.json")).unwrap()
}

fn meta_json(m: &Meta) -> Value {
    let mut o = serde_json::Map::new();
    if let Some(v) = &m.id {
        o.insert("id".into(), v.clone().into());
    }
    if let Some(v) = m.minutes {
        o.insert("minutes".into(), v.into());
    }
    if let Some(v) = &m.energy {
        o.insert("energy".into(), v.clone().into());
    }
    if let Some(v) = m.clarify {
        o.insert("clarify".into(), v.into());
    }
    if let Some(v) = &m.excerpt {
        o.insert("excerpt".into(), v.clone().into());
    }
    if let Some(v) = &m.column {
        o.insert("column".into(), v.clone().into());
    }
    if let Some(v) = m.worked {
        o.insert("worked".into(), v.into());
    }
    Value::Object(o)
}

#[test]
fn rows_and_metadata_match_082() {
    let f = fixture();
    let text = f["text"].as_str().unwrap();
    let cards = taskboard::cards("Projet.md", text);
    let rows = f["rows"].as_array().unwrap();
    assert_eq!(cards.len(), rows.len());
    for (c, r) in cards.iter().zip(rows) {
        assert_eq!(c.task.line as u64, r["index"].as_u64().unwrap());
        assert_eq!(c.task.title, r["title"].as_str().unwrap());
        assert_eq!(c.task.label, r["label"].as_str().unwrap());
        assert_eq!(c.task.done, r["done"].as_bool().unwrap());
        assert_eq!(c.task.due.as_deref(), r["due"].as_str());
        assert_eq!(c.meta.id.as_deref(), r["id"].as_str());
        assert_eq!(c.meta.minutes.map(u64::from), r["minutes"].as_u64());
        assert_eq!(c.meta.energy.as_deref(), r["energy"].as_str());
        assert_eq!(c.meta.excerpt.as_deref(), r["excerpt"].as_str());
        assert_eq!(c.column, r["column"].as_str().unwrap());
        assert_eq!(c.worked, r["worked"].as_u64().unwrap());
        assert_eq!(c.needs_clarity(), r["needsClarity"].as_bool().unwrap(), "{}", c.task.label);
    }
    let lines: Vec<&str> = text.split('\n').collect();
    for m in f["metas"].as_array().unwrap() {
        let line = lines[m[0].as_u64().unwrap() as usize].trim_end_matches('\r');
        assert_eq!(meta_json(&taskboard::meta(line)), m[1], "ligne {line}");
    }
}

#[test]
fn line_edits_match_082_byte_for_byte() {
    let f = fixture();
    let text = f["text"].as_str().unwrap();
    let ok = |r: Result<String, String>| match r {
        Ok(t) => Value::String(t),
        Err(e) => serde_json::json!({ "error": e }),
    };
    for m in f["moves"].as_array().unwrap() {
        let got = ok(taskboard::move_to(text, m[0].as_u64().unwrap() as usize, m[1].as_str().unwrap()));
        assert_eq!(got, m[2], "déplacement {} vers {}", m[0], m[1]);
    }
    for m in f["ids"].as_array().unwrap() {
        assert_eq!(ok(taskboard::with_id(text, m[0].as_u64().unwrap() as usize, "nouvel-id")), m[1], "identifiant {}", m[0]);
    }
    for m in f["worked"].as_array().unwrap() {
        assert_eq!(ok(taskboard::add_worked(text, m[0].as_u64().unwrap() as usize, m[1].as_u64().unwrap())), m[2], "séance {}", m[0]);
    }
    assert_eq!(taskboard::move_to(text, 1, "ailleurs"), Err(taskboard::BAD_COLUMN.into()));
    assert_eq!(taskboard::add_worked(text, 1, 0), Err(taskboard::TOO_SHORT.into()));
    assert_eq!(taskboard::move_to(text, 0, "doing"), Err(taskboard::CHANGED.into()));
}
