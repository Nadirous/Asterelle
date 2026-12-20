use asterelle_studios::engine::{self, Engine};
use asterelle_studios::levels::Level;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/engine-0.8.2.json")).unwrap()
}

fn levels(g: &Value) -> Vec<(String, Level)> {
    g["levels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let note = format!("```asterelle-level\n{}\n```", l["level"]);
            (l["title"].as_str().unwrap().to_owned(), Level::parse(&note).unwrap())
        })
        .collect()
}

#[test]
fn files_match_0_8_2_byte_for_byte() {
    let g = golden();
    let owned = levels(&g);
    let refs: Vec<(String, &Level)> = owned.iter().map(|(t, l)| (t.clone(), l)).collect();
    for e in engine::ENGINES {
        let (name, files) = engine::export(Some(e), "Forêt d’Élise : épisode 1", &refs).unwrap();
        let want = &g[e.key()];
        assert_eq!(name, want["name"].as_str().unwrap());
        let wanted: Vec<&String> = want["files"].as_object().unwrap().keys().collect();
        let got: Vec<&String> = files.iter().map(|(p, _)| p).collect();
        assert_eq!(got, wanted);
        for (path, bytes) in &files {
            assert_eq!(String::from_utf8(bytes.clone()).unwrap(), want["files"][path].as_str().unwrap(), "{} {path}", e.key());
        }
        engine::check(e, &name, &files).unwrap();
    }
}

#[test]
fn errors_and_names_match_0_8_2() {
    let g = golden();
    let owned = levels(&g);
    let refs: Vec<(String, &Level)> = owned.iter().map(|(t, l)| (t.clone(), l)).collect();
    let errors = [engine::export(Engine::parse("godot"), "x", &refs).unwrap_err(), engine::export(Some(Engine::Unity), "x", &[]).unwrap_err()];
    assert_eq!(errors.to_vec(), g["errors"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>());
    let titles = ["Été — Œuvre !", &"a".repeat(80), "---"];
    let names: Vec<String> = titles.iter().flat_map(|t| [engine::name(t, Engine::Unity), engine::name(t, Engine::Unreal)]).collect();
    assert_eq!(names, g["names"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>());
}

#[test]
fn writing_a_project_never_overwrites_and_rolls_back() {
    let g = golden();
    let owned = levels(&g);
    let refs: Vec<(String, &Level)> = owned.iter().map(|(t, l)| (t.clone(), l)).collect();
    let dir = tempfile::tempdir().unwrap();
    let (name, files) = engine::export(Some(Engine::Unreal), "Forêt", &refs).unwrap();
    let a = engine::write_project(dir.path(), Engine::Unreal, &name, &files).unwrap();
    let b = engine::write_project(dir.path(), Engine::Unreal, &name, &files).unwrap();
    assert_ne!(a, b);
    assert!(a.file_name().unwrap().to_str().unwrap().starts_with("Foret-Unreal-"));
    assert_eq!(std::fs::read(a.join("Content/AsterelleData/Projet.json")).unwrap(), files.iter().find(|(p, _)| p == "Content/AsterelleData/Projet.json").unwrap().1);
    let mut bad = files.clone();
    bad.push(("../evade.txt".into(), b"x".to_vec()));
    assert_eq!(engine::write_project(dir.path(), Engine::Unreal, &name, &bad).unwrap_err().to_string(), "Le projet du moteur est incomplet ou trop volumineux.");
    assert_eq!(engine::write_project(dir.path(), Engine::Unreal, "a/b", &files).unwrap_err().to_string(), "Choisis un projet Unity ou Unreal valide.");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    assert!(Engine::Unity.executable_ok(std::path::Path::new("/opt/Unity/Editor/Unity")));
    assert!(Engine::Unreal.executable_ok(std::path::Path::new("C:/UE/UnrealEditor.exe")));
    assert!(!Engine::Unreal.executable_ok(std::path::Path::new("/bin/sh")));
}
