use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

/// Indice d’une note dans son coffre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteId(pub usize);

#[derive(Clone, Debug)]
pub struct Note {
    /// Chemin relatif au coffre, avec `/`, extension comprise.
    pub path: String,
    pub title: String,
    /// Premier dossier du chemin, ou chaîne vide à la racine.
    pub folder: String,
    pub text: String,
    /// Jours depuis l’époque Unix.
    pub modified: i64,
}

impl Note {
    pub fn new(path: impl Into<String>, text: impl Into<String>, modified: i64) -> Self {
        let path = path.into();
        let file = path.rsplit('/').next().unwrap_or(&path);
        let title = match file.rsplit_once('.') {
            Some((name, ext)) if ext.eq_ignore_ascii_case("md") => name,
            _ => file,
        }
        .to_owned();
        let folder = path.split_once('/').map(|(f, _)| f.to_owned()).unwrap_or_default();
        Self { path, title, folder, text: text.into(), modified }
    }

    /// Texte sans le titre de premier niveau qui répète le nom de la note.
    pub fn body(&self) -> &str {
        let text = self.text.trim_start_matches('\u{feff}');
        match text.strip_prefix("# ") {
            Some(rest) => {
                let (first, after) = rest.split_once('\n').unwrap_or((rest, ""));
                if fold(first.trim()) == fold(&self.title) { after.trim_start_matches(['\n', '\r']) } else { text }
            }
            None => text,
        }
    }

    /// Premier paragraphe de prose, sans titre ni liste, pour les aperçus.
    pub fn summary(&self) -> &str {
        self.body()
            .split("\n\n")
            .map(str::trim)
            .find(|p| !p.is_empty() && !p.starts_with('#') && !p.starts_with('-'))
            .unwrap_or("")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub note: NoteId,
    pub label: String,
    pub done: bool,
}

/// Coffre en mémoire et ses liens résolus.
pub struct Vault {
    notes: Vec<Note>,
    outgoing: Vec<Vec<NoteId>>,
    incoming: Vec<Vec<NoteId>>,
}

/// Cibles des liens `[[cible]]` et `[[cible|libellé]]` d’un texte.
pub fn wiki_links(text: &str) -> impl Iterator<Item = &str> {
    text.split("[[").skip(1).filter_map(|chunk| {
        let inner = chunk.split_once("]]")?.0;
        let target = inner.split('|').next()?.split('#').next()?.trim();
        (!target.is_empty() && !target.contains('\n')).then_some(target)
    })
}

fn fold(value: &str) -> String {
    value.nfc().collect::<String>().to_lowercase()
}

impl Vault {
    pub fn new(notes: Vec<Note>) -> Self {
        let mut by_title: HashMap<String, NoteId> = HashMap::with_capacity(notes.len());
        for (i, note) in notes.iter().enumerate() {
            by_title.entry(fold(&note.title)).or_insert(NoteId(i));
            by_title.entry(fold(note.path.trim_end_matches(".md"))).or_insert(NoteId(i));
        }
        let mut incoming = vec![Vec::new(); notes.len()];
        let outgoing: Vec<Vec<NoteId>> = notes
            .iter()
            .enumerate()
            .map(|(i, note)| {
                let mut out: Vec<NoteId> = wiki_links(&note.text)
                    .filter_map(|t| by_title.get(&fold(t)).copied())
                    .filter(|t| t.0 != i)
                    .collect();
                out.sort();
                out.dedup();
                for t in &out {
                    incoming[t.0].push(NoteId(i));
                }
                out
            })
            .collect();
        Self { notes, outgoing, incoming }
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn note(&self, id: NoteId) -> &Note {
        &self.notes[id.0]
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn links(&self, id: NoteId) -> &[NoteId] {
        &self.outgoing[id.0]
    }

    pub fn backlinks(&self, id: NoteId) -> &[NoteId] {
        &self.incoming[id.0]
    }

    /// Paires orientées `(source, cible)` de tous les liens résolus.
    pub fn edges(&self) -> impl Iterator<Item = (NoteId, NoteId)> + '_ {
        self.outgoing
            .iter()
            .enumerate()
            .flat_map(|(i, out)| out.iter().map(move |t| (NoteId(i), *t)))
    }

    /// Dossiers de premier niveau, dans l’ordre de première apparition.
    pub fn folders(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = Vec::new();
        for note in &self.notes {
            if !seen.contains(&note.folder.as_str()) {
                seen.push(&note.folder);
            }
        }
        seen
    }

    /// Cases à cocher Markdown `- [ ]` et `- [x]` de tout le coffre.
    pub fn tasks(&self) -> Vec<Task> {
        let mut tasks = Vec::new();
        for (i, note) in self.notes.iter().enumerate() {
            for line in note.text.lines() {
                let line = line.trim_start();
                let (done, rest) = if let Some(r) = line.strip_prefix("- [ ] ") {
                    (false, r)
                } else if let Some(r) = line.strip_prefix("- [x] ").or_else(|| line.strip_prefix("- [X] ")) {
                    (true, r)
                } else {
                    continue;
                };
                tasks.push(Task { note: NoteId(i), label: rest.trim().to_owned(), done });
            }
        }
        tasks
    }

    /// Notes triées de la plus récente à la plus ancienne.
    pub fn recent(&self) -> Vec<NoteId> {
        let mut ids: Vec<NoteId> = (0..self.notes.len()).map(NoteId).collect();
        ids.sort_by(|a, b| self.notes[b.0].modified.cmp(&self.notes[a.0].modified).then(a.cmp(b)));
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_links_with_accents_aliases_and_backlinks() {
        let vault = Vault::new(vec![
            Note::new("A/Étoile.md", "# Étoile\n\nVoir [[cométe|la comète]] et [[Inconnue]].", 1),
            Note::new("B/Cométe.md", "Retour vers [[A/Étoile]].\n- [ ] Relire\n- [x] Noter", 2),
        ]);
        assert_eq!(vault.links(NoteId(0)), [NoteId(1)]);
        assert_eq!(vault.backlinks(NoteId(0)), [NoteId(1)]);
        assert_eq!(vault.note(NoteId(0)).body(), "Voir [[cométe|la comète]] et [[Inconnue]].");
        let tasks = vault.tasks();
        assert_eq!(tasks.len(), 2);
        assert!(!tasks[0].done && tasks[1].done);
        assert_eq!(vault.recent()[0], NoteId(1));
    }
}
