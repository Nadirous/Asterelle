//! Témoins tirés du vrai bundle 0.8.2 (`A9`, `j9`, `O9`, `M9`) par `scene3d-golden.mjs`.

use asterelle_studios::scene3d::{day_light, model, read, sun, write};
use base64::Engine;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/scene3d-0.8.2.json")).unwrap()
}

#[test]
fn scenes_are_read_and_written_exactly_like_0_8_2() {
    let d = golden();
    for (case, want) in d["cases"].as_array().unwrap().iter().zip(d["out"].as_array().unwrap()) {
        let text = case.as_str().unwrap();
        match (read(text), want["err"].as_str()) {
            (Err(e), Some(w)) => assert_eq!(e, w),
            (Ok(book), None) => {
                assert_eq!(serde_json::to_string(&book).unwrap(), serde_json::to_string(&want["ok"]).unwrap());
                assert_eq!(write(text, &book).unwrap(), want["text"].as_str().unwrap());
            }
            (got, w) => panic!("{text}\n{got:?}\n{w:?}"),
        }
    }
}

#[test]
fn the_sun_and_models_follow_0_8_2() {
    let d = golden();
    let places = [(48., 172., 12.), (48., 355., 8.), (-33., 10., 18.5), (0., 81., 6.)];
    for ((lat, day, hour), want) in places.iter().zip(d["suns"].as_array().unwrap()) {
        let got = sun(&day_light(), *lat, *day, *hour);
        for key in ["sky", "color"] {
            assert_eq!(got[key], want[key], "{lat} {day} {hour}");
        }
        for key in ["height", "azimuth", "power", "fill"] {
            let (a, b) = (got[key].as_f64().unwrap(), want[key].as_f64().unwrap());
            assert!((a - b).abs() < 1e-9, "{key} {a} {b}");
        }
    }
    let kinds = ["glb", "gltf", "glb", "gltf"];
    for (m, kind) in d["models"].as_array().unwrap().iter().zip(kinds) {
        let bytes = base64::engine::general_purpose::STANDARD.decode(m["bytes"].as_str().unwrap()).unwrap();
        match model(&bytes, kind) {
            Ok(b) => assert_eq!(Some(b.as_str()), m["ok"].as_str()),
            Err(e) => assert_eq!(Some(e), m["err"].as_str()),
        }
    }
}

/// Témoins du vrai module `game-scene-view` (Three.js) par `scene3d-view-golden.mjs`.
#[test]
fn meshes_measures_and_snapping_follow_0_8_2() {
    use asterelle_studios::scene3d_view::Stage;
    let d: Value = serde_json::from_str(include_str!("fixtures/scene3d-view-0.8.2.json")).unwrap();
    let stage = Stage::new(&asterelle_studios::scene3d::check(&d["book"]).unwrap());
    assert_eq!(stage.error, None);
    assert_eq!(Some(stage.stats.triangles), d["stats"]["triangles"].as_u64());
    assert_eq!(Some(stage.stats.bytes), d["stats"]["bytes"].as_u64());
    assert_eq!(serde_json::json!(stage.stats.copies), d["stats"]["copies"]);
    let close = |a: [f64; 3], b: &Value, what: &str| {
        for i in 0..3 {
            assert!((a[i] - b[i].as_f64().unwrap()).abs() < 1e-5, "{what} {a:?} {b}");
        }
    };
    for (i, o) in stage.objects.iter().enumerate() {
        assert_eq!(Some(o.mesh.triangles.len() as u64), d["each"][i][0].as_u64(), "{}", o.name);
        assert_eq!(Some(o.mesh.bytes), d["each"][i][1].as_u64(), "{}", o.name);
        close(o.bounds().unwrap().size(), &d["sizes"][i], &o.name);
    }
    for s in d["snaps"].as_array().unwrap() {
        let t = |k: &str| s[k].as_str().unwrap();
        close(stage.snap(t("a"), t("b"), t("side"), t("mode") == "vertex").unwrap(), &s["point"], &s.to_string());
    }
}
