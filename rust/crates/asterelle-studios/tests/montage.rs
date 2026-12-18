//! Carnet de montage comparé au vrai code de la 0.8.2 (fixtures/montage-0.8.2.cjs).

use asterelle_studios::montage::{self, Book, Kind, Segment};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/montage-0.8.2.json")).unwrap()
}

fn res<T: Into<Value>, E: ToString>(r: Result<T, E>) -> Value {
    match r {
        Ok(v) => json!({ "ok": v.into() }),
        Err(e) => json!({ "err": e.to_string() }),
    }
}

fn seg_json(s: &[Segment]) -> Value {
    s.iter().map(|s| json!({ "start": s.start, "end": s.end, "title": s.title })).collect()
}

fn book_text() -> String {
    let book = json!({
        "version": 1,
        "shots": [{ "id": "p1", "title": "  Plan large\nde la scène ", "length": 5000, "place": "Toit", "keywords": "aube, ville" }, { "id": "p2", "title": "Gros plan", "length": 2000 }],
        "markers": [{ "id": "m2", "title": "Refrain", "at": 45000 }, { "id": "m1", "title": "Intro <début> & co", "at": 0 }],
        "cuts": [{ "id": "c1", "title": "Début", "start": 0, "end": 10000, "variant": "A" }, { "id": "c2", "title": "Fin", "start": 20000, "end": 30000, "variant": "X" }],
        "subtitles": [{ "id": "s1", "title": "Bonjour", "start": 1000, "end": 4000 }, { "id": "s2", "title": "Au revoir", "start": 21000, "end": 25000 }, { "id": "s3", "title": "Hors coupe", "start": 15000, "end": 16000 }],
    });
    format!("# Montage\r\n\r\n```asterelle-montage\r\n{book}\r\n```\r\n")
}

#[test]
fn times_and_paths_match_the_0_8_2() {
    let g = golden();
    assert_eq!(montage::book_path("Projets/Montage vidéo/Clip"), g["path"]);
    let seconds: Vec<Value> = ["12.5", " 3 ", "0", "86400", "86401", "-1", "abc", "", "1.0004"].iter().map(|s| res(montage::seconds(s))).collect();
    assert_eq!(Value::from(seconds), g["seconds"]);
    let times: Vec<String> = [0, 999, 61001, 3_600_000 + 2 * 60000 + 3004, 86_400_000].iter().map(|t| montage::clock(*t)).collect();
    assert_eq!(json!(times), g["times"]);
    assert_eq!(montage::seconds("12,5"), Ok(12500), "virgule française acceptée");
}

#[test]
fn books_are_read_and_written_like_the_0_8_2() {
    let g = golden();
    assert_eq!(Book::parse("# Montage\n").unwrap().to_json(), g["empty"]);
    let mut book = Book::parse(&book_text()).unwrap();
    assert_eq!(book.to_json().to_string(), g["parsed"].as_str().unwrap());
    book.add_marker("m3", "Pont", 60000).unwrap();
    assert_eq!(book.write_into(&book_text()), g["written"].as_str().unwrap());
    assert_eq!(book.write_into("# Montage\n"), g["appended"].as_str().unwrap());
    assert_eq!(book.add_marker("m4", "Encore", 60000), Err(montage::MARKER_TAKEN));
    for (i, bad) in g["bad"].as_array().unwrap().iter().enumerate() {
        let text = [
            "```asterelle-montage\n{\"version\":2,\"shots\":[],\"markers\":[]}\n```",
            "```asterelle-montage\n{abc\n```",
            "```asterelle-montage\n{\"version\":1,\"shots\":[],\"markers\":[{\"id\":\"a\",\"title\":\"x\",\"at\":1},{\"id\":\"b\",\"title\":\"y\",\"at\":1}]}\n```",
            "```asterelle-montage\n{\"version\":1,\"shots\":[{\"id\":\"a\",\"title\":\"x\",\"length\":0}],\"markers\":[]}\n```",
            "```asterelle-montage\n{\"version\":1,\"shots\":[],\"markers\":[],\"cuts\":[{\"id\":\"a\",\"title\":\"x\",\"start\":5,\"end\":5}]}\n```",
        ][i];
        assert_eq!(res(Book::parse(text).map(|b| b.to_json())), *bad, "{text}");
    }
    let errors = vec![
        res(montage::shot(&json!({ "id": "a", "title": " " })).map(|_| ())),
        res(montage::shot(&json!({ "id": "a", "title": "x", "length": 1.5 })).map(|_| ())),
        res(montage::span(&json!({ "id": "a", "title": "x", "start": 4, "end": 2 }), Kind::Cuts).map(|_| ())),
    ];
    assert_eq!(Value::from(errors), g["shotErrors"]);
}

#[test]
fn exports_match_the_0_8_2() {
    let g = golden();
    let mut book = Book::parse(&book_text()).unwrap();
    book.add_marker("m3", "Pont", 60000).unwrap();
    assert_eq!(montage::chapters(&book.markers, 90000).unwrap(), g["chapters"].as_str().unwrap());
    assert_eq!(Value::from(vec![res(montage::chapters(&[], 1000)), res(montage::chapters(&book.markers, 50000))]), g["chapterErrors"]);
    let a = montage::segments(&book, "A", 60000).unwrap();
    let subset = |v: &Value| -> Value { v.as_array().unwrap().iter().map(|c| json!({ "start": c["start"], "end": c["end"], "title": c["title"] })).collect() };
    assert_eq!(seg_json(&a), subset(&g["cutsA"]));
    let none = Book { cuts: Some(vec![]), ..book.clone() };
    assert_eq!(seg_json(&montage::segments(&none, "A", 60000).unwrap()), g["cutsNone"]);
    let errs = vec![res(montage::segments(&book, "B", 60000).map(|s| seg_json(&s))), res(montage::segments(&book, "A", 5000).map(|s| seg_json(&s)))];
    assert_eq!(Value::from(errs), g["cutErrors"]);
    assert_eq!(montage::total(&a), g["total"]);
    let subs = book.list(Kind::Subtitles).to_vec();
    let cuts: Vec<Segment> = book.list(Kind::Cuts).iter().map(|c| Segment { start: c.start, end: c.end, title: c.title.clone() }).collect();
    assert_eq!(montage::subtitles_vtt(&subs, &cuts).unwrap(), g["subtitles"].as_str().unwrap());
    assert_eq!(Value::from(vec![res(montage::subtitles_vtt(&[], &cuts)), res(montage::subtitles_vtt(&subs[2..], &cuts))]), g["subtitleErrors"]);
}

#[test]
fn transcripts_and_word_cuts_match_the_0_8_2() {
    let g = golden();
    let srt = "\u{feff}1\r\n00:00:01,000 --> 00:00:02,500\r\nBonjour <i>à tous</i>\r\n\r\nNOTE rien\r\n00:00:09.000 --> 00:00:10.000\r\nignoré\r\n\r\n2\r\n00:03.000 --> 00:04.000 align:start\r\nDeuxième\r\nligne\r\n\r\n3\r\n00:00:05,000 --> 00:00:05,000\r\nvide\r\n";
    let lines: Vec<Value> = montage::transcript(srt).unwrap().iter().map(|s| json!({ "id": s.id, "start": s.start, "end": s.end, "title": s.title })).collect();
    assert_eq!(Value::from(lines), g["transcript"]);
    assert_eq!(res(montage::transcript("pas de temps").map(|_| ())), g["transcriptError"]);
    let mut book = Book::parse(&book_text()).unwrap();
    book.add_marker("m3", "Pont", 60000).unwrap();
    let a = montage::segments(&book, "A", 60000).unwrap();
    let mut n = 0;
    let removed = montage::cut_words(&a, &[(2000, 3000), (2500, 4000), (9000, 12000)], "A", || {
        n += 1;
        format!("x{n}")
    })
    .unwrap();
    let removed: Vec<Value> = removed.iter().map(|s| json!({ "id": s.id, "title": s.title, "start": s.start, "end": s.end, "variant": s.variant })).collect();
    assert_eq!(Value::from(removed), g["removed"]);
    let cuts: Vec<Segment> = book.list(Kind::Cuts).iter().map(|c| Segment { start: c.start, end: c.end, title: c.title.clone() }).collect();
    let fresh = || "y".to_owned();
    let errs =
        vec![res(montage::cut_words(&cuts, &[], "A", fresh).map(|_| ())), res(montage::cut_words(&cuts[..1], &[(50000, 51000)], "A", fresh).map(|_| ()))];
    assert_eq!(Value::from(errs), g["removeErrors"]);
}
