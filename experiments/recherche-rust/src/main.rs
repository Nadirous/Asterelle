use serde::{Deserialize, Serialize};
use std::io;
use std::time::Instant;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Deserialize)]
struct Note {
    path: String,
    text: String,
}

#[derive(Deserialize)]
struct Benchmark {
    notes: Vec<Note>,
    queries: Vec<String>,
}

struct Entry {
    title: String,
    path: String,
    text: String,
}

impl From<Note> for Entry {
    fn from(note: Note) -> Self {
        let filename = note.path.rsplit('/').next().unwrap_or(&note.path);
        let title = match filename.rsplit_once('.') {
            Some((name, extension)) if extension.eq_ignore_ascii_case("md") => name,
            _ => filename,
        };
        Self {
            title: fold(title),
            path: fold(&note.path),
            text: fold(&note.text),
        }
    }
}

#[derive(Debug, PartialEq, Serialize)]
struct Hit {
    index: usize,
    score: usize,
}

#[derive(Serialize)]
struct Measurements {
    index_ms: f64,
    query_ms: Vec<f64>,
    results: Vec<Vec<Hit>>,
}

fn fold(value: &str) -> String {
    value
        .nfc()
        .collect::<String>()
        .to_lowercase()
        .nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .collect()
}

fn js_whitespace(letter: char) -> bool {
    match letter {
        '\u{0085}' => false,
        '\u{feff}' => true,
        letter => letter.is_whitespace(),
    }
}

fn search(entries: &[Entry], query: &str) -> Vec<Hit> {
    let folded = fold(query);
    let words: Vec<_> = folded
        .split(js_whitespace)
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let mut score = 0;
            for word in &words {
                score += if entry.title.starts_with(word) {
                    8
                } else if entry.title.contains(word) {
                    4
                } else if entry.path.contains(word) {
                    2
                } else if entry.text.contains(word) {
                    1
                } else {
                    return None;
                };
            }
            Some(Hit { index, score })
        })
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Benchmark { notes, queries } = serde_json::from_reader(io::stdin().lock())?;
    let started = Instant::now();
    let entries: Vec<_> = notes.into_iter().map(Entry::from).collect();
    let index_ms = started.elapsed().as_secs_f64() * 1_000.0;
    let mut measurements = Measurements {
        index_ms,
        query_ms: Vec::new(),
        results: Vec::new(),
    };
    for query in &queries {
        let started = Instant::now();
        let hits = search(&entries, query);
        measurements
            .query_ms
            .push(started.elapsed().as_secs_f64() * 1_000.0);
        measurements.results.push(hits);
    }
    serde_json::to_writer(io::stdout().lock(), &measurements)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_accented_partial_terms_and_title_weights() {
        let entry = |path: &str, text: &str| {
            Entry::from(Note {
                path: path.to_owned(),
                text: text.to_owned(),
            })
        };
        let entries = [
            entry("Projets/Éclairage.MD", "La lumière du jardin."),
            entry("Équipe/Plan.md", "L'e\u{301}clairage et sa lumie\u{300}re."),
            entry("Projets/Plan.md", "Un nouvel éclairage."),
        ];
        assert_eq!(
            search(&entries, "eclair\u{feff}LUMI"),
            [Hit { index: 0, score: 9 }, Hit { index: 1, score: 2 },]
        );
        assert!(search(&entries, " ").is_empty());
    }
}
