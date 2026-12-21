//! Tâches du coffre : mêmes tâches, filtres, groupes, paires et créneaux que la 0.8.2.
use asterelle_core::agenda::Event;
use asterelle_studios::planner::{self, Fields, Filters, Slot};
use asterelle_studios::taskboard::{Card, cards};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/planner-0.8.2.json")).unwrap()
}

fn all(g: &Value) -> Vec<Card> {
    g["notes"].as_array().unwrap().iter().flat_map(|n| cards(n["path"].as_str().unwrap(), n["text"].as_str().unwrap())).collect()
}

fn key(c: &Card) -> String {
    format!("{}:{}", c.task.path, c.task.line)
}

#[test]
fn tasks_filters_and_pairs_match_0_8_2() {
    let g = golden();
    let all = all(&g);
    let rows: Vec<Value> = all
        .iter()
        .map(|c| json!({ "path": c.task.path, "line": c.task.line, "label": c.task.label, "needs": c.needs_clarity(), "vague": planner::vague_date(c) }))
        .collect();
    assert_eq!(Value::from(rows), g["tasks"]);
    for f in g["filters"].as_array().unwrap() {
        let clean = Filters::clean(&f["raw"]);
        assert_eq!(serde_json::to_value(&clean).unwrap(), f["clean"]);
        let groups: Vec<Value> =
            clean.groups(&all).iter().map(|(label, list)| json!({ "label": label, "entries": list.iter().map(key).collect::<Vec<_>>() })).collect();
        assert_eq!(Value::from(groups), f["groups"], "{}", f["raw"]);
    }
    for f in g["folders"].as_array().unwrap() {
        let list: Vec<String> = all.iter().filter(|c| planner::in_folder(&c.task.path, f["folder"].as_str().unwrap())).map(key).collect();
        assert_eq!(json!(list), f["list"]);
    }
    let pairs: Vec<[String; 2]> = planner::similar(&all).iter().map(|(a, b)| [key(a), key(b)]).collect();
    assert_eq!(json!(pairs), g["similar"]);
    for m in g["minutes"].as_array().unwrap() {
        assert_eq!(planner::duration_label(m[0].as_u64().unwrap() as u32), m[1].as_str().unwrap());
    }
}

#[test]
fn a_task_sheet_and_its_slots_match_0_8_2() {
    let g = golden();
    let text = g["notes"][0]["text"].as_str().unwrap();
    let same = |ours: Result<Value, String>, theirs: &Value| match ours {
        Ok(v) => assert_eq!(v, theirs["ok"], "{theirs}"),
        Err(e) => assert_eq!(e, theirs["error"], "{theirs}"),
    };
    for f in g["forms"].as_array().unwrap() {
        let get = |k: &str| f["fields"][k].as_str().unwrap_or("").to_owned();
        let fields = Fields { title: get("title"), due: get("due"), minutes: get("minutes"), energy: get("energy"), clarify: get("clarify") == "yes" };
        same(planner::update(text, 2, &fields, "id-1").map(Value::from), f);
    }
    let events: Vec<Event> = g["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let mut e = e.clone();
            e["title"] = "Rendez-vous".into();
            serde_json::from_value(e).unwrap()
        })
        .collect();
    let slot = |v: &Value| serde_json::from_value::<Slot>(v.clone()).unwrap();
    for s in g["slots"].as_array().unwrap() {
        let [day, from, to] = ["day", "from", "to"].map(|k| s[k].as_str().unwrap());
        same(planner::free_slots(&events, day, from, to, slot(s)).map(Value::from), s);
    }
    for f in g["free"].as_array().unwrap() {
        assert_eq!(json!(planner::is_free(&events, f["day"].as_str().unwrap(), f["time"].as_str().unwrap(), slot(f))), f["ok"], "{f}");
    }
}

#[test]
fn folders_list_every_parent_once() {
    assert_eq!(planner::folders(["Études/Physique/a.md", "b.md", "Projets/c.md", "Études/d.md"].into_iter()), ["Études", "Études/Physique", "Projets"]);
}
