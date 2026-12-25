//! Liens entre notes, comme `linksIn()` et `linkIndex()` de la 0.8.3 : `[[cible]]`,
//! `[[cible|libellé]]` et `[libellé](cible.md)`, hors code et commentaires.

use std::collections::HashMap;

use crate::tags::normal;
use crate::vault::{Note, NoteId};

/// Un lien écrit dans une note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link<'a> {
    /// Cible telle qu’écrite, libellé d’un lien de note compris.
    pub target: &'a str,
    /// `[[…]]` plutôt que `[…](…)`.
    pub wiki: bool,
}

/// Longueur du code ou du commentaire qui commence `rest` : son contenu n’est pas du texte.
pub(crate) fn hidden(rest: &str) -> Option<usize> {
    let block = |open: &str, close: &str| rest.strip_prefix(open).map(|after| after.find(close).map_or(rest.len(), |j| open.len() + j + close.len()));
    block("```", "```").or_else(|| block("~~~", "~~~")).or_else(|| block("<!--", "-->")).or_else(|| {
        let after = rest.strip_prefix('`')?;
        let j = after.find(['`', '\n'])?;
        after[j..].starts_with('`').then_some(j + 2)
    })
}

/// Lien qui commence `rest` et sa longueur.
fn link_at(rest: &str) -> Option<(Link<'_>, usize)> {
    if let Some(after) = rest.strip_prefix("[[") {
        let j = after.find(['[', ']', '\n'])?;
        if j > 0 && after[j..].starts_with("]]") {
            return Some((Link { target: &after[..j], wiki: true }, j + 4));
        }
    }
    let after = rest.strip_prefix('[')?;
    let j = after.find([']', '\n'])?;
    let target = after[j..].strip_prefix("](")?;
    let at = 1 + j + 2;
    let (value, len) = match target.strip_prefix('<') {
        Some(inner) => {
            let k = inner.find(['>', '\n']).filter(|k| *k > 0 && inner[*k..].starts_with('>'))?;
            (&target[..k + 2], k + 2)
        }
        None => {
            let k = target.find(|c: char| c.is_whitespace() || matches!(c, '(' | ')')).filter(|k| *k > 0)?;
            (&target[..k], k)
        }
    };
    let mut tail = &target[len..];
    // Titre facultatif : ` "…"`.
    let bare = tail.trim_start_matches(' ');
    if bare.len() < tail.len()
        && let Some(title) = bare.strip_prefix('"')
    {
        let k = title.find(['"', '\n']).filter(|k| title[*k..].starts_with('"'))?;
        tail = &title[k + 1..];
    }
    tail.starts_with(')').then(|| (Link { target: value, wiki: false }, at + (target.len() - tail.len()) + 1))
}

/// Liens d’un texte, dans l’ordre.
pub fn links_in(text: &str) -> Vec<Link<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(['`', '~', '<', '[']) {
        rest = &rest[i..];
        if let Some(n) = hidden(rest) {
            rest = &rest[n..];
        } else if let Some((link, n)) = link_at(rest) {
            out.push(link);
            rest = &rest[n..];
        } else {
            rest = &rest[1..];
        }
    }
    out
}

fn decode(value: &str) -> Option<String> {
    if !value.contains('%') {
        return Some(value.to_owned());
    }
    let b = value.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'%' {
            let hex = value.get(i + 1..i + 3).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Cible sans ancre ni libellé, sans extension `.md`.
fn target_name(value: &str) -> String {
    let bare = value.split(['#', '|']).next().unwrap_or("").trim();
    let name = match decode(bare) {
        Some(d) => {
            let d = d.strip_prefix('<').unwrap_or(&d);
            d.strip_suffix('>').unwrap_or(d).to_owned()
        }
        None => bare.to_owned(),
    };
    match name.len().checked_sub(3) {
        Some(i) if name.is_char_boundary(i) && name[i..].eq_ignore_ascii_case(".md") => name[..i].to_owned(),
        _ => name,
    }
}

/// `https:`, `mailto:` ou `//hôte` : pas une note.
fn external(target: &str) -> bool {
    if target.starts_with("//") {
        return true;
    }
    target.find(':').is_some_and(|i| i > 0 && target[..i].chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '.' | '-')))
}

/// Chemin sans `.` ni `..` ; rien s’il sort du coffre.
fn normalized(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// Notes d’un coffre par chemin et par titre. Une cible ambiguë ne mène nulle part.
#[derive(Default)]
pub struct LinkIndex {
    by_path: HashMap<String, Option<NoteId>>,
    by_title: HashMap<String, Option<NoteId>>,
}

impl LinkIndex {
    pub fn new(notes: &[Note]) -> Self {
        let mut index = Self { by_path: HashMap::with_capacity(notes.len()), by_title: HashMap::with_capacity(notes.len()) };
        for (i, note) in notes.iter().enumerate() {
            index.by_path.entry(normal(&target_name_of(&note.path))).and_modify(|e| *e = None).or_insert(Some(NoteId(i)));
            index.by_title.entry(normal(&note.title)).and_modify(|e| *e = None).or_insert(Some(NoteId(i)));
        }
        index
    }

    fn exact(&self, name: &str) -> Option<NoteId> {
        self.by_path.get(&normal(name)).copied().flatten()
    }

    /// Note visée par `value`, écrite dans la note `source` (chemin).
    pub fn resolve(&self, value: &str, source: &str, wiki: bool) -> Option<NoteId> {
        let target = target_name(value);
        if target.is_empty() {
            return crate::blocks::block_target(value).and_then(|_| self.exact(&target_name_of(source)));
        }
        if external(&target) {
            return None;
        }
        let directory = source.rfind('/').map_or("", |i| &source[..=i]);
        if target.starts_with('/') {
            return self.exact(&normalized(&target)?);
        }
        let relative = normalized(&format!("{directory}{target}"));
        if !wiki || target.starts_with("./") || target.starts_with("../") {
            return self.exact(&relative?);
        }
        if target.contains('/') {
            return normalized(&target).and_then(|p| self.exact(&p)).or_else(|| self.exact(&relative?));
        }
        if !directory.is_empty()
            && let Some(id) = self.exact(&format!("{directory}{target}"))
        {
            return Some(id);
        }
        self.by_title.get(&normal(&target)).copied().flatten()
    }
}

/// Chemin d’une note sans son extension.
fn target_name_of(path: &str) -> String {
    match path.len().checked_sub(3) {
        Some(i) if path.is_char_boundary(i) && path[i..].eq_ignore_ascii_case(".md") => path[..i].to_owned(),
        _ => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(text: &str) -> Vec<&str> {
        links_in(text).iter().map(|l| l.target).collect()
    }

    #[test]
    fn links_are_read_outside_code_and_comments() {
        assert_eq!(targets("[[Un|libellé]] puis ![[Deux]] et [trois](a%20b.md \"titre\") et [q](<c d.md>)"), ["Un|libellé", "Deux", "a%20b.md", "<c d.md>"]);
        assert_eq!(targets("`[[non]]` ```\n[[non]]\n``` <!-- [[non]] --> [[oui]]"), ["oui"]);
        assert_eq!(targets("- [ ] tâche [[Lien]] [seul] [[cassé\n]] [vide]()"), ["Lien"]);
    }

    #[test]
    fn targets_resolve_like_the_reference() {
        let notes: Vec<Note> = ["A/Plan.md", "A/Suite.md", "B/Plan.md", "B/c d.md", "Seul.md", "B/Sous/Fin.md"].into_iter().map(|p| Note::new(p, "", 0)).collect();
        let index = LinkIndex::new(&notes);
        let to = |v: &str, from: &str, wiki| index.resolve(v, from, wiki).map(|id| notes[id.0].path.as_str());
        assert_eq!(to("Plan", "A/Suite.md", true), Some("A/Plan.md"), "le même dossier passe d’abord");
        assert_eq!(to("Plan", "Seul.md", true), None, "deux notes portent ce titre");
        assert_eq!(to("b/PLAN|ici", "Seul.md", true), Some("B/Plan.md"));
        assert_eq!(to("seul.md#Partie", "B/Plan.md", true), Some("Seul.md"));
        assert_eq!(to("c%20d.md", "B/Plan.md", false), Some("B/c d.md"));
        assert_eq!(to("Seul.md", "B/Plan.md", false), None, "un lien simple est relatif au dossier");
        assert_eq!(to("../Seul.md", "B/Plan.md", false), Some("Seul.md"));
        assert_eq!(to("../../Seul", "B/Plan.md", true), None);
        assert_eq!(to("/Seul", "B/Sous/Fin.md", true), Some("Seul.md"));
        assert_eq!(to("Sous/Fin", "B/Plan.md", true), Some("B/Sous/Fin.md"));
        assert_eq!(to("#^bloc-1", "B/Plan.md", true), Some("B/Plan.md"));
        assert_eq!(to("#Titre", "B/Plan.md", true), None);
        assert_eq!(to("https://exemple.fr/Seul", "Seul.md", false), None);
    }
}
