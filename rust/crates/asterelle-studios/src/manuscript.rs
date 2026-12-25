//! Atelier du manuscrit (`manuscript.mjs`, `manuscript-export.mjs`) : plan, variantes,
//! vérifications et exports EPUB et DOCX. Variantes, noms et sources vont dans les réglages, sous
//! la clé `manuscript:[coffre, chemin]` ; la note ne reçoit que ce que l’auteur y insère.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

const MAX_VARIANTS: usize = 30;
const MAX_VARIANT: usize = 22_000;
const MAX_NAMES: usize = 20;
const MAX_FOUND: usize = 200;
const MAX_CLAIMS: usize = 100;
pub const INTRODUCTION: &str = "Introduction";
pub const BAD_VARIANT: &str = "Donne un nom à la variante et limite son texte à 22 000 caractères.";
pub const BAD_NAMES: &str = "Indique le nom à retenir et au moins une variante.";
pub const BAD_LINK: &str = "Choisis un lien de source HTTP ou HTTPS.";

/// Titre et ce qu’il couvre, sous-titres compris.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub title: String,
    pub level: usize,
    pub start: usize,
    /// Début du texte, après la ligne du titre.
    pub body: usize,
    pub end: usize,
    pub parent: Option<usize>,
}

/// Barrière de code ouverte par la ligne, si elle en est une.
fn fence(line: &str) -> Option<&str> {
    let inner = line.trim_start_matches(' ');
    let mark = inner.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = inner.len() - inner.trim_start_matches(mark).len();
    (line.len() - inner.len() <= 3 && len >= 3).then(|| &inner[..len])
}

/// Suit les blocs de code ligne à ligne ; vrai si la ligne en fait partie.
#[derive(Default)]
struct Code(String);

impl Code {
    fn holds(&mut self, line: &str) -> bool {
        match fence(line) {
            Some(mark) if self.0.is_empty() => self.0 = mark.to_owned(),
            Some(mark) if self.0.starts_with(&mark[..1]) && mark.len() >= self.0.len() && line.trim() == mark => self.0.clear(),
            None if self.0.is_empty() => return false,
            _ => {}
        }
        true
    }
}

pub fn chapters(text: &str) -> Vec<Chapter> {
    let (mut out, mut open): (Vec<Chapter>, Vec<usize>) = (vec![], vec![]);
    let (mut offset, mut code) = (0, Code::default());
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches('\n').trim_end_matches('\r');
        let inner = line.trim_start_matches(' ');
        let level = inner.len() - inner.trim_start_matches('#').len();
        let title = inner[level..].trim();
        if !code.holds(line) && line.len() - inner.len() <= 3 && (1..=6).contains(&level) && inner[level..].starts_with([' ', '\t']) && !title.is_empty() {
            while let Some(i) = open.pop_if(|i| out[*i].level >= level) {
                out[i].end = offset;
            }
            // « ## Titre ## » se lit « Titre ».
            let bare = title.trim_end_matches('#');
            let title = if bare.len() < title.len() && bare.ends_with([' ', '\t']) { bare.trim_end() } else { title };
            out.push(Chapter { title: title.to_owned(), level, start: offset, body: offset + raw.len(), end: text.len(), parent: open.last().copied() });
            open.push(out.len() - 1);
        }
        offset += raw.len();
    }
    out
}

/// Voisins du chapitre `at`, dans l’ordre : ceux avec qui il peut échanger sa place.
pub fn siblings(chapters: &[Chapter], at: usize) -> Vec<usize> {
    (0..chapters.len()).filter(|i| chapters[*i].parent == chapters[at].parent).collect()
}

fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Échange un chapitre et tout son contenu avec son voisin ; `None` s’il n’y en a pas.
pub fn move_chapter(text: &str, at: usize, down: bool) -> Option<String> {
    let all = chapters(text);
    all.get(at)?;
    let peers = siblings(&all, at);
    let place = peers.iter().position(|i| *i == at)?;
    let other = *peers.get(if down { place + 1 } else { place.checked_sub(1)? })?;
    let (a, b) = (&all[at.min(other)], &all[at.max(other)]);
    let (first, second, nl) = (&text[a.start..a.end], &text[b.start..b.end], newline(text));
    let glue = if second.ends_with('\n') { "" } else { nl };
    let out = [&text[..a.start], second, glue, &text[a.end..b.start], first, &text[b.end..]].concat();
    // Le fichier garde sa fin, avec ou sans retour à la ligne.
    Some(if text.ends_with('\n') { out } else { out.strip_suffix(nl).map(str::to_owned).unwrap_or(out) })
}

fn fold(text: &str) -> String {
    text.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

fn clean(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub id: String,
    pub chapter: String,
    pub name: String,
    pub text: String,
}

/// Nom retenu et les autres façons de l’écrire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Name {
    pub preferred: String,
    pub variants: Vec<String>,
}

/// Ce que l’atelier garde d’une note, au format de la 0.8.2.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notebook {
    pub versions: Vec<Variant>,
    pub names: Vec<Name>,
    /// Affirmation, sans accents ni majuscules, et le lien qui la vérifie.
    pub claims: BTreeMap<String, String>,
}

pub fn key(vault: &str, path: &str) -> String {
    format!("manuscript:{}", serde_json::json!([vault, path]))
}

impl Notebook {
    pub fn of_chapter<'a>(&'a self, chapter: &'a str) -> impl Iterator<Item = &'a Variant> {
        self.versions.iter().filter(move |v| v.chapter == chapter)
    }

    fn keep(&mut self, chapter: &str, name: String, text: String) {
        self.versions.insert(0, Variant { id: uuid::Uuid::new_v4().to_string(), chapter: chapter.to_owned(), name, text });
        self.versions.truncate(MAX_VARIANTS);
    }

    /// Une variante du même nom, dans le même chapitre, est remplacée.
    pub fn save(&mut self, chapter: &str, name: &str, text: &str) -> Result<(), String> {
        let (name, text) = (clean(name, 80), text.trim().to_owned());
        if name.is_empty() || text.is_empty() || text.chars().count() > MAX_VARIANT {
            return Err(BAD_VARIANT.into());
        }
        self.versions.retain(|v| v.chapter != chapter || v.name != name);
        self.keep(chapter, name, text);
        Ok(())
    }

    /// Met une variante à la place du texte du chapitre `at`. Le texte remplacé devient lui-même
    /// une variante, « Avant … ».
    pub fn insert(&mut self, text: &str, at: usize, id: &str) -> Option<String> {
        let chapter = chapters(text).into_iter().nth(at)?;
        let row = self.versions.iter().find(|v| v.id == id && v.chapter == chapter.title)?.clone();
        let nl = newline(text);
        let content = row.text.trim().replace("\r\n", "\n").replace('\n', nl);
        let old = text[chapter.body..chapter.end].trim();
        if !old.is_empty() && old != content && !self.of_chapter(&chapter.title).any(|v| v.text == old) {
            self.keep(&chapter.title, clean(&format!("Avant {}", row.name), 80), old.to_owned());
        }
        let head = &text[..chapter.body];
        let (before, rest) = (if head.ends_with('\n') { nl.to_owned() } else { nl.repeat(2) }, &text[chapter.end..]);
        Some([head, &before, &content, nl, if rest.is_empty() { "" } else { nl }, rest].concat())
    }

    pub fn add_name(&mut self, preferred: &str, variants: &str) -> Result<(), String> {
        let preferred = clean(preferred, 100);
        let low = preferred.to_lowercase();
        let variants: Vec<String> = variants.split(',').map(|v| v.trim().to_owned()).filter(|v| !v.is_empty() && v.to_lowercase() != low).take(12).collect();
        if preferred.is_empty() || variants.is_empty() {
            return Err(BAD_NAMES.into());
        }
        self.names.retain(|n| n.preferred != preferred);
        self.names.insert(0, Name { preferred, variants });
        self.names.truncate(MAX_NAMES);
        Ok(())
    }

    pub fn set_source(&mut self, claim: &str, link: &str) -> Result<(), String> {
        let link = link.trim();
        let url = url::Url::parse(link).ok().filter(|u| {
            matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty()) && u.username().is_empty() && u.password().is_none() && link.len() <= 250
        });
        self.claims.insert(claim.to_owned(), url.ok_or(BAD_LINK)?.into());
        Ok(())
    }
}

fn chapter_at(chapters: &[Chapter], offset: usize) -> String {
    chapters.iter().rev().find(|c| c.start <= offset).map_or(INTRODUCTION.into(), |c| c.title.clone())
}

/// Autre appellation trouvée dans le texte.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub variant: String,
    pub preferred: String,
    pub at: usize,
    pub chapter: String,
}

pub fn names(text: &str, entries: &[Name]) -> Vec<Found> {
    let all = chapters(text);
    let mut out = vec![];
    for (entry, variant) in entries.iter().flat_map(|e| e.variants.iter().map(move |v| (e, v))) {
        let Ok(pattern) = RegexBuilder::new(&regex::escape(variant)).case_insensitive(true).build() else { continue };
        for m in pattern.find_iter(text) {
            let whole = !text[..m.start()].ends_with(char::is_alphanumeric) && !text[m.end()..].starts_with(char::is_alphanumeric);
            if whole {
                out.push(Found { variant: variant.clone(), preferred: entry.preferred.clone(), at: m.start(), chapter: chapter_at(&all, m.start()) });
            }
        }
    }
    out.sort_by_key(|f| f.at);
    out.truncate(MAX_FOUND);
    out
}

/// Phrase chiffrée ou catégorique, sans référence.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    pub key: String,
    pub sentence: String,
    pub chapter: String,
}

pub fn claims(text: &str) -> Vec<Claim> {
    static CITED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"https?://|\[\^[A-Za-z0-9_][A-Za-z0-9_-]*\]|\[\[[^\]]+\]\]|\([A-Za-zÉÈÀ][^)]*,\s*(?:19|20)[0-9]{2}\)").expect("motif"));
    static TELLING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)[0-9]|prouve|montre que|selon|la majorité|aucun|tous les|toujours|n[’']a jamais|augmentation|diminué|estimé").expect("motif"));
    let all = chapters(text);
    let (mut out, mut offset, mut code): (Vec<Claim>, _, _) = (vec![], 0, Code::default());
    for raw in text.split_inclusive('\n') {
        let at = offset;
        offset += raw.len();
        let line = raw.trim().trim_start_matches(['-', '*', '>']).trim_start();
        if code.holds(raw.trim_end()) || line.is_empty() || line.starts_with('#') {
            continue;
        }
        for sentence in sentences(line) {
            let size = sentence.chars().count();
            if !(24..=500).contains(&size) || CITED.is_match(sentence) || !TELLING.is_match(sentence) {
                continue;
            }
            let key = fold(sentence).split_whitespace().collect::<Vec<_>>().join(" ");
            if !out.iter().any(|c| c.key == key) {
                out.push(Claim { key, sentence: sentence.to_owned(), chapter: chapter_at(&all, at) });
            }
        }
        if out.len() >= MAX_CLAIMS {
            break;
        }
    }
    out
}

/// Coupe après « . », « ! » ou « ? » suivi d’une espace.
pub fn sentences(line: &str) -> Vec<&str> {
    let (mut out, mut from) = (vec![], 0);
    let mut before = ' ';
    for (i, c) in line.char_indices() {
        if c.is_whitespace() && matches!(before, '.' | '!' | '?' | '…') {
            // « Quoi ? » : le signe est déjà dans la phrase, l’espace d’avant ne coupe pas.
            out.push(line[from..i].trim());
            from = i;
        }
        before = c;
    }
    out.push(line[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// Morceau de texte d’une seule mise en forme.
#[derive(Clone, Debug, Default, PartialEq)]
struct Run {
    text: String,
    bold: bool,
    italic: bool,
    code: bool,
    /// Appel de note, compté à partir de 1.
    note: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Heading(usize),
    Paragraph,
    Quote,
    /// Élément de liste, avec son numéro si la liste en a.
    Item(Option<u64>),
    Code,
}

#[derive(Clone, Debug, PartialEq)]
struct Block {
    kind: Kind,
    runs: Vec<Run>,
}

impl Block {
    fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect::<String>().replace('\n', " ").trim().to_owned()
    }
}

/// Contenu mis en page : blocs, puis notes dans l’ordre des appels.
#[derive(Default)]
struct Content {
    blocks: Vec<Block>,
    notes: Vec<Vec<Run>>,
}

fn content(markdown: &str) -> Content {
    let options = Options::ENABLE_FOOTNOTES | Options::ENABLE_TABLES | Options::ENABLE_WIKILINKS | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut out = Content::default();
    let mut names: Vec<String> = vec![];
    let mut defined: BTreeMap<String, Vec<Run>> = BTreeMap::new();
    let (mut kind, mut runs) = (None, Vec::<Run>::new());
    let (mut bold, mut italic, mut quotes, mut skip) = (0usize, 0usize, 0usize, 0usize);
    let mut lists: Vec<Option<u64>> = vec![];
    let (mut item, mut note): (Option<Option<u64>>, Option<String>) = (None, None);
    let mut flush = |kind: &mut Option<Kind>, runs: &mut Vec<Run>, note: &Option<String>, item: &mut Option<Option<u64>>, quotes: usize, out: &mut Content| {
        let mut taken = std::mem::take(runs);
        if let Some(last) = taken.last_mut().filter(|_| *kind == Some(Kind::Code)) {
            last.text.truncate(last.text.trim_end_matches('\n').len());
        }
        let explicit = kind.take();
        if taken.iter().all(|r| r.note.is_none() && r.text.trim().is_empty()) {
            return;
        }
        if let Some(name) = note {
            let into = defined.entry(name.clone()).or_default();
            if !into.is_empty() {
                into.push(Run { text: " ".into(), ..Default::default() });
            }
            into.extend(taken);
            return;
        }
        // Le marqueur ne vaut que pour le premier paragraphe d’un élément.
        let kind = explicit.unwrap_or_else(|| item.take().map_or(if quotes > 0 { Kind::Quote } else { Kind::Paragraph }, Kind::Item));
        out.blocks.push(Block { kind, runs: taken });
    };
    for event in Parser::new_ext(markdown, options) {
        let say = |text: &str, code: bool, runs: &mut Vec<Run>| {
            let run = Run { text: text.to_owned(), bold: bold > 0, italic: italic > 0, code, note: None };
            match runs.last_mut().filter(|l| l.note.is_none() && (l.bold, l.italic, l.code) == (run.bold, run.italic, run.code)) {
                Some(last) => last.text.push_str(&run.text),
                None => runs.push(run),
            }
        };
        match event {
            Event::Start(Tag::MetadataBlock(_)) => skip += 1,
            Event::End(TagEnd::MetadataBlock(_)) => skip -= 1,
            _ if skip > 0 => {}
            Event::Text(text) => say(&text, kind == Some(Kind::Code), &mut runs),
            Event::Code(text) => say(&text, true, &mut runs),
            Event::SoftBreak => say(" ", false, &mut runs),
            Event::HardBreak => say("\n", false, &mut runs),
            Event::FootnoteReference(name) => {
                let at = names.iter().position(|n| **n == *name).unwrap_or_else(|| {
                    names.push(name.to_string());
                    names.len() - 1
                });
                runs.push(Run { note: Some(at + 1), ..Default::default() });
            }
            Event::Start(tag) => match tag {
                Tag::Strong => bold += 1,
                Tag::Emphasis => italic += 1,
                Tag::Heading { level, .. } => {
                    flush(&mut kind, &mut runs, &note, &mut item, quotes, &mut out);
                    kind = Some(Kind::Heading(level_of(level)));
                }
                Tag::CodeBlock(CodeBlockKind::Fenced(_) | CodeBlockKind::Indented) | Tag::Table(_) => {
                    flush(&mut kind, &mut runs, &note, &mut item, quotes, &mut out);
                    kind = Some(Kind::Code);
                }
                Tag::TableCell if runs.last().is_some_and(|r| !r.text.is_empty() && !r.text.ends_with('\n')) => say(" | ", true, &mut runs),
                Tag::BlockQuote(_) => {
                    flush(&mut kind, &mut runs, &note, &mut item, quotes, &mut out);
                    quotes += 1;
                }
                Tag::List(from) => {
                    flush(&mut kind, &mut runs, &note, &mut item, quotes, &mut out);
                    lists.push(from);
                }
                Tag::Item => {
                    let number = lists.last_mut().and_then(|n| n.as_mut().map(|n| std::mem::replace(n, *n + 1)));
                    item = Some(number);
                }
                Tag::FootnoteDefinition(name) => {
                    flush(&mut kind, &mut runs, &note, &mut item, quotes, &mut out);
                    note = Some(name.to_string());
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Strong => bold -= 1,
                TagEnd::Emphasis => italic -= 1,
                TagEnd::TableHead | TagEnd::TableRow => say("\n", true, &mut runs),
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock | TagEnd::Table | TagEnd::Item => {
                    flush(&mut kind, &mut runs, &note, &mut item, quotes, &mut out);
                    if tag == TagEnd::Item {
                        item = None;
                    }
                }
                TagEnd::BlockQuote(_) => quotes -= 1,
                TagEnd::List(_) => {
                    lists.pop();
                }
                TagEnd::FootnoteDefinition => {
                    flush(&mut kind, &mut runs, &note, &mut item, quotes, &mut out);
                    note = None;
                }
                _ => {}
            },
            _ => {}
        }
    }
    let _ = flush;
    // Une note jamais appelée reste dans le document, à la suite des autres.
    names.extend(defined.keys().filter(|k| !names.contains(k)).cloned().collect::<Vec<_>>());
    out.notes = names.iter().map(|n| defined.get(n).cloned().unwrap_or_else(|| vec![Run { text: format!("[^{n}]"), ..Default::default() }])).collect();
    out
}

fn level_of(level: HeadingLevel) -> usize {
    level as usize
}

fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            // Un caractère de commande rend le fichier illisible pour Word.
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;

fn html(runs: &[Run]) -> String {
    runs.iter()
        .map(|r| {
            if let Some(n) = r.note {
                return format!(r#"<sup><a epub:type="noteref" href="notes.xhtml#n{n}">{n}</a></sup>"#);
            }
            let mut text = xml(&r.text).replace('\n', "<br/>");
            for (on, tag) in [(r.code, "code"), (r.italic, "em"), (r.bold, "strong")] {
                if on {
                    text = format!("<{tag}>{text}</{tag}>");
                }
            }
            text
        })
        .collect()
}

/// Corps d’un chapitre ; les éléments d’une même liste restent ensemble.
fn chapter_html(blocks: &[Block]) -> String {
    let (mut out, mut list) = (String::new(), None::<&str>);
    for (i, b) in blocks.iter().enumerate() {
        let body = html(&b.runs);
        let tag = match b.kind {
            Kind::Item(None) => Some("ul"),
            Kind::Item(Some(_)) => Some("ol"),
            _ => None,
        };
        if let Kind::Item(number) = b.kind {
            let restart = number == Some(1) && i > 0;
            if list != tag || restart {
                if let Some(open) = list {
                    out += &format!("</{open}>");
                }
                out += &match number {
                    Some(n) if n != 1 => format!(r#"<ol start="{n}">"#),
                    _ => format!("<{}>", tag.unwrap_or("ul")),
                };
            }
            out += &format!("<li>{body}</li>");
        } else {
            if let Some(open) = list {
                out += &format!("</{open}>");
            }
            out += &match b.kind {
                Kind::Heading(n) => format!("<h{n}>{body}</h{n}>"),
                Kind::Quote => format!("<blockquote><p>{body}</p></blockquote>"),
                Kind::Code => format!("<pre><code>{}</code></pre>", xml(&b.runs.iter().map(|r| r.text.as_str()).collect::<String>())),
                _ => format!("<p>{body}</p>"),
            };
        }
        list = tag;
    }
    list.map(|open| out.clone() + &format!("</{open}>")).unwrap_or(out)
}

/// Livre EPUB 3 : un fichier par grande partie, un sommaire et les notes. `modified` est une date
/// `2026-12-15T21:04:00Z`.
pub fn epub(title: &str, source: &str, modified: &str) -> Result<Vec<u8>, String> {
    let Content { blocks, notes } = content(source);
    let mut parts: Vec<Vec<Block>> = vec![vec![]];
    for b in blocks {
        if matches!(b.kind, Kind::Heading(1 | 2)) && parts.last().is_some_and(|p| p.iter().any(|b| !matches!(b.kind, Kind::Heading(_)))) {
            parts.push(vec![]);
        }
        parts.last_mut().expect("partie").push(b);
    }
    if parts[0].is_empty() {
        parts[0].push(Block { kind: Kind::Paragraph, runs: vec![Run { text: title.to_owned(), ..Default::default() }] });
    }
    let labels: Vec<String> =
        parts.iter().enumerate().map(|(i, p)| p.iter().find(|b| matches!(b.kind, Kind::Heading(_))).map_or_else(|| format!("Partie {}", i + 1), Block::text)).collect();
    let page = |name: &str, body: &str| {
        format!(
            r#"{DECL}<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="fr" lang="fr"><head><title>{}</title></head><body>{body}</body></html>"#,
            xml(name)
        )
    };
    let mut files = vec![
        ("mimetype".to_owned(), "application/epub+zip".to_owned()),
        (
            "META-INF/container.xml".into(),
            format!(
                r#"{DECL}<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="EPUB/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#
            ),
        ),
    ];
    let (mut manifest, mut spine, mut toc) = (String::new(), String::new(), String::new());
    for (i, (part, label)) in parts.iter().zip(&labels).enumerate() {
        let n = i + 1;
        files.push((format!("EPUB/chapitre-{n}.xhtml"), page(label, &chapter_html(part))));
        manifest += &format!(r#"<item id="c{n}" href="chapitre-{n}.xhtml" media-type="application/xhtml+xml"/>"#);
        spine += &format!(r#"<itemref idref="c{n}"/>"#);
        toc += &format!(r#"<li><a href="chapitre-{n}.xhtml">{}</a></li>"#, xml(label));
    }
    if !notes.is_empty() {
        let body: String = notes.iter().enumerate().map(|(i, r)| format!(r#"<aside epub:type="footnote" id="n{0}"><p>{0}. {1}</p></aside>"#, i + 1, html(r))).collect();
        files.push(("EPUB/notes.xhtml".into(), page("Notes", &format!("<h1>Notes</h1>{body}"))));
        manifest += r#"<item id="notes" href="notes.xhtml" media-type="application/xhtml+xml"/>"#;
        spine += r#"<itemref idref="notes"/>"#;
        toc += r#"<li><a href="notes.xhtml">Notes</a></li>"#;
    }
    files.push(("EPUB/nav.xhtml".into(), page("Sommaire", &format!(r#"<nav epub:type="toc" id="toc"><h1>Sommaire</h1><ol>{toc}</ol></nav>"#))));
    files.push((
        "EPUB/package.opf".into(),
        format!(
            r#"{DECL}<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="book-id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="book-id">urn:uuid:{}</dc:identifier><dc:title>{}</dc:title><dc:language>fr</dc:language><meta property="dcterms:modified">{}</meta></metadata><manifest><item id="nav" href="nav.xhtml" properties="nav" media-type="application/xhtml+xml"/>{manifest}</manifest><spine>{spine}</spine></package>"#,
            uuid::Uuid::new_v4(),
            xml(title),
            xml(modified)
        ),
    ));
    pack(files)
}

fn pack(files: Vec<(String, String)>) -> Result<Vec<u8>, String> {
    let files: Vec<(String, Vec<u8>)> = files.into_iter().map(|(name, text)| (name, text.into_bytes())).collect();
    asterelle_core::zip::stored(&files).map_err(|_| "Le manuscrit est trop long pour cet export.".into())
}

const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn word_run(r: &Run) -> String {
    if let Some(n) = r.note {
        return format!(r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="{n}"/></w:r>"#);
    }
    let mut look = String::new();
    if r.code {
        look += r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/>"#;
    }
    if r.bold {
        look += "<w:b/>";
    }
    if r.italic {
        look += "<w:i/>";
    }
    let look = if look.is_empty() { look } else { format!("<w:rPr>{look}</w:rPr>") };
    let text = xml(&r.text).split('\n').map(|line| format!(r#"<w:t xml:space="preserve">{line}</w:t>"#)).collect::<Vec<_>>().join("<w:br/>");
    format!("<w:r>{look}{text}</w:r>")
}

/// Document Word, avec de vraies notes de bas de page.
pub fn docx(title: &str, source: &str) -> Result<Vec<u8>, String> {
    let Content { mut blocks, notes } = content(source);
    if blocks.is_empty() {
        blocks.push(Block { kind: Kind::Heading(1), runs: vec![Run { text: title.to_owned(), ..Default::default() }] });
    }
    let plain = |text: String| word_run(&Run { text, ..Default::default() });
    let body: String = blocks
        .iter()
        .map(|b| {
            let (style, mark) = match b.kind {
                Kind::Heading(n) => (format!("Heading{n}"), None),
                Kind::Quote => ("Quote".into(), None),
                Kind::Code => ("Code".into(), None),
                Kind::Item(None) => ("ListText".into(), Some("• ".to_owned())),
                Kind::Item(Some(n)) => ("ListText".into(), Some(format!("{n}. "))),
                Kind::Paragraph => ("Normal".into(), None),
            };
            let runs: String = mark.map(plain).into_iter().chain(b.runs.iter().map(word_run)).collect();
            format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{runs}</w:p>"#)
        })
        .collect();
    let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let pkg = "http://schemas.openxmlformats.org/package/2006/relationships";
    let base = "application/vnd.openxmlformats-officedocument.wordprocessingml.";
    let has = !notes.is_empty();
    let part = |name: &str| format!(r#"<Override PartName="/word/{name}.xml" ContentType="{base}{}+xml"/>"#, if name == "document" { "document.main" } else { name });
    let style = |id: &str, name: &str, more: &str| format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/>{more}</w:style>"#);
    let headings: String = (1..=6)
        .map(|n| {
            let more = format!(
                r#"<w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:b/><w:sz w:val="{}"/></w:rPr>"#,
                n - 1,
                39 - n * 3
            );
            style(&format!("Heading{n}"), &format!("heading {n}"), &more)
        })
        .collect();
    let styles = [
        style("Normal", "Normal", r#"<w:pPr><w:spacing w:after="160" w:line="276" w:lineRule="auto"/></w:pPr>"#),
        headings,
        style("Quote", "Quote", r#"<w:pPr><w:ind w:left="600"/></w:pPr><w:rPr><w:i/></w:rPr>"#),
        style("ListText", "List paragraph", r#"<w:pPr><w:ind w:left="360"/></w:pPr>"#),
        style("Code", "Code", r#"<w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/></w:rPr>"#),
        r#"<w:style w:type="character" w:styleId="FootnoteReference"><w:name w:val="Footnote Reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>"#.into(),
    ]
    .concat();
    let mut files = vec![
        (
            "[Content_Types].xml".to_owned(),
            format!(
                r#"{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}</Types>"#,
                part("document"),
                part("styles"),
                if has { part("footnotes") } else { String::new() }
            ),
        ),
        (
            "_rels/.rels".into(),
            format!(r#"{DECL}<Relationships xmlns="{pkg}"><Relationship Id="rel1" Type="{office}/officeDocument" Target="word/document.xml"/></Relationships>"#),
        ),
        (
            "word/document.xml".into(),
            format!(
                r#"{DECL}<w:document xmlns:w="{WORD}"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
            ),
        ),
        (
            "word/_rels/document.xml.rels".into(),
            format!(
                r#"{DECL}<Relationships xmlns="{pkg}"><Relationship Id="rStyle" Type="{office}/styles" Target="styles.xml"/>{}</Relationships>"#,
                if has { format!(r#"<Relationship Id="rNotes" Type="{office}/footnotes" Target="footnotes.xml"/>"#) } else { String::new() }
            ),
        ),
        ("word/styles.xml".into(), format!(r#"{DECL}<w:styles xmlns:w="{WORD}">{styles}</w:styles>"#)),
    ];
    if has {
        let rows: String = notes
            .iter()
            .enumerate()
            .map(|(i, runs)| {
                let runs: String = runs.iter().map(word_run).collect();
                let mark = r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r>"#;
                format!(r#"<w:footnote w:id="{}"><w:p>{mark}{}{runs}</w:p></w:footnote>"#, i + 1, plain(" ".into()))
            })
            .collect();
        files.push((
            "word/footnotes.xml".into(),
            format!(
                r#"{DECL}<w:footnotes xmlns:w="{WORD}"><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>{rows}</w:footnotes>"#
            ),
        ));
    }
    pack(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str =
        "---\nauteur: moi\n---\n# Le phare\n\nIl fait nuit.\n\n## Un\n\nPremier.\n\n### Détail\n\nFin du premier.\n\n## Deux ##\n\n```\n## pas un titre\n```\n\nSecond.";

    #[test]
    fn chapters_nest_and_swap_with_everything_they_hold() {
        let all = chapters(BOOK);
        assert_eq!(
            all.iter().map(|c| (c.title.as_str(), c.level, c.parent)).collect::<Vec<_>>(),
            [("Le phare", 1, None), ("Un", 2, Some(0)), ("Détail", 3, Some(1)), ("Deux", 2, Some(0))]
        );
        assert!(BOOK[all[1].body..all[1].end].contains("Fin du premier."));
        let moved = move_chapter(BOOK, 1, true).unwrap();
        assert_eq!(chapters(&moved).iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Le phare", "Deux", "Un", "Détail"]);
        assert!(!moved.ends_with('\n') || moved.ends_with("Fin du premier.\n"), "{moved:?}");
        assert_eq!((move_chapter(BOOK, 0, true), move_chapter(BOOK, 3, true), move_chapter(BOOK, 9, false)), (None, None, None));
        // Aller puis retour rend les mêmes chapitres, fins de ligne Windows comprises.
        let windows = "# A\r\n\r\nun\r\n\r\n# B\r\n\r\ndeux\r\n";
        let twice = move_chapter(&move_chapter(windows, 0, true).unwrap(), 1, false).unwrap();
        assert!(!twice.replace("\r\n", "").contains('\n'));
        assert_eq!(chapters(&twice).iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    }

    #[test]
    fn variants_replace_a_chapter_and_keep_what_they_replace() {
        let text = "# Un\r\n\r\nAncien texte.\r\n\r\n# Deux";
        let mut book = Notebook::default();
        assert_eq!(book.save("Un", " ", "x").unwrap_err(), BAD_VARIANT);
        assert_eq!(book.save("Un", "x", &"é".repeat(MAX_VARIANT + 1)).unwrap_err(), BAD_VARIANT);
        book.save("Un", "Plus sec", "Vieux.\nEncore.").unwrap();
        book.save("Un", "Plus sec", "Neuf.\nEncore.").unwrap();
        assert_eq!(book.versions.len(), 1, "le même nom remplace");
        let id = book.versions[0].id.clone();
        let out = book.insert(text, 0, &id).unwrap();
        assert_eq!(out, "# Un\r\n\r\nNeuf.\r\nEncore.\r\n\r\n# Deux");
        assert_eq!(book.of_chapter("Un").map(|v| (v.name.as_str(), v.text.as_str())).collect::<Vec<_>>(), [("Avant Plus sec", "Ancien texte."), ("Plus sec", "Neuf.\nEncore.")]);
        assert_eq!(book.insert(text, 1, &id), None, "une variante reste dans son chapitre");
        // Dernier titre sans retour à la ligne : le texte ne se colle pas au titre.
        book.save("Deux", "Début", "Bonjour").unwrap();
        let id = book.versions[0].id.clone();
        assert!(book.insert(text, 1, &id).unwrap().ends_with("# Deux\r\n\r\nBonjour\r\n"));
        // Relu tel que la 0.8.2 l’écrit.
        let stored = serde_json::json!({ "versions": [], "names": [{ "preferred": "Anna", "variants": ["Ana"] }], "claims": { "a": "https://b.fr/" } });
        assert_eq!(serde_json::to_value(serde_json::from_value::<Notebook>(stored.clone()).unwrap()).unwrap(), stored);
        assert_eq!(key("C:\\Coffre", "Écrits/Un.md"), r#"manuscript:["C:\\Coffre","Écrits/Un.md"]"#);
    }

    #[test]
    fn checks_find_unsourced_claims_and_stray_names() {
        let text = "Selon une étude, la mer monte vite ici.\n\n# Côte\n\n- La mer a pris 12 mètres en dix ans. Joli. Il en reste 40 selon (Durand, 2019).\n\nLa mer a pris 12  mètres en dix ans.\n\n```\nCe code affirme 100 choses fausses.\n```\n\nana et Ana-Lise, Banana, ANA.";
        let found = claims(text);
        assert_eq!(
            found.iter().map(|c| (c.sentence.as_str(), c.chapter.as_str())).collect::<Vec<_>>(),
            [("Selon une étude, la mer monte vite ici.", INTRODUCTION), ("La mer a pris 12 mètres en dix ans.", "Côte")]
        );
        assert_eq!(found[1].key, "la mer a pris 12 metres en dix ans.");
        let mut book = Notebook::default();
        for bad in ["javascript:alert(1)", "https://moi:secret@exemple.fr", "exemple.fr", ""] {
            assert_eq!(book.set_source(&found[1].key, bad).unwrap_err(), BAD_LINK, "{bad}");
        }
        book.set_source(&found[1].key, " https://exemple.fr/mer ").unwrap();
        assert_eq!(book.claims[&found[1].key], "https://exemple.fr/mer");
        assert_eq!(book.add_name("Anna", " anna , ").unwrap_err(), BAD_NAMES);
        book.add_name("Anna", "Ana, anna").unwrap();
        let hits = names(text, &book.names);
        assert_eq!(hits.iter().map(|f| &text[f.at..f.at + 3]).collect::<Vec<_>>(), ["ana", "Ana", "ANA"]);
        assert!(hits.iter().all(|f| f.preferred == "Anna" && f.chapter == "Côte"));
    }

    const RICH: &str = "# Le **phare**\n\nUn & deux[^b], puis *trois*  \nligne[^a].\n\n1. un\n2. deux\n\n- puce\n\n> Citation\n\n```rust\nlet a = 1;\n\nb < c\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n## Suite\n\nVoir [[Autre|l’autre]] et [un lien](https://exemple.fr).\n\n[^a]: Note *a*.\n[^b]: Note b.\n[^c]: Jamais appelée.\n";

    fn unpack(bytes: &[u8]) -> BTreeMap<String, String> {
        asterelle_core::zip::read_stored(bytes, 100, 10_000_000).unwrap().into_iter().map(|(n, b)| (n, String::from_utf8(b).unwrap())).collect()
    }

    #[test]
    fn epub_has_chapters_lists_and_numbered_notes() {
        let bytes = epub("Le phare & moi", RICH, "2026-12-15T21:04:00Z").unwrap();
        assert_eq!(&bytes[30..58], b"mimetypeapplication/epub+zip", "premier fichier, non compressé");
        let files = unpack(&bytes);
        let one = &files["EPUB/chapitre-1.xhtml"];
        for wanted in [
            "<h1>Le <strong>phare</strong></h1>",
            r##"Un &amp; deux<sup><a epub:type="noteref" href="notes.xhtml#n1">1</a></sup>, puis <em>trois</em><br/>ligne"##,
            "<ol><li>un</li><li>deux</li></ol><ul><li>puce</li></ul><blockquote><p>Citation</p></blockquote>",
            "<pre><code>let a = 1;\n\nb &lt; c</code></pre>",
            "<pre><code>A | B\n1 | 2</code></pre>",
        ] {
            assert!(one.contains(wanted), "{wanted}\n{one}");
        }
        assert!(files["EPUB/chapitre-2.xhtml"].contains("Voir l’autre et un lien."));
        assert!(
            files["EPUB/notes.xhtml"].contains("1. Note b.")
                && files["EPUB/notes.xhtml"].contains("2. Note <em>a</em>.")
                && files["EPUB/notes.xhtml"].contains("3. Jamais appelée.")
        );
        assert!(files["EPUB/nav.xhtml"].contains("Le phare</a>") && files["EPUB/package.opf"].contains("Le phare &amp; moi"));
        assert!(unpack(&epub("Vide", "", "x").unwrap())["EPUB/chapitre-1.xhtml"].contains("<p>Vide</p>"));
    }

    #[test]
    fn docx_has_styles_real_footnotes_and_no_control_characters() {
        let files = unpack(&docx("Le phare", &format!("{RICH}\nSonne\u{7}rie")).unwrap());
        let doc = &files["word/document.xml"];
        assert!(doc.contains(r#"<w:pStyle w:val="Heading1"/>"#) && doc.contains("<w:b/>") && doc.contains(r#"<w:footnoteReference w:id="2"/>"#));
        assert!(doc.contains("let a = 1;</w:t><w:br/>"), "le code garde ses lignes");
        assert!(doc.contains("2. </w:t>") && doc.contains("Sonnerie"));
        assert!(files["word/footnotes.xml"].contains(r#"<w:footnote w:id="1">"#) && files["word/footnotes.xml"].contains("Note b."));
        assert!(!unpack(&docx("Seul", "# Rien").unwrap()).contains_key("word/footnotes.xml"));
    }
}
