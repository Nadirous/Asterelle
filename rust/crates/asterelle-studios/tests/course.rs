//! Cartes mémoire des cours : mêmes cartes, échéances et rappels que la 0.8.2.
use asterelle_studios::course::{self, Progress};
use serde_json::Value;

#[test]
fn cards_reminders_and_dates_match_0_8_2() {
    let g: Value = serde_json::from_str(include_str!("fixtures/course-0.8.2.json")).unwrap();
    let today = g["today"].as_str().unwrap();
    for note in g["notes"].as_array().unwrap() {
        let text = note["text"].as_str().unwrap();
        let ours: Vec<Value> = course::cards("n.md", text, &Progress::new()).iter().map(|c| serde_json::json!({ "label": c.label, "answer": c.answer })).collect();
        assert_eq!(Value::from(ours), note["cards"], "{text:?}");
    }
    let progress: Progress = serde_json::from_value(g["progress"].clone()).unwrap();
    for r in g["reminders"].as_array().unwrap() {
        let ours: Vec<Value> =
            course::reminders(&progress, r["day"].as_str().unwrap(), today).iter().map(|r| serde_json::json!({ "path": r.path, "title": r.title, "count": r.count })).collect();
        assert_eq!(Value::from(ours), r["list"], "{}", r["day"]);
    }
    assert_eq!(serde_json::json!(course::days(&progress, today)), g["days"]);
    for r in g["rates"].as_array().unwrap() {
        let ours = course::rate(r["interval"].as_i64().unwrap(), r["known"].as_bool().unwrap(), today);
        assert_eq!(serde_json::to_value(ours).unwrap(), r["out"]);
    }
}

#[test]
fn a_session_opened_from_the_agenda_keeps_its_day() {
    let text = "## Cartes mémoire\n### A\nun\n### B\ndeux\n### C\ntrois\n";
    let progress: Progress =
        serde_json::from_value(serde_json::json!({ "n.md": { "[0,\"A\"]": { "due": "2026-12-10", "interval": 1 }, "[1,\"B\"]": { "due": "2026-12-20", "interval": 3 } } })).unwrap();
    let cards = course::cards("n.md", text, &progress);
    let labels = |day: Option<&str>| course::queue(&cards, day, "2026-12-15").into_iter().map(|c| c.label).collect::<Vec<_>>();
    assert_eq!(labels(None), ["C", "A"], "jamais vue d’abord, puis en retard");
    assert_eq!(labels(Some("2026-12-15")), ["A"]);
    assert_eq!(labels(Some("2026-12-20")), ["B"]);
}
