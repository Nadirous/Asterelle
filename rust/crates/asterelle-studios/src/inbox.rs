//! Règles de tri des captures (`inbox-rules.mjs`), sous la clé `inbox-rules:<coffre>`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

pub const DEFAULT: &str = "Boîte de réception";
pub const MAX_RULES: usize = 40;
pub const MAX_TERMS: usize = 240;
pub const INCOMPLETE: &str = "Renseigne une règle avec des mots et un dossier.";

/// Une capture qui contient tous les `terms` part dans `folder`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub terms: String,
    pub folder: String,
}

fn fold(text: &str) -> String {
    text.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// Dossier du coffre écrit proprement : pas de partie vide, cachée ou interdite sous Windows.
pub fn safe_folder(folder: &str) -> bool {
    folder.chars().count() <= 280
        && folder
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(['.', ' ']) && !part.chars().any(|c| c.is_control() || r#"<>:"|?*\"#.contains(c)))
}

/// Règles lisibles parmi ce qui est enregistré ; le reste est ignoré.
pub fn clean(stored: &Value) -> Vec<Rule> {
    let rows = stored.as_array().map_or(&[][..], Vec::as_slice);
    rows.iter()
        .take(MAX_RULES)
        .filter_map(|row| serde_json::from_value::<Rule>(row.clone()).ok())
        .filter(|r| !r.terms.trim().is_empty() && r.terms.chars().count() <= MAX_TERMS && safe_folder(&r.folder))
        .collect()
}

fn words(terms: &str) -> Vec<String> {
    fold(terms).split(',').map(|w| w.trim().to_owned()).filter(|w| !w.is_empty()).collect()
}

/// Dossier d’une capture : la première règle dont tous les mots s’y trouvent, sinon la boîte.
pub fn folder<'a>(rules: &'a [Rule], text: &str) -> &'a str {
    let text = fold(text);
    rules
        .iter()
        .find(|r| {
            let words = words(&r.terms);
            !words.is_empty() && words.iter().all(|w| text.contains(w))
        })
        .map_or(DEFAULT, |r| &r.folder)
}

pub fn add(rules: &mut Vec<Rule>, terms: &str, folder: &str) -> Result<(), String> {
    let terms = terms.trim();
    if rules.len() >= MAX_RULES {
        return Err(format!("{MAX_RULES} règles au plus. Retire celle qui ne sert plus."));
    }
    if words(terms).is_empty() || terms.chars().count() > MAX_TERMS || !safe_folder(folder) {
        return Err(INCOMPLETE.into());
    }
    rules.push(Rule { id: uuid::Uuid::new_v4().to_string(), terms: terms.to_owned(), folder: folder.to_owned() });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn captures_follow_the_first_rule_whose_words_all_match() {
        let mut rules = vec![];
        add(&mut rules, " élève, Maths ", "Cours/Maths").unwrap();
        add(&mut rules, "maths", "Révisions").unwrap();
        assert_eq!(folder(&rules, "MATHS : l’ELEVE révise"), "Cours/Maths");
        assert_eq!(folder(&rules, "Exercices de maths"), "Révisions");
        assert_eq!(folder(&rules, "Acheter du pain"), DEFAULT);
        assert_eq!(add(&mut rules, " , ", "Cours").unwrap_err(), INCOMPLETE);
        for bad in ["../dehors", "Cours/", ".cache", "a:b", "Fin. ", ""] {
            assert_eq!(add(&mut rules, "x", bad).unwrap_err(), INCOMPLETE, "{bad}");
        }
        // Ce que la 0.8.2 a écrit se relit ; une règle abîmée ou qui sort du coffre est ignorée.
        let stored = json!([{ "id": "a", "terms": "pain", "folder": "Maison" }, { "id": "b", "terms": "x", "folder": "../../ailleurs" }, { "id": 3 }, null]);
        assert_eq!(clean(&stored), [Rule { id: "a".into(), terms: "pain".into(), folder: "Maison".into() }]);
        assert_eq!(serde_json::to_value(clean(&stored)).unwrap(), json!([stored[0]]));
        assert!(clean(&json!(null)).is_empty());
    }
}
