//! Projection Galaxie, portée de `src/galaxy-model.mjs` (0.7.2) : centres des familles,
//! position des notes par spirale, poussière d’étoiles. Déterministe.

use std::f32::consts::PI;

use asterelle_core::{NoteId, Vault};

const TURN: f32 = 2.0 * PI;
const SPIRAL_CENTERS: [[f32; 3]; 5] = [[-4.44, -1.32, 0.42], [-3.05, 1.86, -0.52], [0.08, 0.14, 0.95], [3.17, -1.68, -0.08], [4.38, 1.54, 0.02]];
const PREFERRED: [&str; 5] = ["Études", "Alternance", "Création", "Montage", "Journal"];

/// `seeded()` de la 0.7.2 : FNV-1a sur les unités UTF-16, puis générateur congruentiel.
pub struct Seeded(u32);

impl Seeded {
    pub fn new(text: &str) -> Self {
        let mut v: u32 = 2_166_136_261;
        for unit in text.encode_utf16() {
            v = (v ^ unit as u32).wrapping_mul(16_777_619);
        }
        Self(v)
    }
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 as f64 / 4_294_967_296.0) as f32
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    pub name: String,
    pub center: [f32; 3],
    pub scale: f32,
    pub count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Star {
    /// Position monde (repère de la 0.7.2 : y vers le haut).
    pub pos: [f32; 3],
    pub group: u16,
    /// Rayon en points à l’échelle 1.
    pub size: f32,
    pub brightness: f32,
    /// Note représentée, ou poussière décorative.
    pub note: Option<NoteId>,
}

pub struct GalaxyModel {
    pub groups: Vec<Group>,
    /// Étoiles des notes d’abord, puis poussière.
    pub stars: Vec<Star>,
    pub note_count: usize,
    /// Arêtes entre indices d’étoiles de notes.
    pub edges: Vec<(u32, u32)>,
    /// `star_of[note]` : indice de l’étoile d’une note.
    pub star_of: Vec<u32>,
    /// Rayon monde qui contient toute la galaxie.
    pub extent: f32,
}

fn center_for(index: usize, total: usize) -> [f32; 3] {
    if total <= 5 {
        return SPIRAL_CENTERS[index];
    }
    let arm = index % 2;
    let rank = index / 2;
    let radius = 1.15 + 4.4 * (rank + 1) as f32 / (total as f32 / 2.0).ceil();
    let theta = arm as f32 * PI + radius * 0.48 - 0.96;
    [radius * theta.cos(), radius * 0.52 * theta.sin(), 0.4 * theta.cos()]
}

fn particle(group: &Group, index: usize, count: usize, rng: &mut Seeded, dust: bool) -> [f32; 3] {
    let radius = if dust {
        (-2.0 * rng.unit().max(0.001).ln()).sqrt().min(3.0) * 0.68
    } else {
        ((index as f32 + 0.35) / count.max(1) as f32).sqrt() * 1.56
    } * group.scale;
    let _angle = 2.399_963 * index as f32 + (rng.unit() - 0.5) * 0.8;
    let phi = (index % 2) as f32 * PI + radius * 1.29 + (rng.unit() - 0.5) * if dust { 2.45 } else { 2.1 };
    let depth = (rng.unit() - 0.5) * group.scale;
    let c = group.center;
    [c[0] + radius * phi.cos() * 1.25, c[1] + radius * phi.sin() * 0.66, c[2] + depth]
}

impl GalaxyModel {
    /// `dust` : nombre de grains décoratifs (0 pour les tests).
    pub fn build(vault: &Vault, dust: usize) -> Self {
        // Familles = dossiers de premier niveau, ordre préféré puis alphabétique.
        let mut names: Vec<String> = vault.folders().into_iter().map(str::to_owned).collect();
        names.sort_by(|a, b| {
            let rank = |n: &str| PREFERRED.iter().position(|p| *p == n).unwrap_or(PREFERRED.len());
            rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
        });
        let total = names.len().max(1);
        let mut members: Vec<Vec<NoteId>> = vec![Vec::new(); names.len()];
        for (i, note) in vault.notes().iter().enumerate() {
            let g = names.iter().position(|n| *n == note.folder).unwrap_or(0);
            members[g].push(NoteId(i));
        }
        let groups: Vec<Group> = names
            .iter()
            .enumerate()
            .map(|(i, name)| Group {
                name: name.clone(),
                center: center_for(i, total),
                scale: (5.7 / total as f32).clamp(0.23, 1.05),
                count: members[i].len(),
            })
            .collect();
        let mut stars = Vec::with_capacity(vault.len() + dust);
        let mut star_of = vec![0u32; vault.len()];
        for (g, group) in groups.iter().enumerate() {
            for (k, id) in members[g].iter().enumerate() {
                let note = vault.note(*id);
                let mut local = Seeded::new(&note.path);
                let _phase = local.unit();
                let linked = vault.links(*id).len() + vault.backlinks(*id).len();
                star_of[id.0] = stars.len() as u32;
                stars.push(Star {
                    pos: particle(group, k, members[g].len(), &mut local, false),
                    group: g as u16,
                    size: 2.4 + ((1 + linked) as f32).log2().min(4.0) * 0.6,
                    brightness: 0.72 + 0.08 * (k % 5) as f32,
                    note: Some(*id),
                });
            }
        }
        let note_count = stars.len();
        if !groups.is_empty() {
            for (g, group) in groups.iter().enumerate() {
                let mut rng = Seeded::new(&format!("{} poussière", group.name));
                let len = dust / groups.len() + usize::from(g < dust % groups.len());
                for k in 0..len {
                    let pos = particle(group, k, len, &mut rng, true);
                    let size = 0.45 + rng.unit().powi(6) * 1.6;
                    let brightness = 0.05 + rng.unit().powi(4) * 0.4;
                    stars.push(Star { pos, group: g as u16, size, brightness, note: None });
                }
            }
        }
        let edges = vault.edges().map(|(a, b)| (star_of[a.0], star_of[b.0])).collect();
        let extent = stars.iter().map(|s| s.pos[0].abs().max(s.pos[1].abs() * 1.6)).fold(1.0f32, f32::max);
        let _ = TURN;
        Self { groups, stars, note_count, edges, star_of, extent }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_matches_javascript() {
        // FNV-1a de « a » = 0xe40c292c, comme Math.imul dans seeded().
        assert_eq!(Seeded::new("a").0, 0xe40c292c);
        let mut r = Seeded::new("a");
        let expected = 0xe40c292cu32.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) as f64 / 4_294_967_296.0;
        assert!((r.unit() as f64 - expected).abs() < 1e-6);
    }

    #[test]
    fn demo_galaxy_places_five_families_on_the_spiral() {
        let vault = asterelle_core::demo::vault();
        let m = GalaxyModel::build(&vault, 0);
        assert_eq!(m.groups.len(), 5);
        assert_eq!(m.groups[0].name, "Études");
        assert_eq!(m.note_count, 48);
        assert_eq!(m.stars.len(), 48);
        assert!(m.edges.len() > 100);
        // Chaque note reste près du centre de sa famille.
        for s in &m.stars {
            let c = m.groups[s.group as usize].center;
            let d = ((s.pos[0] - c[0]).powi(2) + (s.pos[1] - c[1]).powi(2)).sqrt();
            assert!(d < 2.5, "étoile trop loin : {d}");
        }
        // Déterministe.
        let again = GalaxyModel::build(&vault, 0);
        assert_eq!(m.stars[7].pos, again.stars[7].pos);
    }

    #[test]
    fn ten_thousand_notes_and_dust() {
        let vault = asterelle_core::synthetic::vault(10_000, 7);
        let m = GalaxyModel::build(&vault, 4000);
        assert_eq!(m.note_count, 10_000);
        assert_eq!(m.stars.len(), 14_000);
        assert_eq!(m.groups.len(), 8);
    }
}
