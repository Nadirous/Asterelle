//! Correspondances : portage de `natif/os/renderer/matches.mjs` (branche `codex/asterelle-os`).
//!
//! Rapprochements privés, calculés à partir des textes ouverts. Les mots partagés restent
//! distincts des liens Markdown écrits : une note déjà liée n’est jamais proposée.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::memory::{MAX_FILES, Memory, Row, natural_fr, plain, strip, title};

static COMMON: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "dans pour avec sans depuis sous mais quand alors aussi quand plus cette apres comme avant rien tout tous tous toute toutes chez deja sont leur leurs elles tres plus puis etre fait fait faire entre afin vers note notes liens sujet jour titre ajout exemple fichier reference references voir sources texte autres autre ici suite points idee idees documents liste travail par quoi dont vous nous cette celui ceux sera faut faire prochaine quel comment bien chaque dire fois"
        .split(' ')
        .collect()
});
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}][\p{L}0-9'-]{3,48}").unwrap());
static WIKI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]]+\]\]").unwrap());

/// Vocabulaire d’une note, dans l’ordre de lecture : mot → poids (3 pour le titre, 1 pour le texte).
fn vocabulary(row: &Row) -> (Vec<(String, u32)>, HashMap<String, usize>) {
    let mut words: Vec<(String, u32)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut add = |text: &str, boost: u32| {
        for m in WORD.find_iter(&strip(text)) {
            let mut token = m.as_str();
            for p in ["d'", "l'"] {
                if let Some(rest) = token.strip_prefix(p) {
                    token = rest;
                    break;
                }
            }
            let token = token.trim_end_matches(['-', '\'']);
            let token = if token.chars().count() >= 5 && token.ends_with('s') { &token[..token.len() - 1] } else { token };
            if token.chars().count() < 4 || COMMON.contains(token) {
                continue;
            }
            match at.get(token) {
                Some(&i) => words[i].1 = words[i].1.max(boost),
                None => {
                    at.insert(token.to_owned(), words.len());
                    words.push((token.to_owned(), boost));
                }
            }
            if words.len() >= 96 {
                break;
            }
        }
    };
    add(&row.title, 3);
    let head = String::from_utf16_lossy(&row.note.text.encode_utf16().take(2000).collect::<Vec<u16>>());
    add(&plain(&WIKI.replace_all(&head, " ")), 1);
    (words, at)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub path: String,
    pub weight: f64,
    /// Mots partagés qui justifient la correspondance.
    pub reasons: Vec<String>,
}

/// `suggestions` : huit notes au plus, non liées, qui partagent des mots rares avec `path`.
/// `stop` est consulté à chaque note : la recherche s’interrompt sans résultat partiel.
pub fn suggestions(m: &Memory, path: &str, stop: &dyn Fn() -> bool) -> Vec<Suggestion> {
    let Some(row) = m.get(path) else { return Vec::new() };
    let (reference_words, reference_at) = vocabulary(row);
    if reference_words.is_empty() {
        return Vec::new();
    }
    let reference = |w: &str| reference_at.get(w).map(|&i| reference_words[i].1);
    let mut frequencies: HashMap<String, usize> = HashMap::new();
    let mut hits: Vec<(&Row, Vec<(String, u32)>)> = Vec::new();
    let mut scanned = 0usize;
    for &i in &m.recent {
        if stop() {
            return Vec::new();
        }
        let candidate = &m.rows[i];
        let (words, _) = vocabulary(candidate);
        let mut matches = Vec::new();
        for (w, score) in words {
            let Some(r) = reference(&w) else { continue };
            *frequencies.entry(w.clone()).or_default() += 1;
            matches.push((w, r + score));
        }
        if !matches.is_empty() && candidate.path() != path && !m.linked(path, candidate.path()) {
            hits.push((candidate, matches));
        }
        scanned += 1;
    }
    if stop() {
        return Vec::new();
    }
    let ceiling = 3f64.max(scanned as f64 * 0.55);
    let mut picked: Vec<(&Row, f64, Vec<String>)> = Vec::new();
    for (candidate, matches) in hits {
        let mut terms: Vec<(String, f64)> = matches
            .into_iter()
            .filter(|(w, _)| frequencies[w] as f64 <= ceiling)
            .map(|(w, weight)| {
                let rank = weight as f64 * (1.0 + (scanned as f64 / frequencies[&w] as f64).ln());
                (w, rank)
            })
            .collect();
        terms.sort_by(|a, b| b.1.total_cmp(&a.1));
        terms.truncate(4);
        if terms.is_empty() {
            continue;
        }
        let same = if candidate.group == row.group { 1.0 } else { 1.24 };
        let weight = terms.iter().map(|t| t.1).sum::<f64>() * same;
        picked.push((candidate, weight, terms.into_iter().map(|t| t.0).collect()));
    }
    picked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| natural_fr(&a.0.title, &b.0.title)));
    picked.into_iter().take(8).map(|(r, weight, reasons)| Suggestion { path: r.path().to_owned(), weight, reasons }).collect()
}

/// Dossier de la Mémoire : les notes citées sous « Documents à consulter ».
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub path: String,
    pub title: String,
    pub paths: Vec<String>,
    pub missing: Vec<String>,
    pub valid: bool,
}

static DOC_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-\s+\[\[([^\]|#]+)(?:\|[^\]]+)?\]\]\s*$").unwrap());

/// `readGroup` : relu à partir des seuls liens explicites de la section, jamais des consignes.
pub fn read_group(m: &Memory, path: &str) -> Option<Group> {
    let row = m.get(path)?;
    if !path.starts_with("Mémoire/Dossiers/") {
        return None;
    }
    let body: String = String::from_utf16_lossy(&row.note.text.encode_utf16().take(20_000).collect::<Vec<u16>>());
    let mut refs: Vec<String> = Vec::new();
    let mut inside = false;
    for line in body.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if !inside {
            inside = line.trim_end() == "## Documents à consulter";
            continue;
        }
        if line.starts_with("## ") {
            break;
        }
        if let Some(c) = DOC_LINE.captures(line) {
            let target = &c[1];
            let target = target.strip_suffix(".md").or_else(|| target.strip_suffix(".MD")).unwrap_or(target);
            let full = format!("{target}.md");
            if !refs.contains(&full) {
                refs.push(full);
            }
        }
        if refs.len() > MAX_FILES {
            break;
        }
    }
    let missing = refs.iter().filter(|p| m.get(p).is_none()).cloned().collect();
    Some(Group { path: path.to_owned(), title: title(path), valid: !refs.is_empty() && refs.len() <= MAX_FILES, paths: refs, missing })
}

/// Une page bornée d’un itinéraire, même long de plusieurs milliers de notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub start: usize,
    pub end: usize,
    pub before: Option<usize>,
    pub after: Option<usize>,
}

/// `itinerary` : page de `size` (1 à 32, 16 par défaut) qui contient `offset`.
pub fn itinerary(len: usize, offset: i64, size: usize) -> Page {
    let n = if size == 0 { 16 } else { size.min(32) };
    let last = len.saturating_sub(1) as i64;
    let start = (offset.min(last).max(0) as usize) / n * n;
    let end = (start + n).min(len);
    Page { start, end, before: (start > 0).then(|| start - n), after: (len > start + n).then_some(start + n) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{Note, search};

    const P: &str = "Cours/Éclipse.md";
    const Q: &str = "Jeu/Cartes.md";
    const R: &str = "Sciences/Distance.md";
    const GROUP: &str = "Mémoire/Dossiers/Optique.md";

    fn note(path: &str, text: &str) -> Note {
        Note { path: path.into(), text: text.into(), ..Default::default() }
    }

    fn memory() -> Memory {
        Memory::new(
            vec![
                note(P, "Ombres de la lentille. [[Jeu/Cartes]]"),
                note(Q, "Les ombres éclairent le plateau."),
                note(R, "Lentille et astronomie."),
                note(GROUP, "## Documents à consulter\r\n\r\n- [[Cours/Éclipse]]\r\n- [[Jeu/Cartes]]\r\n\r\n## Travail demandé\r\n- [[Autre]]"),
                note("Studio/Montage.md", "film"),
                note("Budget.md", "Prix"),
            ],
            &[(P.into(), R.into())],
        )
    }

    #[test]
    fn local_matches_are_justified_and_skip_linked_notes() {
        let m = memory();
        let results = suggestions(&m, P, &|| false);
        assert_eq!(results.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), [Q]);
        assert_eq!(results[0].reasons, ["ombre"]);
        assert!(suggestions(&m, P, &|| true).is_empty());
        assert!(suggestions(&m, "inconnu", &|| false).is_empty());
    }

    #[test]
    fn group_is_read_from_explicit_links_only() {
        let m = memory();
        let entry = read_group(&m, GROUP).unwrap();
        assert_eq!(entry.paths, [P, Q]);
        assert!(entry.valid);
        assert!(entry.missing.is_empty());
        assert_eq!(read_group(&m, P), None);
        let alone = Memory::new(vec![m.get(GROUP).unwrap().note.clone()], &[]);
        assert_eq!(read_group(&alone, GROUP).unwrap().missing, [P, Q]);
    }

    #[test]
    fn ten_thousand_steps_stay_reachable_by_bounded_pages() {
        let page = itinerary(10_000, 160, 16);
        assert_eq!((page.start, page.end - page.start), (160, 16));
        assert_eq!(page.before, Some(144));
        assert_eq!(page.after, Some(176));
        assert_eq!(itinerary(10_000, 1_000_000_000, 16).after, None);
        assert_eq!(itinerary(10_000, -1, 16).before, None);
    }

    #[test]
    fn filters_tell_root_files_and_grammar_words_apart() {
        let m = memory();
        assert_eq!(search(&m, "dossier:.", 12).iter().map(|r| r.path()).collect::<Vec<_>>(), ["Budget.md"]);
        assert!(search(&m, "questceque", 12).is_empty());
        assert!(search(&m, "explique", 12).is_empty());
    }
}
