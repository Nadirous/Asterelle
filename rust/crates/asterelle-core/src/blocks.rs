//! Blocs adressables d’une note (`note-blocks.mjs` de la 0.8.3) : une ligne de texte qui finit
//! par ` ^identifiant` se vise avec `[[note#^identifiant]]`.

fn valid(id: &str) -> bool {
    (1..=72).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Marque en fin de ligne : longueur du texte qui la précède, identifiant.
pub fn block_marker(line: &str) -> Option<(usize, &str)> {
    let bare = line.trim_end_matches([' ', '\t']);
    let at = bare.rfind('^')?;
    let id = &bare[at + 1..];
    let before = bare[..at].trim_end_matches([' ', '\t']);
    (valid(id) && before.len() < at).then_some((before.len(), id))
}

/// Identifiant de bloc visé par un lien `note#^identifiant|libellé`.
pub fn block_target(link: &str) -> Option<&str> {
    let link = link.split('|').next()?;
    let id = &link[link.rfind("#^")? + 2..];
    valid(id).then_some(id)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteBlock {
    /// Numéro de la ligne dans la note.
    pub line: usize,
    /// Vide tant que le bloc n’a pas d’identifiant.
    pub id: String,
    pub text: String,
}

fn fence(line: &str) -> Option<&'static str> {
    let l = line.trim_start();
    ["```", "~~~"].into_iter().find(|f| l.starts_with(f))
}

/// Lignes de texte d’une note, sans en-tête, code, séparateurs ni commentaires.
pub fn note_blocks(text: &str) -> Vec<NoteBlock> {
    let mut out = Vec::new();
    let mut open: Option<&str> = None;
    let mut header = text.lines().next().is_some_and(|l| l.trim_start_matches('\u{feff}').trim() == "---");
    for (line, raw) in text.lines().enumerate() {
        if header {
            header = line == 0 || !matches!(raw.trim_end(), "---" | "...");
            continue;
        }
        if let Some(mark) = fence(raw) {
            match open {
                None => open = Some(mark),
                Some(o) if o == mark => open = None,
                _ => {}
            }
            continue;
        }
        let bare = raw.trim();
        if open.is_some() || bare.is_empty() || bare.starts_with("<!--") || bare.len() >= 3 && bare.bytes().all(|b| b == b'-') {
            continue;
        }
        let (text, id) = match block_marker(raw) {
            Some((end, id)) => (raw[..end].to_owned(), id.to_owned()),
            None => (raw.to_owned(), String::new()),
        };
        out.push(NoteBlock { line, id, text });
    }
    out
}

/// Donne l’identifiant `new` au bloc de la ligne `line`. Un bloc déjà marqué garde le sien.
pub fn tag_block(text: &str, line: usize, new: &str) -> Result<(String, String), &'static str> {
    let blocks = note_blocks(text);
    let block = blocks.iter().find(|b| b.line == line).filter(|_| valid(new)).ok_or("Choisis un bloc de texte disponible.")?;
    if !block.id.is_empty() {
        return Ok((text.to_owned(), block.id.clone()));
    }
    if blocks.iter().any(|b| b.id == new) {
        return Err("Cet identifiant est déjà pris.");
    }
    let mut out = String::with_capacity(text.len() + new.len() + 2);
    for (i, raw) in text.split_inclusive('\n').enumerate() {
        if i == line {
            let bare = raw.trim_end_matches(['\r', '\n']);
            out.push_str(bare.trim_end());
            out.push_str(" ^");
            out.push_str(new);
            out.push_str(&raw[bare.len()..]);
        } else {
            out.push_str(raw);
        }
    }
    Ok((out, new.to_owned()))
}

/// Une partie de note : son titre et le texte jusqu’au titre suivant de même rang ou plus haut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockSection {
    pub title: String,
    pub body: String,
    pub line: usize,
}

/// `## Titre` : rang et texte.
fn heading(line: &str) -> Option<(usize, &str)> {
    let rest = line.trim_start_matches('#');
    let rank = line.len() - rest.len();
    let title = rest.trim_start();
    ((1..=6).contains(&rank) && title.len() < rest.len() && !title.is_empty()).then_some((rank, title))
}

pub fn block_sections(text: &str) -> Vec<BlockSection> {
    let lines: Vec<&str> = text.lines().collect();
    let heads: Vec<(usize, usize, String)> = note_blocks(text).iter().filter_map(|b| heading(&b.text).map(|(rank, title)| (b.line, rank, title.trim_end().to_owned()))).collect();
    let mut out = Vec::new();
    for (i, (line, rank, title)) in heads.iter().enumerate() {
        let end = heads[i + 1..].iter().find(|h| h.1 <= *rank).map_or(lines.len(), |h| h.0);
        let body = lines[line + 1..end].join("\n").trim().to_owned();
        if !body.is_empty() {
            out.push(BlockSection { title: title.clone(), body, line: *line });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\ntags: [a]\n---\n# Optique\n\nLa lumière file droit. ^droit\n---\n```\ncode ^non\n```\n<!-- caché -->\n## Miroirs\r\nAngle égal\n### Courbes\nFoyer\n## Vide\n\n## Lentilles\nFin";

    #[test]
    fn blocks_skip_headers_code_and_rules() {
        let b: Vec<(usize, String, String)> = note_blocks(NOTE).into_iter().map(|b| (b.line, b.id, b.text)).collect();
        assert_eq!(b[0], (3, "".into(), "# Optique".into()));
        assert_eq!(b[1], (5, "droit".into(), "La lumière file droit.".into()));
        assert_eq!(b.iter().map(|b| b.0).collect::<Vec<_>>(), [3, 5, 11, 12, 13, 14, 15, 17, 18]);
        assert_eq!(block_marker("a^b"), None, "il faut une espace avant la marque");
        assert_eq!(block_target("Dossier/Note#^droit|ici"), Some("droit"));
        assert_eq!(block_target("Note#Titre"), None);
    }

    #[test]
    fn a_block_gets_one_identifier_and_the_rest_stays_as_is() {
        let (text, id) = tag_block(NOTE, 11, "bloc-1").unwrap();
        assert_eq!(id, "bloc-1");
        assert_eq!(text, NOTE.replace("## Miroirs\r\n", "## Miroirs ^bloc-1\r\n"));
        assert_eq!(tag_block(NOTE, 5, "autre").unwrap(), (NOTE.to_owned(), "droit".to_owned()));
        assert!(tag_block(NOTE, 12, "droit").is_err());
        assert!(tag_block(NOTE, 8, "code").is_err());
        assert!(tag_block(NOTE, 12, "avec espace").is_err());
    }

    #[test]
    fn sections_end_at_the_next_heading_of_the_same_rank() {
        let s = block_sections(NOTE);
        assert_eq!(s.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Optique", "Miroirs", "Courbes", "Lentilles"]);
        assert_eq!(s[1].body, "Angle égal\n### Courbes\nFoyer");
        assert_eq!(s[2].body, "Foyer");
    }
}
