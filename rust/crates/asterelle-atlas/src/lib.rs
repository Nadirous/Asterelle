//! Atlas des notes. Au Lot 1 : projection Galaxie, 10 000 étoiles et plus, rendu GPU
//! instancié (quads GPUI), sélection et caméra.

pub mod model;
pub mod view;

pub use model::{GalaxyModel, Star};
pub use view::{Galaxy, GalaxyEvent};
