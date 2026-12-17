//! Mesure de « Mon atelier » sur 10 000 notes, dont 100 projets de 20 notes.
//! `cargo run --release -p asterelle-app --example mesure_projets`

use std::time::Instant;

use asterelle_studios::projects::{TEMPLATES, collect, create};

fn main() {
    let vault = asterelle_core::synthetic::vault(8_000, 7);
    let mut notes: Vec<(String, String, i64)> = vault.notes().iter().map(|n| (n.path.clone(), n.text.clone(), n.modified)).collect();
    for p in 0..100 {
        let template = TEMPLATES[p % TEMPLATES.len()];
        let (path, text) = create(&format!("Projet {p}"), template, |_| false).unwrap();
        let folder = path.rsplit_once('/').unwrap().0.to_owned();
        notes.push((path, text, p as i64));
        for n in 0..19 {
            notes.push((format!("{folder}/Note {n}.md"), format!("# Note {n}\n\n- [ ] Étape {n} @2026-12-{:02}\n- [x] Faite\n", 1 + n % 28), n as i64));
        }
    }
    let refs: Vec<(&str, &str, i64)> = notes.iter().map(|(p, t, m)| (p.as_str(), t.as_str(), *m)).collect();
    let mut times = Vec::new();
    let mut found = 0;
    for _ in 0..11 {
        let t = Instant::now();
        found = collect(&refs).len();
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    println!("{{\"notes\":{},\"projets\":{found},\"mediane_ms\":{:.2},\"max_ms\":{:.2}}}", refs.len(), times[5], times[10]);
}
