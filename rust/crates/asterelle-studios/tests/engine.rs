use asterelle_studios::engine::{self, Engine};
use asterelle_studios::levels::Level;
use asterelle_studios::mechanics::{Logic, Switch};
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
            // Le témoin ne décrit que les interrupteurs : ils sont posés tels quels sur le niveau lu.
            let mut v = l["level"].clone();
            let logic = v.as_object_mut().unwrap().shift_remove("logic");
            let mut level = Level::parse(&format!("```asterelle-level\n{v}\n```")).unwrap();
            level.mechanics.logic = logic.map(|l| Logic {
                switches: l["switches"].as_array().unwrap().iter().map(|s| Switch {
                    cell: s["cell"].as_u64().unwrap() as usize,
                    gates: s["gates"].as_array().unwrap().iter().map(|g| g.as_u64().unwrap() as usize).collect(),
                    toggle: s["mode"] == "toggle",
                }).collect(),
                ..Logic::default()
            });
            (l["title"].as_str().unwrap().to_owned(), level)
        })
        .collect()
}

#[test]
fn files_match_0_8_2_byte_for_byte() {
    let g = golden();
    let owned = levels(&g);
    let refs: Vec<(String, &Level)> = owned.iter().map(|(t, l)| (t.clone(), l)).collect();
    for e in engine::ENGINES {
        let (name, files) = engine::export(Some(e), "Forêt d’Élise : épisode 1", &refs, None).unwrap();
        let want = &g[e.key()];
        assert_eq!(name, want["name"].as_str().unwrap());
        let wanted: Vec<&String> = want["files"].as_object().unwrap().keys().collect();
        let got: Vec<&String> = files.iter().map(|(p, _)| p).collect();
        assert_eq!(got, wanted);
        for (path, bytes) in &files {
            let mut wanted = want["files"][path].as_str().unwrap().to_owned();
            if path.ends_with("Source Asterelle.json") {
                // Le témoin n’écrit que les interrupteurs ; l’app écrit aussi les listes vides, comme `Zl`.
                let mut v: Value = serde_json::from_str(&wanted).unwrap();
                let switches = v["levels"][1]["level"]["logic"]["switches"].take();
                v["levels"][1]["level"]["logic"] = Logic::default().to_json();
                v["levels"][1]["level"]["logic"]["switches"] = switches;
                let end = if wanted.ends_with('\n') { "\n" } else { "" };
                wanted = serde_json::to_string_pretty(&v).unwrap() + end;
            }
            assert_eq!(String::from_utf8(bytes.clone()).unwrap(), wanted, "{} {path}", e.key());
        }
        engine::check(e, &name, &files).unwrap();
    }
}

/// Témoin tiré du vrai module, avec la scène 3D ; seul le contenu du GLB dépend de Three.js.
#[test]
fn a_scene_adds_its_view_its_loader_and_its_decor_like_0_8_2() {
    use asterelle_studios::{scene3d, scene3d_view::Stage};
    let g: Value = serde_json::from_str(include_str!("fixtures/engine-scene-0.8.2.json")).unwrap();
    let book = scene3d::check(&g["scene"]).unwrap();
    let stage = Stage::new(&book);
    for e in engine::ENGINES {
        let (_, files) = engine::export(Some(e), "Phare du nord", &[], Some((&book, &stage))).unwrap();
        let want = g[e.key()].as_object().unwrap();
        assert_eq!(files.iter().map(|(p, _)| p).collect::<Vec<_>>(), want.keys().collect::<Vec<_>>());
        for (path, bytes) in &files {
            if path == e.decor() {
                // Le décor se relit et occupe la même place, posé dans les sommets pour Unreal.
                let data = scene3d::model(bytes, "glb").unwrap();
                let mut again = scene3d::fresh();
                again["forms"] = serde_json::json!([{ "id": "d", "shape": "model", "format": "glb", "data": data }]);
                again["objects"] = serde_json::json!([{ "id": "d", "form": "d", "name": "Décor", "point": [0, 0, 0] }]);
                let again = Stage::new(&scene3d::check(&again).unwrap());
                let (a, b) = (stage.bounds(None).unwrap(), again.bounds(None).unwrap());
                assert_eq!(again.stats.triangles, stage.stats.triangles);
                assert!((0..3).all(|i| (a.min[i] - b.min[i]).abs() < 1e-4 && (a.max[i] - b.max[i]).abs() < 1e-4), "{a:?} {b:?}");
                let text = String::from_utf8_lossy(bytes);
                assert_eq!(text.contains("\"translation\""), e == Engine::Unity);
            } else {
                assert_eq!(String::from_utf8(bytes.clone()).unwrap(), want[path].as_str().unwrap(), "{} {path}", e.key());
            }
        }
        engine::check(e, "Phare-Unity", &files).unwrap();
    }
}

#[test]
fn errors_and_names_match_0_8_2() {
    let g = golden();
    let owned = levels(&g);
    let refs: Vec<(String, &Level)> = owned.iter().map(|(t, l)| (t.clone(), l)).collect();
    let errors = [engine::export(Engine::parse("godot"), "x", &refs, None).unwrap_err(), engine::export(Some(Engine::Unity), "x", &[], None).unwrap_err()];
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
    let (name, files) = engine::export(Some(Engine::Unreal), "Forêt", &refs, None).unwrap();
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
