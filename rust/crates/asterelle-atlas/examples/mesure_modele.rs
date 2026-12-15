//! Temps de construction du modèle de galaxie et de l’index de recherche à 10 000 notes.
fn main() {
    let vault = asterelle_core::synthetic::vault(10_000, 7);
    for _ in 0..3 {
        let t = std::time::Instant::now();
        let m = asterelle_atlas::GalaxyModel::build(&vault, 60_000);
        let a = t.elapsed();
        let t = std::time::Instant::now();
        let v = asterelle_core::Vault::new(vault.notes().to_vec());
        let b = t.elapsed();
        println!("modèle {:.1} ms, index des liens {:.1} ms ({} étoiles, {} notes)", a.as_secs_f64() * 1e3, b.as_secs_f64() * 1e3, m.stars.len(), v.len());
    }
}
