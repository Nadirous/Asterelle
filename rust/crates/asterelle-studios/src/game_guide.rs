//! « Guide du jeu » de la 0.8.2 (`oS`) : la note `Guide du jeu.md` du projet est un guide pour
//! les joueurs. Le brouillon se compose depuis six rubriques et des notes du projet reprises dans
//! un ordre choisi (`aS`), puis s’enregistre ou s’exporte en Markdown ou en HTML.

use std::sync::LazyLock;

use regex::Regex;

use crate::carnet::{Field, FieldKind, f};

/// Limite du brouillon (en unités UTF-16, comme `value.length`).
pub const MAX_LEN: usize = 85_000;
pub const EMPTY: &str = "Écris un guide avant de continuer.";
pub const TOO_LONG: &str = "Le guide dépasse 85 000 caractères. Réduis le nombre d’extraits repris.";

/// Rubriques du formulaire « Composer le guide » : clé, titre, exemple.
pub const SECTIONS: [(&str, &str, &str); 6] = [
    ("intro", "Présentation", "Une phrase pour décrire le jeu"),
    ("goal", "But du jeu", "Ex. Allume les trois lanternes"),
    ("start", "Première partie", "Où démarrer et que faire en premier"),
    ("controls", "Commandes", "Clavier, mobile ou manette"),
    ("rules", "Règles", "Quand la partie prend fin, ce qui aide ou bloque"),
    ("tips", "Conseils", "Le point où les nouveaux joueurs hésitent"),
];

/// Champs du formulaire « Composer le guide » (1 200 caractères chacun).
pub const FIELDS: [Field; 6] = [
    f("intro", "Présentation", FieldKind::Long(1200), false),
    f("goal", "But du jeu", FieldKind::Long(1200), false),
    f("start", "Première partie", FieldKind::Long(1200), false),
    f("controls", "Commandes", FieldKind::Long(1200), false),
    f("rules", "Règles", FieldKind::Long(1200), false),
    f("tips", "Conseils", FieldKind::Long(1200), false),
];

/// Notes d’outils du projet, jamais reprises dans le guide (`cM`).
const TOOL_NOTES: [&str; 11] = [
    "Stocks.md",
    "Prévisions.md",
    "Scène 3D.md",
    "Ressources du jeu.md",
    "Guide du jeu.md",
    "Essais du jeu.md",
    "Interfaces du jeu.md",
    "Conception du jeu.md",
    "Sortie du jeu.md",
    "Récit du jeu.md",
    "Progression du jeu.md",
];

static HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\x{FEFF}?(?:---[ \t]*\r?\n(?:[^\r\n]*\r?\n)*?---[ \t]*\r?\n)?(?:#[ \t]+[^\r\n]+(?:\r?\n|$))?").expect("en-tête"));
static STUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Studio Roblox - [1-9]\d{0,19}\.md$").expect("place"));

/// `String.prototype.trim` (qui retire aussi U+FEFF).
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

pub fn book_path(folder: &str) -> String {
    format!("{folder}/Guide du jeu.md")
}

/// `sS` / `rS` : texte d’un guide neuf.
pub fn starter(title: &str) -> String {
    format!("# Guide de {title}\n")
}

/// `nS` : corps d’une note reprise, sans propriétés ni premier titre.
pub fn strip(text: &str) -> String {
    js_trim(&HEAD.replace(text, "")).to_owned()
}

/// `lM` : la note peut être reprise dans le guide (dans le dossier, hors notes d’outils et
/// places Roblox).
pub fn usable(folder: &str, roblox: bool, path: &str) -> bool {
    let Some(name) = path.strip_prefix(folder).and_then(|r| r.strip_prefix('/')) else { return false };
    !TOOL_NOTES.contains(&name) && !(roblox && (name == "Studio Roblox.md" || STUDIO.is_match(name)))
}

/// `aS` : brouillon composé. `field` lit une rubrique, `notes` : titre et texte des notes reprises.
pub fn compose(title: &str, field: impl Fn(&str) -> String, notes: &[(String, String)]) -> String {
    let mut parts = vec![starter(title).trim().to_owned(), js_trim(&field("intro")).to_owned()];
    for (key, label, _) in &SECTIONS[1..] {
        let text = js_trim(&field(key)).to_owned();
        if !text.is_empty() {
            parts.push(format!("## {label}"));
            parts.push(text);
        }
    }
    for (name, text) in notes {
        let body = strip(text);
        if !body.is_empty() {
            parts.push(format!("## {name}"));
            parts.push(body);
        }
    }
    parts.retain(|p| !p.is_empty());
    parts.join("\n\n") + "\n"
}

/// Brouillon prêt à enregistrer ou exporter.
pub fn check(draft: &str) -> Result<(), &'static str> {
    if js_trim(draft).is_empty() {
        return Err(EMPTY);
    }
    if draft.encode_utf16().count() > MAX_LEN {
        return Err(TOO_LONG);
    }
    Ok(())
}

pub(crate) fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// Corps HTML du guide : le HTML brut de la note est montré comme du texte.
pub fn body_html(markdown: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser, html};
    let parser = Parser::new_ext(markdown, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS).map(|e| match e {
        Event::Html(t) | Event::InlineHtml(t) => Event::Text(t),
        other => other,
    });
    let mut out = String::new();
    html::push_html(&mut out, parser);
    out
}

/// Page HTML exportée, avec la feuille de style de la 0.8.2.
pub fn html(title: &str, markdown: &str) -> String {
    format!(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} · Guide du jeu</title><style>body{{font:1rem/1.65 system-ui,sans-serif;color:#21192c;background:#f3eef5;margin:0}}main{{padding:clamp(16px,5vw,36px);max-width:70ch;margin:0 auto;background:#fff;overflow-wrap:anywhere}}pre{{white-space:pre-wrap;background:#f5eef7;padding:8px}}h1,h2{{line-height:1.15}}h1{{font-size:clamp(1.7rem,6vw,2.7rem)}}blockquote{{margin:0;border-left:3px solid #6c4a99;padding:4px 10px}}</style></head><body><main>{}</main></body></html>",
        escape(title),
        body_html(markdown)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_of_the_folder_skip_tool_notes_and_roblox_places() {
        let f = "Projets/Jeux/Phare";
        assert!(usable(f, false, "Projets/Jeux/Phare/Idées.md"));
        assert!(usable(f, false, "Projets/Jeux/Phare/Sons/Vagues.md"));
        assert!(!usable(f, false, "Projets/Jeux/Phare/Guide du jeu.md"));
        assert!(!usable(f, false, "Projets/Jeux/Autre/Idées.md"));
        assert!(!usable(f, true, "Projets/Jeux/Phare/Studio Roblox - 12.md"));
        assert!(usable(f, false, "Projets/Jeux/Phare/Studio Roblox - 12.md"));
    }

    #[test]
    fn export_shows_raw_html_as_text() {
        let page = html("Phare <b>", "# Titre\n\n<script>x()</script>\n\nTexte");
        assert!(page.contains("<title>Phare &lt;b&gt; · Guide du jeu</title>"));
        assert!(page.contains("<h1>Titre</h1>"));
        assert!(!page.contains("<script>"));
        assert_eq!(check("  \n"), Err(EMPTY));
        assert_eq!(check(&"é".repeat(85_001)), Err(TOO_LONG));
        assert_eq!(check(&"é".repeat(85_000)), Ok(()));
    }
}
