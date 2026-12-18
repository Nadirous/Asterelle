//! Témoins du cahier de devoirs : mêmes sorties que 0.8.2 (`tools/homework-golden.mjs`).

use asterelle_studios::homework::{self, Fields};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/homework-0.8.2.json")).unwrap()
}

fn fields(v: &Value) -> Fields {
    let mut out = vec![];
    for (k, v) in v.as_object().unwrap() {
        match v {
            Value::Array(a) => out.extend(a.iter().map(|x| (k.clone(), x.as_str().unwrap().to_owned()))),
            _ => out.push((k.clone(), v.as_str().unwrap().to_owned())),
        }
    }
    Fields(out)
}

#[test]
fn the_homework_book_replays_commands_like_0_8_2() {
    let g = golden();
    let today = g["today"].as_str().unwrap();
    let mut book = homework::read("# Devoirs\n").unwrap();
    let mut n = 0;
    let mut make_id = || {
        n += 1;
        format!("h{n}")
    };
    for (i, step) in g["steps"].as_array().unwrap().iter().enumerate() {
        let r = homework::apply(&book, step["op"].as_str().unwrap(), &fields(&step["fields"]), today, &mut make_id);
        let got = match r {
            Ok((b, id)) => {
                book = b;
                json!({ "id": id })
            }
            Err(e) => json!({ "error": e }),
        };
        assert_eq!(got, step["result"], "étape {i} : {}", step["op"]);
    }
    let mut expected = g["book"].clone();
    expected["works"][0].as_object_mut().unwrap().remove("practice");
    assert_eq!(book, expected);
}

#[test]
fn the_homework_block_is_written_and_read_back_like_0_8_2() {
    let g = golden();
    let book = &g["book"];
    let mut raw = book.clone();
    raw["works"][0]["practice"] = json!({
        "hints": [{"id": " a ", "title": " Indice 1 ", "body": "Pense au déterminisme."}],
        "reasons": [],
        "examples": [{"id": "e", "title": "Esclave", "body": "Contre-exemple", "type": "zz"}],
        "arguments": [{"id": "g", "title": "Partie 1", "evidence": "Spinoza", "source": "Éthique", "draft": "Brouillon"}],
        "rephrase": {"points": ["liberté et déterminisme", "", "choix conscient"], "answer": "La liberté suppose un choix conscient face au déterminisme."},
        "lab": {"question": "Q", "bogus": "x"},
        "drafts": {"original": "A"}
    });
    let written = homework::write("# Devoirs\n\nNotes.\n", &raw).unwrap();
    assert_eq!(written, g["written"].as_str().unwrap());
    let reread = homework::read(&written).unwrap();
    assert_eq!(reread, g["reread"]);
    let crlf = homework::write(&written.replace('\n', "\r\n"), &reread).unwrap();
    assert_eq!(crlf, g["crlf"].as_str().unwrap());
    assert_eq!(homework::read("```asterelle-homework\n{\"version\":1"), None);
    assert_eq!(homework::read("```asterelle-homework\n{\"version\":2,\"works\":[]}\n```\n"), None);
    assert_eq!(homework::read("# Devoirs\n"), Some(homework::empty()));
    assert!(homework::write("```asterelle-homework\n{", &homework::empty()).is_err());
}

#[test]
fn practice_rubric_and_statement_helpers_match_0_8_2() {
    let g = golden();
    let errors: Vec<Value> = [
        json!({"hints": [{"id": "a", "title": "x"}]}),
        json!({"hints": [{"id": "a", "title": "x", "body": "b"}, {"id": "a", "title": "y", "body": "c"}]}),
        json!({"reasons": [{"id": "r", "title": "x", "body": "b"}]}),
        json!({"examples": [{"id": "", "title": "x"}]}),
    ]
    .iter()
    .map(|p| json!({ "error": homework::practice(p).unwrap_err() }))
    .collect();
    assert_eq!(json!(errors), g["practiceErrors"]);

    let statement = g["statement"].as_str().unwrap();
    assert_eq!(json!(homework::candidates(statement)), g["candidates"]);

    let rubric: Vec<Value> = ["", "A\t1\tB", "Critère\tPoints"].iter().map(|c| json!({ "error": homework::rubric(c).unwrap_err() })).collect();
    assert_eq!(json!(rubric), g["rubricErrors"]);

    let book = &g["book"];
    let plan: Vec<Value> = book["works"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            json!(
                homework::plan(w)
                    .into_iter()
                    .map(|(mut s, on)| {
                        s["on"] = json!(on);
                        s
                    })
                    .collect::<Vec<_>>()
            )
        })
        .collect();
    assert_eq!(json!(plan), g["plan"]);
    let weeks: Vec<Value> = homework::weeks(book).into_iter().map(|w| json!({"monday": w.monday, "minutes": w.minutes, "works": w.works})).collect();
    assert_eq!(json!(weeks), g["weeks"]);
    let durations: Vec<String> = [0, 5, 60, 61, 125, 600].into_iter().map(homework::duration).collect();
    assert_eq!(json!(durations), g["durations"]);

    let points = ["liberté et déterminisme".to_owned(), "choix conscient des actes".to_owned()];
    let found: Vec<Value> = homework::rephrase(&points, "La liberté suppose un choix conscient face au déterminisme.")
        .into_iter()
        .map(|p| json!({"point": p.point, "present": p.present, "total": p.total, "found": p.found}))
        .collect();
    assert_eq!(json!(found), g["rephrase"]);
}
