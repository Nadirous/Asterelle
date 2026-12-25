//! « Garder un article » (`reference-capture.mjs` de la 0.8.2) : une page enregistrée devient une
//! note lisible hors ligne, sans menus, publicités ni scripts.

/// Taille d’un fichier choisi et longueur d’un texte collé.
pub const MAX_FILE: usize = 480_000;
pub const MAX_TEXT: usize = 400_000;
pub const TOO_BIG: &str = "Choisis un fichier de moins de 480 Ko.";
pub const BAD_LINK: &str = "Choisis le lien HTTP ou HTTPS de l’article.";
pub const BAD_TEXT: &str = "Indique le titre et un article de 400 000 caractères maximum.";
pub const EMPTY: &str = "Le fichier ne contient pas de texte lisible à garder.";
/// Dossier des articles gardés.
pub const FOLDER: &str = "Références";

/// Au-delà, les balises s’ajoutent au même parent : une page piégée ne vide pas la pile.
const MAX_DEPTH: usize = 200;

const DROPPED: [&str; 17] =
    ["script", "style", "svg", "noscript", "nav", "header", "footer", "aside", "form", "button", "iframe", "canvas", "figure", "head", "title", "template", "textarea"];
const VOID: [&str; 14] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
/// Balises qui restent dans la phrase.
const INLINE: [&str; 26] = [
    "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "del", "dfn", "em", "font", "i", "ins", "kbd", "mark", "q", "s", "small", "span", "strong", "sub", "sup", "time",
    "u",
];

enum Node {
    Text(String),
    Element { tag: String, main: bool, children: Vec<usize> },
}

struct Page {
    nodes: Vec<Node>,
}

fn entity(name: &str) -> Option<String> {
    if let Some(code) = name.strip_prefix('#') {
        let n = match code.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => code.parse().ok()?,
        };
        return char::from_u32(n).filter(|c| *c != '\0').map(String::from);
    }
    let found = match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{a0}",
        "laquo" => "«",
        "raquo" => "»",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "hellip" => "…",
        "ndash" => "–",
        "mdash" => "—",
        "bull" => "•",
        "middot" => "·",
        "deg" => "°",
        "euro" => "€",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "times" => "×",
        "divide" => "÷",
        "plusmn" => "±",
        "frac12" => "½",
        "sup2" => "²",
        "sup3" => "³",
        "agrave" => "à",
        "Agrave" => "À",
        "acirc" => "â",
        "Acirc" => "Â",
        "auml" => "ä",
        "ccedil" => "ç",
        "Ccedil" => "Ç",
        "eacute" => "é",
        "Eacute" => "É",
        "egrave" => "è",
        "Egrave" => "È",
        "ecirc" => "ê",
        "Ecirc" => "Ê",
        "euml" => "ë",
        "icirc" => "î",
        "Icirc" => "Î",
        "iuml" => "ï",
        "ocirc" => "ô",
        "Ocirc" => "Ô",
        "ouml" => "ö",
        "ugrave" => "ù",
        "ucirc" => "û",
        "uuml" => "ü",
        "oelig" => "œ",
        "OElig" => "Œ",
        "aelig" => "æ",
        "ntilde" => "ñ",
        "shy" | "zwnj" | "zwj" => "",
        "ensp" | "emsp" | "thinsp" => " ",
        _ => return None,
    };
    Some(found.into())
}

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        match end.and_then(|end| entity(&rest[1..end]).map(|e| (e, end))) {
            Some((e, end)) => {
                out.push_str(&e);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// Fin d’une balise, guillemets compris.
fn tag_end(html: &str) -> usize {
    let mut quote = None;
    for (i, b) in html.bytes().enumerate() {
        match (quote, b) {
            (None, b'>') => return i,
            (None, b'"' | b'\'') if html.as_bytes()[..i].iter().rev().find(|b| !b.is_ascii_whitespace()) == Some(&b'=') => quote = Some(b),
            (Some(q), _) if q == b => quote = None,
            _ => {}
        }
    }
    html.len()
}

fn is_main(tag: &str, attributes: &str) -> bool {
    let compact: String = attributes.to_ascii_lowercase().chars().filter(|c| !matches!(c, '"' | '\'')).collect();
    matches!(tag, "article" | "main") || compact.split_ascii_whitespace().any(|a| a == "role=main")
}

impl Page {
    fn read(html: &str) -> Self {
        let mut page = Self { nodes: vec![Node::Element { tag: String::new(), main: false, children: vec![] }] };
        let mut open = vec![0usize];
        let mut rest = html;
        while !rest.is_empty() {
            let at = rest.find('<').unwrap_or(rest.len());
            if at > 0 {
                page.push(&open, Node::Text(decode(&rest[..at])));
                rest = &rest[at..];
                continue;
            }
            if let Some(after) = rest.strip_prefix("<!--") {
                rest = after.find("-->").map_or("", |i| &after[i + 3..]);
                continue;
            }
            let closing = rest[1..].starts_with('/');
            let name_at = 1 + usize::from(closing);
            let name: String = rest[name_at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>().to_ascii_lowercase();
            if name.is_empty() {
                if rest[1..].starts_with(['!', '?', '/']) {
                    rest = rest.get(tag_end(rest) + 1..).unwrap_or("");
                } else {
                    page.push(&open, Node::Text("<".into()));
                    rest = &rest[1..];
                }
                continue;
            }
            let end = tag_end(rest);
            let attributes = rest.get(name_at + name.len()..end).unwrap_or("");
            let empty = attributes.trim_end().ends_with('/');
            let main = is_main(&name, attributes);
            rest = rest.get(end + 1..).unwrap_or("");
            if closing {
                if let Some(depth) = open.iter().rposition(|n| page.tag(*n) == name) {
                    open.truncate(depth.max(1));
                }
                continue;
            }
            page.close_implied(&mut open, &name);
            let node = page.push(&open, Node::Element { tag: name.clone(), main, children: vec![] });
            if VOID.contains(&name.as_str()) || (empty && name == "svg") {
                continue;
            }
            // Le contenu de ces balises n’est pas du HTML.
            if matches!(name.as_str(), "script" | "style" | "textarea" | "title" | "noscript" | "iframe") {
                let close = format!("</{name}");
                let lower = rest.to_ascii_lowercase();
                rest = lower.find(&close).map_or("", |i| rest[i..].find('>').map_or("", |j| &rest[i + j + 1..]));
                continue;
            }
            if open.len() < MAX_DEPTH {
                open.push(node);
            }
        }
        page
    }

    fn tag(&self, node: usize) -> &str {
        match &self.nodes[node] {
            Node::Element { tag, .. } => tag,
            Node::Text(_) => "",
        }
    }

    fn push(&mut self, open: &[usize], node: Node) -> usize {
        let id = self.nodes.len();
        self.nodes.push(node);
        if let Some(Node::Element { children, .. }) = open.last().and_then(|p| self.nodes.get_mut(*p)) {
            children.push(id);
        }
        id
    }

    /// `<li>`, `<p>`, `<dt>` et `<dd>` se ferment seuls.
    fn close_implied(&self, open: &mut Vec<usize>, name: &str) {
        let last = open.last().map(|n| self.tag(*n)).unwrap_or_default();
        let closes = match last {
            "p" => !INLINE.contains(&name) && !VOID.contains(&name) || name == "hr",
            "li" => name == "li",
            "dt" | "dd" => matches!(name, "dt" | "dd"),
            _ => false,
        };
        if closes {
            open.pop();
            // `<li><p>…<li>` ferme les deux.
            self.close_implied(open, name);
        }
    }

    fn text(&self, node: usize, out: &mut String) {
        match &self.nodes[node] {
            Node::Text(t) => out.push_str(t),
            Node::Element { tag, .. } if DROPPED.contains(&tag.as_str()) => {}
            Node::Element { tag, children, .. } => {
                let spaced = !INLINE.contains(&tag.as_str()) || tag == "br";
                if spaced {
                    out.push(' ');
                }
                children.iter().for_each(|c| self.text(*c, out));
                if spaced {
                    out.push(' ');
                }
            }
        }
    }

    fn blocks(&self, node: usize, line: &mut String, out: &mut Vec<String>) {
        let (tag, children) = match &self.nodes[node] {
            Node::Text(t) => return line.push_str(t),
            Node::Element { tag, .. } if DROPPED.contains(&tag.as_str()) => return,
            Node::Element { tag, children, .. } => (tag.as_str(), children),
        };
        if INLINE.contains(&tag) {
            if tag == "br" {
                line.push(' ');
            }
            // Un lien peut entourer un titre : ses blocs restent des blocs.
            children.iter().for_each(|c| self.blocks(*c, line, out));
            return;
        }
        flush(line, out);
        let mut text = String::new();
        let mark = match tag {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => Some("#".repeat(usize::from(tag.as_bytes()[1] - b'0')) + " "),
            "li" => Some("- ".into()),
            "blockquote" => Some("> ".into()),
            "p" | "dt" | "dd" => Some(String::new()),
            _ => None,
        };
        if tag == "pre" {
            self.raw(node, &mut text);
            if !text.trim().is_empty() {
                out.push(format!("```\n{}\n```", text.trim_matches('\n').replace("```", "``")));
            }
        } else if let Some(mark) = mark {
            self.text(node, &mut text);
            let text = compact(&text);
            if !text.is_empty() {
                out.push(mark + &text);
            }
        } else {
            children.iter().for_each(|c| self.blocks(*c, line, out));
            flush(line, out);
        }
    }

    /// Texte tel quel, pour le code.
    fn raw(&self, node: usize, out: &mut String) {
        match &self.nodes[node] {
            Node::Text(t) => out.push_str(t),
            Node::Element { tag, .. } if tag == "br" => out.push('\n'),
            Node::Element { children, .. } => children.iter().for_each(|c| self.raw(*c, out)),
        }
    }
}

fn compact(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn flush(line: &mut String, out: &mut Vec<String>) {
    let text = compact(&std::mem::take(line));
    if !text.is_empty() {
        out.push(text);
    }
}

/// Texte de l’article d’une page HTML, en Markdown simple.
pub fn html_text(html: &str) -> String {
    let page = Page::read(html);
    // Le premier `article` ou `main` ouvert ; toute la page sinon.
    let root = page.nodes.iter().position(|n| matches!(n, Node::Element { main: true, .. })).unwrap_or(0);
    let (mut line, mut out) = (String::new(), vec![]);
    if let Node::Element { children, .. } = &page.nodes[root] {
        children.iter().for_each(|c| page.blocks(*c, &mut line, &mut out));
    }
    flush(&mut line, &mut out);
    let mut text = String::new();
    for (i, block) in out.iter().enumerate() {
        if i > 0 {
            // Une liste reste d’un seul tenant.
            text.push_str(if block.starts_with("- ") && out[i - 1].starts_with("- ") { "\n" } else { "\n\n" });
        }
        text.push_str(block);
    }
    text
}

/// Note d’un article : titre, source, jour et texte.
pub fn offline(title: &str, source: &str, body: &str, html: bool, day: &str) -> Result<String, String> {
    let origin = url::Url::parse(source.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.username().is_empty() && u.password().is_none()).ok_or(BAD_LINK)?;
    let name: String = compact(title).chars().take(130).collect();
    if name.is_empty() || body.trim().is_empty() || body.chars().count() > MAX_TEXT {
        return Err(BAD_TEXT.into());
    }
    let content = if html { html_text(body) } else { body.trim().to_owned() };
    if content.is_empty() {
        return Err(EMPTY.into());
    }
    Ok(format!("# {name}\n\nSource · <{origin}>\nCapturé le {day}\n\n{content}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_page_keeps_its_article_and_loses_the_rest() {
        let page = r#"<!doctype html><html><head><title>Journal</title><style>p{color:red}</style></head><body>
<nav><ul><li>Accueil<li>Sport</ul></nav><script>if (a < b) { document.write("<p>pub</p>") }</script>
<article class="a > b"><header>Par la rédaction</header><h1>La <em>lumi&egrave;re</em></h1>
<p>Elle file&nbsp;droit<br>dans le vide &amp; l&#8217;air.<p>Sans <a href="/x">fin</a>, non ?
<ul><li>Miroir<li><p>Prisme</p></ul><blockquote><p>Que la lumière soit</p></blockquote>
<pre><code>let c = 299_792_458;
  // m/s</code></pre><div>Une ligne <b>libre</b><h2>Suite</h2>fin</div>
<figure><img src=x><figcaption>Photo</figcaption></figure><!-- <p>caché</p> --></article><footer>Mentions</footer></body></html>"#;
        let text = html_text(page);
        assert_eq!(
            text,
            "# La lumière\n\nElle file droit dans le vide & l’air.\n\nSans fin, non ?\n\n- Miroir\n- Prisme\n\n> Que la lumière soit\n\n```\nlet c = 299_792_458;\n  // m/s\n```\n\nUne ligne libre\n\n## Suite\n\nfin"
        );
        // Sans `article`, toute la page compte ; une page cassée ne bloque pas.
        assert_eq!(html_text("Bonjour <b>toi</b><div role=\"main\">Ici</div>"), "Ici");
        assert_eq!(html_text("a < b & c <p"), "a < b & c");
        assert_eq!(html_text(&"<div>".repeat(50_000)), "");
    }

    #[test]
    fn an_article_needs_a_plain_link_a_title_and_text() {
        let day = "2026-12-15";
        let note = offline("  La\n lumière ", " https://exemple.fr/a?b=1 ", "Texte\n", false, day).unwrap();
        assert_eq!(note, "# La lumière\n\nSource · <https://exemple.fr/a?b=1>\nCapturé le 2026-12-15\n\nTexte\n");
        for bad in ["exemple.fr", "file:///C:/a.html", "https://moi:secret@exemple.fr/"] {
            assert_eq!(offline("Titre", bad, "Texte", false, day).unwrap_err(), BAD_LINK);
        }
        assert_eq!(offline("", "https://exemple.fr", "Texte", false, day).unwrap_err(), BAD_TEXT);
        assert_eq!(offline("Titre", "https://exemple.fr", "<script>1</script>", true, day).unwrap_err(), EMPTY);
    }
}
