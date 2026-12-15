//! Cœur d’Asterelle : coffre, index des liens, tâches.
//!
//! L’interface ne lit ni n’écrit jamais le disque : elle passe par ce crate.

pub mod agenda;
pub mod backup;
pub mod date;
pub mod disk;
pub mod journal;
pub mod kv;
pub mod demo;
pub mod profile;
pub mod store;
pub mod synthetic;
mod vault;

pub use vault::{Note, NoteId, Task, Vault, wiki_links};
