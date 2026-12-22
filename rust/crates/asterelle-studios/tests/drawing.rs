//! Toiles comparées au vrai code de la 0.8.2 (fixtures/drawing-0.8.2.cjs).

use asterelle_studios::drawing::{self, Drawing, Scene, num};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/drawing-0.8.2.json")).unwrap()
}

fn g(key: &str) -> String {
    golden()[key].as_str().unwrap().to_owned()
}

fn scene_json(s: &Scene) -> String {
    let groups: Vec<Value> = s.groups.iter().map(|g| json!({ "id": g.id, "name": g.name, "visible": g.visible })).collect();
    let layers: Vec<Value> = s
        .layers
        .iter()
        .map(|l| json!({ "id": l.id, "name": l.name, "group": l.group, "visible": l.visible, "opacity": num(l.opacity), "blend": l.blend, "alphaLock": l.alpha_lock, "strokes": l.strokes.iter().map(|e| (**e).clone()).collect::<Vec<_>>() }))
        .collect();
    json!({ "width": s.width, "height": s.height, "groups": groups, "layers": layers }).to_string()
}

fn stroke() -> Value {
    json!({ "type": "stroke", "id": "first-layer", "tool": "brush", "brush": "round", "color": "#f0b495", "size": 14, "opacity": 1, "alphaLock": false, "symmetry": "none", "axis": 0.5, "points": [[10, 20, 1], [30.5, 40.25, 1]] })
}

#[test]
fn canvases_are_written_like_the_0_8_2() {
    let errors: Vec<Value> = [Drawing::new(8, 600, 96), Drawing::new(900, 600, 0)].iter().map(|r| Value::from(r.clone().unwrap_err())).collect();
    assert_eq!(Value::from(errors), Value::from(golden()["errors"].as_array().unwrap()[..2].to_vec()));
    let mut d = Drawing::new(900, 600, 96).unwrap();
    assert_eq!(d.write_into("# Ciel\n"), g("created"));
    d.push(stroke()).unwrap();
    d.push(drawing::Layer::new("calque-2", "Calque 2", drawing::GROUP).edit()).unwrap();
    let mut erase = stroke();
    erase["id"] = "calque-2".into();
    erase["tool"] = "erase".into();
    erase["color"] = "#25243a".into();
    erase["points"] = json!([[100, 100, 0.5]]);
    d.push(erase).unwrap();
    assert_eq!(d.write_into(&g("created").replace('\n', "\r\n")), g("three"));
    assert_eq!(Drawing::parse(&g("three")).unwrap().to_json().to_string(), g("parsed"));
    assert_eq!(scene_json(&d.scene(d.cursor)), g("scene"));
    assert_eq!(scene_json(&d.scene(1)), g("sceneAt1"));
    assert_eq!(Value::from(d.edits.iter().map(|e| drawing::label(e)).collect::<Vec<_>>()), golden()["labels"]);

    let mut undone = d.clone();
    undone.cursor = 1;
    let mut green = stroke();
    green["color"] = "#83a99b".into();
    undone.push(green).unwrap();
    assert_eq!(undone.to_json().to_string(), g("branched"));
}

#[test]
fn invalid_canvases_and_notes_are_recognized_the_same_way() {
    let d = Drawing::parse(&g("three")).unwrap();
    let mut out = stroke();
    out["points"] = json!([[901, 1, 1]]);
    let mut red = stroke();
    red["color"] = "red".into();
    let bad = |edits: Value, cursor: usize| {
        let mut j = d.to_json();
        j["edits"] = edits;
        j["cursor"] = cursor.into();
        Drawing::parse(&format!("```asterelle-drawing\n{j}\n```"))
    };
    assert!(bad(json!([]), 2).is_none());
    assert!(bad(json!([out]), 1).is_none());
    assert!(bad(json!([red]), 1).is_none());
    let folder = "Projets/Dessin/Ciel";
    let got = [
        drawing::is_drawing_note(folder, "Projets/Dessin/Ciel/Toiles/Aube.md", &g("created")),
        drawing::is_drawing_note(folder, "Projets/Dessin/Ciel/Toiles/a/Aube.md", &g("created")),
        drawing::is_drawing_note(folder, "Projets/Dessin/Ciel/Aube.md", &g("created")),
    ];
    assert_eq!(Value::from(got.to_vec()), golden()["isNote"]);
    // Un trait de la souris s’écrit comme dans la 0.8.2 : centièmes, entiers sans « .0 ».
    let brush = drawing::Brush { erase: false, kind: "round", color: 0xf0b495, size: 14., opacity: 1., symmetry: "none", axis: 0.5 };
    assert_eq!(drawing::stroke("first-layer", &brush, false, &[(10., 20.), (30.5, 40.254)]), stroke());
}
