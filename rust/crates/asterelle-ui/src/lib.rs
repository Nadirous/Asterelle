//! Système de design d’Asterelle.
//!
//! Un seul jeu de composants pour tous les écrans. Les couleurs, espacements, rayons,
//! polices et durées viennent de [`theme`].

pub mod assets;
pub mod components;
pub mod editor;
pub mod langue;
pub mod markdown;
pub mod scene;
pub mod sky;
pub mod star;
pub mod theme;

pub use assets::{Assets, load_fonts};
pub use theme::{ActiveTheme, Matter, Theme};
