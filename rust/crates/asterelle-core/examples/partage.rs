//! Preuve d’échange avec la 0.8.2 (`desktop/team-sharing.mjs`).
//! `partage host <coffre> <dossier> <invitation.json>` partage un dossier
//! jusqu’à la fin de l’entrée standard ; `partage join <invitation.json>` lit
//! la liste, la première note puis l’enregistre si le rôle le permet.

use std::sync::Arc;

use asterelle_core::share::{Invite, Remote, Sharing};
use asterelle_core::store::Store;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sharing = Sharing::new();
    match args.get(1).map(String::as_str) {
        Some("host") => {
            let root = std::path::PathBuf::from(&args[2]);
            let (store, _) = Store::open(&root, &root.with_extension("recup")).unwrap();
            let values = Invite {
                host: "127.0.0.1".into(),
                role: "editor".into(),
                title: "Preuve Rust".into(),
                expires: Some(chrono::Utc::now().timestamp_millis() + 3_600_000),
            };
            let (file, _) = sharing.invite(&args[3], &store, &values, Arc::new(|| true)).unwrap();
            std::fs::write(&args[4], serde_json::to_string_pretty(&file).unwrap()).unwrap();
            println!("prêt");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
        }
        Some("join") => {
            let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&args[2]).unwrap()).unwrap();
            let joined = sharing.join(&file).unwrap();
            println!("titre={} rôle={} notes={:?}", joined.title, joined.role, joined.notes.iter().map(|n| &n.0).collect::<Vec<_>>());
            let note = sharing.read(&joined.handle, &joined.notes[0].0).unwrap();
            println!("lu {} = {:?}", note.path, note.text);
            let saved = sharing.save(&joined.handle, &Remote { text: format!("{}Ajout Rust\n", note.text), ..note }).unwrap();
            println!("enregistré rev={}", &saved.rev[..8]);
        }
        _ => eprintln!("usage : partage host|join"),
    }
}
