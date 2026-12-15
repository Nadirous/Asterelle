//! Projection Galaxie, portée de `src/galaxy-model.mjs` (0.7.2) : centres des familles,
//! position des notes par spirale, poussière d’étoiles. Déterministe.

use std::f32::consts::PI;

use asterelle_core::{NoteId, Vault};

const TURN: f32 = 2.0 * PI;
const SPIRAL_CENTERS: [[f32; 3]; 5] = [[-4.44, -1.32, 0.42], [-3.05, 1.86, -0.52], [0.08, 0.14, 0.95], [3.17, -1.68, -0.08], [4.38, 1.54, 0.02]];
const PREFERRED: [&str; 5] = ["Études", "Alternance", "Création", "Montage", "Journal"];
/// Angles des repères de dossiers sur l’orbite quand il y a cinq familles (0.8.3).
const FOLDER_ANGLES: [f32; 5] = [3.56, 2.25, 1.36, 5.28, 0.17];

/// `orbitPoint()` de la 0.8.3 : ellipse inclinée de 15° qui entoure la galaxie.
pub fn orbit_point(angle: f32, scale: f32) -> [f32; 3] {
    let (x, y, tilt) = (6.9 * angle.cos() * scale, 3.12 * angle.sin() * scale, PI / 12.0);
    [x * tilt.cos() - y * tilt.sin(), x * tilt.sin() + y * tilt.cos(), 0.8 + 0.65 * angle.sin()]
}

/// Angles des repères sur l’orbite. Cinq familles : les angles fixes de la 0.8.3. Sinon,
/// chaque repère se place face à sa constellation, puis les repères trop proches s’écartent.
pub fn hub_angles(groups: &[Group]) -> Vec<f32> {
    if groups.len() == 5 {
        return FOLDER_ANGLES.to_vec();
    }
    let tilt = PI / 12.0;
    let mut angles: Vec<(usize, f32)> = groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let [x, y, _] = g.center;
            let (u, v) = (x * tilt.cos() + y * tilt.sin(), -x * tilt.sin() + y * tilt.cos());
            (i, (v / 3.12).atan2(u / 6.9).rem_euclid(TURN))
        })
        .collect();
    angles.sort_by(|a, b| a.1.total_cmp(&b.1));
    let gap = (TURN / groups.len().max(1) as f32).min(0.55);
    for _ in 0..8 {
        for k in 0..angles.len() {
            let next = (k + 1) % angles.len();
            if next == k {
                break;
            }
            let mut d = angles[next].1 - angles[k].1;
            if next == 0 {
                d += TURN;
            }
            if d < gap {
                let push = (gap - d) / 2.0;
                angles[k].1 -= push;
                angles[next].1 += push;
            }
        }
    }
    let mut out = vec![0.0; groups.len()];
    for (i, a) in angles {
        out[i] = a;
    }
    out
}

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

/// Les quatre façons de lire l’Atlas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Projection {
    /// Spirale de constellations autour de l’orbite (0.8.2).
    #[default]
    Galaxie,
    /// Amas répartis dans l’espace (`space` de la 0.8.3).
    Univers,
    /// Les amas se replient en deux hémisphères (`brain` de la 0.8.3).
    Cerveau,
    /// Disposition par forces : les notes liées se rapprochent.
    Reseau,
}

impl Projection {
    pub const ALL: [Projection; 4] = [Projection::Galaxie, Projection::Univers, Projection::Cerveau, Projection::Reseau];

    pub fn label(self) -> &'static str {
        match self {
            Projection::Galaxie => "Galaxie",
            Projection::Univers => "Univers",
            Projection::Cerveau => "Cerveau",
            Projection::Reseau => "Réseau",
        }
    }
}

/// `layouts` de la 0.8.3 : centre, échelle et inclinaison des cinq premiers amas.
const UNIVERSE_LAYOUTS: [[f32; 5]; 5] =
    [[-4.6, 2.1, 0.4, 1.08, -0.25], [3.7, 2.55, -0.2, 0.88, 0.35], [0.85, -0.15, 0.6, 1.48, -0.35], [-3.6, -2.25, 0.1, 0.84, 0.24], [4.5, -2.3, -0.5, 0.8, 0.38]];

/// `clusterLocation()` de la 0.8.3 : [x, y, z, échelle, inclinaison].
pub fn cluster_location(i: usize, total: usize) -> [f32; 5] {
    if total <= 5 {
        return UNIVERSE_LAYOUTS[i];
    }
    let angle = i as f32 * PI * 2.0 / total as f32 + 0.9;
    [5.4 * angle.cos(), 3.1 * angle.sin(), (i as f32).sin() * 1.6, (4.2 / total as f32).max(0.39), angle]
}

/// `brainPosition()` de la 0.8.3 : un point sur deux hémisphères striés.
pub fn brain_position(i: usize, total: usize, random: &mut Seeded, scale: f32) -> [f32; 3] {
    const REGIONS: [f32; 5] = [2.6, 1.35, 0.04, 3.8, 5.08];
    let center = if total == 5 { REGIONS[i] } else { i as f32 * 2.0 * PI / total.max(1) as f32 + 0.3 };
    let angle = center + (random.unit() - 0.5) * if total < 6 { 1.59 } else { 7.8 / total as f32 } * scale.min(1.0);
    let surface = if scale < 0.3 { 0.82 } else { 0.28 + 0.72 * random.unit().sqrt() };
    let groove = 1.0 + 0.040 * (13.0 * angle + surface * 14.0).sin() + 0.026 * (23.0 * angle - surface * 9.0).cos();
    let x = 4.30 * angle.cos() * surface * groove;
    let y = 2.53 * angle.sin() * surface * groove + 0.17 - x.max(0.0) * 0.10;
    let hemisphere = if random.unit() < 0.5 { -1.0 } else { 1.0 };
    let z = hemisphere * (0.11 + 1.79 * (1.0 - surface * surface).max(0.0).sqrt()) * (0.71 + random.unit() * 0.29);
    [x, y, z]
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
    /// Positions des étoiles de notes dans la projection Univers.
    pub universe: Vec<[f32; 3]>,
    /// Positions des étoiles de notes dans la projection Cerveau.
    pub brain: Vec<[f32; 3]>,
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
    // Deux bras comme en 0.8.3 ; une grande famille s’ouvre en disque, sinon ses notes
    // dessinent deux croissants pleins.
    let spread = if dust { 2.45 } else { 2.1 + 4.2 * ((count as f32 - 60.0) / 400.0).clamp(0.0, 1.0) };
    let phi = (index % 2) as f32 * PI + radius * 1.29 + (rng.unit() - 0.5) * spread;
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
        let mut universe = Vec::with_capacity(vault.len());
        let mut brain = Vec::with_capacity(vault.len());
        for (g, group) in groups.iter().enumerate() {
            for (k, id) in members[g].iter().enumerate() {
                let note = vault.note(*id);
                let mut local = Seeded::new(&note.path);
                let _phase = local.unit();
                let linked = vault.links(*id).len() + vault.backlinks(*id).len();
                star_of[id.0] = stars.len() as u32;
                // Univers et Cerveau : le même tirage que la 0.8.3 (`rng(note.path)`).
                let [cx, cy, cz, scale, tilt] = cluster_location(g, groups.len());
                let mut seeded = Seeded::new(&note.path);
                let a = k as f32 * 2.399_963;
                let r = (0.23 + 1.40 * ((k as f32 + 0.4) / members[g].len() as f32).sqrt()) * scale;
                let (x, y) = (r * a.cos() * 1.32, r * a.sin() * 0.70);
                universe.push([cx + x * tilt.cos() - y * tilt.sin(), cy + x * tilt.sin() + y * tilt.cos(), cz + (seeded.unit() - 0.5) * 0.8]);
                brain.push(brain_position(g, groups.len(), &mut seeded, 1.0));
                stars.push(Star {
                    pos: particle(group, k, members[g].len(), &mut local, false),
                    group: g as u16,
                    size: 5.6 + (((1 + linked) as f32).log2() * 1.5).min(6.0),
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
                    let size = 0.82 + rng.unit().powi(6) * 4.0;
                    let brightness = 0.038 + rng.unit().powi(4) * 0.38;
                    stars.push(Star { pos, group: g as u16, size, brightness, note: None });
                }
            }
        }
        let edges = vault.edges().map(|(a, b)| (star_of[a.0], star_of[b.0])).collect();
        // L’orbite des repères (6,9 × 3,12, inclinée) borne la vue d’ensemble.
        let extent = stars.iter().map(|s| s.pos[0].abs().max(s.pos[1].abs() * 1.6)).fold(7.2f32, f32::max);
        Self { groups, stars, note_count, edges, star_of, extent, universe, brain }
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
        // Chaque repère est plus près de sa constellation que la moyenne des autres.
        let angles = hub_angles(&m.groups);
        let dist = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        for (i, g) in m.groups.iter().enumerate() {
            let hub = orbit_point(angles[i], 1.0);
            let own = dist(hub, g.center);
            let others = m.groups.iter().map(|o| dist(hub, o.center)).sum::<f32>() / m.groups.len() as f32;
            assert!(own < others, "repère {i} : {own} contre {others}");
        }
    }

    #[test]
    fn universe_and_brain_follow_the_0_8_3_formulas() {
        let vault = asterelle_core::demo::vault();
        let m = GalaxyModel::build(&vault, 0);
        assert_eq!((m.universe.len(), m.brain.len()), (48, 48));
        // La première note de « Études » : k = 0, amas 0 de la table `layouts`.
        let first = m.stars.iter().position(|s| s.group == 0).unwrap();
        let note = vault.note(m.stars[first].note.unwrap());
        let mut rng = Seeded::new(&note.path);
        let r = (0.23 + 1.40 * (0.4 / m.groups[0].count as f32).sqrt()) * 1.08;
        let (x, y, tilt) = (r * 1.32, 0.0, -0.25f32);
        let expected = [-4.6 + x * tilt.cos() - y * tilt.sin(), 2.1 + x * tilt.sin() + y * tilt.cos(), 0.4 + (rng.unit() - 0.5) * 0.8];
        for (a, b) in m.universe[first].iter().zip(expected) {
            assert!((a - b).abs() < 1e-5);
        }
        // Cerveau : tout tient dans l’ellipse de 4,3 × 2,53 (plus les stries) et Études va vers la gauche.
        for p in &m.brain {
            assert!(p[0].abs() <= 4.3 * 1.07 && p[1].abs() <= 2.53 * 1.07 + 0.2, "{p:?}");
        }
        let left = m.stars[..m.note_count].iter().zip(&m.brain).filter(|(s, _)| s.group == 0).map(|(_, p)| p[0]).sum::<f32>();
        assert!(left < 0.0);
        assert_eq!(Projection::ALL.map(Projection::label), ["Galaxie", "Univers", "Cerveau", "Réseau"]);
    }

    #[test]
    fn orbit_surrounds_the_families_and_hubs_sit_on_it() {
        let vault = asterelle_core::demo::vault();
        let m = GalaxyModel::build(&vault, 0);
        let angles = hub_angles(&m.groups);
        for (i, g) in m.groups.iter().enumerate() {
            let p = orbit_point(angles[i], 1.0);
            let d = ((p[0] - g.center[0]).powi(2) + (p[1] - g.center[1]).powi(2)).sqrt();
            assert!(d > 1.0 && d < 6.0, "repère {i} à {d}");
        }
        // Le point de l’orbite à l’angle 0 est à 6,9 unités, incliné de 15°.
        let p = orbit_point(0.0, 1.0);
        assert!((p[0] - 6.9 * (PI / 12.0).cos()).abs() < 1e-4);
        assert!(m.extent >= 7.2);
    }
}
