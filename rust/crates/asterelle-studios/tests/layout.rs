//! Témoins de la mise en page : mêmes sorties que 0.8.2 (`tools/layout-golden.mjs`).

use asterelle_studios::layout::{self, Rect, Style, SvgOptions};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/layout-0.8.2.json")).unwrap()
}

/// Compare comme JavaScript : 1 et 1.0 sont égaux, et l'analyseur de serde_json
/// peut lire un flottant du témoin à un ulp près.
fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-12 * x.abs().max(1.)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| close(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w))),
        _ => a == b,
    }
}

fn same(got: &Value, want: &Value, what: &str) {
    assert!(close(got, want), "{what}\n  obtenu : {got}\n  attendu : {want}");
}

fn rects(v: &Value) -> Vec<Rect> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| Rect {
            id: r["id"].as_str().unwrap().into(),
            x: r["x"].as_f64().unwrap_or(0.),
            y: r["y"].as_f64().unwrap_or(0.),
            w: r["w"].as_f64().unwrap_or(0.),
            h: r["h"].as_f64().unwrap_or(0.),
        })
        .collect()
}

fn rects_value(r: &[Rect]) -> Value {
    Value::Array(r.iter().map(|r| json!({ "id": r.id, "x": r.x, "y": r.y, "w": r.w, "h": r.h })).collect())
}

#[test]
fn the_layout_book_normalizes_reads_and_writes_like_0_8_2() {
    let g = golden();
    let book = layout::book(Some(&g["raw"]));
    same(&book.to_value(), &g["book"], "B_(raw)");
    same(&layout::Book::default().to_value(), &g["empty"], "B_()");
    let written = layout::write("# Mise en page\n\nNotes.", &book);
    assert_eq!(written, g["written"].as_str().unwrap(), "H_ ajoute le bloc");
    same(&layout::read(&written).unwrap().to_value(), &g["reread"], "V_");
    let mut longer = book.clone();
    longer.duration = 20.;
    assert_eq!(layout::write(&written, &longer), g["rewritten"].as_str().unwrap(), "H_ remplace le bloc");
    assert_eq!(layout::read("```asterelle-design\n{oops\n```").unwrap_err(), g["bad"]["error"].as_str().unwrap());
    for (i, want) in g["identities"].as_array().unwrap().iter().enumerate() {
        let raw = [json!({"ratio": 3}), json!({"ratio": "1"}), json!({"base": "abc", "space": "12.5", "primary": "#12345G"})];
        same(&layout::identity(Some(&raw[i])).to_value(), want, "F_");
    }
    // CRLF : le bloc est retrouvé et la fin de ligne conservée.
    let crlf = written.replace('\n', "\r\n");
    assert_eq!(layout::read(&crlf).unwrap(), layout::read(&written).unwrap());
    let again = layout::write(&crlf, &book);
    assert!(again.ends_with("```\r\n"), "{again:?}");
}

#[test]
fn the_layout_geometry_matches_0_8_2() {
    let g = golden();
    let book = layout::book(Some(&g["raw"]));
    for (i, b) in book.boards.iter().enumerate() {
        let (l, r) = layout::margins(b, i);
        same(&json!({"left": l, "right": r}), &g["margins"][i], "U_");
        let cols: Vec<Value> = layout::columns(b, i).into_iter().map(|(x, w)| json!({"x": x, "w": w})).collect();
        same(&Value::Array(cols), &g["columns"][i], "W_");
    }
    for (i, l) in ["display", "title", "body", "small", "other"].iter().enumerate() {
        let s = layout::style(&book.identity, l);
        same(&json!({"font": s.font, "size": s.size}), &g["styles"][i], "K_");
    }
    for (i, t) in [0., 0.1, 0.25, 0.5, 0.75, 0.9, 1., 1.2].iter().enumerate() {
        same(&json!(layout::ease_at(*t, &layout::EASE)), &g["eases"][i], "J_");
    }
    for (i, t) in [0.3, 0.6].iter().enumerate() {
        same(&json!(layout::ease_at(*t, &[0.42, 0., 1., 1.])), &g["easeIn"][i], "J_ easeIn");
    }
    let e3 = book.boards[0].elements.iter().find(|e| e.id == "e3").unwrap();
    for (i, t) in [None, Some(0.), Some(0.2), Some(1.), Some(2.), Some(3.)].iter().enumerate() {
        let r = layout::animate(e3, *t);
        same(&json!({"x": r.x, "y": r.y, "opacity": r.opacity}), &g["at"][i], "Y_");
    }
    let els = rects(&json!([{"id": "a", "x": 0, "y": 0, "w": 100, "h": 50}, {"id": "b", "x": 200, "y": 100, "w": 60, "h": 60}, {"id": "c", "x": 400, "y": 30, "w": 20, "h": 20}]));
    for (i, (who, x, y)) in [(2, 197., 103.), (2, 300., 300.), (0, 245., 104.)].iter().enumerate() {
        let s = layout::snap(&els, &els[*who], *x, *y, 6.);
        let mut v = json!({"x": s.x, "y": s.y});
        if let Some(gx) = s.guide_x {
            v["guideX"] = json!(gx);
        }
        if let Some(gy) = s.guide_y {
            v["guideY"] = json!(gy);
        }
        same(&v, &g["snaps"][i], "X_");
    }
    same(&rects_value(&layout::distribute(&els, 'x', None).unwrap()), &g["distrib"][0], "Z_ x");
    same(&rects_value(&layout::distribute(&els, 'y', Some(10.)).unwrap()), &g["distrib"][1], "Z_ y");
    assert_eq!(layout::distribute(&els[..2], 'x', None).unwrap_err(), g["distrib"][2]["error"].as_str().unwrap());
    let tight = rects(&json!([{"id":"a","x":0,"y":0,"w":300,"h":0},{"id":"b","x":10,"y":0,"w":300,"h":0},{"id":"c","x":20,"y":0,"w":10,"h":0}]));
    assert_eq!(layout::distribute(&tight, 'x', None).unwrap_err(), g["distrib"][3]["error"].as_str().unwrap());
}

#[test]
fn the_layout_text_flow_and_svg_match_0_8_2() {
    let g = golden();
    let measure = |s: &str| s.chars().count() as f64 * 5.;
    for (i, (s, w)) in [("", 100.), ("Bonjour le monde entier", 60.), ("Un\nDeux trois", 1000.), ("Anticonstitutionnellement", 40.), ("a  b   c", 15.), ("   Début", 30.)]
        .iter()
        .enumerate()
    {
        let (line, rest) = layout::wrap(s, *w, &measure);
        same(&json!({"line": line, "remainder": rest}), &g["wraps"][i], "$_");
    }
    let book = layout::book(Some(&g["raw"]));
    let fl = layout::flow(&book, &|s: &str, st: &Style| s.chars().count() as f64 * st.size * 0.5);
    let frames: serde_json::Map<String, Value> = fl
        .by_frame
        .iter()
        .map(|(k, f)| (k.clone(), json!({"lines": f.lines, "lineHeight": f.line_height, "font": f.font, "size": f.size})))
        .collect();
    let left: serde_json::Map<String, Value> = fl.unplaced.iter().map(|(k, n)| (k.clone(), json!(n))).collect();
    same(&json!({"byFrame": frames, "unplaced": left}), &g["flow"], "e1");
    assert_eq!(fl.by_frame.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["e1", "z", "e5", "e4"], "ordre de la Map");
    let contents: Vec<Value> = layout::contents(&book.boards).into_iter().map(|(t, p)| json!({"title": t, "page": p})).collect();
    same(&Value::Array(contents), &g["contents"], "t1");
    for i in 0..book.boards.len() {
        assert_eq!(layout::svg_body(&book, i, &fl, SvgOptions::default()), g["svg"][i].as_str().unwrap(), "i1 plan {i}");
    }
    let linked = layout::svg_body(&book, 0, &fl, SvgOptions { linked: true, at: Some(1.), preview: false });
    assert_eq!(linked, g["svgLinked"].as_str().unwrap());
    assert_eq!(layout::file_name("a1-Logo été", layout::extension("data:image/jpeg;base64,xx")), g["names"][0].as_str().unwrap());
    assert_eq!(layout::file_name(&"x".repeat(80), layout::extension("")), g["names"][1].as_str().unwrap());
    assert_eq!(layout::file_name("😀é", "png"), "--e.png", "une paire UTF-16 donne deux tirets");
    assert_eq!(layout::js(1e21), "1e+21");
    assert_eq!(layout::js(1.5e-7), "1.5e-7");
    assert_eq!(layout::js(-0.), "0");
    assert_eq!(layout::js(66.66666666666667), "66.66666666666667");
}

fn png_data() -> String {
    use base64::Engine;
    let img = image::RgbaImage::from_fn(4, 3, |x, _| image::Rgba([200, 100, 50, if x == 0 { 128 } else { 255 }]));
    let mut bytes = std::io::Cursor::new(vec![]);
    img.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes.into_inner()))
}

#[test]
fn the_layout_exports_pdf_svg_archive_and_checks() {
    use asterelle_studios::layout_pdf;
    let g = golden();
    let mut raw = g["raw"].clone();
    raw["assets"][0]["source"] = json!(png_data());
    let book = layout::book(Some(&raw));
    // Vraies polices : la largeur suit les avances de Liberation Sans (« a » = 1139/2048).
    assert!((layout_pdf::width("sans", "a", 2048.) - 1139.).abs() < 1e-9);
    assert!(layout_pdf::width("mono", "iiii", 10.) == layout_pdf::width("mono", "WWWW", 10.), "Liberation Mono est à chasse fixe");
    let pdf = layout_pdf::printable(&book).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.starts_with("%PDF-1.7") && text.trim_end().ends_with("%%EOF"));
    assert_eq!(text.matches("/Type /Page ").count(), 3, "une page par plan");
    assert!(text.contains("/TrimBox [9 9 57 3609]"), "fond perdu de 12 px = 9 pt");
    assert!(text.contains("/FontFile2") && text.contains("/SMask"));
    // Une image illisible donne le message de 0.8.2.
    let mut broken = raw.clone();
    broken["assets"][0]["source"] = json!("data:image/png;base64,iVBORw0KGgo=");
    assert_eq!(layout_pdf::printable(&layout::book(Some(&broken))).unwrap_err(), layout_pdf::IMAGE_ERROR);
    let fl = layout_pdf::flow(&book);
    let svg = layout::svg_file(&book, 1, &fl, false);
    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"600\" height=\"800\" viewBox=\"0 0 600 800\">"));
    assert!(svg.contains(">Sommaire</text>") && svg.ends_with("</svg>"));
    let zip = layout::archive(&book, &fl).unwrap();
    let names = String::from_utf8_lossy(&zip);
    for n in ["1-Couverture.svg", "2-Page-2.svg", "3-Page-3.svg", "Assets/a1-Logo.png", "Mise en page.json"] {
        assert!(names.contains(n), "{n} manque dans l'archive");
    }
    let checks = layout::checks(&book, &fl);
    assert_eq!((checks[0].width, checks[0].height, checks[0].bleed), (16.93, 1270., 3.18));
    assert_eq!(checks[0].outside, 5, "e1, e3, e4, e5 et la ligne dépassent les 64 px du plan");
    assert_eq!(checks[0].missing, 0);
    assert_eq!(checks[2].outside, 1);
    assert_eq!(checks[0].fonts, ["Liberation Mono", "Liberation Sans"]);
    if let Ok(dir) = std::env::var("ASTERELLE_LAYOUT_PDF") {
        std::fs::write(format!("{dir}/layout.pdf"), &pdf).unwrap();
    }
}

#[test]
fn the_layout_forms_keep_0_8_2_rules_and_messages() {
    use layout::Command;
    let mut n = 0;
    let mut id = || {
        n += 1;
        format!("id{n}")
    };
    let f = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect::<Vec<_>>();
    let cmd = |op, target, fields: &'static [(String, String)], remove| Command { op, target, board: "first-board", object: "", checked: &[], fields, remove };
    let book = layout::Book::default();
    let leak = |v: Vec<(String, String)>| -> &'static [(String, String)] { Box::leak(v.into_boxed_slice()) };
    // Plan : le dernier ne part pas, un nom vide est refusé, les dimensions sont bornées.
    // 0.8.2 tire l’identifiant avant de valider : le refus ci-dessous consomme id1.
    assert_eq!(layout::apply(&book, &cmd("board", "first-board", leak(vec![]), true), &mut id).unwrap_err(), "Un document doit garder au moins un plan de travail.");
    assert_eq!(layout::apply(&book, &cmd("board", "", leak(f(&[("name", " ")])), false), &mut id).unwrap_err(), "Choisis un nom de plan de travail.");
    let out = layout::apply(&book, &cmd("board", "", leak(f(&[("name", "Verso"), ("width", "10"), ("mode", "spread")])), false), &mut id).unwrap();
    assert_eq!((out.book.boards[1].width, out.board.as_deref()), (64., Some("id2")));
    // Élément : nom obligatoire, opacité en pourcentage.
    let empty = leak(f(&[("name", ""), ("type", "text")]));
    assert_eq!(layout::apply(&out.book, &cmd("object", "", empty, false), &mut id).unwrap_err(), "Renseigne le nom de l’élément.");
    let out = layout::apply(&out.book, &cmd("object", "", leak(f(&[("name", "Bloc"), ("opacity", "40"), ("x", "12.6")])), false), &mut id).unwrap();
    let el = &out.book.boards[0].elements[0];
    assert_eq!((el.opacity, el.x, el.name.as_str()), (0.4, 13., "Bloc"));
    // Image clé : élément requis, pas deux au même instant, préréglage de courbe.
    let key = leak(f(&[("time", "1.5"), ("x", "0"), ("y", "0"), ("opacity", "100"), ("curve", "linear")]));
    assert_eq!(layout::apply(&out.book, &cmd("key", "", key, false), &mut id).unwrap_err(), "Choisis un élément dans le plan.");
    let with = |c: Command<'static>, o: &'static str| Command { object: o, ..c };
    let el_id: &'static str = Box::leak(el.id.clone().into_boxed_str());
    let out = layout::apply(&out.book, &with(cmd("key", "", key, false), el_id), &mut id).unwrap();
    assert_eq!(out.book.boards[0].elements[0].keys[0].ease, [0., 0., 1., 1.]);
    assert_eq!(layout::apply(&out.book, &with(cmd("key", "", key, false), el_id), &mut id).unwrap_err(), "Il y a déjà une image clé à cet instant.");
    // Durée : garde les images clés ; marqueur : nom obligatoire.
    assert_eq!(
        layout::apply(&out.book, &cmd("duration", "", leak(f(&[("duration", "1")])), false), &mut id).unwrap_err(),
        "La durée doit garder les marqueurs et les images clés."
    );
    assert_eq!(layout::apply(&out.book, &cmd("marker", "", leak(f(&[("name", " ")])), false), &mut id).unwrap_err(), "Indique un nom. La séquence accepte 60 marqueurs.");
    // Texte chaîné retiré : les cadres qui le suivaient sont libérés.
    let out = layout::apply(&out.book, &cmd("story", "", leak(f(&[("name", "Article"), ("body", "Un texte")])), false), &mut id).unwrap();
    let story: &'static str = Box::leak(out.book.stories[0].id.clone().into_boxed_str());
    let target: &'static str = Box::leak(out.book.boards[0].elements[0].id.clone().into_boxed_str());
    let out = layout::apply(&out.book, &cmd("object", target, leak(f(&[("name", "Bloc"), ("type", "text"), ("flow", story)])), false), &mut id).unwrap();
    assert_eq!(out.book.boards[0].elements[0].flow, story);
    let out = layout::apply(&out.book, &cmd("story", story, leak(vec![]), true), &mut id).unwrap();
    assert!(out.book.stories.is_empty() && out.book.boards[0].elements[0].flow.is_empty());
    // Sommaire : ajouté en tête une fois, puis seulement affiché.
    let first = layout::add_contents(&out.book, "first-board", &mut id).unwrap().unwrap();
    assert_eq!(first.book.boards[0].content, "contents");
    assert_eq!(layout::add_contents(&first.book, "first-board", &mut id).unwrap().unwrap_err(), first.book.boards[0].id);
    // Image liée trop lourde ou d'un autre format.
    assert_eq!(layout::link_image(&first.book, "first-board", "x.png", &"a".repeat(900_001), &mut id).unwrap_err(), "Choisis une image plus légère.");
    assert!(layout::data_url(b"GIF89a....").is_none());
}
