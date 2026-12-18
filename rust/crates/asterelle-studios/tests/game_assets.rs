//! « Ressources du jeu » comparé à la 0.8.2 : témoin produit par le code du bundle
//! (`x7`, `b7`, `S7`, `C7`, `w7`, filtres et crédits de l’écran) sur la même bibliothèque.

use asterelle_studios::carnet::Fields;
use asterelle_studios::game_assets as ga;
use serde_json::{Value, json};

#[test]
fn reading_filters_credits_and_audit_match_the_082_code() {
    let g: Value = serde_json::from_str(include_str!("fixtures/game-assets-golden.json")).unwrap();
    let text = g["text"].as_str().unwrap();
    let book = ga::read(text).unwrap();
    assert_eq!(serde_json::to_string(&book).unwrap(), serde_json::to_string(&g["read"]).unwrap());
    assert_eq!(ga::write(text, &book), g["written"].as_str().unwrap());
    assert_eq!(ga::write("# Ressources\n", &book), g["appended"].as_str().unwrap());
    let items = book["items"].as_array().unwrap();
    assert_eq!(json!(items.iter().map(|x| ga::conforms(x, &book)).collect::<Vec<_>>()), g["conforms"]);
    let kebab = json!({"scheme": "kebab", "prefix": ""});
    assert_eq!(json!(items.iter().map(|x| ga::conforms(x, &kebab)).collect::<Vec<_>>()), g["kebab"]);
    for case in g["filters"].as_array().unwrap() {
        let f = &case[0];
        let filter = ga::Filter {
            query: f["query"].as_str().unwrap().into(),
            kind: f["type"].as_str().unwrap().into(),
            scene: f["scene"].as_str().unwrap().into(),
        };
        let kept: Vec<&str> = items.iter().filter(|x| filter.keeps(x)).map(|x| x["id"].as_str().unwrap()).collect();
        assert_eq!(json!(kept), case[1], "{f}");
    }
    assert_eq!(ga::credits(&book, "Obby des lucioles"), g["credits"].as_str().unwrap());
    let audit = |files: Option<&[String]>, build: &str| {
        let (missing, checked) = ga::audit(items, build, files);
        json!([missing.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(), checked])
    };
    let files = vec!["Projets/Jeux/Obby/Titre Final.png".to_owned()];
    assert_eq!(json!([audit(None, ""), audit(Some(&files), "Projets/Jeux/Obby/jeu.rbxl")]), g["audit"]);
    for (name, case) in g["errors"].as_object().unwrap() {
        let want = case.as_str().unwrap();
        let got = match name.as_str() {
            "no_type" | "port" | "ok" => {
                let raw = match name.as_str() {
                    "no_type" => json!({"title": "a", "type": "x", "stage": "needed"}),
                    "port" => json!({"title": "a", "type": "image", "stage": "needed", "source": "https://x.fr:8443/a"}),
                    _ => json!({"title": "a", "type": "image", "stage": "needed", "source": " https://Exemple.fr/a b "}),
                };
                ga::item(&raw).map(|v| serde_json::to_string(&v).unwrap()).unwrap_or_else(|e| e)
            }
            _ => continue,
        };
        assert_eq!(got, want, "{name}");
    }
    let bad = |b: Value| ga::read(&format!("```asterelle-game-assets\n{b}\n```")).map(|v| serde_json::to_string(&v).unwrap()).unwrap_or_else(|e| e.to_owned());
    let raw: Value = serde_json::from_str(&text[text.find('{').unwrap()..text.rfind('}').unwrap() + 1]).unwrap();
    let with = |k: &str, v: Value| {
        let mut b = raw.clone();
        b[k] = v;
        b
    };
    let mut http = raw["items"][0].clone();
    http["source"] = json!("http://x.fr");
    assert_eq!(ga::read("# vide").map(|v| v.to_string()).unwrap(), g["errors"]["no_block"].as_str().unwrap());
    assert_eq!(bad(with("scheme", json!("camel"))), g["errors"]["bad_scheme"].as_str().unwrap());
    assert_eq!(bad(with("items", json!([raw["items"][0], raw["items"][0]]))), g["errors"]["dup"].as_str().unwrap());
    assert_eq!(bad(with("items", json!([http]))), g["errors"]["http"].as_str().unwrap());
    assert_eq!(bad(with("prefix", json!("a".repeat(40)))), g["errors"]["long_prefix"].as_str().unwrap());
}

#[test]
fn saving_merges_sheets_and_scanning_finds_project_media() {
    let mut fields = Fields::new();
    for (k, v) in [("id", ""), ("title", "Lanterne"), ("type", "model"), ("stage", "review"), ("path", "Projets/Jeux/Obby/a.glb"), ("kind", "file")] {
        fields.insert(k.into(), json!(v));
    }
    let book = ga::save(&ga::fresh(), &fields, || "n1".into()).unwrap();
    assert_eq!((book["items"][0]["id"].as_str(), book["items"][0]["kind"].as_str()), (Some("n1"), Some("file")));
    // Modifier garde le chemin et le type de fiche absents du formulaire.
    let mut edit = Fields::new();
    for (k, v) in [("id", "n1"), ("title", "Lanterne bleue"), ("type", "model"), ("stage", "approved"), ("source", "ftp://x")] {
        edit.insert(k.into(), json!(v));
    }
    assert_eq!(ga::save(&book, &edit, || unreachable!()).unwrap_err(), ga::BAD_LINK);
    edit.insert("source".into(), json!(""));
    let next = ga::save(&book, &edit, || unreachable!()).unwrap();
    assert_eq!((next["items"][0]["path"].as_str(), next["items"][0]["title"].as_str()), (Some("Projets/Jeux/Obby/a.glb"), Some("Lanterne bleue")));
    let mut rule = Fields::new();
    rule.insert("scheme".into(), json!("kebab"));
    rule.insert("prefix".into(), json!("  obby-  "));
    assert_eq!(ga::save_convention(&next, &rule)["prefix"], "obby-");
    rule.insert("scheme".into(), json!("camel"));
    assert_eq!(ga::save_convention(&next, &rule), next);

    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("Projets/Jeux/Obby");
    std::fs::create_dir_all(project.join("sons")).unwrap();
    std::fs::create_dir_all(project.join(".cache")).unwrap();
    for f in ["Obby.md", "titre.PNG", "sons/porte.ogg", "sons/notes.txt", ".cache/x.png", "Écran.webp"] {
        std::fs::write(project.join(f), b"x").unwrap();
    }
    let files = ga::scan(dir.path(), "Projets/Jeux/Obby");
    let found: Vec<(&str, &str)> = files.iter().map(|f| (f["path"].as_str().unwrap(), f["type"].as_str().unwrap())).collect();
    assert_eq!(found, vec![("Projets/Jeux/Obby/Écran.webp", "image"), ("Projets/Jeux/Obby/sons/porte.ogg", "sound"), ("Projets/Jeux/Obby/titre.PNG", "image")]);
    let loose = ga::loose(&next, &files, &ga::Filter { kind: "sound".into(), ..Default::default() });
    assert_eq!(loose.len(), 1);
}
