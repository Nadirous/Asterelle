//! Atelier Roblox et essais du jeu comparés au vrai code de la 0.8.2 (fixtures/roblox-0.8.2.cjs).

use asterelle_studios::game_tests as tests;
use asterelle_studios::roblox::{self, Config};
use serde_json::{Value, json};

const WHEN: &str = "2030-01-01T00:00:00.000Z";

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/roblox-0.8.2.json")).unwrap()
}

fn outcome<T>(r: Result<T, &str>, ok: impl Fn(T) -> Value) -> Value {
    match r {
        Ok(v) => json!({ "ok": ok(v) }),
        Err(e) => json!({ "err": e }),
    }
}

fn cases(v: &Value) -> impl Iterator<Item = (&Value, &Value)> {
    v.as_array().unwrap().iter().map(|c| (&c[0], &c[1]))
}

fn fields(v: &Value) -> tests::Fields {
    v.as_object().unwrap().clone()
}

fn s(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[test]
fn the_studio_note_reads_and_writes_like_0_8_2() {
    let g = &golden()["roblox"];
    assert_eq!(roblox::plugin_rbxmx(), g["plugin"].as_str().unwrap());
    assert_eq!(roblox::starter_rbxmx(), g["starter"].as_str().unwrap());
    assert_eq!(tests::scenario(&fields(&roblox::starter_scenario())).unwrap(), g["starterScenario"]);

    let folder = "Projets/Jeux Roblox/Obby";
    assert_eq!(json!([roblox::path(folder, ""), roblox::path(folder, "123")]), g["paths"]);
    for (note, want) in cases(&g["slots"]) {
        assert_eq!(json!(roblox::slot(folder, note.as_str().unwrap())), *want, "{note}");
    }
    for (input, want) in cases(&g["places"]) {
        assert_eq!(json!(roblox::place_id(input.as_str().unwrap())), *want, "{input}");
    }
    for (input, want) in cases(&g["names"]) {
        assert_eq!(json!(roblox::module_name(input.as_str().unwrap())), *want, "{input}");
    }
    for (input, want) in cases(&g["versions"]) {
        assert_eq!(json!(roblox::version_name(input.as_str().unwrap())), *want, "{input}");
    }
    for (f, want) in cases(&g["validate"]) {
        let got = roblox::validate(&s(&f["place"]), f["label"].as_str().unwrap(), f["module"].as_str().unwrap(), f["source"].as_str().unwrap());
        assert_eq!(outcome(got, |c| c.to_json()), *want, "{f}");
    }
    for (text, want) in cases(&g["read"]) {
        assert_eq!(outcome(roblox::read(text.as_str().unwrap()), |c| c.to_json()), *want, "{text}");
    }
    let f = &g["writeFields"];
    let config = Config { place: s(&f["place"]), label: s(&f["label"]), module: s(&f["module"]), source: s(&f["source"]) };
    for (text, want) in cases(&g["write"]) {
        assert_eq!(roblox::write(text.as_str().unwrap(), &config).unwrap(), want.as_str().unwrap(), "{text}");
    }
}

#[test]
fn the_places_of_a_project_follow_their_notes() {
    let folder = "Projets/Jeux Roblox/Obby";
    let other = roblox::write("# B\n", &Config { place: "77".into(), label: "Place B".into(), ..Config::default() }).unwrap();
    let notes = [
        (format!("{folder}/Studio Roblox - 77.md"), other),
        (format!("{folder}/Studio Roblox - 9.md"), "```asterelle-roblox\n{abîmé\n```\n".to_owned()),
        (format!("{folder}/Notes.md"), String::new()),
    ];
    let places = roblox::places(folder, notes.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    let summary: Vec<(String, Option<String>, String)> = places.into_iter().map(|p| (p.slot, p.place, p.label)).collect();
    assert_eq!(
        summary,
        vec![(String::new(), Some("0".into()), roblox::MAIN_LABEL.into()), ("77".into(), Some("77".into()), "Place B".into()), ("9".into(), None, "9".into()),]
    );
}

#[test]
fn the_game_tests_book_matches_0_8_2() {
    let g = &golden()["tests"];
    assert_eq!(tests::book_path("Projets/Jeux Roblox/Obby"), g["path"]);
    assert_eq!(tests::fresh(), g["fresh"]);
    for (input, want) in cases(&g["keys"]) {
        assert_eq!(tests::term_key(input.as_str().unwrap()), *want);
    }
    for (f, want) in cases(&g["groups"]) {
        assert_eq!(outcome(tests::group(&fields(f)), |v| v), *want, "{f}");
    }
    let groups = g["reportGroups"].as_array().unwrap();
    for (f, want) in cases(&g["reports"]) {
        assert_eq!(outcome(tests::report(&fields(f), groups, WHEN), |v| v), *want, "{f}");
    }
    for (f, want) in cases(&g["terms"]) {
        assert_eq!(outcome(tests::term(&fields(f)), |v| v), *want, "{f}");
    }
    for (f, want) in cases(&g["plans"]) {
        assert_eq!(outcome(tests::plan(&fields(f)), |v| v), *want, "{f}");
    }
    for (input, want) in cases(&g["checks"]) {
        assert_eq!(outcome(tests::studio_checks(Some(input)), |v| json!(v)), *want, "{input}");
    }
    for (f, want) in cases(&g["replays"]) {
        assert_eq!(outcome(tests::studio_replay(f), |v| v), *want, "{f}");
    }
    for (f, want) in cases(&g["scenarios"]) {
        assert_eq!(outcome(tests::scenario(&fields(f)), |v| v), *want, "{f}");
    }
    for (f, want) in cases(&g["activity"]) {
        assert_eq!(outcome(tests::activity(&fields(f)), |v| v), *want, "{f}");
    }
    for (text, want) in cases(&g["read"]) {
        assert_eq!(outcome(tests::read(text.as_str().unwrap(), WHEN), |v| v), *want, "{text}");
    }
    let book = tests::read(cases(&g["read"]).nth(1).unwrap().0.as_str().unwrap(), WHEN).unwrap();
    for (text, want) in cases(&g["write"]) {
        assert_eq!(tests::write(text.as_str().unwrap(), &book), want.as_str().unwrap(), "{text}");
    }
    let rows: Vec<&Value> = book["reports"].as_array().unwrap().iter().collect();
    let themes: Vec<Value> =
        tests::feedback_themes(&book, &rows).into_iter().map(|t| json!({"title": t.title, "players": t.players, "scenes": t.scenes})).collect();
    assert_eq!(json!(themes), g["themes"]);
    let feedback: Vec<Value> = tests::activity_feedback(&book["activity"][0], &book).into_iter().cloned().collect();
    assert_eq!(json!(feedback), g["feedback"]);
    let all = book["groups"].as_array().unwrap();
    let actual: Vec<String> = all.iter().map(|gr| tests::actual_version(gr, all)).collect();
    assert_eq!(json!(actual), g["actual"]);
}
