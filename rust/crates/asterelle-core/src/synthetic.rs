//! Coffre généré pour les mesures (jusqu’à 10 000 notes et plus).
//! Jamais écrit sur disque.

use crate::{Note, Vault};

const WORDS: [&str; 40] = [
    "lumière", "étoile", "révision", "projet", "montage", "carnet", "spectre", "orbite", "méthode",
    "atelier", "équipe", "planning", "esquisse", "rythme", "palette", "théorie", "mesure", "récit",
    "cadre", "matière", "énergie", "courbe", "écoute", "signal", "trajet", "nuance", "repère",
    "fragment", "boussole", "horizon", "constellation", "prototype", "calque", "séance", "étude",
    "texture", "réglage", "relecture", "cahier", "observation",
];
const FOLDERS: [&str; 8] = ["Études", "Alternance", "Création", "Montage", "Journal", "Jeux", "Lectures", "Projets"];

/// Générateur congruentiel identique à `generator()` de `sky.mjs`.
pub struct Lcg(u32);

impl Lcg {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }
    pub fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 as f32 / 4_294_967_296.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next_f32() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

pub fn notes(count: usize, seed: u32) -> Vec<Note> {
    let mut rng = Lcg::new(seed);
    let title = |i: usize, rng: &mut Lcg| {
        let a = WORDS[rng.below(WORDS.len())];
        let b = WORDS[rng.below(WORDS.len())];
        format!("{} {b} {i}", capitalize(a))
    };
    let titles: Vec<String> = (0..count).map(|i| title(i, &mut rng)).collect();
    (0..count)
        .map(|i| {
            let folder = FOLDERS[(i * 7 + rng.below(3)) % FOLDERS.len()];
            let mut text = format!("# {}\n\n", titles[i]);
            for _ in 0..(3 + rng.below(6)) {
                for _ in 0..(8 + rng.below(10)) {
                    text.push_str(WORDS[rng.below(WORDS.len())]);
                    text.push(' ');
                }
                text.push_str(".\n");
            }
            text.push_str("\n## Liens\n\n");
            for _ in 0..(1 + rng.below(3)) {
                let near = (i + 1 + rng.below(40)) % count.max(1);
                text.push_str(&format!("- [[{}]]\n", titles[near]));
            }
            Note::new(format!("{folder}/{}.md", titles[i]), text, 20_000 + (i % 400) as i64)
        })
        .collect()
}

pub fn vault(count: usize, seed: u32) -> Vault {
    Vault::new(notes(count, seed))
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
