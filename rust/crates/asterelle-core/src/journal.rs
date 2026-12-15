//! Journal : note du jour (réglages Obsidian `daily-notes.json`) et bloc
//! « Journal Asterelle » écrit dans cette note, au même format que la 0.8.3.

use serde_json::{Map, Value};

use crate::disk::Daily;

pub const QUESTIONS: [(&str, &str); 4] = [
    ("energy", "Qu’est-ce qui me donne de l’énergie aujourd’hui ?"),
    ("focus", "Quelle est ma priorité de la journée ?"),
    ("good", "Qu’est-ce qui s’est bien passé aujourd’hui ?"),
    ("tomorrow", "Qu’est-ce que j’emporte pour demain ?"),
];

const START: &str = "<!-- Asterelle journal début -->\n";
const END: &str = "<!-- Asterelle journal fin -->";
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// Chemin de la note du jour `key` (`AAAA-MM-JJ`) selon le format Obsidian.
pub fn day_path(key: &str, settings: Option<&Daily>) -> String {
    use chrono::Datelike;
    let Some(date) = crate::agenda::parse_day(key) else { return String::new() };
    let (y, m, d) = (&key[..4], &key[5..7], &key[8..10]);
    let month = MONTHS[date.month0() as usize];
    let weekday = WEEKDAYS[date.weekday().num_days_from_monday() as usize];
    let pattern = settings.map(|s| s.format.as_str()).filter(|f| !f.is_empty()).unwrap_or("YYYY-MM-DD");
    let tokens: [(&str, String); 10] = [
        ("YYYY", y.into()),
        ("MMMM", month.into()),
        ("dddd", weekday.into()),
        ("MMM", month[..3].into()),
        ("YY", y[2..].into()),
        ("MM", m.into()),
        ("DD", d.into()),
        ("M", m.trim_start_matches('0').into()),
        ("D", d.trim_start_matches('0').into()),
        ("", String::new()),
    ];
    let mut name = String::new();
    let mut rest = pattern;
    'outer: while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix('[')
            && let Some(end) = inner.find(']')
            && end > 0
        {
            name.push_str(&inner[..end]);
            rest = &inner[end + 1..];
            continue;
        }
        for (token, value) in &tokens[..9] {
            if let Some(after) = rest.strip_prefix(token) {
                name.push_str(value);
                rest = after;
                continue 'outer;
            }
        }
        let c = rest.chars().next().unwrap();
        name.push(c);
        rest = &rest[c.len_utf8()..];
    }
    let folder = settings.map_or("Journal", |s| s.folder.as_str()).trim_matches('/');
    if folder.is_empty() { format!("{name}.md") } else { format!("{folder}/{name}.md") }
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode_uri_component(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(value.get(i + 1..i + 3)?, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn block(text: &str) -> Option<(usize, usize)> {
    let start = text.find(START)?;
    let end = text[start..].find(END)? + start + END.len();
    Some((start, end))
}

/// Réponses du journal enregistrées dans une note du jour.
pub fn get_journal(text: &str) -> Map<String, Value> {
    let Some((a, b)) = block(text) else { return Map::new() };
    let section = &text[a..b];
    let raw = section.split("<!-- asterelle-data ").nth(1).and_then(|r| r.split(" -->").next()).filter(|r| !r.contains('\n'));
    raw.and_then(decode_uri_component)
        .and_then(|json| serde_json::from_str::<Value>(&json).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// Écrit (ou remplace) le bloc du journal dans le texte de la note du jour.
pub fn write_journal(text: &str, record: &Map<String, Value>) -> String {
    let field = |id: &str| record.get(id).and_then(Value::as_str).unwrap_or("");
    let safe = |value: &str| value.split('\n').map(|l| format!("> {}", l.replace("<!--", "&lt;!--"))).collect::<Vec<_>>().join("\n");
    let state = encode_uri_component(&serde_json::to_string(record).unwrap_or_default()).replace('-', "%2D");
    let body: Vec<String> =
        QUESTIONS.iter().filter(|(id, _)| !field(id).trim().is_empty()).map(|(id, q)| format!("### {q}\n\n{}", safe(field(id)))).collect();
    let mood = match record.get("mood") {
        Some(Value::Number(n)) if n.as_f64().is_some_and(|f| f != 0.0) => format!("Humeur : {n}/5\n\n"),
        Some(Value::String(s)) if !s.is_empty() => format!("Humeur : {s}/5\n\n"),
        _ => String::new(),
    };
    let section = format!("{START}<!-- asterelle-data {state} -->\n## Journal Asterelle\n\n{mood}{}\n{END}", body.join("\n\n"));
    if let Some((a, b)) = block(text) {
        return format!("{}{section}{}", &text[..a], &text[b..]);
    }
    let gap = if text.ends_with("\n\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{text}{gap}{section}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_paths_follow_obsidian_formats() {
        assert_eq!(day_path("2026-03-05", None), "Journal/2026-03-05.md");
        let custom = Daily { folder: "/Carnet/".into(), format: "[Jour] dddd D MMMM YY".into() };
        assert_eq!(day_path("2026-03-05", Some(&custom)), "Carnet/Jour Thursday 5 March 26.md");
        let root = Daily { folder: String::new(), format: "YYYY/MM/DD".into() };
        assert_eq!(day_path("2026-12-15", Some(&root)), "2026/12/15.md");
    }

    #[test]
    fn journal_block_matches_the_electron_format_and_round_trips() {
        let mut record = Map::new();
        record.insert("focus".into(), "Finir l’optique\n<!-- piège".into());
        record.insert("mood".into(), 4.into());
        let text = write_journal("# 2026-12-15\n", &record);
        // Produit par writeJournal de la 0.8.3 avec le même enregistrement.
        let expected = "# 2026-12-15\n\n<!-- Asterelle journal début -->\n<!-- asterelle-data %7B%22focus%22%3A%22Finir%20l%E2%80%99optique%5Cn%3C!%2D%2D%20pi%C3%A8ge%22%2C%22mood%22%3A4%7D -->\n## Journal Asterelle\n\nHumeur : 4/5\n\n### Quelle est ma priorité de la journée ?\n\n> Finir l’optique\n> &lt;!-- piège\n<!-- Asterelle journal fin -->\n";
        assert_eq!(text, expected);
        assert_eq!(get_journal(&text), record);
        record.insert("good".into(), "Une belle séance".into());
        let again = write_journal(&text, &record);
        assert_eq!(again.matches(START).count(), 1, "le bloc est remplacé, pas ajouté");
        assert!(again.contains("> Une belle séance"));
        assert!(get_journal("pas de journal").is_empty());
    }
}
