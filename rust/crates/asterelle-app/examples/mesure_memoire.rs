//! Mesure de la mémoire sur 10 000 notes synthétiques : construction, recherche, chemin, correspondances.
//! `cargo run --release -p asterelle-app --example mesure_memoire`

use std::time::Instant;

use asterelle_agents::matches::suggestions;
use asterelle_agents::memory::{search, Memory, Note};

fn main() {
    let vault = asterelle_core::synthetic::vault(10_000, 7);
    let notes = vault.notes();
    let start = Instant::now();
    let edges: Vec<(String, String)> = vault.edges().map(|(a, b)| (notes[a.0].path.clone(), notes[b.0].path.clone())).collect();
    let list: Vec<Note> = notes.iter().map(|n| Note { path: n.path.clone(), rev: String::new(), modified: n.modified, text: n.text.clone() }).collect();
    let m = Memory::new(list, &edges);
    let build = start.elapsed();
    let t = Instant::now();
    m.warm();
    let warm_build = t.elapsed();
    let (a, b) = (notes[0].path.clone(), notes[notes.len() - 1].path.clone());
    let t = Instant::now();
    let hits = search(&m, "lumière", 18).len();
    let search_ms = t.elapsed();
    let t = Instant::now();
    let _ = search(&m, "lumière", 18).len();
    let warm_ms = t.elapsed();
    let t = Instant::now();
    let route = m.route(&a, &b).len();
    let route_ms = t.elapsed();
    let t = Instant::now();
    let found = suggestions(&m, &a, &|| false).len();
    let matches_ms = t.elapsed();
    println!(
        "{{\"notes\":{},\"liens\":{},\"construction_ms\":{:.1},\"preparation_arriere_plan_ms\":{:.1},\"recherche_ms\":{:.2},\"recherche_suivante_ms\":{:.2},\"resultats\":{hits},\"chemin_ms\":{:.2},\"etapes\":{route},\"correspondances_ms\":{:.1},\"proposees\":{found}}}",
        m.len(),
        m.unique_links,
        build.as_secs_f64() * 1e3,
        warm_build.as_secs_f64() * 1e3,
        search_ms.as_secs_f64() * 1e3,
        warm_ms.as_secs_f64() * 1e3,
        route_ms.as_secs_f64() * 1e3,
        matches_ms.as_secs_f64() * 1e3
    );
}
