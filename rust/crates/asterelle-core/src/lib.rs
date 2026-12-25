//! Cœur d’Asterelle : coffre, index des liens, tâches.
//!
//! L’interface ne lit ni n’écrit jamais le disque : elle passe par ce crate.

pub mod agenda;
pub mod backup;
pub mod blocks;
pub mod date;
pub mod disk;
pub mod journal;
pub mod kv;
pub mod links;
pub mod migration;
pub mod demo;
pub mod preferences;
pub mod profile;
pub mod store;
pub mod synthetic;
pub mod share;
pub mod shortcut;
pub mod tags;
mod vault;

pub use vault::{Note, NoteId, Task, Vault};
pub mod zip;
