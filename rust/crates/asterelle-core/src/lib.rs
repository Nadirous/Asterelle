//! Cœur d’Asterelle : coffre, index des liens, tâches.
//!
//! L’interface ne lit ni n’écrit jamais le disque : elle passe par ce crate.
//! Au Lot 1, seul le coffre de démonstration (en mémoire) et un coffre généré
//! pour les mesures sont disponibles. Le coffre sur disque arrive au Lot 2.

pub mod date;
pub mod demo;
pub mod synthetic;
mod vault;

pub use vault::{Note, NoteId, Task, Vault, wiki_links};
