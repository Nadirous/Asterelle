//! Carnet « Essais du jeu » : enregistrement des fiches comme le `submit` de la 0.8.2.

use asterelle_studios::game_tests::{self as gt, Sheet};
use serde_json::{Value, json};

fn f(pairs: &[(&str, &str)]) -> gt::Fields {
    gt::fields(pairs.iter().copied())
}

#[test]
fn saving_sheets_keeps_ids_dates_and_refuses_duplicates() {
    let now = "2026-12-18T10:00:00.000Z";
    let book = gt::fresh();
    let report =
        f(&[("type", "bug"), ("scene", "Tutoriel"), ("body", "La porte reste fermée"), ("steps", "Sauter"), ("expected", "Elle s’ouvre"), ("version", "v2")]);
    let book = gt::save(&book, Sheet::Report, &report, now, || "r1".into()).unwrap();
    assert_eq!(book["reports"][0]["id"], "r1");
    assert_eq!(book["reports"][0]["when"], now);
    // Modifier garde l’identifiant et la date d’origine.
    let mut edit = report.clone();
    edit.insert("id".into(), "r1".into());
    edit.insert("body".into(), "La porte reste bloquée".into());
    let book = gt::save(&book, Sheet::Report, &edit, "2027-01-01T00:00:00.000Z", || unreachable!()).unwrap();
    assert_eq!(book["reports"].as_array().unwrap().len(), 1);
    assert_eq!((book["reports"][0]["body"].as_str(), book["reports"][0]["when"].as_str()), (Some("La porte reste bloquée"), Some(now)));
    // Un identifiant inconnu crée une nouvelle fiche.
    let mut other = report.clone();
    other.insert("id".into(), "ailleurs".into());
    assert_eq!(gt::save(&book, Sheet::Report, &other, now, || "r2".into()).unwrap()["reports"][1]["id"], "r2");

    let group = f(&[("name", "4e B"), ("version", "v2"), ("code", "ABCDEF")]);
    let book = gt::save(&book, Sheet::Group, &group, now, || "g1".into()).unwrap();
    assert_eq!(
        gt::save(&book, Sheet::Group, &f(&[("name", "4e C"), ("version", "v3"), ("code", "abcdef")]), now, || "g2".into()),
        Err("Ce code a déjà été donné à un autre groupe.")
    );
    let edited = gt::save(&book, Sheet::Group, &f(&[("id", "g1"), ("name", "4e B bis"), ("used", "ABCDEF")]), now, || unreachable!()).unwrap();
    assert_eq!(edited["groups"][0], json!({"id": "g1", "name": "4e B bis", "version": "v2", "code": "ABCDEF", "used": "ABCDEF", "notes": ""}));

    let book =
        gt::save(&book, Sheet::Term, &f(&[("title", "Caméra"), ("aliases", "vue"), ("definition", "Ce que voit le joueur")]), now, || "t1".into()).unwrap();
    assert_eq!(
        gt::save(&book, Sheet::Term, &f(&[("title", "VUE"), ("definition", "x")]), now, || "t2".into()),
        Err("Un terme ou synonyme est déjà dans le glossaire.")
    );
    // Le terme modifié peut garder ses propres mots.
    assert!(
        gt::save(&book, Sheet::Term, &f(&[("id", "t1"), ("title", "Caméra"), ("aliases", "vue, angle"), ("definition", "y")]), now, || unreachable!()).is_ok()
    );

    // 400 fiches d’un type au plus, comme la 0.8.2.
    let mut full = gt::fresh();
    full["plans"] =
        Value::Array((0..400).map(|i| json!({"id": format!("p{i}"), "scene": "N", "discover": 1, "practice": 1, "finish": 1, "notes": ""})).collect());
    let plan = f(&[("scene", "N"), ("discover", "1"), ("practice", "1"), ("finish", "1")]);
    assert_eq!(gt::save(&full, Sheet::Plan, &plan, now, || "p400".into()), Err("Ce carnet contient déjà 400 fiches de ce type."));

    assert_eq!(gt::save_interview(&book, "  \n "), Err("Écris au moins une question."));
    assert_eq!(gt::save_interview(&book, " - Pourquoi ? \n").unwrap()["interview"], "- Pourquoi ?");
}

#[test]
fn group_codes_skip_codes_already_given() {
    let mut book = gt::fresh();
    book["groups"] = json!([{"code": "AAAAAAAA"}]);
    let mut draws = [[0u8; 8], [1u8; 8]].into_iter();
    assert_eq!(gt::group_code(&book, || draws.next().unwrap()).unwrap(), "BBBBBBBB");
    assert_eq!(gt::group_code(&book, || [0u8; 8]), Err("Impossible de créer un code libre. Réessaie."));
}

#[test]
fn studio_checks_and_replayed_commands_round_trip_through_readable_lines() {
    let lines = "Parcours/Arrivee | Présent\nDécor/Ancien | absent\nDécor/Porte";
    assert_eq!(gt::studio_lines(lines).unwrap(), "+ Parcours/Arrivee\n- Décor/Ancien\n+ Décor/Porte");
    assert!(gt::studio_lines("Décor | Peut-être").is_err());
    let checks = gt::studio_checks(Some(&Value::String(gt::studio_lines(lines).unwrap()))).unwrap();
    assert_eq!(gt::studio_text(&Value::Array(checks)), "Parcours/Arrivee | Présent\nDécor/Ancien | Absent\nDécor/Porte | Présent");

    let commands = gt::replay_commands("Rejoindre un objet | Joueur 2 | 2,5 s | Décor/Arrivée\nsauter | tous | 1\nAttendre").unwrap();
    let replay = gt::studio_replay(&json!({"platform": "mobile", "players": "2", "commands": commands})).unwrap();
    assert_eq!(replay["commands"][0], json!({"action": "walk", "player": 2, "seconds": 2.5, "path": ["Décor", "Arrivée"]}));
    assert_eq!(replay["commands"][2], json!({"action": "wait", "player": 1, "seconds": 3}));
    assert_eq!(gt::replay_text(&replay), "Rejoindre | Joueur 2 | 2,5 | Décor/Arrivée\nSauter | Tous | 1\nAttendre | Joueur 1 | 3");
    assert!(gt::replay_commands("Voler | Joueur 1").is_err());
    assert!(gt::replay_commands("Sauter | Joueur un").is_err());
}

#[test]
fn reports_filter_and_measures_sort_like_the_reference() {
    let book = json!({"reports": [
        {"type": "bug", "group": "", "scene": "Forêt", "moment": "Pont"},
        {"type": "feedback", "group": "g1", "scene": "Tutoriel", "moment": "Premier saut"},
    ], "activity": [
        {"version": "v10", "date": "2026-01-01", "scene": "A"},
        {"version": "v2", "date": "2026-01-01", "scene": "B"},
        {"version": "v2", "date": "2026-03-01", "scene": "C"},
    ]});
    assert_eq!(gt::filter_reports(&book, "foret pont", "", "").len(), 1);
    assert_eq!(gt::filter_reports(&book, "", "feedback", "g1").len(), 1);
    assert_eq!(gt::filter_reports(&book, "", "bug", "g1").len(), 0);
    let order: Vec<&str> = gt::sorted_activity(&book).iter().map(|m| m["scene"].as_str().unwrap()).collect();
    assert_eq!(order, ["C", "B", "A"], "v2 avant v10, puis la date la plus récente");
    assert!(gt::natural_cmp("Version 9", "version 10").is_lt());
}
