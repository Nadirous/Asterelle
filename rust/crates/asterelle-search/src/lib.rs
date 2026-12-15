use serde::{Deserialize, Serialize};
pub mod graph;
pub mod markdown;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};


#[derive(Deserialize)]
pub struct Note {
    path: String,
    text: String,
}

pub struct Entry {
    title: String,
    path: String,
    text: String,
}

impl Entry {
    /// Entrée indexée pour un chemin et un texte (pliés une fois pour toutes).
    pub fn new(path: &str, text: &str) -> Self {
        Self::from(Note { path: path.to_owned(), text: text.to_owned() })
    }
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
pub struct Hit {
    index: usize,
    score: usize,
}

impl Hit {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn score(&self) -> usize {
        self.score
    }
}

/// Meilleurs résultats d’abord ; à score égal, l’ordre d’origine (souvent le plus récent).
pub fn search_top(entries: &[Entry], query: &str, limit: usize) -> Vec<Hit> {
    let mut hits = search(entries, query);
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    hits.truncate(limit);
    hits
}

/// Minuscules sans accents, pour comparer « Éclairage » et « eclairage ».
pub fn fold(value: &str) -> String {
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

pub fn search(entries: &[Entry], query: &str) -> Vec<Hit> {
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
                if !entry.path.contains(word) && !entry.text.contains(word) {
                    return None;
                }
                score += if entry.title.starts_with(word) {
                    8
                } else if entry.title.contains(word) {
                    4
                } else if entry.path.contains(word) {
                    2
                } else {
                    1
                };
            }
            Some(Hit { index, score })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_title_matches_first_and_limits() {
        let entries = [
            Entry::new("Cours/Notes.md", "Une idée sur l’optique."),
            Entry::new("Cours/Optique.md", "Lumière et lentilles."),
            Entry::new("Journal/Optique du soir.md", "Rien."),
        ];
        let top = search_top(&entries, "optique", 2);
        assert_eq!(top.iter().map(Hit::index).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(fold("Éclairage"), "eclairage");
    }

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
        let greek = [entry("Dossier/ΟΣ.md", "Sans occurrence")];
        assert!(search(&greek, "ος").is_empty());
    }
}
