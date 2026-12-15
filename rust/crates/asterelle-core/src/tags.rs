//! Étiquettes d’une note, comme `noteTags()` de la 0.8.3 : propriété `tags` de l’en-tête
//! YAML, puis `#étiquette` dans le texte, hors code, commentaires et liens.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Minuscules NFC (`normal()` de la 0.8.3).
pub fn normal(value: &str) -> String {
    value.nfc().collect::<String>().to_lowercase()
}

/// Minuscules sans accents, espaces retirés (`fold()` de l’Atlas 0.8.3).
pub fn fold(value: &str) -> String {
    value.nfc().collect::<String>().to_lowercase().nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().trim().to_owned()
}

fn tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// `validTag` : segments de lettres, chiffres, `_` ou `-`, séparés par `/`.
fn valid(tag: &str) -> bool {
    !tag.is_empty() && tag.split('/').all(|s| !s.is_empty() && s.chars().all(tag_char))
}

fn search_tags(value: &str, out: &mut Vec<String>) {
    for part in value.split(|c: char| c.is_whitespace() || c == ',').filter(|p| !p.is_empty()) {
        let tag = normal(part.trim_start_matches('#'));
        if valid(&tag) {
            out.push(tag);
        }
    }
}

/// Retire un commentaire YAML (`# …`) hors guillemets.
fn without_comment(line: &str) -> &str {
    let (mut quote, mut prev_space) = (None, true);
    for (i, c) in line.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' && prev_space => return &line[..i],
            None => {}
        }
        prev_space = c == ' ' || c == '\t';
    }
    line
}

fn unquote(value: &str) -> &str {
    let v = value.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return &v[1..v.len() - 1];
        }
    }
    v
}

/// En-tête YAML en tête de texte : (propriétés, longueur totale).
fn frontmatter(text: &str) -> Option<(&str, usize)> {
    let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let rest = &text[start..];
    let first = rest.find('\n')?;
    if rest[..first].trim_end_matches(['\r', ' ', '\t']) != "---" {
        return None;
    }
    let body_start = start + first + 1;
    let mut at = body_start;
    for line in text[body_start..].split_inclusive('\n') {
        let bare = line.trim_end_matches(['\r', '\n', ' ', '\t']);
        if bare == "---" || bare == "..." {
            return Some((&text[body_start..at], at + line.len()));
        }
        at += line.len();
    }
    None
}

/// Remplace par des espaces le code, les commentaires HTML et les liens, sans toucher aux sauts de ligne.
fn mask(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let blank = |s: &str, out: &mut String| out.extend(s.chars().map(|c| if c == '\n' { '\n' } else { ' ' }));
    while let Some(i) = rest.find(['`', '~', '<', '[', '!']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let closing = |open: &str, close: &str, rest: &str| -> Option<usize> {
            rest.strip_prefix(open).map(|after| after.find(close).map_or(rest.len(), |j| open.len() + j + close.len()))
        };
        let skip = closing("```", "```", rest)
            .or_else(|| closing("~~~", "~~~", rest))
            .or_else(|| closing("<!--", "-->", rest))
            .or_else(|| {
                let after = rest.strip_prefix('`')?;
                let j = after.find(['`', '\n'])?;
                after[j..].starts_with('`').then_some(j + 2)
            })
            .or_else(|| {
                let r = rest.strip_prefix('!').unwrap_or(rest);
                let lead = rest.len() - r.len();
                let after = r.strip_prefix("[[")?;
                let j = after.find(['[', ']', '\n'])?;
                after[j..].starts_with("]]").then_some(lead + 2 + j + 2)
            })
            .or_else(|| {
                let r = rest.strip_prefix('!').unwrap_or(rest);
                let lead = rest.len() - r.len();
                let after = r.strip_prefix('[')?;
                let j = after.find([']', '\n'])?;
                let target = after[j..].strip_prefix("](")?;
                let k = target.find([')', '\n'])?;
                target[k..].starts_with(')').then_some(lead + 1 + j + 2 + k + 1)
            });
        match skip {
            Some(n) => {
                blank(&rest[..n], &mut out);
                rest = &rest[n..];
            }
            None => {
                let c = rest.chars().next().unwrap_or(' ');
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Étiquettes d’une note, sans doublon, dans l’ordre d’apparition, en minuscules.
pub fn note_tags(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let mut body = text;
    if let Some((properties, len)) = frontmatter(text) {
        let lines: Vec<&str> = properties.lines().collect();
        if let Some(offset) = lines.iter().position(|l| {
            let l = l.to_ascii_lowercase();
            l.strip_prefix("tags").is_some_and(|r| r.trim_start_matches([' ', '\t']).starts_with(':'))
        }) {
            let line = lines[offset];
            let inline = without_comment(&line[line.find(':').map_or(line.len(), |i| i + 1)..]).trim();
            if !inline.is_empty() {
                let inline = inline.trim_start_matches('[').trim_end_matches(']');
                for value in inline.split(',') {
                    search_tags(unquote(value), &mut tags);
                }
            } else {
                for line in &lines[offset + 1..] {
                    let item = line.trim_start_matches([' ', '\t']);
                    let Some(value) = item.strip_prefix('-').filter(|v| v.starts_with([' ', '\t'])) else { break };
                    search_tags(unquote(without_comment(value)), &mut tags);
                }
            }
        }
        body = &text[len..];
    }
    let masked: String = mask(body).nfc().collect();
    let mut prev: Option<char> = None;
    let mut chars = masked.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let starts = prev.is_none_or(|p| p.is_whitespace() || matches!(p, '(' | '[' | '{'));
        prev = Some(c);
        if c != '#' || !starts {
            continue;
        }
        let rest = &masked[i + 1..];
        let mut end = 0;
        let mut last_ok = 0;
        for (j, d) in rest.char_indices() {
            if tag_char(d) {
                end = j + d.len_utf8();
                last_ok = end;
            } else if d == '/' && end > 0 && rest[j + 1..].starts_with(tag_char) {
                end = j + 1;
            } else {
                break;
            }
        }
        // Une étiquette suivie de `/` sans segment ne compte pas (lookahead de la 0.8.3).
        let tail = rest[last_ok..].chars().next();
        if last_ok > 0 && !tail.is_some_and(|d| tag_char(d) || d == '/') {
            tags.push(normal(&rest[..last_ok]));
        }
        while chars.peek().is_some_and(|(j, _)| *j < i + 1 + last_ok) {
            prev = chars.next().map(|(_, d)| d);
        }
    }
    let mut seen = std::collections::HashSet::new();
    tags.retain(|t| seen.insert(t.clone()));
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_tags_skip_code_links_and_headings() {
        let text = "# Titre\n\nUne idée #Lumière et #projet/atelier.\n`#code` et [[Note#Section]] et C#.\n```\n#cache\n```\n(#entre)";
        assert_eq!(note_tags(text), ["lumière", "projet/atelier", "entre"]);
    }

    #[test]
    fn frontmatter_tags_inline_and_list() {
        assert_eq!(note_tags("---\ntags: [Études, \"révision\"] # note\n---\nTexte #études"), ["études", "révision"]);
        assert_eq!(note_tags("---\ntitre: x\ntags:\n  - un\n  - deux/trois\nautre: y\n---\n"), ["un", "deux/trois"]);
    }

    #[test]
    fn fold_removes_accents_and_case() {
        assert_eq!(fold(" Étoile Filante "), "etoile filante");
    }
}
