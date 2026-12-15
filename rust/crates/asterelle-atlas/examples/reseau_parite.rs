//! Écrit en JSON le graphe du coffre de démonstration et la disposition Réseau calculée en Rust,
//! pour la comparer à `forceLayout` + `fitLayout` de la 0.8.3 (voir `rust/BENCH.md`).
use std::collections::HashMap;

use asterelle_atlas::graph::{GraphInput, network_layout};
use asterelle_core::NoteId;

fn main() {
    let v = match std::env::args().nth(1).as_deref() {
        Some("synthetique") => asterelle_core::synthetic::vault(2000, 7),
        Some("dix-mille") => asterelle_core::synthetic::vault(10_000, 7),
        _ => asterelle_core::demo::vault(),
    };
    let group = |id: NoteId| v.note(id).folder.clone();
    let started = std::time::Instant::now();
    let layout = network_layout(&GraphInput::from_vault(&v, group), &mut HashMap::new());
    eprintln!("disposition : {:.1} ms pour {} notes", started.elapsed().as_secs_f64() * 1000.0, v.len());
    let s = |t: &str| format!("{t:?}");
    let notes: Vec<String> = (0..v.len())
        .map(|i| format!("{{\"path\":{},\"group\":{},\"x\":{},\"y\":{}}}", s(&v.note(NoteId(i)).path), s(&group(NoteId(i))), layout[i][0], layout[i][1]))
        .collect();
    let edges: Vec<String> = v.edges().map(|(a, b)| format!("[{},{}]", s(&v.note(a).path), s(&v.note(b).path))).collect();
    println!("{{\"notes\":[{}],\"edges\":[{}]}}", notes.join(","), edges.join(","));
}
