//! Témoins du budget de projet : mêmes sorties que 0.8.2 (`tools/budget-golden.mjs`).

use asterelle_studios::budget::{self, Book, Fields, Movement};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/budget-0.8.2.json")).unwrap()
}

fn fields(v: &Value) -> Fields {
    v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned())).collect()
}

fn movement(m: &Movement) -> Value {
    let mut v = json!({"title": m.title, "on": m.on, "kind": m.kind, "category": m.category, "amount": m.amount, "state": m.state});
    if let Some(id) = &m.id {
        v["id"] = json!(id);
    }
    if m.simulated {
        v["simulated"] = json!(true);
    } else {
        v["series"] = json!(m.series);
        v["due"] = json!(m.due);
    }
    v
}

fn movement_golden(v: &Value) -> Value {
    let mut v = v.clone();
    if v.get("simulated").is_none() {
        v["series"] = v.get("series").cloned().unwrap_or(json!(""));
        v["due"] = v.get("due").cloned().unwrap_or(json!(""));
    }
    v
}

fn build() -> (Value, Book) {
    let g = golden();
    let mut book = budget::read("# Budget\n").unwrap();
    let mut n = 0;
    let today = g["today"].as_str().unwrap().to_owned();
    for s in g["steps"].as_array().unwrap() {
        let mut make = || {
            n += 1;
            format!("id{n}")
        };
        let r = budget::apply(&book, s["op"].as_str().unwrap(), &fields(&s["fields"]), &today, &mut make);
        match (&s["result"]["error"], r) {
            (Value::String(e), Err(got)) => assert_eq!(&got, e, "{s}"),
            (Value::Null, Ok(next)) => {
                assert_eq!(next == book, s["result"]["same"].as_bool().unwrap(), "{s}");
                book = next;
            }
            (want, got) => panic!("{s} : attendu {want}, obtenu {got:?}"),
        }
    }
    (g, book)
}

#[test]
fn commands_build_the_same_book_as_0_8_2() {
    let (g, book) = build();
    assert_eq!(book.to_json(), g["book"]);
    assert_eq!(serde_json::to_value(budget::categories(&book)).unwrap(), g["categories"]);
    let due: Vec<Value> = budget::planned(&book, "2026-12").iter().map(movement).collect();
    assert_eq!(Value::from(due), Value::from(g["due"].as_array().unwrap().iter().map(movement_golden).collect::<Vec<_>>()));
    let money: Vec<String> =
        ["EUR", "CAD", "USD", "CHF", "GBP"].iter().flat_map(|c| [-123456705, 0, 1230, -50, 9999999999].map(|v| budget::money(v, c))).collect();
    assert_eq!(serde_json::to_value(money).unwrap(), g["money"]);
}

#[test]
fn months_forecast_and_simulation_match_0_8_2() {
    let (g, book) = build();
    let sim_fields: Fields = [("on", "2026-12-20"), ("part-0", "25"), ("part-1", "")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let sim = budget::simulate(&book, "2026-12", &sim_fields).unwrap();
    assert_eq!(Value::from(sim.iter().map(movement).collect::<Vec<_>>()), g["sim"]);
    let errs: Vec<String> = [vec![("on", "2026-11-20"), ("part-0", "25")], vec![("on", "2026-12-20")]]
        .iter()
        .map(|f| budget::simulate(&book, "2026-12", &f.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()).unwrap_err())
        .collect();
    assert_eq!(json!(errs), json!(g["simErrors"].as_array().unwrap().iter().map(|e| e["error"].clone()).collect::<Vec<_>>()));
    for (m, want) in g["views"].as_object().unwrap() {
        let view = budget::month(&book, m, if m == "2026-12" { &sim } else { &[] });
        let movements: Vec<Value> = view.movements.iter().map(movement).collect();
        let golden_movements: Vec<Value> = want["movements"].as_array().unwrap().iter().map(movement_golden).collect();
        assert_eq!(movements, golden_movements, "{m}");
        let rows: Vec<Value> = view
            .rows
            .iter()
            .map(|r| {
                json!({"category": r.category, "envelope": r.envelope.as_ref().map(|e| json!({"month": e.month, "category": e.category, "initial": e.initial,
                "revisions": e.revisions.iter().map(|x| json!({"on": x.on, "amount": x.amount, "reason": x.reason})).collect::<Vec<_>>()})), "settled": r.settled, "planned": r.planned})
            })
            .collect();
        assert_eq!(Value::from(rows), want["rows"], "{m}");
        let weeks: Vec<Value> = view.weeks.iter().map(|w| json!({"monday": w.monday, "settled": w.settled, "planned": w.planned})).collect();
        assert_eq!(Value::from(weeks), want["weeks"], "{m}");
        let fc = view.forecast.map(|f| {
            json!({"start": f.start, "opening": f.opening, "closing": f.closing, "low": {"on": f.low.0, "balance": f.low.1},
            "dates": f.dates.iter().map(|d| json!({"on": d.0, "balance": d.1})).collect::<Vec<_>>(), "reserve": f.reserve, "alert": f.alert})
        });
        assert_eq!(fc.unwrap_or(Value::Null), want["forecast"], "{m}");
    }
    let next: Vec<Value> = book
        .recurring
        .iter()
        .map(|r| json!([r.id, budget::next_due(&book, r, "2026-12-02").unwrap_or_default(), budget::next_due(&book, r, "2027-02-01").unwrap_or_default()]))
        .collect();
    assert_eq!(Value::from(next), g["next"]);
    let r = &book.recurring[1];
    let ranges = json!([
        budget::range(r, "2026-02-01", "2026-12-31"),
        budget::range(r, "2027-03-01", "2027-03-31"),
        (0..8).map(|k| budget::due(r, k)).collect::<Vec<_>>()
    ]);
    assert_eq!(ranges, g["ranges"]);
    assert_eq!(json!([budget::flow(&book, "2026-11-20", "2026-12-01"), budget::flow(&book, "2026-01-01", "2027-01-01")]), g["flows"]);
}

#[test]
fn reading_and_writing_keep_the_note_like_0_8_2() {
    let (g, book) = build();
    let written = budget::write("# Budget\n\nNotes.\n", &book).unwrap();
    assert_eq!(written, g["written"].as_str().unwrap());
    let crlf = budget::write(&written.replace('\n', "\r\n"), &Book { envelopes: vec![], ..book.clone() }).unwrap();
    assert_eq!(crlf, g["crlf"].as_str().unwrap());
    let reads: Vec<Value> = ["# Budget\n", "```asterelle-budget\n{\"version\":1", "```asterelle-budget\n{\"version\":2}\n```\n", &written]
        .iter()
        .map(|t| budget::read(t).map_or(Value::Null, |b| b.to_json()))
        .collect();
    assert_eq!(Value::from(reads), g["reads"]);
    assert_eq!(budget::write("```asterelle-budget\n{", &book).unwrap_err(), g["writeErrors"][0]["error"].as_str().unwrap());
    assert_eq!(budget::write("", &Book { currency: "JPY".into(), ..book.clone() }).unwrap_err(), g["writeErrors"][1]["error"].as_str().unwrap());
    let base = book.to_json();
    let mut bad = vec![];
    let mut v = base.clone();
    v.as_object_mut().unwrap().remove("opening");
    bad.push(v);
    let set = |path: &dyn Fn(&mut Value)| {
        let mut v = base.clone();
        path(&mut v);
        v
    };
    bad.push(set(&|v| {
        let mut e = v["entries"][0].clone();
        e["amount"] = json!(0);
        v["entries"] = json!([e]);
    }));
    let settled = base["entries"].as_array().unwrap().iter().find(|e| e["series"] != "").unwrap().clone();
    bad.push(set(&|v| v["entries"].as_array_mut().unwrap().push(settled.clone())));
    bad.push(set(&|v| {
        let mut e = settled.clone();
        e["id"] = json!("zz");
        e["due"] = json!("2026-12-04");
        v["entries"] = json!([e]);
    }));
    bad.push(set(&|v| {
        let mut r = v["recurring"][0].clone();
        r["frequency"] = json!(6);
        v["recurring"] = json!([r]);
    }));
    bad.push(set(&|v| {
        let mut r = v["recurring"][0].clone();
        r["end"] = json!("2026-01-01");
        v["recurring"] = json!([r]);
    }));
    bad.push(set(&|v| {
        let mut e = v["envelopes"][0].clone();
        e["category"] = json!("COURSES");
        v["envelopes"].as_array_mut().unwrap().push(e);
    }));
    bad.push(set(&|v| v["opening"]["balance"] = json!(1.5)));
    for (i, v) in bad.iter().enumerate() {
        assert!(budget::validate(v).is_none(), "cas {i}");
    }
    assert_eq!(g["invalid"].as_array().unwrap().len(), bad.len());
    assert!(budget::validate(&base).is_some());
}

#[test]
fn amounts_dates_and_inputs() {
    assert_eq!(budget::amount(" 1500,5 ", true, false), Ok(Some(150050)));
    assert_eq!(budget::amount("", false, true), Ok(None));
    assert!(budget::amount("1,234", false, false).is_err());
    assert_eq!(budget::input(Some(-25075)), "-250,75");
    assert_eq!(budget::last_day("2028-02"), "2028-02-29");
    assert_eq!(budget::monday("2026-12-06"), "2026-11-30");
    assert_eq!(budget::shift_month("2026-01", -1), "2025-12");
    assert_eq!(budget::month_title("2026-12"), "décembre 2026");
}
