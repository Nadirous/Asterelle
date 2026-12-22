//! Moteur de dessin comparé, pixel par pixel, à celui de la 0.8.2 exécuté dans Chromium
//! (fixtures/drawing-raster-0.8.2.cjs).

use std::sync::LazyLock;

use asterelle_studios::drawing::Drawing;
use asterelle_studios::drawing_raster::{self as raster, Raster, Rasters, View};
use base64::Engine as _;
use serde_json::{Value, json};

static GOLDEN: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("fixtures/drawing-raster-0.8.2.json")).unwrap());

fn bytes(v: &Value) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(v.as_str().unwrap()).unwrap()
}

fn drawing(v: &Value) -> Drawing {
    Drawing::parse(&format!("```asterelle-drawing\n{v}\n```")).expect("toile du témoin valide")
}

fn render(d: &Drawing) -> Raster {
    let scene = d.scene(d.cursor);
    let mut all = Rasters::default();
    all.update(&scene);
    let mut out = Raster::new(d.width as usize, d.height as usize);
    let full = out.full();
    all.compose(&scene, None, None, full, &mut out);
    out
}

/// Écart moyen et part des pixels nettement différents, sur couleurs prémultipliées.
fn gap(got: &Raster, png: &[u8]) -> (f64, f64) {
    let want = image::load_from_memory(png).unwrap().to_rgba8();
    assert_eq!((got.w, got.h), (want.width() as usize, want.height() as usize));
    let (mut sum, mut far) = (0., 0.);
    for (a, b) in got.px.iter().zip(want.pixels()) {
        let alpha = f64::from(b[3]) / 255.;
        let b = [f64::from(b[0]) * alpha, f64::from(b[1]) * alpha, f64::from(b[2]) * alpha, f64::from(b[3])];
        let d = a.iter().zip(b).map(|(a, b)| (f64::from(*a) - b).abs()).fold(0., f64::max);
        sum += d;
        if d > 24. {
            far += 1.;
        }
    }
    let n = got.px.len() as f64;
    (sum / n, far / n)
}

#[test]
fn every_brush_and_blend_matches_the_0_8_2() {
    // Seuls les bords adoucis diffèrent : Chromium approche ses disques à quelques centièmes près.
    let golden = GOLDEN["raster"].as_object().unwrap();
    let mut wrong = Vec::new();
    for (name, scene) in GOLDEN["scenes"].as_object().unwrap() {
        let got = render(&drawing(scene));
        let (mean, far) = gap(&got, &bytes(&golden[name]));
        println!("{name:20} écart moyen {mean:.3}, pixels éloignés {:.2} %", far * 100.);
        // Le maillage de la 0.8.2 laisse en plus des coutures le long de ses huit triangles.
        let (m, f) = if name == "maillage" { (2.5, 0.04) } else { (1.6, 0.02) };
        // Le témoin le plus proche doit être le sien, pas celui d’un autre réglage.
        let closest = golden.iter().map(|(n, png)| (gap(&got, &bytes(png)).0, n)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
        if mean > m || far > f || closest != name {
            wrong.push((name, closest));
        }
    }
    assert!(wrong.is_empty(), "rendus éloignés : {wrong:?}");
}

#[test]
fn mirrored_copies_match_the_0_8_2_and_can_be_drawn() {
    let d = drawing(&GOLDEN["scenes"]["ronde"]);
    let layer = render(&d);
    let path = [[20., 10.], [80.5, 14.], [70., 60.], [16., 50.]];
    for (axis, horizontal) in [("x", true), ("y", false)] {
        let want = &GOLDEN["mirror"][axis];
        let edit = raster::mirror(&layer, &path, horizontal, "copie").unwrap();
        for k in ["x", "y", "w", "h"] {
            assert_eq!(edit[k], want[k], "{axis} {k}");
        }
        // La copie se relit telle quelle dans une toile neuve.
        let mut copy = Drawing::new(96, 72, 72).unwrap();
        copy.push(asterelle_studios::drawing::Layer::new("copie", "Copie miroir", asterelle_studios::drawing::GROUP).edit()).unwrap();
        copy.push(edit.clone()).unwrap();
        let n = |k: &str| edit[k].as_u64().unwrap() as usize;
        let (mean, far) = gap(&render(&copy).crop(n("x"), n("y"), n("w"), n("h")), &bytes(&want["png"]));
        assert!(mean < 2.5 && far < 0.03, "{axis} : {mean} {far}");
        // Des données abîmées ou trop longues ne dessinent rien.
        for data in ["AAAA", "eJwDAAAAAAE="] {
            let mut broken = copy.clone();
            let mut e = edit.clone();
            e["data"] = data.into();
            broken.cursor = 1;
            broken.push(e).unwrap();
            assert!(render(&broken).px.iter().all(|p| p[3] == 0));
        }
    }
}

#[test]
fn layers_stay_exact_through_undo_and_partial_paints() {
    let mut d = Drawing::new(96, 72, 72).unwrap();
    for i in 0..30 {
        let y = f64::from(i) * 2. + 4.;
        d.push(json!({ "type": "stroke", "id": "first-layer", "tool": if i % 5 == 4 { "erase" } else { "brush" }, "brush": "round", "color": "#83a99b", "size": 9, "opacity": 0.7,
            "alphaLock": false, "symmetry": "none", "axis": 0.5, "points": [[4, y, 1], [90, 70. - y, 0.6]] }))
            .unwrap();
    }
    let mut all = Rasters::default();
    for cursor in [30, 29, 28, 12, 13, 3, 30, 0, 17] {
        d.cursor = cursor;
        let scene = d.scene(cursor);
        all.update(&scene);
        let mut kept = Raster::new(96, 72);
        let full = kept.full();
        all.compose(&scene, None, None, full, &mut kept);
        assert_eq!(kept, render(&d), "étape {cursor}");
    }
    // Un geste posé point après point salit une zone qui suffit à remettre l’écran à jour.
    let scene = d.scene(17);
    let edit = json!({ "size": 12, "color": "#25243a", "opacity": 0.5, "tool": "brush", "brush": "grain", "symmetry": "vertical", "axis": 0.5 });
    let mut draft = all.layer("first-layer").unwrap().clone();
    let mut shown = Raster::new(96, 72);
    let full = shown.full();
    all.compose(&scene, None, None, full, &mut shown);
    let mut pen = raster::Pen::new(&edit, 96, 72);
    for p in [[10., 10., 1.], [30., 25., 0.8], [44., 60., 0.2]] {
        let zone = pen.to(&mut draft, p);
        all.compose(&scene, Some(("first-layer", &draft)), None, zone, &mut shown);
    }
    let mut whole = Raster::new(96, 72);
    all.compose(&scene, Some(("first-layer", &draft)), None, full, &mut whole);
    assert_eq!(shown, whole);
}

#[test]
fn colours_match_the_0_8_2() {
    let list = |v: &Value| v.as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let s = |v: &Value| v.as_str().unwrap().to_owned();
    assert_eq!(raster::sample(&bytes(&GOLDEN["colors"]["pixels"])), list(&GOLDEN["colors"]["out"]));
    for h in GOLDEN["harmony"].as_array().unwrap() {
        assert_eq!(raster::harmony(&s(&h[0]), &s(&h[1])), list(&h[2]), "{} {}", h[0], h[1]);
    }
    for m in GOLDEN["mix"].as_array().unwrap() {
        assert_eq!(raster::pigment(&s(&m[0][0]), &s(&m[0][1]), m[0][2].as_f64().unwrap()), s(&m[1]));
    }
    for n in GOLDEN["nearest"].as_array().unwrap() {
        assert_eq!(raster::nearest(&s(&n[0][0]), &list(&n[0][1])) as u64, n[1].as_u64().unwrap());
    }
    assert_eq!(raster::swatches(GOLDEN["ase"]["name"].as_str().unwrap(), &list(&GOLDEN["ase"]["colors"])), bytes(&GOLDEN["ase"]["out"]));
    for m in GOLDEN["smooth"].as_array().unwrap() {
        let p = |v: &Value| std::array::from_fn(|i| v[i].as_f64().unwrap());
        assert_eq!(raster::steady(p(&m[0][0]), p(&m[0][1]), m[0][2].as_f64().unwrap()), p(&m[1]));
    }
}

#[test]
fn exported_png_keeps_transparency_and_resolution() {
    let png = render(&drawing(&GOLDEN["scenes"]["ronde"])).png(300).unwrap();
    let at = png.windows(4).position(|w| w == b"pHYs").unwrap();
    assert_eq!(&png[at + 4..at + 12], [11811u32.to_be_bytes(), 11811u32.to_be_bytes()].concat());
    let image = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(image.get_pixel(0, 0)[3], 0);
    assert_eq!(image.get_pixel(12, 14).0, [0x25, 0x24, 0x3a, 255]);
}

#[test]
fn a_turned_view_finds_the_same_point_back() {
    let view = View { w: 300, h: 200, doc: (96., 72.), scale: 2., angle: 33., grey: true, sharp: false, tile: 16., paper: [[255; 3], [240; 3]] };
    let [x, y] = view.to_screen(20., 50.);
    let [a, b] = view.to_doc(x, y);
    assert!((a - 20.).abs() < 1e-9 && (b - 50.).abs() < 1e-9);
    let k = View::fit(300., 200., 90.);
    assert!((k - 200. / 300.).abs() < 1e-9);
    let mut out = vec![9; 300 * 200 * 4];
    let src = render(&drawing(&GOLDEN["scenes"]["ronde"]));
    view.paint(&src, src.full(), &mut out);
    // Le coin de l’écran est hors de la toile, le centre est opaque et sans couleur.
    let middle = (100 * 300 + 150) * 4;
    assert!(out[middle] == out[middle + 1] && out[middle + 3] == 255);
}
